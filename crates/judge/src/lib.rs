//! Decides whether a key-value database behaved correctly, using only what its clients saw.
//!
//! Correct means *linearizable*: the database behaves as if each operation happened at a single moment
//! between its request and its answer. `docs/JUDGE.md` explains how this is decided.

mod history;
mod search;

pub use history::{Answer, Call, History, Operation, OperationId, Violation};
