//! A cluster whose rules are checked after every event.

use std::collections::BTreeMap;
use std::time::Duration;

use faultline_raft::{Index, Message, Term, cluster};
use faultline_sim::network::NetworkConfig;
use faultline_sim::node::NodeId;
use faultline_sim::simulation::Simulation;
use faultline_sim::trace::Record;

pub type Command = String;
pub type Raft = faultline_raft::Raft<Command>;
pub type LogEntry = faultline_raft::LogEntry<Command>;

pub struct Checked {
    pub seed: u64,
    pub simulation: Simulation<Raft>,
    /// Who has led each term, over the whole run.
    pub leaders: BTreeMap<Term, NodeId>,
    /// Every change that was ever confirmed, and the term in which that happened. Nothing may be
    /// removed from this or altered.
    pub confirmed: Vec<(LogEntry, Term)>,
    /// Who each server has voted for in each term, going by the messages it really sent. Unlike its
    /// memory, this can't be lost in a crash.
    votes: BTreeMap<(NodeId, Term), NodeId>,
    /// Every entry ever written, by place and term, with the term of the entry before it.
    written: BTreeMap<(Index, Term), (LogEntry, Term)>,
    /// How much of the trace has been checked.
    trace_read: usize,
    /// The term, vote and number of confirmed changes of each server after the last event.
    before: Vec<(Term, Option<NodeId>, Index)>,
}

impl Checked {
    pub fn new(seed: u64, size: u32, config: NetworkConfig) -> Self {
        Self {
            seed,
            simulation: Simulation::new(seed, config, cluster(size)),
            leaders: BTreeMap::new(),
            confirmed: Vec::new(),
            votes: BTreeMap::new(),
            written: BTreeMap::new(),
            trace_read: 0,
            before: vec![(0, None, 0); size as usize],
        }
    }

    pub fn run_until(&mut self, end: Duration) {
        while self.simulation.step_until(end) {
            self.check_rules();
        }
    }

    pub fn check_rules(&mut self) {
        let has_saved = self.check_trace();
        let confirmed_before = self.confirmed.len();
        for id in (0..self.before.len() as u32).map(NodeId) {
            self.check_election_rules(id);
            self.check_confirmed_by(id);
        }
        if has_saved || self.confirmed.len() > confirmed_before {
            self.check_confirmed_are_safe();
        }
    }

    /// Checks what servers sent and saved during the last event. Returns whether any disk may have changed.
    fn check_trace(&mut self) -> bool {
        let trace = self.simulation.trace();
        let mut has_saved = false;
        for entry in &trace[self.trace_read..] {
            let at = format_args!("seed {}, {:?}", self.seed, entry.time);
            let (from, term, choice) = match &entry.record {
                // A crash can leave a save on disk that was never reported as done.
                Record::Saved { node, .. } | Record::Crashed(node) => {
                    has_saved = true;
                    let log = self.simulation.node(*node).log();
                    check_log(&mut self.written, log, *node, at);
                    continue;
                }
                // Asking for votes is a promise to vote for oneself.
                Record::Sent {
                    from,
                    message: Message::RequestVote { term, .. },
                    ..
                } => (*from, *term, *from),
                Record::Sent {
                    from,
                    to,
                    message:
                        Message::Vote {
                            term,
                            granted: true,
                        },
                    ..
                } => (*from, *term, *to),
                _ => continue,
            };
            let first = *self.votes.entry((from, term)).or_insert(choice);
            assert_eq!(
                first, choice,
                "{at}: {from} voted for two servers in term {term}"
            );
        }
        self.trace_read = trace.len();
        has_saved
    }

    fn check_election_rules(&mut self, id: NodeId) {
        let (seed, now) = (self.seed, self.simulation.now());
        let server = self.simulation.node(id);
        let (term, vote) = (server.term(), server.voted_for());

        if server.is_leader() && !self.leaders.contains_key(&term) {
            self.leaders.insert(term, id);
            for (index, (entry, confirmed_in)) in (1..).zip(&self.confirmed) {
                assert!(
                    *confirmed_in >= term || server.log().get(index - 1) == Some(entry),
                    "seed {seed}, {now:?}: {id} leads term {term} without confirmed change {index}"
                );
            }
        }
        assert!(
            !server.is_leader() || self.leaders[&term] == id,
            "seed {seed}, {now:?}: two leaders in term {term}"
        );

        let (old_term, old_vote, _) = self.before[id.0 as usize];
        assert!(
            term >= old_term,
            "seed {seed}, {now:?}: {id} went from term {old_term} back to {term}"
        );
        assert!(
            term > old_term || old_vote.is_none() || vote == old_vote,
            "seed {seed}, {now:?}: {id} changed its vote in term {term}"
        );
        let before = &mut self.before[id.0 as usize];
        (before.0, before.1) = (term, vote);
    }

    /// Checks that a server confirms the same changes, in the same order, as every server before it.
    fn check_confirmed_by(&mut self, id: NodeId) {
        let server = self.simulation.node(id);
        let count = server.committed();
        if self.before[id.0 as usize].2 == count {
            return;
        }
        self.before[id.0 as usize].2 = count;
        for (index, entry) in (1..=count).zip(server.log()) {
            match self.confirmed.get(index - 1) {
                None => self.confirmed.push((entry.clone(), server.term())),
                Some((first, _)) => assert_eq!(
                    entry,
                    first,
                    "seed {}, {:?}: {id} confirmed something else as change {index}",
                    self.seed,
                    self.simulation.now()
                ),
            }
        }
    }

    /// Checks that more than half of the servers have each confirmed change on disk.
    fn check_confirmed_are_safe(&self) {
        let nodes = self.simulation.nodes();
        for (index, (entry, _)) in (1..).zip(&self.confirmed) {
            let has_it = |server: &&Raft| server.log().get(index - 1) == Some(entry);
            let copies = nodes.iter().filter(has_it).count();
            assert!(
                copies * 2 > nodes.len(),
                "seed {}, {:?}: change {index} was confirmed, but only {copies} of {} servers have it",
                self.seed,
                self.simulation.now(),
                nodes.len()
            );
        }
    }

    /// Returns the leader, if every server is in the same term and exactly one leads.
    pub fn agreed_leader(&self) -> Option<NodeId> {
        let nodes = self.simulation.nodes();
        let mut leaders = nodes.iter().filter(|server| server.is_leader());
        let leader = leaders.next()?;
        let agreed =
            leaders.next().is_none() && nodes.iter().all(|server| server.term() == leader.term());
        agreed.then(|| leader.id())
    }

    /// Cuts or restores every link between one server and the rest.
    pub fn set_isolated(&mut self, id: NodeId, isolated: bool) {
        let others: Vec<NodeId> = self.simulation.nodes().iter().map(Raft::id).collect();
        for other in others.into_iter().filter(|other| *other != id) {
            if isolated {
                self.simulation.cut_link(id, other);
            } else {
                self.simulation.restore_link(id, other);
            }
        }
    }
}

/// Checks that a place in the log, together with a term, always means the same change after the same
/// history. So if two logs agree on one entry, they agree on everything before it.
fn check_log(
    written: &mut BTreeMap<(Index, Term), (LogEntry, Term)>,
    log: &[LogEntry],
    id: NodeId,
    at: std::fmt::Arguments,
) {
    let mut previous_term = 0;
    for (index, entry) in (1..).zip(log) {
        let found = (entry.clone(), previous_term);
        let first = written
            .entry((index, entry.term))
            .or_insert_with(|| found.clone());
        assert_eq!(*first, found, "{at}: {id} has a different entry {index}");
        previous_term = entry.term;
    }
}

pub fn seconds(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

pub fn healthy() -> NetworkConfig {
    NetworkConfig {
        min_delay: Duration::from_millis(1),
        max_delay: Duration::from_millis(50),
        loss_percent: 0,
    }
}
