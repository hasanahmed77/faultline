//! Runs a group of nodes, and carries out what they ask for.

use std::time::Duration;

use crate::event_queue::EventQueue;
use crate::network::{Network, NetworkConfig};
use crate::node::{Action, Event, Node, NodeId};
use crate::rng::Rng;

/// A group of nodes, the network between them, and everything that's about to happen.
#[derive(Debug)]
pub struct Simulation<N: Node> {
    nodes: Vec<N>,
    network: Network,
    queue: EventQueue<(NodeId, Event<N::Message>)>,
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

        let mut queue = EventQueue::new();
        for (id, _) in (0..).zip(&nodes) {
            queue.schedule(Duration::ZERO, (NodeId(id), Event::Started));
        }

        Self {
            nodes,
            network,
            queue,
        }
    }

    /// Runs every event due up to and including `end`, measured from the start of the run.
    pub fn run_until(&mut self, end: Duration) {
        while self.queue.next_time().is_some_and(|time| time <= end) {
            self.step();
        }
    }

    /// Returns a node, to see what it knows.
    ///
    /// # Panics
    ///
    /// Panics if there is no node with this id.
    pub fn node(&self, id: NodeId) -> &N {
        &self.nodes[id.0 as usize]
    }

    /// Returns the network, to cut and restore links.
    pub fn network_mut(&mut self) -> &mut Network {
        &mut self.network
    }

    fn step(&mut self) {
        let Some((id, event)) = self.queue.pop() else {
            return;
        };
        for action in self.nodes[id.0 as usize].handle(event) {
            match action {
                Action::Send { to, message } => {
                    if let Some(delay) = self.network.send(id, to) {
                        let event = Event::Received { from: id, message };
                        self.queue.schedule(delay, (to, event));
                    }
                }
                Action::WakeAfter(delay) => self.queue.schedule(delay, (id, Event::Woke)),
            }
        }
    }
}
