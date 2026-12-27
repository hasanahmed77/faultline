//! Lets a web page run a FaultLine cluster.
//!
//! The page decides when time moves and which server to crash. Everything else is decided here, by the same
//! code that the tests attack. `docs/WEB.md` explains how the two sides fit together.

mod link;
mod message;

use std::time::Duration;

use faultline_kv::{Answer, Client, Command, Member, Message as Sent, Operation, Request, cluster};
use faultline_raft::{Raft, Role};
use faultline_sim::network::{Delivery, NetworkConfig};
use faultline_sim::node::{Event, NodeId};
use faultline_sim::simulation::Simulation;
use faultline_sim::trace::Record;
use wasm_bindgen::prelude::wasm_bindgen;

use link::{Action, Recipe};

pub use message::{Kind, Message};

/// The only key that a visitor can change.
const KEY: &str = "balance";

/// The longest time a message can take.
const MAX_DELAY: Duration = Duration::from_millis(50);

/// What a server is doing.
#[wasm_bindgen]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Down,
    Follower,
    Candidate,
    Leader,
}

/// What a piece of news is about, for a page that wants to react to it.
#[wasm_bindgen]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    /// The visitor was told that their balance is saved.
    Saved,
    /// The visitor was told what the balance is.
    Balance,
    LeaderCrashed,
    Other,
}

/// Something worth telling the visitor.
#[wasm_bindgen(getter_with_clone)]
#[derive(Debug, Clone, PartialEq)]
pub struct News {
    /// Simulated time since the start of the run.
    pub seconds: f64,
    /// Who it's about: a server, or the visitor if there's no number.
    pub server: Option<u32>,
    pub topic: Topic,
    pub text: String,
}

/// A database cluster that a page can watch, use and crash. The visitor is its only client.
///
/// # Panics
///
/// Every method that takes a server panics if there is no server with that number.
#[wasm_bindgen]
pub struct Cluster {
    seed: u32,
    loss_percent: u32,
    /// What the visitor did, and when. With the seed, this is all it takes to repeat the run.
    actions: Vec<(Duration, Action)>,
    /// How many of the actions were carried out so far. The rest come later, after going back in time.
    done: usize,
    /// The latest moment that the run ever got to.
    end: Duration,
    is_exact: bool,
    simulation: Simulation<Member>,
    /// Which servers are cut off from the others. They can still reach each other, and the visitor.
    cut_off: Vec<bool>,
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
            max_delay: MAX_DELAY,
            loss_percent: loss_percent.into(),
        };
        // One client, as in `faultline database`. Its number comes right after the servers'.
        let members = cluster(servers, 1);
        Self {
            seed,
            loss_percent,
            actions: Vec::new(),
            done: 0,
            end: Duration::ZERO,
            is_exact: true,
            cut_off: vec![false; servers as usize],
            simulation: Simulation::new(seed.into(), config, members),
            seen: vec![(State::Follower, 0); servers as usize],
            news: Vec::new(),
            messages: Vec::new(),
            trace_read: 0,
            answered: 0,
        }
    }

    /// Opens a link that [`Cluster::link`] made, at the start of its run. Playing it repeats the whole run.
    ///
    /// Returns nothing if the link is damaged.
    pub fn open(link: &str, servers: u32, loss_percent: u32) -> Option<Self> {
        let recipe = link::read(link, servers)?;
        let mut cluster = Self {
            actions: recipe.actions,
            end: recipe.end,
            ..Self::new(recipe.seed, servers, loss_percent)
        };
        cluster.seek(cluster.end());
        let is_exact = cluster.fingerprint() == recipe.fingerprint;
        cluster.seek(0.0);
        cluster.is_exact = is_exact;
        Some(cluster)
    }

    /// Whether a link that was opened goes the same way as when it was made. It doesn't if the database, or
    /// anything else that a run depends on, was changed since.
    #[wasm_bindgen(js_name = isExact)]
    pub fn is_exact(&self) -> bool {
        self.is_exact
    }

    /// Writes down the whole run, also what comes later if the visitor went back in time, so that it fits in a
    /// web address. Returns nothing if the run is too long for that, or if something else than a number was saved.
    pub fn link(&self) -> Option<String> {
        let mut whole = self.replay();
        whole.run_to(self.end);
        link::write(&Recipe {
            seed: self.seed,
            fingerprint: whole.fingerprint(),
            actions: whole.actions,
            end: self.end,
        })
    }

    pub fn seed(&self) -> u32 {
        self.seed
    }

    /// Lets this much simulated time pass. After going back in time, this also repeats what the visitor did.
    pub fn advance(&mut self, microseconds: u32) {
        // While time stands still, nothing may happen. Otherwise a pause would change the order of things
        // that are due at this very moment, and a replay would go another way.
        if microseconds > 0 {
            self.run_to(self.simulation.now() + Duration::from_micros(microseconds.into()));
        }
    }

    /// Goes to any moment between the start of the run and the latest one it ever got to.
    ///
    /// There is nothing stored to go back to. This starts again from the seed and repeats everything. The
    /// next [`Cluster::take_news`] tells all of it, from the start.
    pub fn seek(&mut self, seconds: f64) {
        // Whole microseconds, like every step forward. Nonsense such as a negative time becomes 0.
        let target = Duration::from_micros((seconds * 1e6).round() as u64).min(self.end);
        *self = self.replay();
        self.run_to(target);
        let now = self.simulation.now().as_secs_f64();
        self.messages
            .retain(|message| message.sent + MAX_DELAY.as_secs_f64() > now);
    }

    /// Returns the latest moment that the run ever got to, in seconds.
    pub fn end(&self) -> f64 {
        self.end.as_secs_f64()
    }

    /// Lets the visitor save a balance. Their requests are carried out one after another.
    ///
    /// Like everything a visitor does, this replaces whatever they did later, if they went back in time.
    pub fn save(&mut self, balance: String) {
        self.act(Action::Save(balance));
    }

    /// Lets the visitor read the balance.
    pub fn read(&mut self) {
        self.act(Action::Read);
    }

    /// Crashes a server. It loses everything that isn't on its disk.
    pub fn crash(&mut self, server: u32) {
        self.raft(server);
        self.act(Action::Crash(server));
    }

    /// Starts a crashed server again.
    pub fn restart(&mut self, server: u32) {
        self.raft(server);
        self.act(Action::Restart(server));
    }

    /// Cuts a server off from the others. Servers that are cut off can still reach each other, and the visitor
    /// can still reach everyone.
    #[wasm_bindgen(js_name = cutOff)]
    pub fn cut_off(&mut self, server: u32) {
        self.raft(server);
        self.act(Action::CutOff(server));
    }

    /// Lets a server that was cut off reach the others again.
    pub fn reconnect(&mut self, server: u32) {
        self.raft(server);
        self.act(Action::Reconnect(server));
    }

    #[wasm_bindgen(js_name = isCutOff)]
    pub fn is_cut_off(&self, server: u32) -> bool {
        self.cut_off[server as usize]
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

    /// Returns this run from the start, with everything that the visitor did still to come.
    fn replay(&self) -> Self {
        Self {
            actions: self.actions.clone(),
            end: self.end,
            is_exact: self.is_exact,
            ..Self::new(self.seed, self.seen.len() as u32, self.loss_percent)
        }
    }

    /// Does something new. If the visitor went back in time, everything they did after this moment is dropped.
    fn act(&mut self, action: Action) {
        let now = self.simulation.now();
        self.actions.truncate(self.done);
        self.end = now;
        self.actions.push((now, action));
        self.carry_out_next();
    }

    /// Runs up to and including `target`, and does what the visitor did at the same moments as they did.
    fn run_to(&mut self, target: Duration) {
        while let Some((time, _)) = self.actions.get(self.done)
            && *time <= target
        {
            self.step_to(*time);
            self.carry_out_next();
        }
        self.step_to(target);
        self.end = self.end.max(target);
    }

    fn step_to(&mut self, target: Duration) {
        // See `advance`: several actions at the same moment must stay together.
        if target > self.simulation.now() {
            while self.simulation.step_until(target) {
                self.look_for_news();
            }
        }
    }

    fn carry_out_next(&mut self) {
        let (_, action) = self.actions[self.done].clone();
        self.done += 1;
        match action {
            Action::Save(value) => {
                self.add_news(None, Topic::Other, format!("ask to save {value}"));
                let key = KEY.to_string();
                self.ask(Operation::Set { key, value });
            }
            Action::Read => {
                self.add_news(None, Topic::Other, "ask for the balance".to_string());
                let key = KEY.to_string();
                self.ask(Operation::Get { key });
            }
            Action::Crash(server) => self.simulation.crash(NodeId(server)),
            Action::Restart(server) => self.simulation.restart(NodeId(server)),
            Action::CutOff(server) => self.set_cut_off(server, true),
            Action::Reconnect(server) => self.set_cut_off(server, false),
        }
        self.look_for_news();
    }

    fn set_cut_off(&mut self, server: u32, cut_off: bool) {
        if std::mem::replace(&mut self.cut_off[server as usize], cut_off) == cut_off {
            return;
        }
        for (other, other_is_cut_off) in (0..).zip(&self.cut_off) {
            let (a, b) = (NodeId(server), NodeId(other));
            if a == b {
                continue;
            }
            if *other_is_cut_off == cut_off {
                self.simulation.restore_link(a, b);
            } else {
                self.simulation.cut_link(a, b);
            }
        }
        let text = if cut_off {
            "is cut off from the others"
        } else {
            "can reach the others again"
        };
        self.add_news(Some(server), Topic::Other, text.to_string());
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

    fn add_news(&mut self, server: Option<u32>, topic: Topic, text: String) {
        let seconds = self.seconds();
        self.news.push(News {
            seconds,
            server,
            topic,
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
            let topic = if state == State::Down && before.0 == State::Leader {
                Topic::LeaderCrashed
            } else {
                Topic::Other
            };
            self.add_news(Some(server), topic, text);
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
                    let topic = match answer {
                        Answer::Saved => Topic::Saved,
                        Answer::Value(_) => Topic::Balance,
                    };
                    let text = format!("are told by server {}: {}", from.0, in_words(answer));
                    answers.push((topic, text));
                }
                _ => {}
            }
        }
        self.trace_read = self.simulation.trace().len();
        for (topic, text) in answers {
            self.add_news(None, topic, text);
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
