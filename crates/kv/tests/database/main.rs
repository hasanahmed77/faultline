//! Uses the whole database as clients do, while servers crash and messages are lost.

mod attack;
mod checks;

use std::ops::Range;
use std::time::Duration;

use faultline_kv::{Answer, Client, Member, Operation, Server, cluster};
use faultline_sim::network::NetworkConfig;
use faultline_sim::node::NodeId;
use faultline_sim::seeds::seeds;
use faultline_sim::simulation::Simulation;

use crate::attack::Attack;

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

/// The main attack. Every run must end well, and a failure is made small before it's shown.
fn attack(usual: Range<u64>) {
    let mut finished = 0;
    let mut repeated = 0;
    for seed in seeds(usual) {
        let attack = Attack::random(seed);
        match attack.run() {
            Ok(stats) => {
                finished += stats.answered;
                repeated += stats.repeats;
            }
            Err(failure) => {
                // Shown first, in case shrinking runs into something else.
                eprintln!("seed {seed}: {failure}");
                let (small, failure) = attack.shrink(&failure);
                panic!("seed {seed}: {failure}\n{small}");
            }
        }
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
