//! What a page draws of a message.

use faultline_kv::Message as Sent;
use faultline_raft::Message as Raft;
use wasm_bindgen::prelude::wasm_bindgen;

/// What a message is for.
#[wasm_bindgen]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A server asks for a vote.
    VoteRequest,
    /// The answer to that, whether yes or no.
    Vote,
    /// A leader says that it's still there.
    Heartbeat,
    /// A leader sends entries for the log.
    Change,
    /// A server tells the leader how far its log goes.
    Progress,
    /// The visitor asks a server for something.
    Request,
    /// A server answers the visitor.
    Answer,
}

/// A message, from the moment it was sent.
#[wasm_bindgen]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Message {
    pub from: u32,
    pub to: u32,
    pub kind: Kind,
    /// Simulated time since the start of the run.
    pub sent: f64,
    /// When it arrives, or nothing if it never does.
    pub arrives: Option<f64>,
}

pub fn kind(message: &Sent) -> Kind {
    match message {
        Sent::Raft(Raft::RequestVote { .. }) => Kind::VoteRequest,
        Sent::Raft(Raft::Vote { .. }) => Kind::Vote,
        Sent::Raft(Raft::Append { entries, .. }) if entries.is_empty() => Kind::Heartbeat,
        Sent::Raft(Raft::Append { .. }) => Kind::Change,
        Sent::Raft(Raft::Accepted { .. } | Raft::Refused { .. }) => Kind::Progress,
        Sent::Request(_) => Kind::Request,
        Sent::Answer { .. } | Sent::NotLeader { .. } => Kind::Answer,
    }
}
