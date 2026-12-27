//! Judges a database that has nothing to do with ours: one server that takes every change, and a copy
//! that hears about changes a little later. Reading from such a copy is common, and not linearizable.

use std::time::Duration;

use faultline_judge::{Answer, Call, History, shrink};
use faultline_sim::network::NetworkConfig;
use faultline_sim::node::{Action, Event, Node, NodeId};
use faultline_sim::rng::Rng;
use faultline_sim::seeds::seeds;
use faultline_sim::simulation::Simulation;
use faultline_sim::trace::Record;

const MAIN: NodeId = NodeId(0);
const COPY: NodeId = NodeId(1);
const CLIENTS: [NodeId; 3] = [NodeId(2), NodeId(3), NodeId(4)];

#[derive(Debug, Clone)]
enum Message {
    Ask { number: usize, call: Call },
    Answer { number: usize, answer: Answer },
    Copy(String),
}

/// Everyone in this small database. Clients only pass on requests, and never look at `value`.
struct Member {
    value: Option<String>,
    reads_from: NodeId,
}

impl Node for Member {
    type Message = Message;
    type Request = (usize, Call);
    type Saved = ();

    fn handle(&mut self, event: Event<Message, (usize, Call)>) -> Vec<Action<Message>> {
        match event {
            Event::Requested((number, call)) => {
                let to = if call == Call::Get {
                    self.reads_from
                } else {
                    MAIN
                };
                let message = Message::Ask { number, call };
                vec![Action::Send { to, message }]
            }
            Event::Received { from, message } => match message {
                Message::Ask { number, call } => {
                    let mut actions = Vec::new();
                    let answer = match call {
                        Call::Get => Answer::Value(self.value.clone()),
                        Call::Set(value) => {
                            self.value = Some(value.clone());
                            let message = Message::Copy(value);
                            actions.push(Action::Send { to: COPY, message });
                            Answer::Saved
                        }
                    };
                    let message = Message::Answer { number, answer };
                    actions.push(Action::Send { to: from, message });
                    actions
                }
                Message::Copy(value) => {
                    self.value = Some(value);
                    Vec::new()
                }
                Message::Answer { .. } => Vec::new(),
            },
            Event::Started | Event::Woke => Vec::new(),
        }
    }

    fn restart(&self, _saved: Vec<()>) -> Self {
        unreachable!("nobody crashes here")
    }
}

/// One request, and how long to wait before the next one.
#[derive(Debug, Clone)]
struct Step {
    client: NodeId,
    call: Call,
    pause: Duration,
}

fn random_steps(seed: u64) -> Vec<Step> {
    let mut choices = Rng::new(seed);
    let step = |number: u32| Step {
        call: match choices.chance(50) {
            true => Call::Set(number.to_string()),
            false => Call::Get,
        },
        client: CLIENTS[choices.below(3) as usize],
        pause: Duration::from_millis(choices.below(100)),
    };
    (0..40).map(step).collect()
}

fn run(seed: u64, reads_from: NodeId, steps: &[Step]) -> History {
    let config = NetworkConfig {
        min_delay: Duration::from_millis(1),
        max_delay: Duration::from_millis(100),
        loss_percent: 0,
    };
    let everyone = (0..5).map(|_| Member {
        value: None,
        reads_from,
    });
    let mut simulation = Simulation::new(seed, config, everyone.collect());
    for (number, step) in steps.iter().enumerate() {
        simulation.request(step.client, (number, step.call.clone()));
        simulation.run_until(simulation.now() + step.pause);
    }
    simulation.run_until(simulation.now() + Duration::from_secs(1));

    let mut history = History::default();
    let mut ids = Vec::new();
    for entry in simulation.trace() {
        match &entry.record {
            Record::Sent {
                from,
                message: Message::Ask { number, call },
                ..
            } => {
                assert_eq!(*number, ids.len());
                ids.push(history.begin(from.0, "x", call.clone()));
            }
            Record::Handled {
                event:
                    Event::Received {
                        message: Message::Answer { number, answer },
                        ..
                    },
                ..
            } => history.finish(ids[*number], answer.clone()),
            _ => {}
        }
    }
    history
}

#[test]
fn reading_from_the_main_server_is_fine_and_from_the_copy_is_not() {
    let mut caught = 0;
    for seed in seeds(0..200) {
        let steps = random_steps(seed);
        let verdict = run(seed, MAIN, &steps).judge();
        assert!(verdict.is_ok(), "seed {seed}: {}", verdict.unwrap_err());
        caught += usize::from(run(seed, COPY, &steps).judge().is_err());
    }
    // The copy is behind for a moment only, so in about half the runs nobody notices.
    assert!(caught > 60, "caught in only {caught} of 200 runs");
}

#[test]
fn a_failure_shrinks_from_40_requests_to_a_few() {
    let mut failures = 0;
    // Always the same seeds, because with other luck a few could end up a little longer.
    for seed in 0..200 {
        let is_wrong = |steps: &[Step], seed: u64| run(seed, COPY, steps).judge().is_err();
        let steps = random_steps(seed);
        if !is_wrong(&steps, seed) {
            continue;
        }
        failures += 1;
        let (small, small_seed) = shrink(&steps, seed, is_wrong);
        assert!(is_wrong(&small, small_seed), "seed {seed}");
        assert!(small.len() <= 8, "seed {seed}: {small:#?}");
    }
    assert!(failures > 60, "only {failures} failures");
}
