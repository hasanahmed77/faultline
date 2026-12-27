//! Tests that a cluster elects one leader, and replaces it when it fails.

use std::time::Duration;

use faultline_sim::network::NetworkConfig;
use faultline_sim::node::NodeId;
use faultline_sim::rng::Rng;
use faultline_sim::seeds::seeds;
use faultline_sim::trace::Record;

use crate::checked::{Checked, Raft, healthy, seconds};
use crate::replication::change;

#[test]
fn a_healthy_cluster_elects_one_leader_and_keeps_it() {
    for seed in seeds(0..50) {
        for size in [1, 2, 3, 5, 7] {
            let mut cluster = Checked::new(seed, size, healthy());
            cluster.run_until(seconds(20));
            let leader = cluster.agreed_leader();
            let term = cluster.simulation.nodes()[0].term();
            assert!(leader.is_some(), "seed {seed}, size {size}: no leader");

            cluster.run_until(seconds(60));
            assert_eq!(cluster.agreed_leader(), leader, "seed {seed}, size {size}");
            assert_eq!(cluster.simulation.nodes()[0].term(), term);
        }
    }
}

#[test]
fn a_lost_leader_is_replaced_and_steps_down_when_it_returns() {
    for seed in seeds(0..100) {
        let mut cluster = Checked::new(seed, 5, healthy());
        cluster.run_until(seconds(20));
        let old = cluster.agreed_leader().expect("a leader");
        let old_term = cluster.simulation.node(old).term();

        cluster.set_isolated(old, true);
        cluster.run_until(seconds(40));

        // The old leader can't know that it was replaced, so it still believes it leads its old term.
        assert!(cluster.simulation.node(old).is_leader());
        assert_eq!(cluster.simulation.node(old).term(), old_term);
        let nodes = cluster.simulation.nodes();
        let new: Vec<&Raft> = nodes
            .iter()
            .filter(|server| server.is_leader() && server.id() != old)
            .collect();
        assert_eq!(new.len(), 1, "seed {seed}");
        assert!(new[0].term() > old_term);
        let new = new[0].id();

        cluster.set_isolated(old, false);
        cluster.run_until(seconds(60));
        assert_eq!(cluster.agreed_leader(), Some(new), "seed {seed}");
        assert!(!cluster.simulation.node(old).is_leader());
    }
}

#[test]
fn without_a_majority_nobody_leads() {
    for seed in seeds(0..100) {
        let mut cluster = Checked::new(seed, 4, healthy());
        // Two groups of two. Neither is more than half of four.
        for a in [0, 1] {
            for b in [2, 3] {
                cluster.simulation.cut_link(NodeId(a), NodeId(b));
            }
        }
        cluster.run_until(seconds(60));

        assert!(cluster.leaders.is_empty(), "seed {seed}");
    }
}

/// The main attack. The seed picks the cluster's size, the network's speed and loss, and a series of
/// faults: servers cut off, crashed between events, or crashed halfway through one. Then everything is
/// repaired, and the cluster must recover.
#[test]
fn the_rules_hold_through_random_faults_and_the_cluster_recovers() {
    let mut elections = 0;
    let mut crashes = 0;
    for seed in seeds(0..1_000) {
        let mut choices = Rng::new(seed);
        let size = 3 + choices.below(5) as u32;
        let config = NetworkConfig {
            min_delay: Duration::ZERO,
            max_delay: Duration::from_millis(1 + choices.below(400)),
            loss_percent: choices.below(30),
        };
        let mut cluster = Checked::new(seed, size, config);

        let mut now = Duration::ZERO;
        for _ in 0..30 {
            now += Duration::from_millis(choices.below(2_000));
            cluster.run_until(now);
            let id = NodeId(choices.below(size.into()) as u32);
            match choices.below(6) {
                0 => cluster.set_isolated(id, true),
                1 => cluster.set_isolated(id, false),
                2 => cluster.simulation.crash(id),
                3 => {
                    // Often 0, because servers save first, and a crash halfway through a save is the worst kind.
                    let actions = choices.below(9).saturating_sub(4) as usize;
                    cluster.simulation.crash_during_next_event(id, actions);
                }
                _ => cluster.simulation.restart(id),
            }
        }

        for id in (0..size).map(NodeId) {
            cluster.set_isolated(id, false);
            cluster.simulation.restart(id);
        }
        let deadline = now + seconds(120);
        while cluster.agreed_leader().is_none() {
            assert!(
                cluster.simulation.step_until(deadline),
                "seed {seed}: no agreed leader 2 minutes after everything was repaired"
            );
            cluster.check_rules();
        }
        elections += cluster.leaders.len();
        let trace = cluster.simulation.trace().iter();
        crashes += trace
            .filter(|entry| matches!(entry.record, Record::Crashed(_)))
            .count();
    }
    // Make sure the faults really do happen, and cause leaders to be replaced.
    assert!(
        elections > 2_000,
        "only {elections} elections in 1,000 runs"
    );
    assert!(crashes > 5_000, "only {crashes} crashes in 1,000 runs");
}

/// Delays longer than a whole election, so messages often arrive terms too late.
#[test]
fn the_rules_hold_when_messages_are_very_late() {
    let mut elections = 0;
    let mut confirmed = 0;
    for seed in seeds(0..500) {
        let config = NetworkConfig {
            min_delay: Duration::ZERO,
            max_delay: seconds(5),
            loss_percent: 10,
        };
        let mut cluster = Checked::new(seed, 3 + (seed % 3) as u32, config);
        for number in 0..120 {
            cluster.run_until(seconds(number));
            let nodes = cluster.simulation.nodes().iter();
            let leaders = nodes.filter(|server| server.is_leader());
            let leaders: Vec<_> = leaders.map(|server| server.id()).collect();
            for leader in leaders {
                cluster.simulation.request(leader, change(number));
            }
        }
        cluster.run_until(seconds(120));
        elections += cluster.leaders.len();
        confirmed += cluster.confirmed.len();
    }
    assert!(elections > 500, "only {elections} elections in 500 runs");
    assert!(confirmed > 500, "only {confirmed} confirmed in 500 runs");
}

/// Servers keep crashing in the middle of answering, and come straight back while candidates are still
/// asking for votes. A server that answers before saving is exposed.
#[test]
fn no_server_votes_twice_however_often_it_crashes() {
    for seed in seeds(0..300) {
        let mut choices = Rng::new(seed);
        let config = NetworkConfig {
            min_delay: Duration::ZERO,
            max_delay: Duration::from_millis(1 + choices.below(1_500)),
            loss_percent: 0,
        };
        let size = 3 + (seed % 3) as u32;
        let mut cluster = Checked::new(seed, size, config);

        let mut now = Duration::ZERO;
        for _ in 0..200 {
            now += Duration::from_millis(choices.below(300));
            cluster.run_until(now);
            for id in (0..size).map(NodeId) {
                cluster.simulation.restart(id);
                if choices.chance(50) {
                    let actions = choices.below(4) as usize;
                    cluster.simulation.crash_during_next_event(id, actions);
                }
            }
        }
    }
}
