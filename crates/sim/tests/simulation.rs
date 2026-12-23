//! Runs whole groups of nodes over good and bad networks.

use std::time::Duration;

use faultline_sim::network::NetworkConfig;
use faultline_sim::node::{Action, Event, Node, NodeId};
use faultline_sim::ping_pong::PingPong;
use faultline_sim::simulation::Simulation;

const A: NodeId = NodeId(0);
const B: NodeId = NodeId(1);

fn config(loss_percent: u64) -> NetworkConfig {
    NetworkConfig {
        min_delay: Duration::from_millis(10),
        max_delay: Duration::from_millis(200),
        loss_percent,
    }
}

fn ping_pong(seed: u64, loss_percent: u64) -> Simulation<PingPong> {
    let nodes = vec![PingPong::new(B), PingPong::new(A)];
    Simulation::new(seed, config(loss_percent), nodes)
}

/// Pings go out on every whole second, so stopping just before one lets all the answers arrive.
fn just_before(seconds: u64) -> Duration {
    Duration::from_secs(seconds) - Duration::from_millis(1)
}

#[test]
fn on_a_healthy_network_every_ping_is_answered() {
    let mut simulation = ping_pong(1, 0);
    simulation.run_until(just_before(10));

    for id in [A, B] {
        assert_eq!(simulation.node(id).pings_sent(), 10);
        assert_eq!(simulation.node(id).pongs_received(), 10);
    }
}

#[test]
fn when_everything_is_lost_nodes_keep_trying_and_hear_nothing() {
    let mut simulation = ping_pong(1, 100);
    simulation.run_until(just_before(10));

    for id in [A, B] {
        assert_eq!(simulation.node(id).pings_sent(), 10);
        assert_eq!(simulation.node(id).pongs_received(), 0);
    }
}

#[test]
fn answers_stop_while_the_link_is_cut_and_resume_when_it_is_restored() {
    let mut simulation = ping_pong(1, 0);
    let pongs = |simulation: &Simulation<PingPong>| simulation.node(A).pongs_received();

    simulation.run_until(just_before(10));
    assert_eq!(pongs(&simulation), 10);

    simulation.network_mut().cut(A, B);
    simulation.run_until(just_before(20));
    assert_eq!(pongs(&simulation), 10);

    simulation.network_mut().restore(A, B);
    simulation.run_until(just_before(30));
    assert_eq!(pongs(&simulation), 20);
}

#[test]
fn running_until_a_moment_includes_events_due_at_that_moment() {
    let mut simulation = ping_pong(1, 0);
    simulation.run_until(Duration::from_secs(1));

    assert_eq!(simulation.node(A).pings_sent(), 2);
}

/// Sends the numbers 0 to 19 at once when it starts, and remembers what it receives and from whom.
struct Burst {
    send_to: Option<NodeId>,
    received: Vec<(NodeId, u32)>,
}

impl Node for Burst {
    type Message = u32;

    fn handle(&mut self, event: Event<u32>) -> Vec<Action<u32>> {
        match (event, self.send_to) {
            (Event::Started, Some(to)) => (0..20)
                .map(|message| Action::Send { to, message })
                .collect(),
            (Event::Received { from, message }, _) => {
                self.received.push((from, message));
                vec![]
            }
            _ => vec![],
        }
    }
}

fn burst(seed: u64, loss_percent: u64) -> Vec<(NodeId, u32)> {
    let node = |send_to| Burst {
        send_to,
        received: vec![],
    };
    let nodes = vec![node(Some(B)), node(None)];
    let mut simulation = Simulation::new(seed, config(loss_percent), nodes);
    simulation.run_until(Duration::from_secs(1));
    simulation.node(B).received.clone()
}

#[test]
fn messages_can_overtake_each_other_but_each_arrives_once_with_its_sender() {
    let mut received = burst(1, 0);
    assert!(!received.is_sorted(), "nothing was overtaken: {received:?}");

    received.sort_unstable();
    assert_eq!(received, (0..20).map(|n| (A, n)).collect::<Vec<_>>());
}

#[test]
fn the_same_seed_loses_and_reorders_the_same_messages() {
    for seed in 0..100 {
        assert_eq!(burst(seed, 30), burst(seed, 30), "seed {seed}");
    }
    assert_ne!(burst(1, 30), burst(2, 30));
}
