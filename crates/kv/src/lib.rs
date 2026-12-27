//! A key-value database that is copied across servers with Raft, and the clients that use it.
//!
//! Clients send requests to the leader. It puts them in Raft's log, and answers a request once its entry
//! is confirmed. `docs/KV.md` explains why this is safe.

mod client;
mod encode;
mod server;
mod store;

use faultline_raft as raft;
use faultline_sim::node::{Action, Event, Node, NodeId};

pub use client::{Client, RETRY_AFTER};
pub use server::Server;
pub use store::Store;

/// What a client can ask for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    Set { key: String, value: String },
    Get { key: String },
}

/// The result of an operation that was carried out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// The value is stored, and survives a crash of fewer than half the servers.
    Saved,
    /// The value of a key, or `None` if it was never set.
    Value(Option<String>),
}

/// An operation, with what's needed to recognise it when it's sent again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub client: NodeId,
    /// Counts the client's operations. A repeat has the same number as the original.
    pub number: u64,
    pub operation: Operation,
}

/// What the servers' log holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Request(Request),
    /// Changes nothing. Every new leader starts with one, because Raft lets a leader confirm older entries
    /// only along with one of its own. Without it, they'd have to wait for the next request.
    NewLeader,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// Between servers.
    Raft(raft::Message<Command>),
    /// From a client to a server.
    Request(Request),
    /// From the leader to a client.
    Answer { number: u64, answer: Answer },
    /// From a server that can't carry out a request, with the leader's id if it knows.
    NotLeader { number: u64, leader: Option<NodeId> },
}

/// One record on a server's disk. The data itself isn't there, because the log can rebuild it.
pub type Saved = raft::Change<Command>;

/// Anyone who takes part in a run.
#[derive(Debug)]
pub enum Member {
    Server(Server),
    Client(Client),
}

/// Creates servers, numbered from 0, followed by clients that use them.
pub fn cluster(servers: u32, clients: u32) -> Vec<Member> {
    let rafts = raft::cluster(servers).into_iter();
    let clients = (servers..servers + clients).map(|id| Client::new(NodeId(id), servers));
    rafts
        .map(|raft| Member::Server(Server::new(raft)))
        .chain(clients.map(Member::Client))
        .collect()
}

impl Node for Member {
    type Message = Message;
    type Request = Operation;
    type Saved = Saved;

    fn handle(&mut self, event: Event<Message, Operation>) -> Vec<Action<Message, Saved>> {
        match self {
            Member::Server(server) => server.handle(event),
            Member::Client(client) => client.handle(event),
        }
    }

    /// # Panics
    ///
    /// Panics for a client. One that forgot its last number would use it again for something else, and
    /// the servers would take that for a repeat.
    fn restart(&self, saved: Vec<Saved>) -> Self {
        match self {
            Member::Server(server) => Member::Server(server.restart(saved)),
            Member::Client(_) => panic!("a crashed client must come back under a new id"),
        }
    }
}
