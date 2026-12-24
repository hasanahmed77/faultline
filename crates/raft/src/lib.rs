//! The Raft consensus algorithm. So far, only leader election.
//!
//! `docs/RAFT.md` explains the algorithm and lists the rules it must never break.

use std::collections::BTreeSet;
use std::time::Duration;

use faultline_sim::node::{Action, Event, Node, NodeId};

/// How often a leader tells the others that it's still there.
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_millis(200);

/// The shortest time a server waits for a leader before it stands for election.
pub const MIN_ELECTION_TIMEOUT: Duration = Duration::from_secs(1);

/// The longest time a server waits for a leader before it stands for election.
pub const MAX_ELECTION_TIMEOUT: Duration = Duration::from_secs(2);

/// Numbers the periods that time is divided into. Each term has at most one leader.
pub type Term = u64;

/// What servers say to each other. Each message carries its sender's term.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// "Please vote for me."
    RequestVote { term: Term },
    /// The answer to a request for a vote.
    Vote { term: Term, granted: bool },
    /// "I'm the leader, and I'm still here."
    Heartbeat { term: Term },
}

impl Message {
    fn term(self) -> Term {
        match self {
            Message::RequestVote { term }
            | Message::Vote { term, .. }
            | Message::Heartbeat { term } => term,
        }
    }
}

/// What a server must never forget, even in a crash.
///
/// A server that forgot its vote could vote again in the same term, and help elect two leaders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Saved {
    pub term: Term,
    pub voted_for: Option<NodeId>,
}

/// What a server is doing at the moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Role {
    /// Following a leader, or waiting for one.
    Follower,
    /// Asking the others for votes.
    Candidate { votes: BTreeSet<NodeId> },
    /// In charge.
    Leader,
}

/// One server in a Raft cluster.
#[derive(Debug)]
pub struct Raft {
    id: NodeId,
    peers: Vec<NodeId>,
    saved: Saved,
    role: Role,
}

/// Creates a cluster of servers that all know each other, numbered from 0.
pub fn cluster(size: u32) -> Vec<Raft> {
    (0..size)
        .map(|id| {
            let peers = (0..size).filter(|peer| *peer != id).map(NodeId).collect();
            Raft::new(NodeId(id), peers)
        })
        .collect()
}

impl Raft {
    /// Creates a server that knows the id of every other server in its cluster.
    pub fn new(id: NodeId, peers: Vec<NodeId>) -> Self {
        Self {
            id,
            peers,
            saved: Saved::default(),
            role: Role::Follower,
        }
    }

    pub fn id(&self) -> NodeId {
        self.id
    }

    pub fn term(&self) -> Term {
        self.saved.term
    }

    /// Returns who this server voted for in its current term.
    pub fn voted_for(&self) -> Option<NodeId> {
        self.saved.voted_for
    }

    pub fn role(&self) -> &Role {
        &self.role
    }

    pub fn is_leader(&self) -> bool {
        self.role == Role::Leader
    }

    fn react(&mut self, event: Event<Message>) -> Vec<Action<Message, Saved>> {
        match event {
            Event::Started => vec![wait_for_leader()],
            Event::Woke if self.is_leader() => self.send_heartbeats(),
            Event::Woke => self.stand_for_election(),
            Event::Received { from, message } => self.receive(from, message),
        }
    }

    fn receive(&mut self, from: NodeId, message: Message) -> Vec<Action<Message, Saved>> {
        let mut actions = Vec::new();
        if message.term() > self.saved.term {
            actions.extend(self.move_to_term(message.term()));
        }
        let is_current = message.term() == self.saved.term;

        match message {
            Message::RequestVote { .. } => {
                let granted =
                    is_current && self.saved.voted_for.is_none_or(|choice| choice == from);
                if granted {
                    self.saved.voted_for = Some(from);
                    actions.push(wait_for_leader());
                }
                let term = self.saved.term;
                actions.push(Action::Send {
                    to: from,
                    message: Message::Vote { term, granted },
                });
            }
            Message::Vote { granted, .. } => {
                if is_current && granted {
                    actions.extend(self.count_vote(from));
                }
            }
            Message::Heartbeat { .. } => {
                if is_current {
                    self.role = Role::Follower;
                    actions.push(wait_for_leader());
                }
            }
        }
        actions
    }

    /// Joins a newer term, as a follower that hasn't voted in it.
    fn move_to_term(&mut self, term: Term) -> Option<Action<Message, Saved>> {
        let was_leader = self.is_leader();
        self.saved.term = term;
        self.saved.voted_for = None;
        self.role = Role::Follower;
        // A leader's alarm is set for its next heartbeat, which is far too soon to stand again. The
        // others are already waiting for a leader, and news of a term isn't a sign of one.
        was_leader.then(wait_for_leader)
    }

    fn stand_for_election(&mut self) -> Vec<Action<Message, Saved>> {
        self.saved.term += 1;
        self.saved.voted_for = Some(self.id);
        self.role = Role::Candidate {
            votes: BTreeSet::new(),
        };

        let mut actions = vec![wait_for_leader()];
        actions.extend(self.send_to_all(Message::RequestVote {
            term: self.saved.term,
        }));
        actions.extend(self.count_vote(self.id));
        actions
    }

    /// Counts a vote for this server, which becomes leader if it now has enough.
    fn count_vote(&mut self, voter: NodeId) -> Vec<Action<Message, Saved>> {
        let cluster_size = self.peers.len() + 1;
        let Role::Candidate { votes } = &mut self.role else {
            return Vec::new(); // Already elected, or no longer standing.
        };
        votes.insert(voter);
        if votes.len() * 2 <= cluster_size {
            return Vec::new();
        }
        self.role = Role::Leader;
        self.send_heartbeats()
    }

    fn send_heartbeats(&self) -> Vec<Action<Message, Saved>> {
        let mut actions = self.send_to_all(Message::Heartbeat {
            term: self.saved.term,
        });
        actions.push(Action::WakeAfter(HEARTBEAT_INTERVAL));
        actions
    }

    fn send_to_all(&self, message: Message) -> Vec<Action<Message, Saved>> {
        self.peers
            .iter()
            .map(|&to| Action::Send { to, message })
            .collect()
    }
}

impl Node for Raft {
    type Message = Message;
    type Saved = Saved;

    fn handle(&mut self, event: Event<Message>) -> Vec<Action<Message, Saved>> {
        let before = self.saved;
        let mut actions = self.react(event);
        // Save before anything else. If a server answered first and then crashed, others would act on a
        // promise that it no longer remembers.
        if self.saved != before {
            actions.insert(0, Action::Save(self.saved));
        }
        actions
    }

    fn restart(&self, saved: Saved) -> Self {
        Self {
            saved,
            ..Self::new(self.id, self.peers.clone())
        }
    }
}

/// Gives a leader time to be heard from. The random part stops all servers from standing at once.
fn wait_for_leader() -> Action<Message, Saved> {
    Action::WakeBetween(MIN_ELECTION_TIMEOUT, MAX_ELECTION_TIMEOUT)
}

#[cfg(test)]
mod tests;
