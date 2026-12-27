//! Uses the whole database as clients do, while servers crash and messages are lost.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::time::Duration;

use faultline_judge::{self as judge, Call, History};
use faultline_kv::{Answer, Client, Command, Member, Message, Operation, Server, Store, cluster};
use faultline_sim::network::NetworkConfig;
use faultline_sim::node::{Event, NodeId};
use faultline_sim::rng::Rng;
use faultline_sim::seeds::seeds;
use faultline_sim::simulation::Simulation;
use faultline_sim::trace::Record;

struct Database {
    simulation: Simulation<Member>,
    servers: u32,
}

impl Database {
    fn new(seed: u64, servers: u32, clients: u32, config: NetworkConfig) -> Self {
        let simulation = Simulation::new(seed, config, cluster(servers, clients));
        Self {
            simulation,
            servers,
        }
    }

    fn run_for(&mut self, time: Duration) {
        self.simulation.run_until(self.simulation.now() + time);
    }

    fn server(&self, id: NodeId) -> &Server {
        match self.simulation.node(id) {
            Member::Server(server) => server,
            Member::Client(_) => panic!("{id} is a client"),
        }
    }

    fn servers(&self) -> impl Iterator<Item = &Server> {
        (0..self.servers).map(|id| self.server(NodeId(id)))
    }

    fn client(&self, id: NodeId) -> &Client {
        match self.simulation.node(id) {
            Member::Client(client) => client,
            Member::Server(_) => panic!("{id} is a server"),
        }
    }

    /// Returns the leader of the newest term.
    fn leader(&self) -> Option<NodeId> {
        let leaders = self.servers().filter(|server| server.raft().is_leader());
        let newest = leaders.max_by_key(|server| server.raft().term());
        newest.map(|server| server.raft().id())
    }

    /// Cuts or restores the links between one server and everyone except `friend`.
    fn set_isolated(&mut self, id: NodeId, isolated: bool, friend: Option<NodeId>) {
        let everyone = self.simulation.nodes().len() as u32;
        for other in (0..everyone).map(NodeId) {
            if other == id || Some(other) == friend {
                continue;
            }
            if isolated {
                self.simulation.cut_link(id, other);
            } else {
                self.simulation.restore_link(id, other);
            }
        }
    }
}

fn seconds(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

fn healthy() -> NetworkConfig {
    NetworkConfig {
        min_delay: Duration::from_millis(1),
        max_delay: Duration::from_millis(50),
        loss_percent: 0,
    }
}

fn set(key: &str, value: impl ToString) -> Operation {
    let (key, value) = (key.to_string(), value.to_string());
    Operation::Set { key, value }
}

fn get(key: &str) -> Operation {
    let key = key.to_string();
    Operation::Get { key }
}

fn value(value: &str) -> Answer {
    Answer::Value(Some(value.to_string()))
}

#[test]
fn a_value_can_be_read_back_even_after_the_leader_crashes() {
    for seed in seeds(0..50) {
        let mut database = Database::new(seed, 3, 2, healthy());
        let (writer, reader) = (NodeId(3), NodeId(4));
        database.simulation.request(writer, set("balance", 100));
        database.run_for(seconds(20));
        assert_eq!(database.client(writer).answers(), [Answer::Saved]);

        let leader = database.leader().expect("a leader");
        database.simulation.crash(leader);
        database.simulation.request(reader, get("balance"));
        database.simulation.request(reader, get("name"));
        database.run_for(seconds(20));

        let expected = [value("100"), Answer::Value(None)];
        assert_eq!(database.client(reader).answers(), expected, "seed {seed}");
    }
}

/// Found by the first run with new seeds. The leader fails right after its last answer, before the others
/// hear that the change is confirmed, and no client asks for anything afterwards.
#[test]
fn a_new_leader_confirms_earlier_changes_without_waiting_for_a_client() {
    for seed in seeds(0..50) {
        let mut database = Database::new(seed, 3, 1, healthy());
        let client = NodeId(3);
        database.simulation.request(client, set("x", "last"));
        while !database.client(client).is_done() || database.client(client).answers().is_empty() {
            assert!(database.simulation.step_until(seconds(60)), "seed {seed}");
        }

        let leader = database.leader().expect("a leader");
        database.simulation.crash(leader);
        database.run_for(seconds(20));

        for server in database.servers() {
            let id = server.raft().id();
            if id != leader {
                assert_eq!(server.store().value("x"), Some("last"), "seed {seed}: {id}");
            }
        }
    }
}

#[test]
fn nothing_is_answered_without_a_majority() {
    for seed in seeds(0..50) {
        let mut database = Database::new(seed, 3, 1, healthy());
        database.run_for(seconds(10));
        let leader = database.leader().expect("a leader");
        for id in (0..3).map(NodeId).filter(|id| *id != leader) {
            database.simulation.crash(id);
        }

        let client = NodeId(3);
        database.simulation.request(client, set("balance", 100));
        database.run_for(seconds(30));
        assert_eq!(database.client(client).answers(), [], "seed {seed}");

        // It never gave up, so it succeeds once there is a majority again.
        database.simulation.restart(NodeId((leader.0 + 1) % 3));
        database.run_for(seconds(20));
        assert_eq!(database.client(client).answers(), [Answer::Saved]);
    }
}

/// The old leader is cut off, but one client can still reach it. It doesn't know that it was replaced, so
/// its data is old.
#[test]
fn a_replaced_leader_never_answers_with_an_old_value() {
    for seed in seeds(0..50) {
        let mut database = Database::new(seed, 5, 2, healthy());
        let (writer, reader) = (NodeId(5), NodeId(6));
        database.simulation.request(writer, set("x", "old"));
        // This also tells the reader who leads.
        database.simulation.request(reader, get("x"));
        database.run_for(seconds(20));
        let old_leader = database.leader().expect("a leader");

        database.set_isolated(old_leader, true, Some(reader));
        database.simulation.request(writer, set("x", "new"));
        database.run_for(seconds(20));
        assert_eq!(database.client(writer).answers().len(), 2);
        assert!(database.server(old_leader).raft().is_leader());
        assert_eq!(database.server(old_leader).store().value("x"), Some("old"));

        database.simulation.request(reader, get("x"));
        database.run_for(seconds(20));
        let answers = database.client(reader).answers();
        assert_eq!(answers.last(), Some(&value("new")), "seed {seed}");
        assert_eq!(answers.len(), 2, "seed {seed}");
    }
}

/// The main attack. Several clients read and write the same few keys while servers crash, are cut off and
/// lose messages. Afterwards, everything that clients saw must make sense.
fn attack(usual: Range<u64>) {
    let mut finished = 0;
    let mut repeated = 0;
    for seed in seeds(usual) {
        let mut choices = Rng::new(seed);
        let servers = 3 + choices.below(3) as u32;
        let clients = 2 + choices.below(3) as u32;
        let config = NetworkConfig {
            min_delay: Duration::ZERO,
            max_delay: Duration::from_millis(1 + choices.below(300)),
            loss_percent: choices.below(30),
        };
        let mut database = Database::new(seed, servers, clients, config);
        let client_ids = (servers..servers + clients).map(NodeId);

        for step in 0..40 {
            database.run_for(Duration::from_millis(choices.below(1_500)));
            for client in client_ids.clone() {
                let key = if choices.chance(50) { "x" } else { "y" };
                // Each value is written only once, so an answer shows exactly which write it came from.
                let operation = if choices.chance(50) {
                    set(key, format!("{step} by {client}"))
                } else {
                    get(key)
                };
                database.simulation.request(client, operation);
            }
            let id = NodeId(choices.below(servers.into()) as u32);
            match choices.below(6) {
                0 => database.set_isolated(id, true, None),
                1 => database.set_isolated(id, false, None),
                2 => database.simulation.crash(id),
                3 => {
                    // Often 0, because servers save first, and a crash halfway through a save is the worst kind.
                    let actions = choices.below(8).saturating_sub(3) as usize;
                    database.simulation.crash_during_next_event(id, actions);
                }
                _ => database.simulation.restart(id),
            }
        }

        for id in (0..servers).map(NodeId) {
            database.set_isolated(id, false, None);
            database.simulation.restart(id);
        }
        let deadline = database.simulation.now() + seconds(600);
        while !client_ids.clone().all(|id| database.client(id).is_done()) {
            let now = database.simulation.now();
            assert!(now < deadline, "seed {seed}: clients are still waiting");
            database.run_for(seconds(1));
        }
        // Give the last changes time to reach every server.
        database.run_for(seconds(20));

        // First only what the clients saw, and then also what's inside the servers.
        let history = history(&database);
        assert_eq!(history.operations().len(), 40 * clients as usize);
        if let Err(violation) = history.judge() {
            panic!("seed {seed}: {violation}");
        }
        let (answered, repeats) = check_history(seed, &database);
        assert_eq!(answered, 40 * clients as usize, "seed {seed}");
        finished += answered;
        repeated += repeats;
    }
    assert!(finished > 20_000, "only {finished} operations");
    assert!(repeated > 1_000, "only {repeated} repeats in the logs");
}

// The attack is split into parts, because separate tests run at the same time.

#[test]
fn clients_always_see_one_consistent_history_part_1() {
    attack(0..200);
}

#[test]
fn clients_always_see_one_consistent_history_part_2() {
    attack(200..400);
}

#[test]
fn clients_always_see_one_consistent_history_part_3() {
    attack(400..600);
}

/// Collects what the clients saw. An operation begins when it's first sent, and repeats don't count.
fn history(database: &Database) -> History {
    let mut history = History::default();
    let mut ids = BTreeMap::new();
    let mut answered = BTreeSet::new();
    for entry in database.simulation.trace() {
        match &entry.record {
            Record::Sent {
                from,
                message: Message::Request(request),
                ..
            } => {
                ids.entry((*from, request.number)).or_insert_with(|| {
                    let (key, call) = match &request.operation {
                        Operation::Set { key, value } => (key, Call::Set(value.clone())),
                        Operation::Get { key } => (key, Call::Get),
                    };
                    history.begin(from.0, key, call)
                });
            }
            Record::Handled {
                node,
                event:
                    Event::Received {
                        message: Message::Answer { number, answer },
                        ..
                    },
            } if answered.insert((*node, *number)) => {
                let answer = match answer {
                    Answer::Saved => judge::Answer::Saved,
                    Answer::Value(value) => judge::Answer::Value(value.clone()),
                };
                history.finish(ids[&(*node, *number)], answer);
            }
            _ => {}
        }
    }
    history
}

/// Checks everything that clients saw against the order in the servers' logs:
///
/// - carrying out each request once, in that order, gives exactly the answers that clients got;
/// - if one operation finished before another began, it also comes first in that order;
/// - every server ends up with the same data.
///
/// Together, these mean that the database behaves as if it were a single server that never fails. The
/// usual name for this is *linearizable*.
///
/// Returns how many operations were answered, and how many entries in the log were repeats.
fn check_history(seed: u64, database: &Database) -> (usize, usize) {
    let logs = database.servers().map(|server| server.raft());
    let raft = logs.max_by_key(|raft| raft.committed()).unwrap();
    let mut store = Store::default();
    let mut order: BTreeMap<(NodeId, u64), (usize, Answer)> = BTreeMap::new();
    let mut repeats = 0;
    for (place, entry) in raft.log()[..raft.committed()].iter().enumerate() {
        let Command::Request(request) = &entry.command else {
            continue;
        };
        let (client, number) = (request.client, request.number);
        if order.contains_key(&(client, number)) {
            repeats += 1;
            continue;
        }
        let answer = store.apply(request);
        let answer = answer.expect("a client sends its requests in order");
        order.insert((client, number), (place, answer));
    }
    for server in database.servers() {
        let id = server.raft().id();
        assert_eq!(server.store(), &store, "seed {seed}: {id} has other data");
    }

    let mut started: BTreeMap<(NodeId, u64), Duration> = BTreeMap::new();
    // The furthest place in the order of all operations finished so far, as time goes on.
    let mut finished: Vec<(Duration, usize)> = Vec::new();
    for entry in database.simulation.trace() {
        match &entry.record {
            Record::Sent {
                from,
                message: Message::Request(request),
                ..
            } => {
                started.entry((*from, request.number)).or_insert(entry.time);
            }
            Record::Handled {
                node,
                event:
                    Event::Received {
                        message: Message::Answer { number, answer },
                        ..
                    },
            } => {
                let (place, expected) = order.get(&(*node, *number)).unwrap_or_else(|| {
                    panic!("seed {seed}: {node} got an answer to {number}, which isn't in the log")
                });
                assert_eq!(answer, expected, "seed {seed}: {node}, request {number}");
                let furthest = finished.last().map_or(0, |(_, furthest)| *furthest);
                finished.push((entry.time, furthest.max(*place)));
            }
            _ => {}
        }
    }
    for ((client, number), start) in &started {
        let Some((place, _)) = order.get(&(*client, *number)) else {
            continue;
        };
        let before = finished.partition_point(|(time, _)| time < start);
        if before > 0 {
            let furthest = finished[before - 1].1;
            assert!(
                furthest < *place,
                "seed {seed}: {client}'s request {number} came after one that finished before it began"
            );
        }
    }

    let clients = database.simulation.nodes().iter();
    let answered = clients.map(|member| match member {
        Member::Client(client) => client.answers().len(),
        Member::Server(_) => 0,
    });
    (answered.sum(), repeats)
}
