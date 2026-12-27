//! A database server: Raft decides the order of requests, and the store carries them out.

use faultline_raft::{Index, Raft};
use faultline_sim::node::{Action, Event, Node, NodeId};

use crate::{Command, Message, Operation, Saved, Store};

#[derive(Debug)]
pub struct Server {
    raft: Raft<Command>,
    store: Store,
    /// How many entries, from the start of the log, the store has carried out.
    applied: Index,
}

impl Server {
    pub(crate) fn new(raft: Raft<Command>) -> Self {
        Self {
            raft,
            store: Store::default(),
            applied: 0,
        }
    }

    pub fn raft(&self) -> &Raft<Command> {
        &self.raft
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub(crate) fn handle(
        &mut self,
        event: Event<Message, Operation>,
    ) -> Vec<Action<Message, Saved>> {
        let was_leader = self.raft.is_leader();
        let mut raft_actions = match event {
            Event::Started => self.raft.handle(Event::Started),
            Event::Woke => self.raft.handle(Event::Woke),
            Event::Received {
                from,
                message: Message::Raft(message),
            } => self.raft.handle(Event::Received { from, message }),
            Event::Received {
                from,
                message: Message::Request(request),
            } => {
                if !self.raft.is_leader() {
                    return vec![self.refuse(from, request.number)];
                }
                self.raft
                    .handle(Event::Requested(Command::Request(request)))
            }
            // Answers are for clients, and clients are the only ones that can be asked directly.
            Event::Received { .. } | Event::Requested(_) => Vec::new(),
        };

        if self.raft.is_leader() && !was_leader {
            raft_actions.extend(self.raft.handle(Event::Requested(Command::NewLeader)));
        }

        let mut actions: Vec<_> = raft_actions.into_iter().map(wrap).collect();
        actions.extend(self.apply_confirmed());
        actions
    }

    /// Goes back to an empty store. It fills up again as Raft learns which entries are confirmed.
    pub(crate) fn restart(&self, saved: Vec<Saved>) -> Self {
        Self::new(self.raft.restart(saved))
    }

    fn refuse(&self, client: NodeId, number: u64) -> Action<Message, Saved> {
        let leader = self.raft.leader();
        Action::Send {
            to: client,
            message: Message::NotLeader { number, leader },
        }
    }

    /// Carries out every request that is newly confirmed, and answers those that this leader received.
    ///
    /// Older ones may have been answered by an earlier leader. If not, the client will ask again.
    fn apply_confirmed(&mut self) -> Vec<Action<Message, Saved>> {
        let mut answers = Vec::new();
        for entry in &self.raft.log()[self.applied..self.raft.committed()] {
            let Command::Request(request) = &entry.command else {
                continue;
            };
            let answer = self.store.apply(request);
            let is_mine = self.raft.is_leader() && entry.term == self.raft.term();
            if let Some(answer) = answer
                && is_mine
            {
                let number = request.number;
                answers.push(Action::Send {
                    to: request.client,
                    message: Message::Answer { number, answer },
                });
            }
        }
        self.applied = self.raft.committed();
        answers
    }
}

/// Turns what Raft wants done into the same thing for this server.
fn wrap(action: Action<faultline_raft::Message<Command>, Saved>) -> Action<Message, Saved> {
    match action {
        Action::Save(saved) => Action::Save(saved),
        Action::Send { to, message } => Action::Send {
            to,
            message: Message::Raft(message),
        },
        Action::WakeAfter(delay) => Action::WakeAfter(delay),
        Action::WakeBetween(min, max) => Action::WakeBetween(min, max),
    }
}
