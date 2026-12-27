//! The simplest useful server: it pings one peer every second, and answers pings.

use std::time::Duration;

use crate::node::{Action, Event, Node, NodeId};

/// How long a node waits between pings.
pub const PING_INTERVAL: Duration = Duration::from_secs(1);

/// A message between two [`PingPong`] nodes. The number ties each answer to its question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    Ping(u64),
    Pong(u64),
}

/// A server that checks whether its peer is there.
#[derive(Debug)]
pub struct PingPong {
    peer: NodeId,
    pings_sent: u64,
    pongs_received: u64,
}

impl PingPong {
    /// Creates a node that will ping `peer`.
    pub fn new(peer: NodeId) -> Self {
        Self {
            peer,
            pings_sent: 0,
            pongs_received: 0,
        }
    }

    /// Returns how many pings this node has sent.
    pub fn pings_sent(&self) -> u64 {
        self.pings_sent
    }

    /// Returns how many answers this node has received.
    pub fn pongs_received(&self) -> u64 {
        self.pongs_received
    }
}

impl Node for PingPong {
    type Message = Message;
    type Request = ();
    type Saved = ();

    fn handle(&mut self, event: Event<Message>) -> Vec<Action<Message>> {
        match event {
            Event::Started | Event::Woke => {
                self.pings_sent += 1;
                vec![
                    Action::Send {
                        to: self.peer,
                        message: Message::Ping(self.pings_sent),
                    },
                    Action::WakeAfter(PING_INTERVAL),
                ]
            }
            Event::Received {
                from,
                message: Message::Ping(number),
            } => vec![Action::Send {
                to: from,
                message: Message::Pong(number),
            }],
            Event::Received {
                message: Message::Pong(_),
                ..
            } => {
                self.pongs_received += 1;
                vec![]
            }
            Event::Requested(()) => vec![],
        }
    }

    fn restart(&self, _: Vec<()>) -> Self {
        Self::new(self.peer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PEER: NodeId = NodeId(2);

    fn ping(number: u64) -> Vec<Action<Message>> {
        vec![
            Action::Send {
                to: PEER,
                message: Message::Ping(number),
            },
            Action::WakeAfter(PING_INTERVAL),
        ]
    }

    #[test]
    fn it_pings_on_start_and_again_on_every_wake_up() {
        let mut node = PingPong::new(PEER);

        assert_eq!(node.handle(Event::Started), ping(1));
        assert_eq!(node.handle(Event::Woke), ping(2));
        assert_eq!(node.handle(Event::Woke), ping(3));
        assert_eq!(node.pings_sent(), 3);
    }

    #[test]
    fn it_answers_a_ping_with_the_same_number_to_whoever_sent_it() {
        let mut node = PingPong::new(PEER);
        let stranger = NodeId(9);

        let actions = node.handle(Event::Received {
            from: stranger,
            message: Message::Ping(42),
        });

        assert_eq!(
            actions,
            vec![Action::Send {
                to: stranger,
                message: Message::Pong(42),
            }]
        );
    }

    #[test]
    fn it_counts_a_pong_and_does_not_reply() {
        let mut node = PingPong::new(PEER);

        let actions = node.handle(Event::Received {
            from: PEER,
            message: Message::Pong(1),
        });

        assert_eq!(actions, vec![]);
        assert_eq!(node.pongs_received(), 1);
    }
}
