//! Runs a group of nodes, and carries out what they ask for.

use std::time::Duration;

use faultline_storage::{Encode, Wal};

use crate::disk::File;
use crate::event_queue::EventQueue;
use crate::network::{Delivery, Network, NetworkConfig};
use crate::node::{Action, Event, Node, NodeId};
use crate::rng::Rng;
use crate::trace::{Entry, Record};

/// A group of nodes, the network between them, and everything that's about to happen.
#[derive(Debug)]
pub struct Simulation<N: Node> {
    nodes: Vec<N>,
    network: Network,
    queue: EventQueue<Pending<N::Message, N::Request>>,
    timer_rng: Rng,
    disk_rng: Rng,
    machines: Vec<Machine>,
    trace: Vec<Entry<N::Message, N::Saved, N::Request>>,
}

/// The computer that a node runs on.
#[derive(Debug, Clone, Default)]
struct Machine {
    file: File,
    /// Where the log in the file ends.
    wal: Wal,
    is_down: bool,
    /// How many times the alarm was set or cancelled. Only the latest setting may go off.
    alarm_setting: u64,
    /// If set, the machine crashes during its next event, after carrying out this many actions.
    crash_after: Option<usize>,
}

/// Something waiting in the queue.
#[derive(Debug)]
enum Pending<M, R> {
    Event { node: NodeId, event: Event<M, R> },
    Alarm { node: NodeId, setting: u64 },
}

impl<N: Node> Simulation<N> {
    /// Creates a run in which every node starts at time zero.
    ///
    /// Nodes are numbered from 0, in the order given. The seed decides everything that's left to chance.
    pub fn new(seed: u64, config: NetworkConfig, nodes: Vec<N>) -> Self {
        // The network gets its own generator, so that random numbers used elsewhere can't change which
        // messages are lost. Add new generators below this one, or every old seed will change.
        let mut seeds = Rng::new(seed);
        let network = Network::new(config, Rng::new(seeds.next_u64()));
        let timer_rng = Rng::new(seeds.next_u64());
        let disk_rng = Rng::new(seeds.next_u64());

        let mut queue = EventQueue::new();
        for (id, _) in (0..).zip(&nodes) {
            let node = NodeId(id);
            let event = Event::Started;
            queue.schedule(Duration::ZERO, Pending::Event { node, event });
        }

        Self {
            machines: vec![Machine::default(); nodes.len()],
            nodes,
            network,
            queue,
            timer_rng,
            disk_rng,
            trace: Vec::new(),
        }
    }

    /// Runs every event due up to and including `end`, measured from the start of the run, and leaves
    /// the clock there.
    pub fn run_until(&mut self, end: Duration) {
        while self.step_until(end) {}
    }

    /// Runs one event, if any is due up to and including `end`, and returns `true`.
    ///
    /// If none is, this moves the clock to `end` and returns `false`. Use it instead of
    /// [`Simulation::run_until`] to check something after every event.
    pub fn step_until(&mut self, end: Duration) -> bool {
        while self.queue.next_time().is_some_and(|time| time <= end) {
            match self.queue.pop() {
                Some(Pending::Event { node, event }) => {
                    self.handle(node, event);
                    return true;
                }
                Some(Pending::Alarm { node, setting })
                    if setting == self.machines[node.0 as usize].alarm_setting =>
                {
                    self.handle(node, Event::Woke);
                    return true;
                }
                // This alarm was replaced or cancelled, so nothing happens.
                Some(Pending::Alarm { .. }) | None => {}
            }
        }
        self.queue.advance_to(end);
        false
    }

    /// Returns the simulated time since the start of the run.
    pub fn now(&self) -> Duration {
        self.queue.now()
    }

    /// Returns every node, in order of its id.
    pub fn nodes(&self) -> &[N] {
        &self.nodes
    }

    /// Returns a node, to see what it knows.
    ///
    /// # Panics
    ///
    /// Panics if there is no node with this id.
    pub fn node(&self, id: NodeId) -> &N {
        &self.nodes[id.0 as usize]
    }

    /// Returns `false` from the moment a node crashes until it restarts.
    ///
    /// # Panics
    ///
    /// Panics if there is no node with this id.
    pub fn is_up(&self, id: NodeId) -> bool {
        !self.machines[id.0 as usize].is_down
    }

    /// Returns everything that has happened so far, in order.
    pub fn trace(&self) -> &[Entry<N::Message, N::Saved, N::Request>] {
        &self.trace
    }

    /// Asks a node for something, as a client would. The request arrives at once, unless the node is down.
    pub fn request(&mut self, node: NodeId, request: N::Request) {
        let event = Event::Requested(request);
        self.queue
            .schedule(Duration::ZERO, Pending::Event { node, event });
    }

    /// Cuts the link between two nodes. See [`Network::cut`].
    pub fn cut_link(&mut self, a: NodeId, b: NodeId) {
        self.network.cut(a, b);
        self.record(Record::LinkCut(a, b));
    }

    /// Restores the link between two nodes. See [`Network::restore`].
    pub fn restore_link(&mut self, a: NodeId, b: NodeId) {
        self.network.restore(a, b);
        self.record(Record::LinkRestored(a, b));
    }

    /// Crashes a node. It loses everything it hasn't saved, and notices nothing until it restarts.
    ///
    /// Messages it has already sent still arrive. Does nothing if the node is already down.
    pub fn crash(&mut self, id: NodeId) {
        let machine = &mut self.machines[id.0 as usize];
        if machine.is_down {
            return;
        }
        machine.is_down = true;
        machine.alarm_setting += 1;
        machine.crash_after = None;

        machine.file.crash(&mut self.disk_rng);
        let opened =
            Wal::open(machine.file.contents()).expect("a crash can't damage synced records");
        machine.wal = opened.wal;
        machine.file.truncate(opened.wal.end());
        machine.file.sync();
        let saved = opened.records.iter().map(|record| {
            N::Saved::from_bytes(record).expect("a whole record holds what was saved")
        });

        let node = &mut self.nodes[id.0 as usize];
        *node = node.restart(saved.collect());
        self.record(Record::Crashed(id));
    }

    /// Makes a node crash while it handles its next event, after it has carried out `actions` of the
    /// actions it asks for. If the one after those is a save, the crash comes in the middle of it. If the
    /// node asks for fewer, it crashes after the last one.
    ///
    /// This is how to find out whether a node does things in a safe order.
    pub fn crash_during_next_event(&mut self, id: NodeId, actions: usize) {
        self.machines[id.0 as usize].crash_after = Some(actions);
    }

    /// Starts a crashed node again, with what it had saved. If it's up, this only cancels a crash
    /// planned with [`Simulation::crash_during_next_event`].
    pub fn restart(&mut self, id: NodeId) {
        let machine = &mut self.machines[id.0 as usize];
        machine.crash_after = None;
        if !machine.is_down {
            return;
        }
        machine.is_down = false;
        self.record(Record::Restarted(id));
        let event = Event::Started;
        self.queue
            .schedule(Duration::ZERO, Pending::Event { node: id, event });
    }

    fn record(&mut self, record: Record<N::Message, N::Saved, N::Request>) {
        let time = self.queue.now();
        self.trace.push(Entry { time, record });
    }

    fn handle(&mut self, id: NodeId, event: Event<N::Message, N::Request>) {
        if self.machines[id.0 as usize].is_down {
            self.record(Record::Missed { node: id, event });
            return;
        }
        self.record(Record::Handled {
            node: id,
            event: event.clone(),
        });

        let mut actions = self.nodes[id.0 as usize].handle(event);
        let crash_after = self.machines[id.0 as usize].crash_after;
        let mut interrupted = None;
        if let Some(limit) = crash_after {
            interrupted = actions.drain(limit.min(actions.len())..).next();
        }
        for action in actions {
            self.carry_out(id, action);
        }
        if let Some(Action::Save(saved)) = interrupted {
            // Written but never synced, so the crash decides what is left of it.
            self.write(id, &saved);
        }
        if crash_after.is_some() {
            self.crash(id);
        }
    }

    fn carry_out(&mut self, id: NodeId, action: Action<N::Message, N::Saved>) {
        match action {
            Action::Save(saved) => {
                self.write(id, &saved);
                self.machines[id.0 as usize].file.sync();
                self.record(Record::Saved { node: id, saved });
            }
            Action::Send { to, message } => {
                let delivery = self.network.send(id, to);
                self.record(Record::Sent {
                    from: id,
                    to,
                    message: message.clone(),
                    delivery,
                });
                if let Delivery::After(delay) = delivery {
                    let event = Event::Received { from: id, message };
                    self.queue
                        .schedule(delay, Pending::Event { node: to, event });
                }
            }
            Action::WakeAfter(delay) => self.set_alarm(id, delay),
            Action::WakeBetween(min, max) => {
                let delay = self.timer_rng.duration_between(min, max);
                self.set_alarm(id, delay);
            }
        }
    }

    /// Adds a record to a node's log. It isn't safe until the file is synced.
    fn write(&mut self, id: NodeId, saved: &N::Saved) {
        let machine = &mut self.machines[id.0 as usize];
        let bytes = machine.wal.add(&saved.to_bytes());
        machine.file.append(&bytes);
    }

    fn set_alarm(&mut self, node: NodeId, delay: Duration) {
        let setting = &mut self.machines[node.0 as usize].alarm_setting;
        *setting += 1;
        let setting = *setting;
        self.queue.schedule(delay, Pending::Alarm { node, setting });
    }
}
