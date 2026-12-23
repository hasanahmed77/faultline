//! Sprint 1 demo: events scheduled in a random order come out in time order, the same way every run.
//!
//! Run it with `cargo run --example event_order`.

use std::time::Duration;

use faultline_sim::event_queue::EventQueue;
use faultline_sim::rng::Rng;

fn main() {
    let mut rng = Rng::new(48213);
    let mut queue = EventQueue::new();

    for name in [
        "server 1 starts",
        "server 2 starts",
        "server 3 starts",
        "network splits",
        "server 2 crashes",
    ] {
        let delay = Duration::from_secs(rng.below(3_600));
        println!("scheduled at {:>4} s: {name}", delay.as_secs());
        queue.schedule(delay, name);
    }

    println!();
    while let Some(name) = queue.pop() {
        println!("happened at  {:>4} s: {name}", queue.now().as_secs());
    }
}
