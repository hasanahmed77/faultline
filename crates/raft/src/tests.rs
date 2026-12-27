use super::*;

type Raft = super::Raft<String>;
type Message = super::Message<String>;
type Change = super::Change<String>;
type LogEntry = super::LogEntry<String>;

const A: NodeId = NodeId(0);
const B: NodeId = NodeId(1);
const C: NodeId = NodeId(2);

/// Server A in a cluster of three.
fn server() -> Raft {
    cluster(3).swap_remove(0)
}

fn candidate() -> Raft {
    let mut server = server();
    server.handle(Event::Woke);
    server
}

fn leader() -> Raft {
    let mut server = candidate();
    receive(
        &mut server,
        B,
        Message::Vote {
            term: 1,
            granted: true,
        },
    );
    assert!(server.is_leader());
    server
}

fn receive(server: &mut Raft, from: NodeId, message: Message) -> Vec<Action<Message, Change>> {
    server.handle(Event::Received { from, message })
}

fn save(term: Term, voted_for: Option<NodeId>) -> Action<Message, Change> {
    Action::Save(Change {
        term,
        voted_for,
        keep: 0,
        entries: vec![],
    })
}

fn send(to: NodeId, message: Message) -> Action<Message, Change> {
    Action::Send { to, message }
}

/// A request for a vote from a server with an empty log.
fn request_vote(term: Term) -> Message {
    let last = Position::default();
    Message::RequestVote { term, last }
}

/// A message from a leader with an empty log.
fn heartbeat(term: Term) -> Message {
    append(term, Position::default(), &[], 0)
}

fn append(term: Term, previous: Position, entries: &[LogEntry], committed: Index) -> Message {
    Message::Append {
        term,
        previous,
        entries: entries.to_vec(),
        committed,
    }
}

fn at(term: Term, index: Index) -> Position {
    Position { term, index }
}

fn entry(term: Term, name: &str) -> LogEntry {
    let command = name.to_string();
    LogEntry { term, command }
}

/// Server A in a cluster of three, in the given term, with this log.
fn server_with(term: Term, log: &[LogEntry]) -> Raft {
    server().restart(vec![Change {
        term,
        voted_for: None,
        keep: 0,
        entries: log.to_vec(),
    }])
}

/// Makes a server stand for election and win it.
fn elect(server: &mut Raft) {
    server.handle(Event::Woke);
    let term = server.term();
    let granted = true;
    receive(server, B, Message::Vote { term, granted });
    assert!(server.is_leader());
}

#[test]
fn a_new_server_waits_for_a_leader() {
    let mut server = server();

    assert_eq!(server.handle(Event::Started), vec![wait_for_leader()]);
    assert_eq!(server.role(), &Role::Follower { leader: None });
    assert_eq!(server.term(), 0);
}

#[test]
fn a_server_that_hears_nothing_stands_in_a_new_term_and_votes_for_itself() {
    let mut server = server();
    let request = request_vote(1);

    assert_eq!(
        server.handle(Event::Woke),
        vec![
            save(1, Some(A)),
            wait_for_leader(),
            send(B, request.clone()),
            send(C, request),
        ]
    );
    assert_eq!(server.term(), 1);
    assert_eq!(server.voted_for(), Some(A));
    assert!(matches!(server.role(), Role::Candidate { .. }));
}

#[test]
fn an_election_without_a_winner_is_followed_by_another_in_a_new_term() {
    let mut server = candidate();
    server.handle(Event::Woke);

    assert_eq!(server.term(), 2);
    assert!(matches!(server.role(), Role::Candidate { .. }));
}

#[test]
fn a_majority_makes_a_leader_which_sends_heartbeats_at_once() {
    let mut server = candidate();
    let heartbeat = heartbeat(1);

    let actions = receive(
        &mut server,
        B,
        Message::Vote {
            term: 1,
            granted: true,
        },
    );

    assert!(server.is_leader());
    let expected = vec![
        send(B, heartbeat.clone()),
        send(C, heartbeat),
        Action::WakeAfter(HEARTBEAT_INTERVAL),
    ];
    assert_eq!(actions, expected);
    assert_eq!(server.handle(Event::Woke), expected);
}

#[test]
fn half_of_the_votes_is_not_enough() {
    let mut server = cluster(4).swap_remove(0);
    server.handle(Event::Woke);

    receive(
        &mut server,
        B,
        Message::Vote {
            term: 1,
            granted: true,
        },
    );
    assert!(!server.is_leader(), "2 of 4 is only half");

    receive(
        &mut server,
        C,
        Message::Vote {
            term: 1,
            granted: true,
        },
    );
    assert!(server.is_leader(), "3 of 4 is more than half");
}

#[test]
fn the_same_vote_counts_once() {
    let mut server = cluster(5).swap_remove(0);
    server.handle(Event::Woke);

    for _ in 0..5 {
        receive(
            &mut server,
            B,
            Message::Vote {
                term: 1,
                granted: true,
            },
        );
    }

    assert!(!server.is_leader());
}

#[test]
fn refusals_and_votes_from_an_older_term_do_not_count() {
    let mut server = candidate();
    receive(
        &mut server,
        B,
        Message::Vote {
            term: 1,
            granted: false,
        },
    );
    assert!(!server.is_leader());

    server.handle(Event::Woke);
    assert_eq!(server.term(), 2);
    receive(
        &mut server,
        B,
        Message::Vote {
            term: 1,
            granted: true,
        },
    );
    assert!(!server.is_leader());
}

#[test]
fn a_server_votes_once_per_term() {
    let mut server = server();
    let request = request_vote(1);
    let yes = Message::Vote {
        term: 1,
        granted: true,
    };
    let no = Message::Vote {
        term: 1,
        granted: false,
    };

    assert_eq!(
        receive(&mut server, B, request.clone()),
        vec![save(1, Some(B)), wait_for_leader(), send(B, yes.clone())]
    );
    assert_eq!(receive(&mut server, C, request.clone()), vec![send(C, no)]);
    assert_eq!(server.voted_for(), Some(B));

    // The answer may have been lost, so the same candidate gets the same answer again.
    assert_eq!(
        receive(&mut server, B, request.clone()),
        vec![wait_for_leader(), send(B, yes.clone())]
    );
}

#[test]
fn a_new_term_brings_a_new_vote() {
    let mut server = server();
    receive(&mut server, B, request_vote(1));
    receive(&mut server, C, request_vote(2));

    assert_eq!(server.term(), 2);
    assert_eq!(server.voted_for(), Some(C));
}

#[test]
fn a_request_from_an_older_term_is_refused_with_the_newer_term() {
    let mut server = server();
    receive(&mut server, B, heartbeat(5));

    let answer = Message::Vote {
        term: 5,
        granted: false,
    };
    assert_eq!(
        receive(&mut server, C, request_vote(4)),
        vec![send(C, answer)]
    );
    assert_eq!(server.voted_for(), None);
}

#[test]
fn a_candidate_gives_way_to_a_leader_of_its_own_term() {
    let mut server = candidate();

    assert_eq!(
        receive(&mut server, B, heartbeat(1)),
        vec![
            wait_for_leader(),
            send(
                B,
                Message::Accepted {
                    term: 1,
                    matched: 0
                }
            )
        ]
    );
    assert_eq!(server.role(), &Role::Follower { leader: Some(B) });
    assert_eq!(
        server.voted_for(),
        Some(A),
        "its vote must not be forgotten"
    );
}

#[test]
fn a_leader_that_sees_a_newer_term_steps_down_and_waits() {
    let mut server = leader();

    let actions = receive(
        &mut server,
        B,
        Message::Vote {
            term: 2,
            granted: false,
        },
    );

    assert_eq!(server.role(), &Role::Follower { leader: None });
    assert_eq!(server.term(), 2);
    assert_eq!(actions, vec![save(2, None), wait_for_leader()]);
}

#[test]
fn a_heartbeat_from_an_older_term_is_ignored() {
    let mut server = candidate();
    server.handle(Event::Woke);

    assert_eq!(receive(&mut server, B, heartbeat(1)), vec![]);
    assert!(matches!(server.role(), Role::Candidate { .. }));
}

#[test]
fn a_server_on_its_own_elects_itself() {
    let mut server = cluster::<String>(1).swap_remove(0);
    server.handle(Event::Woke);

    assert!(server.is_leader());
}

#[test]
fn a_restarted_server_remembers_its_term_and_vote_but_not_its_role() {
    // Its own vote was saved when it stood for election.
    let mut saved = server().handle(Event::Woke);
    let Action::Save(change) = saved.swap_remove(0) else {
        panic!("a server saves first");
    };
    let mut restarted = leader().restart(vec![change]);

    assert_eq!(restarted.role(), &Role::Follower { leader: None });
    assert_eq!(restarted.term(), 1);
    assert_eq!(restarted.voted_for(), Some(A));

    let refusal = Message::Vote {
        term: 1,
        granted: false,
    };
    assert_eq!(
        receive(&mut restarted, B, request_vote(1)),
        vec![send(B, refusal)]
    );
}

#[test]
fn an_up_to_date_log_is_needed_to_win_a_vote() {
    let own = [entry(1, "a"), entry(2, "b")];
    for (last, granted) in [
        (at(2, 2), true),  // the same
        (at(2, 3), true),  // longer
        (at(3, 1), true),  // shorter, but from a newer term
        (at(2, 1), false), // shorter
        (at(1, 9), false), // longer, but from an older term
    ] {
        let mut server = server_with(3, &own);
        receive(&mut server, B, Message::RequestVote { term: 4, last });
        assert_eq!(server.voted_for().is_some(), granted, "{last:?}");
    }
}

#[test]
fn a_change_is_saved_and_sent_to_every_server() {
    let mut server = leader();

    let actions = server.handle(Event::Requested("a".to_string()));

    let log = vec![entry(1, "a")];
    let message = append(1, at(0, 0), &log, 0);
    let saved = Change {
        term: 1,
        voted_for: Some(A),
        keep: 0,
        entries: log,
    };
    assert_eq!(
        actions,
        vec![
            Action::Save(saved),
            send(B, message.clone()),
            send(C, message)
        ]
    );
    assert_eq!(server.committed(), 0, "nobody else has it yet");
}

#[test]
fn a_server_that_does_not_lead_adds_nothing() {
    for mut server in [server(), candidate()] {
        let actions = server.handle(Event::Requested("a".to_string()));
        assert_eq!(actions, vec![]);
        assert_eq!(server.log(), []);
    }
}

#[test]
fn a_change_is_confirmed_once_more_than_half_have_it() {
    let mut server = cluster(5).swap_remove(0);
    server.handle(Event::Woke);
    let (term, granted) = (1, true);
    receive(&mut server, B, Message::Vote { term, granted });
    receive(&mut server, C, Message::Vote { term, granted });
    server.handle(Event::Requested("a".to_string()));

    let accepted = Message::Accepted { term, matched: 1 };
    receive(&mut server, B, accepted.clone());
    receive(&mut server, B, accepted.clone());
    assert_eq!(server.committed(), 0, "2 of 5, however often B says it");
    receive(&mut server, C, accepted);
    assert_eq!(server.committed(), 1, "3 of 5");
}

#[test]
fn an_older_answer_does_not_undo_a_newer_one() {
    let mut server = leader();
    server.handle(Event::Requested("a".to_string()));
    server.handle(Event::Requested("b".to_string()));

    for matched in [2, 0] {
        receive(&mut server, B, Message::Accepted { term: 1, matched });
    }

    assert_eq!(server.committed(), 2);
    let to_b = &server.handle(Event::Woke)[0];
    assert_eq!(to_b, &send(B, append(1, at(1, 2), &[], 2)));
}

/// B had two entries in term 1, but another leader may have replaced them since then.
#[test]
fn an_answer_from_an_earlier_term_confirms_nothing() {
    let mut server = server_with(3, &[entry(1, "a")]);
    elect(&mut server);
    server.handle(Event::Requested("new".to_string()));

    let matched = 2;
    receive(&mut server, B, Message::Accepted { term: 1, matched });
    assert_eq!(server.committed(), 0);
    receive(&mut server, B, Message::Accepted { term: 4, matched });
    assert_eq!(server.committed(), 2);
}

/// The trap in section 5.4.2 of the Raft paper. A later leader could still replace the old entry.
#[test]
fn an_entry_from_an_earlier_term_is_confirmed_only_along_with_a_newer_one() {
    let mut server = server_with(1, &[entry(1, "old")]);
    elect(&mut server);

    let matched = 1;
    receive(&mut server, B, Message::Accepted { term: 2, matched });
    assert_eq!(
        server.committed(),
        0,
        "2 of 3 have it, but that's not enough"
    );

    server.handle(Event::Requested("new".to_string()));
    let matched = 2;
    receive(&mut server, B, Message::Accepted { term: 2, matched });
    assert_eq!(server.committed(), 2);
}

#[test]
fn entries_are_refused_if_the_one_before_them_is_missing_or_different() {
    for (own, previous, try_after) in [
        (vec![], at(1, 3), 0),
        (vec![entry(1, "a")], at(1, 3), 1),
        (vec![entry(1, "a"), entry(1, "b")], at(2, 2), 1),
    ] {
        let mut server = server_with(3, &own);
        let actions = receive(&mut server, B, append(3, previous, &[entry(3, "z")], 9));

        let refusal = Message::Refused { term: 3, try_after };
        assert_eq!(actions, vec![wait_for_leader(), send(B, refusal)]);
        assert_eq!(server.log(), own);
        assert_eq!(server.committed(), 0);
    }
}

#[test]
fn entries_that_differ_from_the_leaders_are_replaced() {
    let mut server = server_with(1, &[entry(1, "a"), entry(1, "x"), entry(1, "y")]);

    receive(&mut server, B, append(2, at(1, 1), &[entry(2, "b")], 2));

    assert_eq!(server.log(), [entry(1, "a"), entry(2, "b")]);
    assert_eq!(server.committed(), 2);
}

#[test]
fn a_late_message_does_not_remove_newer_entries() {
    let log = [entry(1, "a"), entry(1, "b"), entry(1, "c")];
    let mut server = server_with(1, &log);

    receive(&mut server, B, append(1, at(0, 0), &log[..1], 0));

    assert_eq!(server.log(), log);
}

/// The leader has confirmed two entries, but this message only proves that the first is the same here.
#[test]
fn a_server_confirms_only_what_it_knows_is_the_same_as_the_leaders() {
    let mut server = server_with(1, &[entry(1, "a"), entry(1, "x")]);

    receive(&mut server, B, append(2, at(1, 1), &[], 2));

    assert_eq!(server.committed(), 1);
}

#[test]
fn a_leader_goes_back_until_it_finds_what_the_other_server_has() {
    let log = [entry(1, "a"), entry(1, "b"), entry(1, "c")];
    let mut server = server_with(1, &log);
    elect(&mut server);

    let refused = Message::Refused {
        term: 2,
        try_after: 1,
    };
    let expected = vec![send(B, append(2, at(1, 1), &log[1..], 0))];
    assert_eq!(receive(&mut server, B, refused.clone()), expected);

    // Once B has accepted everything, a late refusal can't make the leader go back again.
    let matched = 3;
    receive(&mut server, B, Message::Accepted { term: 2, matched });
    assert_eq!(
        receive(&mut server, B, refused),
        vec![send(B, append(2, at(1, 3), &[], 0))]
    );
}

/// Returns what a server saved in one step.
fn saved(actions: &[Action<Message, Change>]) -> &Change {
    match &actions[0] {
        Action::Save(change) => change,
        other => panic!("expected a save first, not {other:?}"),
    }
}

#[test]
fn only_what_changed_is_saved() {
    let mut server = leader();
    server.handle(Event::Requested("a".to_string()));

    let actions = server.handle(Event::Requested("b".to_string()));

    let change = saved(&actions);
    assert_eq!(
        (change.keep, &change.entries[..]),
        (1, &[entry(1, "b")][..])
    );
    let nothing_new = server.handle(Event::Woke);
    assert!(!nothing_new.iter().any(|a| matches!(a, Action::Save(_))));
}

#[test]
fn what_was_saved_gives_the_same_server_back() {
    let mut server = server();
    let mut disk = Vec::new();
    for message in [
        request_vote(1),
        append(1, at(0, 0), &[entry(1, "a"), entry(1, "x")], 0),
        append(1, at(1, 2), &[entry(1, "y")], 0),
        // A new leader replaces the last two entries by one.
        append(3, at(1, 1), &[entry(2, "b")], 0),
        append(3, at(2, 2), &[entry(3, "c")], 0),
    ] {
        disk.push(saved(&receive(&mut server, B, message)).clone());

        let restarted = server.restart(disk.clone());
        assert_eq!(restarted.log(), server.log());
        assert_eq!(restarted.term(), server.term());
        assert_eq!(restarted.voted_for(), server.voted_for());
    }
    assert_eq!(server.log(), [entry(1, "a"), entry(2, "b"), entry(3, "c")]);
    assert_eq!((disk[3].keep, disk[3].entries.len()), (1, 1));
}

#[test]
fn a_change_survives_being_turned_into_bytes() {
    let change = Change {
        term: 7,
        voted_for: Some(C),
        keep: 3,
        entries: vec![entry(6, "a"), entry(7, "")],
    };
    assert_eq!(Change::from_bytes(&change.to_bytes()), Some(change));
}
