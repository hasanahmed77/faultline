//! Tells the story of a cluster that loses its leader: who is elected, what a crash does, who takes over.

use std::io::{self, Write};
use std::time::Duration;

use crate::args::ElectionOptions;
use faultline_raft::{MAX_ELECTION_TIMEOUT, MIN_ELECTION_TIMEOUT, Raft, Role, Term, cluster};
use faultline_sim::network::NetworkConfig;
use faultline_sim::node::NodeId;
use faultline_sim::simulation::Simulation;

/// How long to wait for a leader before giving up. Only a very bad network needs this long.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long to watch the cluster between one part of the story and the next.
const PAUSE: Duration = Duration::from_secs(2);

pub fn run(options: &ElectionOptions, mut output: impl Write) -> io::Result<()> {
    let config = NetworkConfig {
        min_delay: Duration::from_millis(10),
        max_delay: Duration::from_millis(50),
        loss_percent: options.loss_percent,
    };
    let mut story = Story {
        simulation: Simulation::new(options.seed, config, cluster(options.servers)),
        output: &mut output,
    };
    story.tell()?;

    writeln!(
        output,
        "\nTo see this run again: faultline election --seed {} --loss {} --servers {}",
        options.seed, options.loss_percent, options.servers
    )?;
    output.flush()
}

struct Story<W> {
    simulation: Simulation<Raft<()>>,
    output: W,
}

impl<W: Write> Story<W> {
    fn tell(&mut self) -> io::Result<()> {
        if self.wait_for_leader_after(0)?.is_none() {
            return self.give_up();
        }
        self.watch_for(PAUSE)?;
        // On a bad network, that leader may have been replaced by now.
        let Some((old_leader, old_term)) = self.wait_for_leader_after(0)? else {
            return self.give_up();
        };

        let crashed_at = self.simulation.now();
        self.simulation.crash(old_leader);
        writeln!(self.output)?;
        self.line(old_leader, "CRASHED")?;

        let Some((new_leader, new_term)) = self.wait_for_leader_after(old_term)? else {
            return self.give_up();
        };
        let gap = self.simulation.now() - crashed_at;
        self.watch_for(PAUSE)?;

        self.simulation.restart(old_leader);
        writeln!(self.output)?;
        self.line(old_leader, "restarted")?;
        self.watch_for(PAUSE)?;

        writeln!(self.output, "\nAt the end:")?;
        for server in self.simulation.nodes() {
            let role = match server.role() {
                Role::Follower { .. } => "follower",
                Role::Candidate { .. } => "asking for votes",
                Role::Leader { .. } => "LEADER",
            };
            let (id, term) = (server.id(), server.term());
            writeln!(self.output, "  {id}: {role}, term {term}")?;
        }
        writeln!(
            self.output,
            "\n{new_leader} replaced {old_leader}, and leads term {new_term}.\n\
             There was no leader for {:.3} s. A crashed leader can't say goodbye, so the others\n\
             ask for votes {} to {} s after they last heard from it. Lost or split votes add more.",
            gap.as_secs_f64(),
            MIN_ELECTION_TIMEOUT.as_secs(),
            MAX_ELECTION_TIMEOUT.as_secs(),
        )
    }

    fn give_up(&mut self) -> io::Result<()> {
        writeln!(
            self.output,
            "\nNo leader was elected within {} s. Too many messages are being lost.",
            PATIENCE.as_secs()
        )
    }

    /// Runs until there is a leader in a term after `term`, unless that takes too long.
    fn wait_for_leader_after(&mut self, term: Term) -> io::Result<Option<(NodeId, Term)>> {
        let deadline = self.simulation.now() + PATIENCE;
        loop {
            // A leader that was cut off may not know that it's been replaced. The newest is the real one.
            let leaders = self.simulation.nodes().iter().filter(|s| s.is_leader());
            let newest = leaders
                .map(|s| (s.id(), s.term()))
                .max_by_key(|(_, term)| *term);
            if let Some((_, newest_term)) = newest
                && newest_term > term
            {
                return Ok(newest);
            }
            if !self.step(deadline)? {
                return Ok(None);
            }
        }
    }

    fn watch_for(&mut self, time: Duration) -> io::Result<()> {
        let end = self.simulation.now() + time;
        while self.step(end)? {}
        Ok(())
    }

    /// Handles one event and prints what it changed. Returns false once nothing is left before `end`.
    fn step(&mut self, end: Duration) -> io::Result<bool> {
        let before = self.glimpses();
        let more = self.simulation.step_until(end);
        for (id, (old, new)) in (0..).map(NodeId).zip(before.iter().zip(self.glimpses())) {
            for change in changes(id, old, &new) {
                self.line(id, &change)?;
            }
        }
        Ok(more)
    }

    fn glimpses(&self) -> Vec<Glimpse> {
        let glimpse = |server: &Raft<()>| Glimpse {
            term: server.term(),
            voted_for: server.voted_for(),
            is_candidate: matches!(server.role(), Role::Candidate { .. }),
            is_leader: server.is_leader(),
        };
        self.simulation.nodes().iter().map(glimpse).collect()
    }

    fn line(&mut self, id: NodeId, what: &str) -> io::Result<()> {
        let time = self.simulation.now().as_secs_f64();
        writeln!(self.output, "{time:>7.3} s  {id} {what}")
    }
}

/// The parts of a server that the story is about.
struct Glimpse {
    term: Term,
    voted_for: Option<NodeId>,
    is_candidate: bool,
    is_leader: bool,
}

/// Puts what changed about a server into words.
fn changes(id: NodeId, old: &Glimpse, new: &Glimpse) -> Vec<String> {
    let term = new.term;
    let is_new_term = term != old.term;
    let mut changes = Vec::new();

    if old.is_leader && !new.is_leader {
        changes.push("steps down".to_string());
    }
    if new.is_candidate && is_new_term {
        changes.push(format!("asks for votes in term {term}"));
    } else if new.is_leader && !old.is_leader {
        changes.push(format!("is the LEADER of term {term}"));
    } else if let Some(choice) = new.voted_for
        && choice != id
        && (is_new_term || old.voted_for.is_none())
    {
        changes.push(format!("votes for {choice} in term {term}"));
    } else if is_new_term {
        changes.push(format!("joins term {term}"));
    }
    changes
}
