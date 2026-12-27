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
    type Request = ();
    type Saved = ();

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

    fn restart(&self, _: Vec<()>) -> Self {
        unreachable!("this node never crashes")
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
    type Request = ();
    type Saved = ();

    fn handle(&mut self, event: Event<()>) -> Vec<Action<()>> {
        match event {
            Event::Started => self.on_start.clone(),
            _ => {
                self.woken += 1;
                vec![]
            }
        }
    }

    fn restart(&self, _: Vec<()>) -> Self {
        unreachable!("this node never crashes")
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

/// Counts up once a second, and saves the count each time before setting its next alarm.
struct Counter(u32);

impl Node for Counter {
    type Message = ();
    type Request = ();
    type Saved = u32;

    fn handle(&mut self, event: Event<()>) -> Vec<Action<(), u32>> {
        let wake = Action::WakeAfter(Duration::from_secs(1));
        match event {
            Event::Woke => {
                self.0 += 1;
                vec![Action::Save(self.0), wake]
            }
            _ => vec![wake],
        }
    }

    fn restart(&self, saved: Vec<u32>) -> Self {
        Self(saved.last().copied().unwrap_or(0))
    }
}

/// Returns a counter that has just counted to 3, half a second ago.
fn counter(seed: u64) -> Simulation<Counter> {
    let mut simulation = Simulation::new(seed, config(0), vec![Counter(0)]);
    simulation.run_until(Duration::from_millis(3_500));
    assert_eq!(simulation.node(A).0, 3);
    simulation
}

#[test]
fn a_crashed_node_does_nothing_until_it_restarts_with_what_it_saved() {
    let mut simulation = counter(1);

    simulation.crash(A);
    simulation.run_until(Duration::from_millis(10_200));
    assert_eq!(simulation.node(A).0, 3);

    // Its alarm starts afresh, so the next count is a full second after the restart.
    simulation.restart(A);
    simulation.run_until(Duration::from_millis(11_100));
    assert_eq!(simulation.node(A).0, 3);
    simulation.run_until(Duration::from_millis(11_300));
    assert_eq!(simulation.node(A).0, 4);
}

#[test]
fn restarting_at_once_does_not_bring_back_the_old_alarm() {
    let mut simulation = counter(1);
    simulation.crash(A);
    simulation.restart(A);

    simulation.run_until(Duration::from_millis(4_400));
    assert_eq!(simulation.node(A).0, 3, "the alarm set for 4 s was lost");
    simulation.run_until(Duration::from_millis(4_600));
    assert_eq!(simulation.node(A).0, 4);
}

#[test]
fn a_crash_after_a_save_keeps_it() {
    for actions in [1, 99] {
        for seed in 0..50 {
            let mut simulation = counter(seed);
            simulation.crash_during_next_event(A, actions);
            simulation.run_until(Duration::from_secs(10));

            assert_eq!(simulation.node(A).0, 4, "after {actions} actions");
        }
    }
}

/// The new record may or may not have reached the disk, but it's never half there, and older ones are safe.
#[test]
fn a_crash_in_the_middle_of_a_save_keeps_all_of_it_or_nothing() {
    let after_crash = |seed| {
        let mut simulation = counter(seed);
        simulation.crash_during_next_event(A, 0);
        simulation.run_until(Duration::from_secs(10));
        simulation.node(A).0
    };
    let kept: Vec<u32> = (0..200).map(after_crash).collect();

    assert!(kept.iter().all(|count| [3, 4].contains(count)), "{kept:?}");
    assert!(kept.contains(&3) && kept.contains(&4));
}

#[test]
fn a_planned_crash_can_be_cancelled() {
    let mut simulation = counter(1);
    simulation.crash_during_next_event(A, 0);
    simulation.restart(A);
    simulation.run_until(Duration::from_millis(5_500));

    assert_eq!(simulation.node(A).0, 5);
}

#[test]
fn messages_to_a_crashed_node_are_missed_and_it_forgets_what_it_did_not_save() {
    let mut simulation = ping_pong(1, 0);
    simulation.run_until(just_before(5));
    simulation.crash(B);
    simulation.run_until(just_before(10));

    assert_eq!(simulation.node(A).pongs_received(), 5);
    assert_eq!(simulation.node(B).pings_sent(), 0);
    let missed = simulation
        .trace()
        .iter()
        .filter(|entry| matches!(entry.record, Record::Missed { node, .. } if node == B));
    assert_eq!(missed.count(), 5);

    simulation.restart(B);
    simulation.run_until(just_before(15));
    assert_eq!(simulation.node(A).pongs_received(), 10);
}
