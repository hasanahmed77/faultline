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
pub enum Event<M, R = ()> {
    /// The node has just started, or restarted after a crash.
    Started,
    /// A message arrived.
    Received { from: NodeId, message: M },
    /// The node's alarm went off.
    Woke,
    /// Someone outside the group, such as a client, asked for something.
    Requested(R),
}

/// Something a node wants done. The simulator decides whether and when it really happens.
///
/// Actions are carried out in order, and a crash can come between any two of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action<M, S = ()> {
    /// Write this to disk, replacing what was saved before. It survives a crash.
    Save(S),
    /// Send a message. It may arrive late, or never.
    Send { to: NodeId, message: M },
    /// Set the node's alarm, which gives it an [`Event::Woke`] when it goes off.
    ///
    /// A node has one alarm. Setting it again replaces the earlier setting.
    WakeAfter(Duration),
    /// Set the node's alarm to a random time between these two, chosen by the simulator.
    WakeBetween(Duration, Duration),
}

/// The logic of one server.
///
/// A node must depend only on its own state and the events it's given. It must not read a real clock,
/// use a real network, or make its own random choices, because then a run couldn't be replayed. A node
/// that needs a random wait asks for one with [`Action::WakeBetween`].
pub trait Node {
    /// The messages that these nodes send each other. They are copied into the trace of the run.
    type Message: Clone + fmt::Debug;

    /// What clients can ask of a node. Use `()` if they can't ask for anything.
    type Request: Clone + fmt::Debug;

    /// What a node keeps on disk. The default is an empty disk.
    type Saved: Clone + fmt::Debug + Default;

    /// Reacts to one event and returns what the node wants done, in order.
    fn handle(
        &mut self,
        event: Event<Self::Message, Self::Request>,
    ) -> Vec<Action<Self::Message, Self::Saved>>;

    /// Returns this node as it is after a crash: everything forgotten except what was saved.
    fn restart(&self, saved: Self::Saved) -> Self;
}
