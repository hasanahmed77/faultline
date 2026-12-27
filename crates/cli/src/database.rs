//! Tells the story of a value that outlives the server that saved it.

use std::fmt::Display;
use std::io::{self, Write};
use std::time::Duration;

use crate::args::ClusterOptions;
use faultline_kv::{Answer, Command, Member, Message, Operation, Request, Server, cluster};
use faultline_sim::network::NetworkConfig;
use faultline_sim::node::{Event, NodeId};
use faultline_sim::simulation::Simulation;
use faultline_sim::trace::Record;

/// How long to wait for an answer before giving up. Only a very bad network needs this long.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long the crashed server gets to catch up after it restarts.
const CATCH_UP: Duration = Duration::from_secs(3);

const KEY: &str = "balance";
const VALUE: &str = "100";

pub fn run(options: &ClusterOptions, mut output: impl Write) -> io::Result<()> {
    let config = NetworkConfig {
        min_delay: Duration::from_millis(10),
        max_delay: Duration::from_millis(50),
        loss_percent: options.loss_percent,
    };
    let servers = options.servers;
    let mut story = Story {
        simulation: Simulation::new(options.seed, config, cluster(servers, 1)),
        client: NodeId(servers),
        trace_read: 0,
        request: 0,
        tries: 0,
        was_leading: vec![false; servers as usize],
        had_value: vec![false; servers as usize],
        output: &mut output,
    };
    story.tell()?;

    writeln!(
        output,
        "\nTo see this run again: faultline database --seed {} --loss {} --servers {}",
        options.seed, options.loss_percent, servers
    )?;
    output.flush()
}

struct Story<W> {
    simulation: Simulation<Member>,
    client: NodeId,
    /// How much of the trace has been told.
    trace_read: usize,
    /// The number of the client's latest request, and how many times it was sent.
    request: u64,
    tries: u32,
    /// Which servers were leading, and which had the value on disk, after the last event.
    was_leading: Vec<bool>,
    had_value: Vec<bool>,
    output: W,
}

impl<W: Write> Story<W> {
    fn tell(&mut self) -> io::Result<()> {
        let key = KEY.to_string();
        let value = VALUE.to_string();
        let Some((first, _)) = self.ask(Operation::Set { key, value })? else {
            return self.give_up();
        };

        // The worst moment for a crash: the client has just been told that its value is safe.
        self.simulation.crash(first);
        let survivors: Vec<String> = (0..)
            .map(NodeId)
            .zip(&self.had_value)
            .filter(|(id, has_value)| **has_value && *id != first)
            .map(|(id, _)| id.to_string())
            .collect();
        self.was_leading[first.0 as usize] = false;
        writeln!(self.output)?;
        self.line(first, "CRASHED")?;
        writeln!(
            self.output,
            "           still on disk at: {}\n",
            survivors.join(", ")
        )?;

        let key = KEY.to_string();
        let Some((second, answer)) = self.ask(Operation::Get { key })? else {
            return self.give_up();
        };

        self.simulation.restart(first);
        writeln!(self.output)?;
        self.line(first, "restarted")?;
        let end = self.simulation.now() + CATCH_UP;
        while self.step(end)?.is_some() {}

        writeln!(self.output, "\nAt the end:")?;
        for server in servers(&self.simulation) {
            let value = server.store().value(KEY).unwrap_or("(nothing yet)");
            writeln!(self.output, "  {}: {KEY} = {value}", server.raft().id())?;
        }
        writeln!(
            self.output,
            "\n{first} saved the value and crashed. {second} took over, and answered: {}.",
            in_words(&answer)
        )?;
        writeln!(
            self.output,
            "That's no accident. \"Saved\" means that more than half the servers have it, and a server\n\
             without it can't get the votes of more than half to become leader."
        )
    }

    /// Gives the client something to ask. Returns who answered, and the answer, unless that takes too long.
    fn ask(&mut self, operation: Operation) -> io::Result<Option<(NodeId, Answer)>> {
        self.simulation.request(self.client, operation);
        let deadline = self.simulation.now() + PATIENCE;
        loop {
            match self.step(deadline)? {
                None => return Ok(None),
                Some(Some(answered)) => return Ok(Some(answered)),
                Some(None) => {}
            }
        }
    }

    fn give_up(&mut self) -> io::Result<()> {
        writeln!(
            self.output,
            "\nThe client had no answer within {} s, so it was never told that anything is saved.",
            PATIENCE.as_secs()
        )
    }

    /// Handles one event and tells what happened. Returns `None` once nothing is left before `end`, and
    /// otherwise the answer that the client got, if it got one.
    fn step(&mut self, end: Duration) -> io::Result<Option<Option<(NodeId, Answer)>>> {
        if !self.simulation.step_until(end) {
            return Ok(None);
        }
        self.tell_servers()?;
        self.tell_client().map(Some)
    }

    fn tell_servers(&mut self) -> io::Result<()> {
        let mut news = Vec::new();
        for (server, index) in servers(&self.simulation).zip(0..) {
            let raft = server.raft();
            if raft.is_leader() && !self.was_leading[index] {
                news.push((raft.id(), format!("is the LEADER of term {}", raft.term())));
            }
            self.was_leading[index] = raft.is_leader();

            let has_value = raft.log().iter().any(|entry| is_set(&entry.command));
            if has_value && !self.had_value[index] {
                self.had_value[index] = true;
                let copies = self.had_value.iter().filter(|has| **has).count();
                let of = self.had_value.len();
                news.push((raft.id(), format!("has it on disk ({copies} of {of})")));
            }
            self.had_value[index] = has_value;
        }
        for (id, what) in news {
            self.line(id, &what)?;
        }
        Ok(())
    }

    fn tell_client(&mut self) -> io::Result<Option<(NodeId, Answer)>> {
        let mut news = Vec::new();
        let mut answered = None;
        for entry in &self.simulation.trace()[self.trace_read..] {
            match &entry.record {
                Record::Sent {
                    to,
                    message: Message::Request(request),
                    ..
                } => {
                    if request.number == self.request {
                        self.tries += 1;
                        continue;
                    }
                    (self.request, self.tries) = (request.number, 1);
                    let what = match &request.operation {
                        Operation::Set { key, value } => format!("set {key} {value}"),
                        Operation::Get { key } => format!("get {key}"),
                    };
                    news.push(format!("asks {to}: {what}"));
                }
                Record::Handled {
                    node,
                    event:
                        Event::Received {
                            from,
                            message: Message::Answer { number, answer },
                        },
                } if *node == self.client && *number == self.request => {
                    let tries = match self.tries {
                        1 => String::new(),
                        tries => format!(" (after asking {tries} times)"),
                    };
                    news.push(format!("is told by {from}: {}{tries}", in_words(answer)));
                    answered = Some((*from, answer.clone()));
                }
                _ => {}
            }
        }
        self.trace_read = self.simulation.trace().len();
        for what in news {
            self.line("client", &what)?;
        }
        Ok(answered)
    }

    fn line(&mut self, who: impl Display, what: &str) -> io::Result<()> {
        let time = self.simulation.now().as_secs_f64();
        writeln!(self.output, "{time:>7.3} s  {who} {what}")
    }
}

fn servers(simulation: &Simulation<Member>) -> impl Iterator<Item = &Server> {
    simulation.nodes().iter().filter_map(|member| match member {
        Member::Server(server) => Some(server),
        Member::Client(_) => None,
    })
}

fn is_set(command: &Command) -> bool {
    matches!(
        command,
        Command::Request(Request {
            operation: Operation::Set { .. },
            ..
        })
    )
}

fn in_words(answer: &Answer) -> String {
    match answer {
        Answer::Saved => "saved".to_string(),
        Answer::Value(Some(value)) => format!("{KEY} is {value}"),
        Answer::Value(None) => format!("{KEY} was never set"),
    }
}
