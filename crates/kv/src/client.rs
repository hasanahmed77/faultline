//! A client that sends one request at a time, and repeats it until it gets an answer.

use std::collections::VecDeque;
use std::time::Duration;

use faultline_sim::node::{Action, Event, NodeId};

use crate::{Answer, Message, Operation, Request, Saved};

/// How long a client waits for an answer before it tries the next server.
pub const RETRY_AFTER: Duration = Duration::from_millis(500);

#[derive(Debug)]
pub struct Client {
    id: NodeId,
    servers: u32,
    /// The server that is probably the leader.
    target: NodeId,
    /// What is still to be done. The first one is waiting for its answer.
    operations: VecDeque<Operation>,
    /// The answer to each finished operation. Operation number 1 comes first.
    answers: Vec<Answer>,
}

impl Client {
    pub(crate) fn new(id: NodeId, servers: u32) -> Self {
        Self {
            id,
            servers,
            target: NodeId(0),
            operations: VecDeque::new(),
            answers: Vec::new(),
        }
    }

    /// Returns the answers so far, in the order the operations were asked for.
    pub fn answers(&self) -> &[Answer] {
        &self.answers
    }

    pub fn is_done(&self) -> bool {
        self.operations.is_empty()
    }

    pub(crate) fn handle(
        &mut self,
        event: Event<Message, Operation>,
    ) -> Vec<Action<Message, Saved>> {
        match event {
            Event::Started => Vec::new(),
            Event::Requested(operation) => {
                self.operations.push_back(operation);
                if self.operations.len() == 1 {
                    self.send()
                } else {
                    Vec::new()
                }
            }
            // The alarm for the last request can still go off after its answer. The server that gave it is
            // the one to ask next time, so stay with it.
            Event::Woke if self.is_done() => Vec::new(),
            Event::Woke => {
                self.target = NodeId((self.target.0 + 1) % self.servers);
                self.send()
            }
            Event::Received {
                message: Message::Answer { number, answer },
                ..
            } if number == self.number() && !self.is_done() => {
                self.operations.pop_front();
                self.answers.push(answer);
                self.send()
            }
            Event::Received {
                from,
                message:
                    Message::NotLeader {
                        number,
                        leader: Some(leader),
                    },
            } if number == self.number() && !self.is_done() && from == self.target => {
                self.target = leader;
                self.send()
            }
            // Nobody knows the leader, or this is about something that's already finished.
            Event::Received { .. } => Vec::new(),
        }
    }

    /// Returns the number of the first unfinished operation.
    fn number(&self) -> u64 {
        self.answers.len() as u64 + 1
    }

    /// Sends the first unfinished operation, if there is one, and sets the alarm for the next try.
    fn send(&self) -> Vec<Action<Message, Saved>> {
        let Some(operation) = self.operations.front() else {
            return Vec::new();
        };
        let request = Request {
            client: self.id,
            number: self.number(),
            operation: operation.clone(),
        };
        vec![
            Action::Send {
                to: self.target,
                message: Message::Request(request),
            },
            Action::WakeAfter(RETRY_AFTER),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: NodeId = NodeId(3);

    fn get(key: &str) -> Operation {
        let key = key.to_string();
        Operation::Get { key }
    }

    fn sends(to: u32, number: u64, key: &str) -> Vec<Action<Message, Saved>> {
        let request = Request {
            client: ME,
            number,
            operation: get(key),
        };
        let message = Message::Request(request);
        vec![
            Action::Send {
                to: NodeId(to),
                message,
            },
            Action::WakeAfter(RETRY_AFTER),
        ]
    }

    fn receive(client: &mut Client, from: u32, message: Message) -> Vec<Action<Message, Saved>> {
        let from = NodeId(from);
        client.handle(Event::Received { from, message })
    }

    fn answer(number: u64) -> Message {
        let answer = Answer::Value(None);
        Message::Answer { number, answer }
    }

    #[test]
    fn it_sends_one_operation_at_a_time() {
        let mut client = Client::new(ME, 3);
        assert_eq!(client.handle(Event::Requested(get("a"))), sends(0, 1, "a"));
        assert_eq!(client.handle(Event::Requested(get("b"))), vec![]);

        assert_eq!(receive(&mut client, 0, answer(1)), sends(0, 2, "b"));
        assert_eq!(receive(&mut client, 0, answer(2)), vec![]);
        assert!(client.is_done());
        assert_eq!(client.answers().len(), 2);
    }

    #[test]
    fn without_an_answer_it_sends_the_same_request_to_each_server_in_turn() {
        let mut client = Client::new(ME, 3);
        client.handle(Event::Requested(get("a")));

        for server in [1, 2, 0, 1] {
            assert_eq!(client.handle(Event::Woke), sends(server, 1, "a"));
        }
    }

    #[test]
    fn once_it_has_its_answer_it_stays_with_the_server_that_gave_it() {
        let mut client = Client::new(ME, 3);
        client.handle(Event::Requested(get("a")));
        receive(&mut client, 0, answer(1));

        assert_eq!(client.handle(Event::Woke), vec![]);
        assert_eq!(client.handle(Event::Requested(get("b"))), sends(0, 2, "b"));
    }

    #[test]
    fn it_follows_a_server_that_says_who_leads() {
        let mut client = Client::new(ME, 3);
        client.handle(Event::Requested(get("a")));
        let not_leader = |leader| Message::NotLeader { number: 1, leader };

        assert_eq!(receive(&mut client, 0, not_leader(None)), vec![]);
        let hint = not_leader(Some(NodeId(2)));
        assert_eq!(receive(&mut client, 0, hint.clone()), sends(2, 1, "a"));
        // The same news again, from a server it no longer asks.
        assert_eq!(receive(&mut client, 0, hint), vec![]);
    }

    #[test]
    fn a_late_answer_to_an_earlier_request_is_ignored() {
        let mut client = Client::new(ME, 3);
        client.handle(Event::Requested(get("a")));
        client.handle(Event::Requested(get("b")));
        receive(&mut client, 0, answer(1));

        assert_eq!(receive(&mut client, 1, answer(1)), vec![]);
        assert_eq!(client.answers().len(), 1);
        assert!(!client.is_done());
    }
}
