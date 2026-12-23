//! What a simulated server is: something that turns events into actions.

use std::fmt;
use std::time::Duration;

/// Identifies one server in a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct NodeId(pub u32);

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "server {}", self.0)
    }
}

/// Something that happens to a node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event<M> {
    /// The node has just started.
    Started,
    /// A message arrived.
    Received { from: NodeId, message: M },
    /// A wake-up that the node asked for is due.
    Woke,
}

/// Something a node wants done. The simulator decides whether and when it really happens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action<M> {
    /// Send a message. It may arrive late, or never.
    Send { to: NodeId, message: M },
    /// Give this node an [`Event::Woke`] after a delay.
    WakeAfter(Duration),
}

/// The logic of one server.
///
/// A node must depend only on its own state and the events it's given. It must not read a real clock,
/// use a real network, or make its own random choices, because then a run couldn't be replayed.
pub trait Node {
    /// The messages that these nodes send each other. They are copied into the trace of the run.
    type Message: Clone + fmt::Debug;

    /// Reacts to one event and returns what the node wants done, in order.
    fn handle(&mut self, event: Event<Self::Message>) -> Vec<Action<Self::Message>>;
}
