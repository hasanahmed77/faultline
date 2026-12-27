//! A recording of a run: everything that happened, in order.

use std::fmt;
use std::time::Duration;

use crate::network::Delivery;
use crate::node::{Event, NodeId};

/// One thing that happened, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry<M, S = (), R = ()> {
    pub time: Duration,
    pub record: Record<M, S, R>,
}

/// The kinds of thing that a trace records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Record<M, S = (), R = ()> {
    /// A node was given an event.
    Handled { node: NodeId, event: Event<M, R> },
    /// A node sent a message, and the network decided what would become of it.
    Sent {
        from: NodeId,
        to: NodeId,
        message: M,
        delivery: Delivery,
    },
    /// A node added a record to its log, and it's safely on disk.
    Saved { node: NodeId, saved: S },
    /// A node crashed, and lost everything it hadn't saved.
    Crashed(NodeId),
    /// A crashed node started again.
    Restarted(NodeId),
    /// Something happened to a node that was down, so it never noticed.
    Missed { node: NodeId, event: Event<M, R> },
    /// The link between two nodes was cut.
    LinkCut(NodeId, NodeId),
    /// The link between two nodes was restored.
    LinkRestored(NodeId, NodeId),
}

impl<M: fmt::Debug, S: fmt::Debug, R: fmt::Debug> fmt::Display for Entry<M, S, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Times are printed in full. Rounding would make two different runs look the same.
        let (seconds, nanos) = (self.time.as_secs(), self.time.subsec_nanos());
        write!(f, "{seconds:>5}.{nanos:09} s  {}", self.record)
    }
}

impl<M: fmt::Debug, S: fmt::Debug, R: fmt::Debug> fmt::Display for Record<M, S, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Record::Handled { node, event } => match event {
                Event::Started => write!(f, "{node} started"),
                Event::Woke => write!(f, "{node} woke up"),
                Event::Requested(request) => write!(f, "{node} was asked for {request:?}"),
                Event::Received { from, message } => {
                    write!(f, "{node} received {message:?} from {from}")
                }
            },
            Record::Sent {
                from,
                to,
                message,
                delivery,
            } => {
                write!(f, "{from} sent {message:?} to {to}")?;
                match delivery {
                    Delivery::After(delay) => write!(f, " (takes {delay:?})"),
                    Delivery::Lost => write!(f, " (LOST)"),
                    Delivery::Blocked => write!(f, " (BLOCKED: link is cut)"),
                }
            }
            Record::Saved { node, saved } => write!(f, "{node} saved {saved:?}"),
            Record::Crashed(node) => write!(f, "{node} CRASHED"),
            Record::Restarted(node) => write!(f, "{node} restarted"),
            Record::Missed { node, event } => write!(f, "{node} is down and missed {event:?}"),
            Record::LinkCut(a, b) => write!(f, "link cut between {a} and {b}"),
            Record::LinkRestored(a, b) => write!(f, "link restored between {a} and {b}"),
        }
    }
}
