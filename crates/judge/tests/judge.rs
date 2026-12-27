//! Is the judge itself right? Histories with a known verdict, and a comparison with a slow, simple check.

use faultline_judge::{Answer, Call, History, Operation, OperationId};
use faultline_sim::rng::Rng;
use faultline_sim::seeds::seeds;

fn set(value: &str) -> Call {
    Call::Set(value.to_string())
}

fn value(value: &str) -> Answer {
    Answer::Value(Some(value.to_string()))
}

/// Adds an operation that finishes before anything else begins.
fn run(history: &mut History, client: u32, key: &str, call: Call, answer: Answer) -> OperationId {
    let id = history.begin(client, key, call);
    history.finish(id, answer);
    id
}

#[test]
fn one_operation_after_another_must_give_the_latest_value() {
    let mut history = History::default();
    run(&mut history, 1, "x", Call::Get, Answer::Value(None));
    run(&mut history, 1, "x", set("a"), Answer::Saved);
    run(&mut history, 2, "x", Call::Get, value("a"));
    run(&mut history, 1, "x", set("b"), Answer::Saved);
    assert_eq!(history.judge(), Ok(()));

    run(&mut history, 2, "x", Call::Get, value("a"));
    let violation = history.judge().unwrap_err();
    assert_eq!(violation.operation(), &history.operations()[4]);
}

#[test]
fn a_lost_change_is_noticed() {
    let mut history = History::default();
    run(&mut history, 1, "x", set("a"), Answer::Saved);
    run(&mut history, 2, "x", Call::Get, Answer::Value(None));
    assert!(history.judge().is_err());
}

#[test]
fn while_a_set_is_running_a_get_may_see_the_old_or_the_new_value() {
    for seen in ["old", "new"] {
        let mut history = History::default();
        run(&mut history, 1, "x", set("old"), Answer::Saved);
        let running = history.begin(1, "x", set("new"));
        run(&mut history, 2, "x", Call::Get, value(seen));
        history.finish(running, Answer::Saved);
        assert_eq!(history.judge(), Ok(()));
    }
}

#[test]
fn once_someone_has_seen_the_new_value_nobody_may_see_the_old_one() {
    let mut history = History::default();
    run(&mut history, 1, "x", set("old"), Answer::Saved);
    history.begin(1, "x", set("new"));
    run(&mut history, 2, "x", Call::Get, value("new"));
    assert_eq!(history.judge(), Ok(()));
    run(&mut history, 3, "x", Call::Get, value("old"));
    assert!(history.judge().is_err());
}

#[test]
fn a_set_without_an_answer_may_happen_much_later_or_never() {
    let mut history = History::default();
    history.begin(1, "x", set("a"));
    run(&mut history, 2, "x", Call::Get, Answer::Value(None));
    run(&mut history, 2, "x", Call::Get, Answer::Value(None));
    assert_eq!(history.judge(), Ok(()));
    run(&mut history, 2, "x", Call::Get, value("a"));
    assert_eq!(history.judge(), Ok(()));
}

#[test]
fn a_value_that_nobody_set_is_noticed() {
    let mut history = History::default();
    run(&mut history, 1, "x", set("a"), Answer::Saved);
    run(&mut history, 1, "x", Call::Get, value("z"));
    assert!(history.judge().is_err());
}

#[test]
fn the_first_wrong_answer_on_any_key_is_the_one_reported() {
    let mut history = History::default();
    run(&mut history, 1, "a", Call::Get, Answer::Value(None));
    run(&mut history, 1, "z", Call::Get, value("1"));
    run(&mut history, 1, "a", Call::Get, value("2"));
    run(&mut history, 1, "z", Call::Get, value("3"));

    let violation = history.judge().unwrap_err();
    assert_eq!(violation.operation().key, "z");
    assert_eq!(violation.operations().len(), 1);
    assert_eq!(
        violation.to_string(),
        "no order of the operations explains this answer:\n  \
         [2 to 3] client 1 gets z: '1'\n\
         the last operations on that key until then:\n  \
         [2 to 3] client 1 gets z: '1'\n"
    );
}

#[test]
#[should_panic(expected = "is no answer to")]
fn an_answer_must_fit_what_was_asked() {
    let mut history = History::default();
    run(&mut history, 1, "x", Call::Get, Answer::Saved);
}

#[test]
#[should_panic(expected = "answered twice")]
fn an_operation_is_answered_once() {
    let mut history = History::default();
    let id = run(&mut history, 1, "x", set("a"), Answer::Saved);
    history.finish(id, Answer::Saved);
}

/// The definition, word for word and very slow: is there an order that respects who finished before
/// whom, and gives every answer?
fn some_order_works(operations: &[Operation], order: &mut Vec<usize>) -> bool {
    let all_answers_given =
        (0..operations.len()).all(|i| order.contains(&i) || operations[i].answer.is_none());
    if all_answers_given && order_works(operations, order) {
        return true;
    }
    for next in 0..operations.len() {
        if !order.contains(&next) {
            order.push(next);
            let works = some_order_works(operations, order);
            order.pop();
            if works {
                return true;
            }
        }
    }
    false
}

fn order_works(operations: &[Operation], order: &[usize]) -> bool {
    let mut current = None;
    for (place, i) in order.iter().enumerate() {
        let operation = &operations[*i];
        let finished_before_this_began = |later: &usize| {
            let answer = operations[*later].answer.as_ref();
            answer.is_some_and(|(finished, _)| *finished < operation.began)
        };
        if order[place..].iter().any(finished_before_this_began) {
            return false;
        }
        match (&operation.call, &operation.answer) {
            (Call::Set(value), _) => current = Some(value.clone()),
            (Call::Get, Some((_, Answer::Value(seen)))) if *seen != current => return false,
            (Call::Get, _) => {}
        }
    }
    true
}

/// Makes a small history with random answers, so that many are nearly right. Values are used more than
/// once, because that makes several orders possible.
fn random_history(rng: &mut Rng) -> History {
    let mut history = History::default();
    let mut running: [Option<(OperationId, bool)>; 3] = [None; 3];
    let mut begun = 0;
    for _ in 0..12 {
        let client = rng.below(3) as usize;
        let random_value = ["a", "b"][rng.below(2) as usize];
        if let Some((id, is_set)) = running[client].take() {
            let answer = match is_set {
                true => Answer::Saved,
                false if rng.chance(25) => Answer::Value(None),
                false => value(random_value),
            };
            history.finish(id, answer);
        } else if begun < 6 {
            let is_set = rng.chance(50);
            let call = if is_set { set(random_value) } else { Call::Get };
            running[client] = Some((history.begin(client as u32, "x", call), is_set));
            begun += 1;
        }
    }
    history
}

#[test]
fn it_agrees_with_trying_every_order() {
    let (mut right, mut wrong) = (0, 0);
    for seed in seeds(0..10_000) {
        let history = random_history(&mut Rng::new(seed));
        let expected = some_order_works(history.operations(), &mut Vec::new());
        let verdict = history.judge();
        assert_eq!(verdict.is_ok(), expected, "seed {seed}: {history:#?}");

        let Err(violation) = verdict else {
            right += 1;
            continue;
        };
        wrong += 1;
        // It's really the first: without this answer, everything up to then makes sense.
        let (at, _) = violation.operation().answer.clone().unwrap();
        let mut before = violation.operations().to_vec();
        for operation in &mut before {
            operation.answer = operation.answer.take().filter(|(when, _)| *when < at);
        }
        assert!(some_order_works(&before, &mut Vec::new()), "seed {seed}");
    }
    assert!(
        right > 2_000 && wrong > 2_000,
        "{right} right, {wrong} wrong"
    );
}
