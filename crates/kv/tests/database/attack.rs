//! An attack on the database, written down as steps, so that it can be run again with some left out.

use std::fmt;
use std::mem::discriminant;
use std::time::Duration;

use faultline_judge::{Violation, shrink};
use faultline_kv::Operation;
use faultline_sim::network::NetworkConfig;
use faultline_sim::node::NodeId;
use faultline_sim::rng::Rng;

use crate::checks::{check_logs, history};
use crate::{Database, get, seconds, set};

/// Several clients read and write the same few keys while servers crash, are cut off and lose messages.
#[derive(Debug, Clone)]
pub struct Attack {
    /// Decides the delays and losses in the network, and what a crash does to a disk.
    seed: u64,
    servers: u32,
    clients: u32,
    config: NetworkConfig,
    steps: Vec<Step>,
}

#[derive(Debug, Clone)]
enum Step {
    Wait(Duration),
    Ask(NodeId, Operation),
    CutOff(NodeId),
    Reconnect(NodeId),
    Crash(NodeId),
    /// Crash during the next event, after this many actions.
    CrashDuringNextEvent(NodeId, usize),
    Restart(NodeId),
}

/// What an attack did, when nothing went wrong.
pub struct Stats {
    pub answered: usize,
    pub repeats: usize,
}

/// What went wrong.
#[derive(Debug)]
pub enum Failure {
    /// Clients saw something that makes no sense.
    WrongAnswer(Violation),
    /// Clients got no answer, long after everything was repaired.
    StillWaiting,
    // The rest is about what's inside the servers.
    OtherData(String),
    NotInLog(String),
    OtherAnswer(String),
    WrongOrder(String),
}

impl Attack {
    pub fn random(seed: u64) -> Self {
        let mut choices = Rng::new(seed);
        let servers = 3 + choices.below(3) as u32;
        let clients = 2 + choices.below(3) as u32;
        let config = NetworkConfig {
            min_delay: Duration::ZERO,
            max_delay: Duration::from_millis(1 + choices.below(300)),
            loss_percent: choices.below(30),
        };

        let mut steps = Vec::new();
        for round in 0..40 {
            steps.push(Step::Wait(Duration::from_millis(choices.below(1_500))));
            for client in (servers..servers + clients).map(NodeId) {
                let key = if choices.chance(50) { "x" } else { "y" };
                // Each value is written only once, so an answer shows exactly which write it came from.
                let operation = if choices.chance(50) {
                    set(key, format!("{round} by {client}"))
                } else {
                    get(key)
                };
                steps.push(Step::Ask(client, operation));
            }
            let id = NodeId(choices.below(servers.into()) as u32);
            steps.push(match choices.below(6) {
                0 => Step::CutOff(id),
                1 => Step::Reconnect(id),
                2 => Step::Crash(id),
                // Often 0, because servers save first, and a crash halfway through a save is the worst kind.
                3 => Step::CrashDuringNextEvent(id, choices.below(8).saturating_sub(3) as usize),
                _ => Step::Restart(id),
            });
        }
        Self {
            seed,
            servers,
            clients,
            config,
            steps,
        }
    }

    /// Carries out every step, repairs everything, and checks what clients saw and what servers hold.
    pub fn run(&self) -> Result<Stats, Failure> {
        let config = self.config.clone();
        let mut database = Database::new(self.seed, self.servers, self.clients, config);
        let mut asked = 0;
        for step in &self.steps {
            match step {
                Step::Wait(time) => database.run_for(*time),
                Step::Ask(client, operation) => {
                    database.simulation.request(*client, operation.clone());
                    asked += 1;
                }
                Step::CutOff(id) => database.set_isolated(*id, true, None),
                Step::Reconnect(id) => database.set_isolated(*id, false, None),
                Step::Crash(id) => database.simulation.crash(*id),
                Step::CrashDuringNextEvent(id, actions) => {
                    database.simulation.crash_during_next_event(*id, *actions);
                }
                Step::Restart(id) => database.simulation.restart(*id),
            }
        }

        for id in (0..self.servers).map(NodeId) {
            database.set_isolated(id, false, None);
            database.simulation.restart(id);
        }
        let clients = (self.servers..self.servers + self.clients).map(NodeId);
        let deadline = database.simulation.now() + seconds(600);
        while !clients.clone().all(|id| database.client(id).is_done()) {
            if database.simulation.now() >= deadline {
                return Err(Failure::StillWaiting);
            }
            database.run_for(seconds(1));
        }
        // Give the last changes time to reach every server.
        database.run_for(seconds(20));

        // First only what the clients saw, and then also what's inside the servers.
        let history = history(&database);
        let answered = history.operations().len();
        assert_eq!(answered, asked, "seed {}", self.seed);
        history.judge().map_err(Failure::WrongAnswer)?;
        let repeats = check_logs(&database)?;
        Ok(Stats { answered, repeats })
    }

    /// Leaves out every step that isn't needed to go wrong in the same way as in `failure`. Returns what's
    /// left, and how that fails.
    ///
    /// Without the check that it's the same way, shrinking could end at some other bug.
    pub fn shrink(&self, failure: &Failure) -> (Self, Failure) {
        let with = |steps: &[Step], seed| Self {
            seed,
            steps: steps.to_vec(),
            ..self.clone()
        };
        let (steps, seed) = shrink(&self.steps, self.seed, |steps, seed| {
            let result = with(steps, seed).run();
            result.is_err_and(|other| discriminant(&other) == discriminant(failure))
        });
        let small = with(&steps, seed);
        match small.run() {
            Err(failure) => (small, failure),
            Ok(_) => panic!("seed {}: the same steps gave another result", self.seed),
        }
    }
}

impl fmt::Display for Attack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Attack {
            servers,
            clients,
            seed,
            ..
        } = self;
        writeln!(
            f,
            "steps that are needed, with {servers} servers, {clients} clients and {seed} for luck:"
        )?;
        for (place, step) in self.steps.iter().enumerate() {
            writeln!(f, "{:>4}. {step}", place + 1)?;
        }
        Ok(())
    }
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Step::Wait(time) => write!(f, "wait {time:?}"),
            Step::Ask(NodeId(client), Operation::Set { key, value }) => {
                write!(f, "client {client} sets {key} to '{value}'")
            }
            Step::Ask(NodeId(client), Operation::Get { key }) => {
                write!(f, "client {client} gets {key}")
            }
            Step::CutOff(id) => write!(f, "cut off {id}"),
            Step::Reconnect(id) => write!(f, "reconnect {id}"),
            Step::Crash(id) => write!(f, "crash {id}"),
            Step::CrashDuringNextEvent(id, actions) => {
                write!(
                    f,
                    "crash {id} during its next event, after {actions} actions"
                )
            }
            Step::Restart(id) => write!(f, "restart {id}"),
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::WrongAnswer(violation) => write!(f, "{violation}"),
            Failure::StillWaiting => write!(f, "clients are still waiting"),
            Failure::OtherData(what)
            | Failure::NotInLog(what)
            | Failure::OtherAnswer(what)
            | Failure::WrongOrder(what) => write!(f, "{what}"),
        }
    }
}
