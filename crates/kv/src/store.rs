//! The data, and how each request changes it.

use std::collections::BTreeMap;

use faultline_sim::node::NodeId;

use crate::{Answer, Operation, Request};

/// The data on one server.
///
/// It depends only on which requests were applied, and in what order. So servers that apply the same log
/// always hold the same data.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Store {
    values: BTreeMap<String, String>,
    /// The number and answer of each client's latest request.
    latest: BTreeMap<NodeId, (u64, Answer)>,
}

impl Store {
    /// Carries out a request, unless it was carried out before, and returns the answer.
    ///
    /// A repeat of the client's latest request gets the same answer as the first time. Anything older gets
    /// `None`, because the client already had its answer when it sent the next one.
    pub fn apply(&mut self, request: &Request) -> Option<Answer> {
        if let Some((number, answer)) = self.latest.get(&request.client)
            && request.number <= *number
        {
            return (request.number == *number).then(|| answer.clone());
        }

        let answer = match &request.operation {
            Operation::Set { key, value } => {
                self.values.insert(key.clone(), value.clone());
                Answer::Saved
            }
            Operation::Get { key } => Answer::Value(self.values.get(key).cloned()),
        };
        let latest = (request.number, answer.clone());
        self.latest.insert(request.client, latest);
        Some(answer)
    }

    pub fn value(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(client: u32, number: u64, operation: Operation) -> Request {
        let client = NodeId(client);
        Request {
            client,
            number,
            operation,
        }
    }

    fn set(value: &str) -> Operation {
        let (key, value) = ("x".to_string(), value.to_string());
        Operation::Set { key, value }
    }

    fn get() -> Operation {
        let key = "x".to_string();
        Operation::Get { key }
    }

    fn value(value: &str) -> Option<Answer> {
        Some(Answer::Value(Some(value.to_string())))
    }

    #[test]
    fn it_returns_the_latest_value() {
        let mut store = Store::default();
        let nothing = Some(Answer::Value(None));

        assert_eq!(store.apply(&request(7, 1, get())), nothing);
        assert_eq!(store.apply(&request(7, 2, set("a"))), Some(Answer::Saved));
        assert_eq!(store.apply(&request(7, 3, set("b"))), Some(Answer::Saved));
        assert_eq!(store.apply(&request(7, 4, get())), value("b"));
    }

    /// Without this, the repeat would silently undo what the other client did in between.
    #[test]
    fn a_repeated_set_does_not_overwrite_a_newer_value() {
        let mut store = Store::default();
        store.apply(&request(7, 1, set("old")));
        store.apply(&request(8, 1, set("new")));

        assert_eq!(store.apply(&request(7, 1, set("old"))), Some(Answer::Saved));

        assert_eq!(store.value("x"), Some("new"));
    }

    #[test]
    fn a_repeated_get_has_the_same_answer_as_the_first_time() {
        let mut store = Store::default();
        store.apply(&request(7, 1, set("a")));
        assert_eq!(store.apply(&request(8, 1, get())), value("a"));
        store.apply(&request(7, 2, set("b")));

        assert_eq!(store.apply(&request(8, 1, get())), value("a"));
        assert_eq!(store.apply(&request(8, 2, get())), value("b"));
    }

    #[test]
    fn a_request_older_than_the_latest_is_ignored() {
        let mut store = Store::default();
        store.apply(&request(7, 1, set("a")));
        store.apply(&request(7, 2, set("b")));

        assert_eq!(store.apply(&request(7, 1, set("a"))), None);
        assert_eq!(store.value("x"), Some("b"));
    }
}
