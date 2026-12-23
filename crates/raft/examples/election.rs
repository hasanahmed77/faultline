//! Five servers elect a leader, lose it, and elect another.
//!
//! Run it with `cargo run --example election`.

use std::time::Duration;

use faultline_raft::{Raft, Role, cluster};
use faultline_sim::network::NetworkConfig;
use faultline_sim::node::NodeId;
use faultline_sim::simulation::Simulation;

fn main() {
    let config = NetworkConfig {
        min_delay: Duration::from_millis(10),
        max_delay: Duration::from_millis(50),
        loss_percent: 5,
    };
    let mut simulation = Simulation::new(48213, config, cluster(5));

    run(&mut simulation, 5);
    let leader = simulation
        .nodes()
        .iter()
        .find(|server| server.is_leader())
        .expect("this seed has a leader by now")
        .id();

    println!("\n--- {leader} is cut off from everyone ---\n");
    for other in (0..5).map(NodeId).filter(|other| *other != leader) {
        simulation.cut_link(leader, other);
    }
    run(&mut simulation, 10);

    println!("\n--- {leader} is connected again ---\n");
    for other in (0..5).map(NodeId).filter(|other| *other != leader) {
        simulation.restore_link(leader, other);
    }
    run(&mut simulation, 15);
}

/// Runs until `end_seconds`, and prints each change of role.
fn run(simulation: &mut Simulation<Raft>, end_seconds: u64) {
    let roles = |simulation: &Simulation<Raft>| -> Vec<&'static str> {
        let name = |server: &Raft| match server.role() {
            Role::Follower => "follows",
            Role::Candidate { .. } => "asks for votes",
            Role::Leader => "is the LEADER",
        };
        simulation.nodes().iter().map(name).collect()
    };

    let mut before = roles(simulation);
    while simulation.step_until(Duration::from_secs(end_seconds)) {
        let after = roles(simulation);
        for (server, (old, new)) in simulation.nodes().iter().zip(before.iter().zip(&after)) {
            if old != new {
                let time = simulation.now().as_secs_f64();
                println!(
                    "{time:>6.2} s  {} {new} in term {}",
                    server.id(),
                    server.term()
                );
            }
        }
        before = after;
    }
}
