//! Tests that changes are copied to every server, and that confirmed ones are never lost.

use std::time::Duration;

use faultline_sim::network::NetworkConfig;
use faultline_sim::node::NodeId;
use faultline_sim::rng::Rng;
use faultline_sim::seeds::seeds;

use crate::checked::{Checked, Command, Raft, healthy, seconds};

pub fn change(number: u64) -> Command {
    format!("set x {number}")
}

/// Returns the changes that a server knows are confirmed, in order.
fn confirmed_by(server: &Raft) -> Vec<Command> {
    let entries = server.log()[..server.committed()].iter();
    entries.map(|entry| entry.command.clone()).collect()
}

#[test]
fn every_server_gets_every_change_in_the_same_order() {
    for seed in seeds(0..50) {
        for size in [1, 2, 3, 5, 7] {
            let mut cluster = Checked::new(seed, size, healthy());
            cluster.run_until(seconds(20));
            let leader = cluster.agreed_leader().expect("a leader");
            let changes: Vec<Command> = (1..=10).map(change).collect();
            for change in &changes {
                cluster.simulation.request(leader, change.clone());
            }
            cluster.run_until(seconds(25));

            for server in cluster.simulation.nodes() {
                assert_eq!(
                    confirmed_by(server),
                    changes,
                    "seed {seed}, size {size}, {}",
                    server.id()
                );
            }
        }
    }
}

#[test]
fn a_server_that_was_down_catches_up() {
    for seed in seeds(0..50) {
        let mut cluster = Checked::new(seed, 3, healthy());
        cluster.run_until(seconds(20));
        let leader = cluster.agreed_leader().expect("a leader");
        let away = NodeId((leader.0 + 1) % 3);

        cluster.simulation.crash(away);
        for number in 1..=10 {
            cluster.simulation.request(leader, change(number));
        }
        cluster.run_until(seconds(25));
        assert_eq!(cluster.confirmed.len(), 10, "2 of 3 is enough");
        assert_eq!(cluster.simulation.node(away).log(), []);

        cluster.simulation.restart(away);
        cluster.run_until(seconds(50));
        let server = cluster.simulation.node(away);
        assert_eq!(confirmed_by(server).len(), 10, "seed {seed}");
    }
}

#[test]
fn a_change_that_was_never_confirmed_gives_way_to_a_confirmed_one() {
    for seed in seeds(0..50) {
        let mut cluster = Checked::new(seed, 5, healthy());
        cluster.run_until(seconds(20));
        let old = cluster.agreed_leader().expect("a leader");
        cluster.set_isolated(old, true);
        cluster.simulation.request(old, change(1));
        cluster.simulation.request(old, change(2));
        cluster.run_until(seconds(40));
        assert_eq!(cluster.simulation.node(old).log().len(), 2);
        assert!(cluster.confirmed.is_empty(), "1 of 5 is not enough");

        let nodes = cluster.simulation.nodes().iter();
        let new = nodes
            .filter(|server| server.is_leader())
            .max_by_key(|server| server.term())
            .expect("a new leader")
            .id();
        assert_ne!(new, old);
        cluster.simulation.request(new, change(3));
        cluster.run_until(seconds(45));
        assert_eq!(cluster.confirmed.len(), 1);

        cluster.set_isolated(old, false);
        cluster.run_until(seconds(60));
        for server in cluster.simulation.nodes() {
            assert_eq!(confirmed_by(server), [change(3)], "seed {seed}");
            assert_eq!(server.log().len(), 1, "seed {seed}");
        }
    }
}

/// The main attack. The seed picks the cluster's size, the network's speed and loss, and a series of
/// faults, while clients keep sending changes to every server that believes it leads. Then everything
/// is repaired, and all servers must end up with the same data.
#[test]
fn no_confirmed_change_is_lost_through_random_faults() {
    let mut confirmed = 0;
    let mut confirmed_by_two_leaders = 0;
    let mut given_up = 0;
    for seed in seeds(0..1_000) {
        let mut choices = Rng::new(seed);
        let size = 3 + choices.below(3) as u32;
        let config = NetworkConfig {
            min_delay: Duration::ZERO,
            max_delay: Duration::from_millis(1 + choices.below(400)),
            loss_percent: choices.below(30),
        };
        let mut cluster = Checked::new(seed, size, config);
        let mut sent = 0;

        let mut now = Duration::ZERO;
        for _ in 0..40 {
            now += Duration::from_millis(choices.below(1_500));
            cluster.run_until(now);
            for id in (0..size).map(NodeId) {
                if cluster.simulation.node(id).is_leader() {
                    for _ in 0..choices.below(3) {
                        sent += 1;
                        cluster.simulation.request(id, change(sent));
                    }
                }
            }
            let id = NodeId(choices.below(size.into()) as u32);
            match choices.below(6) {
                0 => cluster.set_isolated(id, true),
                1 => cluster.set_isolated(id, false),
                2 => cluster.simulation.crash(id),
                3 => {
                    // Often 0, because servers save first, and a crash halfway through a save is the worst kind.
                    let actions = choices.below(6).saturating_sub(2) as usize;
                    cluster.simulation.crash_during_next_event(id, actions);
                }
                _ => cluster.simulation.restart(id),
            }
        }

        for id in (0..size).map(NodeId) {
            cluster.set_isolated(id, false);
            cluster.simulation.restart(id);
        }
        // Clients keep trying, because a new leader can only confirm old changes along with a new one.
        let deadline = now + seconds(120);
        while !all_have_the_same_data(&cluster) {
            assert!(now < deadline, "seed {seed}: no recovery in 2 minutes");
            if let Some(leader) = cluster.agreed_leader() {
                sent += 1;
                cluster.simulation.request(leader, change(sent));
            }
            now += seconds(5);
            cluster.run_until(now);
        }

        confirmed += cluster.confirmed.len();
        given_up += sent as usize - cluster.confirmed.len();
        let terms = cluster.confirmed.iter().map(|(entry, _)| entry.term);
        if terms.clone().min() != terms.max() {
            confirmed_by_two_leaders += 1;
        }
    }
    // Make sure the attack is a real one: changes are confirmed, leaders are replaced in between, and
    // some changes are lost before they're confirmed.
    assert!(confirmed > 10_000, "only {confirmed} confirmed");
    assert!(
        confirmed_by_two_leaders > 700,
        "only {confirmed_by_two_leaders} runs with changes from several leaders"
    );
    assert!(given_up > 500, "only {given_up} given up");
}

/// Every leader fails soon after it's elected, often with its last change copied to only some servers. This
/// is what it takes to reach the trap in section 5.4.2 of the Raft paper, where a change that more than
/// half of the servers have is still replaced.
#[test]
fn no_confirmed_change_is_lost_when_every_leader_soon_fails() {
    let mut confirmed = 0;
    for seed in seeds(0..1_000) {
        let mut choices = Rng::new(seed);
        let config = NetworkConfig {
            min_delay: Duration::ZERO,
            max_delay: Duration::from_millis(1 + choices.below(100)),
            loss_percent: choices.below(60),
        };
        let mut cluster = Checked::new(seed, 5, config);
        let mut down = Vec::new();
        for number in 0..40 {
            let deadline = cluster.simulation.now() + seconds(10);
            let Some(leader) = wait_for_any_leader(&mut cluster, deadline) else {
                continue;
            };
            if choices.chance(50) {
                cluster.simulation.request(leader, change(number));
            }
            let time = Duration::from_millis(choices.below(300));
            cluster.run_until(cluster.simulation.now() + time);

            // At most 2 of the 5 are down, so there can always be another leader.
            cluster.simulation.crash(leader);
            down.push(leader);
            if down.len() > 2 {
                let lucky = choices.below(down.len() as u64) as usize;
                cluster.simulation.restart(down.swap_remove(lucky));
            }
        }
        confirmed += cluster.confirmed.len();
    }
    assert!(confirmed > 5_000, "only {confirmed} confirmed");
}

fn wait_for_any_leader(cluster: &mut Checked, deadline: Duration) -> Option<NodeId> {
    loop {
        let nodes = cluster.simulation.nodes().iter();
        let leaders = nodes.filter(|server| server.is_leader());
        if let Some(leader) = leaders.max_by_key(|server| server.term()) {
            return Some(leader.id());
        }
        if !cluster.simulation.step_until(deadline) {
            return None;
        }
        cluster.check_rules();
    }
}

fn all_have_the_same_data(cluster: &Checked) -> bool {
    let nodes = cluster.simulation.nodes();
    let first = nodes[0].log();
    let is_done = |server: &Raft| server.log() == first && server.committed() == first.len();
    !first.is_empty() && nodes.iter().all(is_done)
}
