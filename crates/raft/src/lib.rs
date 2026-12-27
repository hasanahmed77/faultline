//! The Raft consensus algorithm: electing a leader, and copying changes from it to every server.
//!
//! `docs/RAFT.md` explains the algorithm and lists the rules it must never break.

mod log;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;
use std::time::Duration;

use faultline_sim::node::{Action, Event, Node, NodeId};
use faultline_storage::Encode;
use log::Log;

/// How often a leader tells the others that it's still there.
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_millis(200);

/// The shortest time a server waits for a leader before it stands for election.
pub const MIN_ELECTION_TIMEOUT: Duration = Duration::from_secs(1);

/// The longest time a server waits for a leader before it stands for election.
pub const MAX_ELECTION_TIMEOUT: Duration = Duration::from_secs(2);

/// Numbers the periods that time is divided into. Each term has at most one leader.
pub type Term = u64;

/// A place in the log. The first entry is number 1, and 0 means "before the first".
pub type Index = usize;

/// A change to the data, such as `set balance 100`. Raft copies it without looking inside, so any type
/// that can be copied, compared, printed and stored will do.
pub trait Command: Clone + Debug + PartialEq + Encode {}

impl<T: Clone + Debug + PartialEq + Encode> Command for T {}

/// One change, and the term of the leader that received it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry<C> {
    pub term: Term,
    pub command: C,
}

/// Where a log ends, or where part of it does.
///
/// Positions are compared by term first, and by index only if the terms are equal. Rust takes that
/// from the order of the fields. The greater position belongs to the more up-to-date log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Position {
    pub term: Term,
    pub index: Index,
}

/// What servers say to each other. Each message carries its sender's term.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message<C> {
    /// "Please vote for me. My log ends here."
    RequestVote { term: Term, last: Position },
    /// The answer to a request for a vote.
    Vote { term: Term, granted: bool },
    /// "I'm the leader, and these entries come right after `previous`." Without entries, it only says
    /// that the leader is still there.
    Append {
        term: Term,
        previous: Position,
        entries: Vec<LogEntry<C>>,
        committed: Index,
    },
    /// "My log is the same as yours up to and including `matched`, and it's on my disk."
    Accepted { term: Term, matched: Index },
    /// "I don't have your `previous` entry. Try again with what comes after `try_after`."
    Refused { term: Term, try_after: Index },
}

impl<C> Message<C> {
    fn term(&self) -> Term {
        match self {
            Message::RequestVote { term, .. }
            | Message::Vote { term, .. }
            | Message::Append { term, .. }
            | Message::Accepted { term, .. }
            | Message::Refused { term, .. } => *term,
        }
    }
}

/// What a server must not forget about one step. Its disk holds one of these for every step that changed
/// any of it, and together they give the server's whole state back.
///
/// A server that forgot its vote could vote again in the same term, and help elect two leaders. One that
/// forgot part of its log could lose a change that it had promised to keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change<C> {
    pub term: Term,
    pub voted_for: Option<NodeId>,
    /// How much of the log stays as it was. Everything after that is replaced by `entries`.
    pub keep: Index,
    pub entries: Vec<LogEntry<C>>,
}

impl<C: Encode> Encode for LogEntry<C> {
    fn encode(&self, out: &mut Vec<u8>) {
        self.term.encode(out);
        self.command.encode(out);
    }

    fn decode(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            term: Encode::decode(input)?,
            command: Encode::decode(input)?,
        })
    }
}

impl<C: Encode> Encode for Change<C> {
    fn encode(&self, out: &mut Vec<u8>) {
        self.term.encode(out);
        self.voted_for.encode(out);
        self.keep.encode(out);
        self.entries.encode(out);
    }

    fn decode(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            term: Encode::decode(input)?,
            voted_for: Encode::decode(input)?,
            keep: Encode::decode(input)?,
            entries: Encode::decode(input)?,
        })
    }
}

/// What a server is doing at the moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Role {
    /// Following a leader, or waiting to hear from one.
    Follower { leader: Option<NodeId> },
    /// Asking the others for votes.
    Candidate { votes: BTreeSet<NodeId> },
    /// In charge, and keeping track of how far each other server has got.
    Leader {
        progress: BTreeMap<NodeId, Progress>,
    },
}

/// What a leader knows about the log of another server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// The first entry to send. This is a guess until the server accepts something.
    next: Index,
    /// How much of the leader's log the server has said is on its disk.
    matched: Index,
}

/// One server in a Raft cluster.
#[derive(Debug)]
pub struct Raft<C> {
    id: NodeId,
    peers: Vec<NodeId>,
    term: Term,
    voted_for: Option<NodeId>,
    log: Log<C>,
    role: Role,
    /// How many entries, from the start of the log, are known to be confirmed. This isn't saved. After a
    /// crash, a server learns it again from the leader.
    committed: Index,
}

/// Creates a cluster of servers that all know each other, numbered from 0.
pub fn cluster<C: Command>(size: u32) -> Vec<Raft<C>> {
    (0..size)
        .map(|id| {
            let peers = (0..size).filter(|peer| *peer != id).map(NodeId).collect();
            Raft::new(NodeId(id), peers)
        })
        .collect()
}

impl<C: Command> Raft<C> {
    /// Creates a server that knows the id of every other server in its cluster.
    pub fn new(id: NodeId, peers: Vec<NodeId>) -> Self {
        Self {
            id,
            peers,
            term: 0,
            voted_for: None,
            log: Log::new(),
            role: Role::Follower { leader: None },
            committed: 0,
        }
    }

    /// Returns every change this server has, confirmed or not, in order.
    pub fn log(&self) -> &[LogEntry<C>] {
        self.log.entries()
    }

    /// Returns how many changes, from the start of the log, this server knows are confirmed.
    pub fn committed(&self) -> Index {
        self.committed
    }

    pub fn id(&self) -> NodeId {
        self.id
    }

    pub fn term(&self) -> Term {
        self.term
    }

    /// Returns who this server voted for in its current term.
    pub fn voted_for(&self) -> Option<NodeId> {
        self.voted_for
    }

    pub fn role(&self) -> &Role {
        &self.role
    }

    pub fn is_leader(&self) -> bool {
        matches!(self.role, Role::Leader { .. })
    }

    /// Returns who leads the current term, if this server knows.
    pub fn leader(&self) -> Option<NodeId> {
        match self.role {
            Role::Follower { leader } => leader,
            Role::Candidate { .. } => None,
            Role::Leader { .. } => Some(self.id),
        }
    }

    fn react(&mut self, event: Event<Message<C>, C>) -> Vec<Action<Message<C>, Change<C>>> {
        match event {
            Event::Started => vec![wait_for_leader()],
            Event::Woke if self.is_leader() => self.send_heartbeats(),
            Event::Woke => self.stand_for_election(),
            Event::Received { from, message } => self.receive(from, message),
            Event::Requested(command) => self.add(command),
        }
    }

    fn receive(&mut self, from: NodeId, message: Message<C>) -> Vec<Action<Message<C>, Change<C>>> {
        let mut actions = Vec::new();
        if message.term() > self.term {
            actions.extend(self.move_to_term(message.term()));
        }
        let is_current = message.term() == self.term;

        match message {
            Message::RequestVote { last, .. } => {
                let granted = is_current
                    && self.voted_for.is_none_or(|choice| choice == from)
                    && last >= self.last();
                if granted {
                    self.voted_for = Some(from);
                    actions.push(wait_for_leader());
                }
                let term = self.term;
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
            Message::Append {
                previous,
                entries,
                committed,
                ..
            } => {
                if is_current {
                    self.role = Role::Follower { leader: Some(from) };
                    actions.push(wait_for_leader());
                    actions.push(Action::Send {
                        to: from,
                        message: self.append(previous, entries, committed),
                    });
                }
            }
            Message::Accepted { matched, .. } => {
                if is_current {
                    self.record_accepted(from, matched);
                }
            }
            Message::Refused { try_after, .. } => {
                if is_current {
                    actions.extend(self.send_earlier_entries(from, try_after));
                }
            }
        }
        actions
    }

    /// Adds a leader's entries to the log, and returns the answer.
    fn append(
        &mut self,
        previous: Position,
        entries: Vec<LogEntry<C>>,
        committed: Index,
    ) -> Message<C> {
        let term = self.term;
        if self.position(previous.index) != Some(previous) {
            let try_after = self.log.len().min(previous.index - 1);
            return Message::Refused { term, try_after };
        }

        let matched = previous.index + entries.len();
        for (index, entry) in (previous.index + 1..).zip(entries) {
            // Remove entries only if they differ. This message may be an old one that arrives late, and
            // the entries after it may already be confirmed.
            if self
                .log
                .get(index)
                .is_some_and(|own| own.term != entry.term)
            {
                self.log.truncate(index - 1);
            }
            if self.log.len() < index {
                self.log.push(entry);
            }
        }
        // Anything after `matched` could still differ from the leader's log.
        self.committed = self.committed.max(committed.min(matched));
        Message::Accepted { term, matched }
    }

    /// Adds a client's change to the log, if this server leads, and starts copying it.
    fn add(&mut self, command: C) -> Vec<Action<Message<C>, Change<C>>> {
        if !self.is_leader() {
            return Vec::new();
        }
        let term = self.term;
        self.log.push(LogEntry { term, command });
        self.update_committed();
        self.send_entries()
    }

    fn record_accepted(&mut self, from: NodeId, matched: Index) {
        let Role::Leader { progress } = &mut self.role else {
            return;
        };
        if let Some(server) = progress.get_mut(&from) {
            // Answers can arrive out of order, so an older one must not undo a newer one.
            server.matched = server.matched.max(matched);
            server.next = server.matched + 1;
        }
        self.update_committed();
    }

    /// Confirms every entry that more than half of the servers have.
    fn update_committed(&mut self) {
        let Role::Leader { progress } = &self.role else {
            return;
        };
        let mut copied: Vec<Index> = progress.values().map(|server| server.matched).collect();
        copied.push(self.log.len());
        copied.sort_unstable();
        // With 5 servers this is the third smallest, so 3 servers have at least this much.
        let index = copied[(copied.len() - 1) / 2];

        // An entry from an earlier term can still be replaced, even when more than half have it. It's
        // safe only once an entry from this term comes after it. See `docs/RAFT.md`.
        let is_from_this_term = self
            .position(index)
            .is_some_and(|position| position.term == self.term);
        if is_from_this_term {
            self.committed = self.committed.max(index);
        }
    }

    /// Goes further back in the log, for a server that is missing more than expected.
    fn send_earlier_entries(
        &mut self,
        to: NodeId,
        try_after: Index,
    ) -> Option<Action<Message<C>, Change<C>>> {
        let Role::Leader { progress } = &mut self.role else {
            return None;
        };
        let server = progress.get_mut(&to)?;
        server.next = server.next.min(try_after + 1).max(server.matched + 1);
        let next = server.next;
        Some(self.send_entries_from(to, next))
    }

    /// Returns the position of the last entry.
    fn last(&self) -> Position {
        self.position(self.log.len()).unwrap_or_default()
    }

    /// Returns the position of an entry, or `None` if the log is too short. Every log has position 0.
    fn position(&self, index: Index) -> Option<Position> {
        if index == 0 {
            return Some(Position::default());
        }
        let term = self.log.get(index)?.term;
        Some(Position { term, index })
    }

    /// Joins a newer term, as a follower that hasn't voted in it.
    fn move_to_term(&mut self, term: Term) -> Option<Action<Message<C>, Change<C>>> {
        let was_leader = self.is_leader();
        self.term = term;
        self.voted_for = None;
        self.role = Role::Follower { leader: None };
        // A leader's alarm is set for its next heartbeat, which is far too soon to stand again. The
        // others are already waiting for a leader, and news of a term isn't a sign of one.
        was_leader.then(wait_for_leader)
    }

    fn stand_for_election(&mut self) -> Vec<Action<Message<C>, Change<C>>> {
        self.term += 1;
        self.voted_for = Some(self.id);
        self.role = Role::Candidate {
            votes: BTreeSet::new(),
        };

        let mut actions = vec![wait_for_leader()];
        actions.extend(self.send_to_all(Message::RequestVote {
            term: self.term,
            last: self.last(),
        }));
        actions.extend(self.count_vote(self.id));
        actions
    }

    /// Counts a vote for this server, which becomes leader if it now has enough.
    fn count_vote(&mut self, voter: NodeId) -> Vec<Action<Message<C>, Change<C>>> {
        let cluster_size = self.peers.len() + 1;
        let Role::Candidate { votes } = &mut self.role else {
            return Vec::new(); // Already elected, or no longer standing.
        };
        votes.insert(voter);
        if votes.len() * 2 <= cluster_size {
            return Vec::new();
        }
        let progress = Progress {
            next: self.log.len() + 1,
            matched: 0,
        };
        self.role = Role::Leader {
            progress: self.peers.iter().map(|&peer| (peer, progress)).collect(),
        };
        self.send_heartbeats()
    }

    fn send_heartbeats(&self) -> Vec<Action<Message<C>, Change<C>>> {
        let mut actions = self.send_entries();
        actions.push(Action::WakeAfter(HEARTBEAT_INTERVAL));
        actions
    }

    /// Sends each server every entry that it hasn't accepted yet, even if it was sent before. This is
    /// also what replaces lost messages.
    fn send_entries(&self) -> Vec<Action<Message<C>, Change<C>>> {
        let Role::Leader { progress } = &self.role else {
            return Vec::new();
        };
        progress
            .iter()
            .map(|(&to, server)| self.send_entries_from(to, server.next))
            .collect()
    }

    fn send_entries_from(&self, to: NodeId, next: Index) -> Action<Message<C>, Change<C>> {
        let previous = self
            .position(next - 1)
            .expect("a leader never removes entries, so it has all that it planned to send");
        let message = Message::Append {
            term: self.term,
            previous,
            entries: self.log.entries()[previous.index..].to_vec(),
            committed: self.committed,
        };
        Action::Send { to, message }
    }

    fn send_to_all(&self, message: Message<C>) -> Vec<Action<Message<C>, Change<C>>> {
        self.peers
            .iter()
            .map(|&to| Action::Send {
                to,
                message: message.clone(),
            })
            .collect()
    }
}

impl<C: Command> Node for Raft<C> {
    type Message = Message<C>;
    type Request = C;
    type Saved = Change<C>;

    fn handle(&mut self, event: Event<Message<C>, C>) -> Vec<Action<Message<C>, Change<C>>> {
        let before = (self.term, self.voted_for);
        let mut actions = self.react(event);
        // Save before anything else. If a server answered first and then crashed, others would act on a
        // promise that it no longer remembers.
        if (self.term, self.voted_for) != before || self.log.has_changed() {
            let (keep, entries) = self.log.take_unsaved();
            let change = Change {
                term: self.term,
                voted_for: self.voted_for,
                keep,
                entries,
            };
            actions.insert(0, Action::Save(change));
        }
        actions
    }

    fn restart(&self, saved: Vec<Change<C>>) -> Self {
        let mut server = Self::new(self.id, self.peers.clone());
        for change in saved {
            server.term = change.term;
            server.voted_for = change.voted_for;
            server.log.truncate(change.keep);
            for entry in change.entries {
                server.log.push(entry);
            }
        }
        // All of this came from the disk, so there's nothing to save.
        server.log.take_unsaved();
        server
    }
}

/// Gives a leader time to be heard from. The random part stops all servers from standing at once.
fn wait_for_leader<C>() -> Action<Message<C>, Change<C>> {
    Action::WakeBetween(MIN_ELECTION_TIMEOUT, MAX_ELECTION_TIMEOUT)
}

#[cfg(test)]
mod tests;
