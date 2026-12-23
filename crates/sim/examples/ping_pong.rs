//! Two servers talking over a perfect network, where every message takes 10 ms.
//!
//! Run it with `cargo run --example ping_pong`.

use std::time::Duration;

use faultline_sim::event_queue::EventQueue;
use faultline_sim::node::{Action, Event, Node, NodeId};
use faultline_sim::ping_pong::PingPong;

const NETWORK_DELAY: Duration = Duration::from_millis(10);
const RUN_FOR: Duration = Duration::from_secs(3);

fn main() {
    let mut servers = [PingPong::new(NodeId(1)), PingPong::new(NodeId(0))];
    let mut queue = EventQueue::new();
    queue.schedule(Duration::ZERO, (NodeId(0), Event::Started));
    queue.schedule(Duration::ZERO, (NodeId(1), Event::Started));

    while let Some((id, event)) = queue.pop() {
        if queue.now() >= RUN_FOR {
            break;
        }
        println!(
            "{:>4} ms  server {}: {event:?}",
            queue.now().as_millis(),
            id.0
        );

        for action in servers[id.0 as usize].handle(event) {
            match action {
                Action::Send { to, message } => {
                    queue.schedule(NETWORK_DELAY, (to, Event::Received { from: id, message }));
                }
                Action::WakeAfter(delay) => queue.schedule(delay, (id, Event::Woke)),
            }
        }
    }

    println!();
    for (id, server) in servers.iter().enumerate() {
        println!(
            "server {id}: {} pings sent, {} answered",
            server.pings_sent(),
            server.pongs_received()
        );
    }
}
