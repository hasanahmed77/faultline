//! What must be true at the end of a run.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use faultline_judge::{self as judge, Call, History};
use faultline_kv::{Answer, Command, Message, Operation, Store};
use faultline_sim::node::{Event, NodeId};
use faultline_sim::trace::Record;

use crate::Database;
use crate::attack::Failure;

/// Collects what the clients saw. An operation begins when it's first sent, and repeats don't count.
pub fn history(database: &Database) -> History {
    let mut history = History::default();
    let mut ids = BTreeMap::new();
    let mut answered = BTreeSet::new();
    for entry in database.simulation.trace() {
        match &entry.record {
            Record::Sent {
                from,
                message: Message::Request(request),
                ..
            } => {
                ids.entry((*from, request.number)).or_insert_with(|| {
                    let (key, call) = match &request.operation {
                        Operation::Set { key, value } => (key, Call::Set(value.clone())),
                        Operation::Get { key } => (key, Call::Get),
                    };
                    history.begin(from.0, key, call)
                });
            }
            Record::Handled {
                node,
                event:
                    Event::Received {
                        message: Message::Answer { number, answer },
                        ..
                    },
            } if answered.insert((*node, *number)) => {
                let answer = match answer {
                    Answer::Saved => judge::Answer::Saved,
                    Answer::Value(value) => judge::Answer::Value(value.clone()),
                };
                history.finish(ids[&(*node, *number)], answer);
            }
            _ => {}
        }
    }
    history
}

/// Checks everything that clients saw against the order in the servers' logs:
///
/// - carrying out each request once, in that order, gives exactly the answers that clients got;
/// - if one operation finished before another began, it also comes first in that order;
/// - every server ends up with the same data.
///
/// Together, these mean that the database behaves as if it were a single server that never fails. The
/// usual name for this is *linearizable*.
///
/// Returns how many entries in the log were repeats.
pub fn check_logs(database: &Database) -> Result<usize, Failure> {
    let logs = database.servers().map(|server| server.raft());
    let raft = logs.max_by_key(|raft| raft.committed()).unwrap();
    let mut store = Store::default();
    let mut order: BTreeMap<(NodeId, u64), (usize, Answer)> = BTreeMap::new();
    let mut repeats = 0;
    for (place, entry) in raft.log()[..raft.committed()].iter().enumerate() {
        let Command::Request(request) = &entry.command else {
            continue;
        };
        let (client, number) = (request.client, request.number);
        if order.contains_key(&(client, number)) {
            repeats += 1;
            continue;
        }
        let answer = store.apply(request);
        let answer = answer.expect("a client sends its requests in order");
        order.insert((client, number), (place, answer));
    }
    for server in database.servers() {
        let id = server.raft().id();
        if server.store() != &store {
            let other = format!("{:?}\ninstead of: {store:?}", server.store());
            return Err(Failure::OtherData(format!("{id} has: {other}")));
        }
    }

    let mut started: BTreeMap<(NodeId, u64), Duration> = BTreeMap::new();
    // The furthest place in the order of all operations finished so far, as time goes on.
    let mut finished: Vec<(Duration, usize)> = Vec::new();
    for entry in database.simulation.trace() {
        match &entry.record {
            Record::Sent {
                from,
                message: Message::Request(request),
                ..
            } => {
                started.entry((*from, request.number)).or_insert(entry.time);
            }
            Record::Handled {
                node,
                event:
                    Event::Received {
                        message: Message::Answer { number, answer },
                        ..
                    },
            } => {
                let Some((place, expected)) = order.get(&(*node, *number)) else {
                    let what = format!("{node} got an answer to {number}, which isn't in the log");
                    return Err(Failure::NotInLog(what));
                };
                if answer != expected {
                    let what = format!("{answer:?} instead of {expected:?}");
                    let what = format!("{node} was told, for request {number}: {what}");
                    return Err(Failure::OtherAnswer(what));
                }
                let furthest = finished.last().map_or(0, |(_, furthest)| *furthest);
                finished.push((entry.time, furthest.max(*place)));
            }
            _ => {}
        }
    }
    for ((client, number), start) in &started {
        let Some((place, _)) = order.get(&(*client, *number)) else {
            continue;
        };
        let before = finished.partition_point(|(time, _)| time < start);
        if before > 0 {
            let furthest = finished[before - 1].1;
            if furthest >= *place {
                let what = "came after one that finished before it began";
                let what = format!("{client}'s request {number} {what}");
                return Err(Failure::WrongOrder(what));
            }
        }
    }

    Ok(repeats)
}
