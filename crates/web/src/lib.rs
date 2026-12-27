//! Lets a web page run a FaultLine cluster.
//!
//! The page decides when time moves and which server to crash. Everything else is decided here, by the same
//! code that the tests attack. `docs/WEB.md` explains how the two sides fit together.

mod message;

use std::time::Duration;

use faultline_kv::{Answer, Client, Command, Member, Message as Sent, Operation, Request, cluster};
use faultline_raft::{Raft, Role};
use faultline_sim::network::{Delivery, NetworkConfig};
use faultline_sim::node::{Event, NodeId};
use faultline_sim::simulation::Simulation;
use faultline_sim::trace::Record;
use wasm_bindgen::prelude::wasm_bindgen;

pub use message::{Kind, Message};

/// The only key that a visitor can change.
const KEY: &str = "balance";

/// What a server is doing.
#[wasm_bindgen]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Down,
    Follower,
    Candidate,
    Leader,
}

/// Something worth telling the visitor.
#[wasm_bindgen(getter_with_clone)]
#[derive(Debug, Clone, PartialEq)]
pub struct News {
    /// Simulated time since the start of the run.
    pub seconds: f64,
    /// Who it's about: a server, or the visitor if there's no number.
    pub server: Option<u32>,
    pub text: String,
}

/// A database cluster that a page can watch, use and crash. The visitor is its only client.
///
/// # Panics
///
/// Every method that takes a server panics if there is no server with that number.
#[wasm_bindgen]
pub struct Cluster {
    simulation: Simulation<Member>,
    /// The state and term of each server after the last event.
    seen: Vec<(State, u64)>,
    news: Vec<News>,
    messages: Vec<Message>,
    /// How much of the simulator's trace was turned into news and messages.
    trace_read: usize,
    /// The number of the visitor's latest request that was answered.
    answered: u64,
}

#[wasm_bindgen]
impl Cluster {
    /// Starts a run. The same seed always gives the same run.
    ///
    /// # Panics
    ///
    /// Panics if `loss_percent` is more than 100.
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u32, servers: u32, loss_percent: u32) -> Self {
        let config = NetworkConfig {
            min_delay: Duration::from_millis(10),
            max_delay: Duration::from_millis(50),
            loss_percent: loss_percent.into(),
        };
        // One client, as in `faultline database`. Its number comes right after the servers'.
        let members = cluster(servers, 1);
        Self {
            simulation: Simulation::new(seed.into(), config, members),
            seen: vec![(State::Follower, 0); servers as usize],
            news: Vec::new(),
            messages: Vec::new(),
            trace_read: 0,
            answered: 0,
        }
    }

    /// Lets this much simulated time pass.
    pub fn advance(&mut self, microseconds: u32) {
        let end = self.simulation.now() + Duration::from_micros(microseconds.into());
        while self.simulation.step_until(end) {
            self.look_for_news();
        }
    }

    /// Lets the visitor save a balance. Their requests are carried out one after another.
    pub fn save(&mut self, balance: String) {
        self.add_news(None, format!("ask to save {balance}"));
        let key = KEY.to_string();
        self.ask(Operation::Set {
            key,
            value: balance,
        });
    }

    /// Lets the visitor read the balance.
    pub fn read(&mut self) {
        self.add_news(None, "ask for the balance".to_string());
        let key = KEY.to_string();
        self.ask(Operation::Get { key });
    }

    /// Crashes a server. It loses everything that isn't on its disk.
    pub fn crash(&mut self, server: u32) {
        self.raft(server);
        self.simulation.crash(NodeId(server));
        self.look_for_news();
    }

    /// Starts a crashed server again.
    pub fn restart(&mut self, server: u32) {
        self.raft(server);
        self.simulation.restart(NodeId(server));
        self.look_for_news();
    }

    /// Returns the simulated time since the start of the run.
    pub fn seconds(&self) -> f64 {
        self.simulation.now().as_secs_f64()
    }

    pub fn state(&self, server: u32) -> State {
        let raft = self.raft(server);
        if !self.simulation.is_up(NodeId(server)) {
            return State::Down;
        }
        match raft.role() {
            Role::Follower { .. } => State::Follower,
            Role::Candidate { .. } => State::Candidate,
            Role::Leader { .. } => State::Leader,
        }
    }

    /// Returns the latest term that a server knows of. An ordinary JavaScript number is a float, which counts
    /// exactly up to 2^53. No run gets that far.
    pub fn term(&self, server: u32) -> f64 {
        self.raft(server).term() as f64
    }

    /// Returns whom a server takes for the leader, if it knows of one. A crashed server knows of none.
    pub fn leader(&self, server: u32) -> Option<u32> {
        self.raft(server).leader().map(|leader| leader.0)
    }

    /// Returns the newest balance on a server's disk, whether or not it's confirmed. A crash doesn't change it.
    #[wasm_bindgen(js_name = onDisk)]
    pub fn on_disk(&self, server: u32) -> Option<String> {
        let mut entries = self.raft(server).log().iter().rev();
        entries.find_map(|entry| match &entry.command {
            Command::Request(Request {
                operation: Operation::Set { value, .. },
                ..
            }) => Some(value.clone()),
            _ => None,
        })
    }

    /// Returns whether the visitor is still waiting for an answer.
    #[wasm_bindgen(js_name = isWaiting)]
    pub fn is_waiting(&self) -> bool {
        !self.client().is_done()
    }

    /// Returns the latest answer that the visitor got.
    pub fn answer(&self) -> Option<String> {
        self.client().answers().last().map(in_words)
    }

    /// Returns the messages that were sent since the last call, oldest first.
    #[wasm_bindgen(js_name = takeMessages)]
    pub fn take_messages(&mut self) -> Vec<Message> {
        std::mem::take(&mut self.messages)
    }

    /// Returns what has happened since the last call, oldest first.
    #[wasm_bindgen(js_name = takeNews)]
    pub fn take_news(&mut self) -> Vec<News> {
        std::mem::take(&mut self.news)
    }

    /// Returns a short code for everything that happened in this run. Two runs with the same code are, for
    /// all practical purposes, the same run.
    pub fn fingerprint(&self) -> String {
        // FNV-1a. Rust's own hasher may change between versions of Rust.
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for entry in self.simulation.trace() {
            for byte in format!("{entry}\n").bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
            }
        }
        format!("{hash:016x}")
    }

    fn raft(&self, server: u32) -> &Raft<Command> {
        match self.simulation.node(NodeId(server)) {
            Member::Server(server) => server.raft(),
            Member::Client(_) => panic!("{server} is a client, not a server"),
        }
    }

    fn client_id(&self) -> NodeId {
        NodeId(self.seen.len() as u32)
    }

    fn client(&self) -> &Client {
        match self.simulation.node(self.client_id()) {
            Member::Client(client) => client,
            Member::Server(_) => unreachable!("the client comes right after the servers"),
        }
    }

    fn ask(&mut self, operation: Operation) {
        self.simulation.request(self.client_id(), operation);
    }

    fn add_news(&mut self, server: Option<u32>, text: String) {
        let seconds = self.seconds();
        self.news.push(News {
            seconds,
            server,
            text,
        });
    }

    fn look_for_news(&mut self) {
        self.look_at_servers();
        self.look_at_trace();
    }

    fn look_at_servers(&mut self) {
        for server in (0..).take(self.seen.len()) {
            let now = (self.state(server), self.raft(server).term());
            let before = std::mem::replace(&mut self.seen[server as usize], now);
            if now == before {
                continue;
            }
            let (state, term) = now;
            let text = match state {
                State::Leader => format!("is the leader of term {term}"),
                State::Candidate => format!("asks for votes in term {term}"),
                State::Down => "crashed".to_string(),
                State::Follower if before.0 == State::Down => "restarted".to_string(),
                State::Follower if before.0 == State::Leader => {
                    format!("steps down, because it heard of term {term}")
                }
                State::Follower => continue,
            };
            self.add_news(Some(server), text);
        }
    }

    fn look_at_trace(&mut self) {
        let client = self.client_id();
        let mut answers = Vec::new();
        for entry in &self.simulation.trace()[self.trace_read..] {
            match &entry.record {
                Record::Sent {
                    from,
                    to,
                    message,
                    delivery,
                } => self.messages.push(Message {
                    from: from.0,
                    to: to.0,
                    kind: message::kind(message),
                    sent: entry.time.as_secs_f64(),
                    arrives: match delivery {
                        Delivery::After(delay) => Some((entry.time + *delay).as_secs_f64()),
                        Delivery::Lost | Delivery::Blocked => None,
                    },
                }),
                Record::Handled {
                    node,
                    event:
                        Event::Received {
                            from,
                            message: Sent::Answer { number, answer },
                        },
                } if *node == client && *number > self.answered => {
                    self.answered = *number;
                    answers.push(format!(
                        "are told by server {}: {}",
                        from.0,
                        in_words(answer)
                    ));
                }
                _ => {}
            }
        }
        self.trace_read = self.simulation.trace().len();
        for text in answers {
            self.add_news(None, text);
        }
    }
}

fn in_words(answer: &Answer) -> String {
    match answer {
        Answer::Saved => "saved".to_string(),
        Answer::Value(Some(balance)) => format!("the balance is {balance}"),
        Answer::Value(None) => "no balance was ever saved".to_string(),
    }
}
