//! Two servers talking over a network that loses messages, and is cut for a while.
//!
//! Run it with `cargo run --example ping_pong`.

use std::time::Duration;

use faultline_sim::network::NetworkConfig;
use faultline_sim::node::NodeId;
use faultline_sim::ping_pong::PingPong;
use faultline_sim::simulation::Simulation;

const A: NodeId = NodeId(0);
const B: NodeId = NodeId(1);

fn main() {
    let config = NetworkConfig {
        min_delay: Duration::from_millis(10),
        max_delay: Duration::from_millis(200),
        loss_percent: 20,
    };
    let nodes = vec![PingPong::new(B), PingPong::new(A)];
    let mut simulation = Simulation::new(48213, config, nodes);

    println!("Server 0 pings server 1 every second. 20% of messages are lost.\n");
    report(&mut simulation, "link working", 20);
    simulation.cut_link(A, B);
    report(&mut simulation, "link cut", 40);
    simulation.restore_link(A, B);
    report(&mut simulation, "link restored", 60);

    println!("\nThe first 5 seconds, as recorded:\n");
    for entry in simulation.trace() {
        if entry.time < Duration::from_secs(5) {
            println!("{entry}");
        }
    }
}

/// Runs until just before `end_seconds`, and prints what server 0 sent and heard in that time.
fn report(simulation: &mut Simulation<PingPong>, phase: &str, end_seconds: u64) {
    let sent_before = simulation.node(A).pings_sent();
    let answered_before = simulation.node(A).pongs_received();

    simulation.run_until(Duration::from_secs(end_seconds) - Duration::from_millis(1));

    let sent = simulation.node(A).pings_sent() - sent_before;
    let answered = simulation.node(A).pongs_received() - answered_before;
    println!("{phase:<14} {sent} pings sent, {answered:>2} answered");
}
