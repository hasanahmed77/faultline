//! What the clients of a database asked for, and what they were told.

use std::collections::BTreeSet;
use std::fmt;

use crate::search::can_be_explained;

/// What a client asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    Set(String),
    Get,
}

/// What a client was told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Saved,
    /// The value of the key, or `None` if it has none.
    Value(Option<String>),
}

/// One operation, as its client saw it.
///
/// Its moments are places in the order of everything that happened, not times. Two things can happen at
/// the same time and still have an order: a client sends its next request at the very moment it gets an
/// answer, but always after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    pub client: u32,
    pub key: String,
    pub call: Call,
    pub began: usize,
    /// When the answer came, and what it was.
    pub answer: Option<(usize, Answer)>,
}

/// Identifies an operation in its history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct OperationId(usize);

/// Everything the clients of one database saw. Keys have no value at first.
#[derive(Debug, Clone, Default)]
pub struct History {
    operations: Vec<Operation>,
    /// The moment that comes next.
    now: usize,
}

impl History {
    /// Notes that a client sent a request. Call this and [`finish`](Self::finish) in the order in which
    /// things really happened.
    pub fn begin(&mut self, client: u32, key: &str, call: Call) -> OperationId {
        let began = self.tick();
        self.operations.push(Operation {
            client,
            key: key.to_string(),
            call,
            began,
            answer: None,
        });
        OperationId(self.operations.len() - 1)
    }

    /// Notes that a client got its answer. An operation that never gets one may or may not have happened.
    ///
    /// # Panics
    ///
    /// Panics if the operation already has an answer, or if this one doesn't fit what was asked for.
    pub fn finish(&mut self, id: OperationId, answer: Answer) {
        let now = self.tick();
        let operation = &mut self.operations[id.0];
        assert!(operation.answer.is_none(), "answered twice: {operation}");
        assert!(
            matches!(
                (&operation.call, &answer),
                (Call::Set(_), Answer::Saved) | (Call::Get, Answer::Value(_))
            ),
            "{answer:?} is no answer to: {operation}"
        );
        operation.answer = Some((now, answer));
    }

    pub fn operations(&self) -> &[Operation] {
        &self.operations
    }

    /// Decides whether some order of the operations explains every answer.
    ///
    /// # Errors
    ///
    /// Returns the first answer that no order explains.
    pub fn judge(&self) -> Result<(), Violation> {
        // If each key makes sense on its own, then so does everything together. Judging them separately
        // is much faster, because there are far fewer orders to try.
        let keys: BTreeSet<&str> = self.operations.iter().map(|o| o.key.as_str()).collect();
        let violations = keys.into_iter().filter_map(|key| self.judge_key(key));
        match violations.min_by_key(|violation| violation.at) {
            Some(violation) => Err(violation),
            None => Ok(()),
        }
    }

    fn judge_key(&self, key: &str) -> Option<Violation> {
        let on_key: Vec<_> = self.operations.iter().filter(|o| o.key == key).collect();
        if can_be_explained(&on_key, self.now) {
            return None;
        }

        // Once a history can't be explained, nothing that happens later can repair it. So the first
        // moment that breaks it can be found by halving.
        let (mut good, mut bad) = (0, self.now);
        while bad - good > 1 {
            let middle = good + (bad - good) / 2;
            if can_be_explained(&on_key, middle) {
                good = middle;
            } else {
                bad = middle;
            }
        }
        let at = bad - 1;
        let seen = on_key.into_iter().filter(|o| o.began <= at).cloned();
        Some(Violation {
            at,
            operations: seen.collect(),
        })
    }

    fn tick(&mut self) -> usize {
        self.now += 1;
        self.now - 1
    }
}

/// Proof that a database misbehaved: an answer that no order of the operations explains.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    at: usize,
    operations: Vec<Operation>,
}

impl Violation {
    /// Returns the operation whose answer can't be explained.
    pub fn operation(&self) -> &Operation {
        let mut operations = self.operations.iter();
        let found = operations.find(|o| o.answer.as_ref().is_some_and(|(at, _)| *at == self.at));
        found.expect("only an answer can make a history wrong")
    }

    /// Returns the operations on the same key that had begun by then. No order of these makes sense.
    pub fn operations(&self) -> &[Operation] {
        &self.operations
    }
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const SHOWN: usize = 10;
        writeln!(f, "no order of the operations explains this answer:")?;
        writeln!(f, "  {}", self.operation())?;
        let hidden = self.operations.len().saturating_sub(SHOWN);
        writeln!(f, "the last operations on that key until then:")?;
        for operation in &self.operations[hidden..] {
            // Answers that came later played no part.
            let mut operation = operation.clone();
            operation.answer = operation.answer.filter(|(at, _)| *at <= self.at);
            writeln!(f, "  {operation}")?;
        }
        Ok(())
    }
}

impl fmt::Display for Operation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Operation { client, key, .. } = self;
        match &self.answer {
            Some((finished, _)) => write!(f, "[{} to {finished}] ", self.began)?,
            None => write!(f, "[{} to ...] ", self.began)?,
        }
        match &self.call {
            Call::Set(value) => write!(f, "client {client} sets {key} to '{value}'")?,
            Call::Get => write!(f, "client {client} gets {key}")?,
        }
        match &self.answer {
            None => write!(f, ": no answer"),
            Some((_, Answer::Saved)) => write!(f, ": saved"),
            Some((_, Answer::Value(None))) => write!(f, ": it has no value"),
            Some((_, Answer::Value(Some(value)))) => write!(f, ": '{value}'"),
        }
    }
}
