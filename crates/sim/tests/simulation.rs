//! Runs whole groups of nodes over good and bad networks.

use std::time::Duration;

use faultline_sim::network::NetworkConfig;
use faultline_sim::node::{Action, Event, Node, NodeId};
use faultline_sim::ping_pong::{Message, PingPong};
use faultline_sim::rng::Rng;
use faultline_sim::simulation::Simulation;
use faultline_sim::trace::Record;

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

    simulation.cut_link(A, B);
    simulation.run_until(just_before(20));
    assert_eq!(pongs(&simulation), 10);

    simulation.restore_link(A, B);
    simulation.run_until(just_before(30));
    assert_eq!(pongs(&simulation), 20);
}

#[test]
fn running_until_a_moment_includes_events_due_at_that_moment() {
    let mut simulation = ping_pong(1, 0);
    simulation.run_until(Duration::from_secs(1));

    assert_eq!(simulation.node(A).pings_sent(), 2);
}

/// Found by bug drill 1. Answers slower than the ping interval were ignored, which no test noticed,
/// because every network in them was fast. See `docs/drills/01-late-answers.md`.
#[test]
fn every_answer_that_arrives_is_counted_however_slow_the_network() {
    for seed in 0..200 {
        let mut choices = Rng::new(seed);
        let config = NetworkConfig {
            min_delay: Duration::ZERO,
            max_delay: Duration::from_millis(choices.below(3_000)),
            loss_percent: choices.below(50),
        };
        let nodes = vec![PingPong::new(B), PingPong::new(A)];
        let mut simulation = Simulation::new(seed, config.clone(), nodes);
        simulation.run_until(Duration::from_secs(10));

        for id in [A, B] {
            let arrived = simulation
                .trace()
                .iter()
                .filter(|entry| match &entry.record {
                    Record::Handled {
                        node,
                        event: Event::Received { message, .. },
                    } => *node == id && matches!(message, Message::Pong(_)),
                    _ => false,
                })
                .count() as u64;
            let counted = simulation.node(id).pongs_received();
            assert_eq!(
                counted, arrived,
                "seed {seed}: {id} counted {counted} of {arrived} answers, with {config:?}"
            );
        }
    }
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

/// Sets its alarm as told when it starts, and counts how often it goes off.
struct Sleeper {
    on_start: Vec<Action<()>>,
    woken: u32,
}

impl Node for Sleeper {
    type Message = ();

    fn handle(&mut self, event: Event<()>) -> Vec<Action<()>> {
        match event {
            Event::Started => self.on_start.clone(),
            _ => {
                self.woken += 1;
                vec![]
            }
        }
    }
}

/// Returns when a node was woken, given the alarms it sets as it starts.
fn wake_times(seed: u64, on_start: Vec<Action<()>>) -> Vec<Duration> {
    let nodes = vec![Sleeper { on_start, woken: 0 }];
    let mut simulation = Simulation::new(seed, config(0), nodes);
    let mut times = vec![];
    while simulation.step_until(Duration::from_secs(60)) {
        if simulation.node(A).woken as usize > times.len() {
            times.push(simulation.now());
        }
    }
    times
}

#[test]
fn setting_an_alarm_again_replaces_it_whether_later_or_sooner() {
    let (soon, late) = (Duration::from_secs(1), Duration::from_secs(5));

    for last in [soon, late] {
        let alarms = vec![
            Action::WakeAfter(soon),
            Action::WakeAfter(late),
            Action::WakeAfter(last),
        ];
        assert_eq!(wake_times(1, alarms), vec![last]);
    }
}

#[test]
fn a_random_alarm_stays_in_its_range_and_depends_on_the_seed() {
    let (min, max) = (Duration::from_secs(1), Duration::from_secs(2));
    let wake = |seed| wake_times(seed, vec![Action::WakeBetween(min, max)]);

    let times: Vec<Duration> = (0..100).flat_map(wake).collect();

    assert_eq!(times.len(), 100);
    assert!(times.iter().all(|time| (min..=max).contains(time)));
    assert_ne!(wake(1), wake(2));
    assert_eq!(wake(1), wake(1));
}
