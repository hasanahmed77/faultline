//! Checks the promise everything else depends on: the same seed and code always give the same run.

use std::fs;
use std::time::Duration;

use faultline_sim::network::NetworkConfig;
use faultline_sim::node::NodeId;
use faultline_sim::ping_pong::PingPong;
use faultline_sim::rng::Rng;
use faultline_sim::simulation::Simulation;

const A: NodeId = NodeId(0);
const B: NodeId = NodeId(1);
const C: NodeId = NodeId(2);

/// Runs three servers in a ring, with network conditions and a cut that are also chosen by the seed.
fn run(seed: u64) -> Simulation<PingPong> {
    let mut choices = Rng::new(seed);
    let min_delay = Duration::from_millis(choices.below(50));
    let config = NetworkConfig {
        min_delay,
        max_delay: min_delay + Duration::from_millis(choices.below(2_000)),
        loss_percent: choices.below(101),
    };
    let cut_at = Duration::from_millis(choices.below(10_000));
    let restore_at = cut_at + Duration::from_millis(choices.below(10_000));

    let nodes = vec![PingPong::new(B), PingPong::new(C), PingPong::new(A)];
    let mut simulation = Simulation::new(seed, config, nodes);
    simulation.run_until(cut_at);
    simulation.cut_link(A, B);
    simulation.run_until(restore_at);
    simulation.restore_link(A, B);
    simulation.run_until(Duration::from_secs(20));
    simulation
}

#[test]
fn the_same_seed_gives_the_same_trace() {
    for seed in 0..500 {
        let (first, second) = (run(seed), run(seed));
        let (first, second) = (first.trace(), second.trace());

        // Point at the first difference. Printing two whole traces would be unreadable.
        for (step, (a, b)) in first.iter().zip(second).enumerate() {
            assert!(
                a == b,
                "seed {seed} split at step {step}:\n  run 1: {a}\n  run 2: {b}"
            );
        }
        assert_eq!(first.len(), second.len(), "seed {seed}: one run is longer");
    }
}

#[test]
fn different_seeds_give_different_traces() {
    assert_ne!(run(1).trace(), run(2).trace());
}

/// Compares against a trace saved in the repository.
///
/// This catches what running twice can't: a difference between machines, or a change to the code that
/// quietly gives old seeds a new meaning. If the change is intended, save the new trace with
/// `UPDATE_TRACES=1 cargo test`, and check the difference before committing it.
#[test]
fn a_saved_trace_still_matches() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/traces/seed-48213.txt");
    let config = NetworkConfig {
        min_delay: Duration::from_millis(10),
        max_delay: Duration::from_millis(200),
        loss_percent: 30,
    };
    let nodes = vec![PingPong::new(B), PingPong::new(A)];
    let mut simulation = Simulation::new(48213, config, nodes);
    simulation.run_until(Duration::from_millis(2_500));
    simulation.cut_link(A, B);
    simulation.run_until(Duration::from_millis(4_500));
    simulation.restore_link(A, B);
    simulation.run_until(Duration::from_millis(6_500));

    let actual: String = simulation
        .trace()
        .iter()
        .map(|entry| format!("{entry}\n"))
        .collect();

    if std::env::var_os("UPDATE_TRACES").is_some() {
        fs::write(path, &actual).expect("the trace should be writable");
    }
    let saved = fs::read_to_string(path).expect("the saved trace should exist");
    assert_eq!(actual, saved);
}
