//! Checks that a seed and the event queue together always give the same run.

use std::time::Duration;

use faultline_sim::event_queue::EventQueue;
use faultline_sim::rng::Rng;

/// Runs 1,000 events and records when each one happened.
///
/// Delays are 0 to 99 ms, so many events share a moment. Half the events are scheduled along the way,
/// as they would be in a real simulation.
fn run(seed: u64) -> Vec<(Duration, u64)> {
    let mut rng = Rng::new(seed);
    let mut queue = EventQueue::new();
    let mut history = Vec::new();

    for event in 0..500 {
        queue.schedule(Duration::from_millis(rng.below(100)), event);
    }
    while let Some(event) = queue.pop() {
        history.push((queue.now(), event));
        if event < 500 {
            queue.schedule(Duration::from_millis(rng.below(100)), event + 500);
        }
    }

    history
}

#[test]
fn the_same_seed_gives_the_same_history() {
    for seed in 0..100 {
        assert_eq!(run(seed), run(seed), "seed {seed} gave two histories");
    }
}

#[test]
fn different_seeds_give_different_histories() {
    assert_ne!(run(1), run(2));
}

#[test]
fn every_event_happens_once_and_time_never_goes_backwards() {
    let history = run(48213);

    assert!(history.is_sorted_by_key(|(time, _)| *time));

    let mut events: Vec<u64> = history.into_iter().map(|(_, event)| event).collect();
    events.sort_unstable();
    assert_eq!(events, (0..1_000).collect::<Vec<_>>());
}
