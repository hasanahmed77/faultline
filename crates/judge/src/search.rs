//! The search for an order of operations that explains every answer.

use std::collections::BTreeSet;

use crate::{Answer, Call, Operation};

/// Decides whether the operations make sense, going by what had happened before the moment `until`.
/// They must all be on one key.
///
/// It puts operations in order one by one, and goes back when it gets stuck. Trying every order would take
/// forever, so it remembers where it has been: what comes next depends only on *which* operations are
/// done and what the value is now, not on how it got there.
pub fn can_be_explained(operations: &[&Operation], until: usize) -> bool {
    let answer = |o: &Operation| o.answer.clone().filter(|(at, _)| *at < until);
    // A `get` without an answer told nobody anything.
    let relevant =
        |o: &&&Operation| o.began < until && (answer(o).is_some() || o.call != Call::Get);
    let operations: Vec<&Operation> = operations.iter().filter(relevant).copied().collect();
    let answers: Vec<Option<(usize, Answer)>> = operations.iter().map(|o| answer(o)).collect();

    let start = State {
        done: vec![false; operations.len()],
        value: None,
    };
    let mut seen = BTreeSet::from([start.clone()]);
    let mut to_try = vec![start];
    while let Some(state) = to_try.pop() {
        let waiting = || (0..operations.len()).filter(|i| !state.done[*i]);
        // Whatever comes next must have begun before all of these answers. Otherwise it would come before
        // an operation that had already finished when it began.
        let first_answer = waiting().filter_map(|i| Some(answers[i].as_ref()?.0)).min();
        let Some(first_answer) = first_answer else {
            // Only operations without an answer are left, and those may never have happened.
            return true;
        };

        for next in waiting().filter(|i| operations[*i].began < first_answer) {
            let value = match (&operations[next].call, &answers[next]) {
                (Call::Set(value), _) => Some(value.as_str()),
                (Call::Get, Some((_, Answer::Value(value)))) if value.as_deref() == state.value => {
                    state.value
                }
                (Call::Get, _) => continue,
            };
            let mut done = state.done.clone();
            done[next] = true;
            let state = State { done, value };
            if seen.insert(state.clone()) {
                to_try.push(state);
            }
        }
    }
    false
}

/// How far the search has come.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct State<'a> {
    /// Which operations have their place in the order.
    done: Vec<bool>,
    /// The value of the key after those.
    value: Option<&'a str>,
}
