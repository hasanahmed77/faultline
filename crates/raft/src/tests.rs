use super::*;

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
    server.receive(
        B,
        Message::Vote {
            term: 1,
            granted: true,
        },
    );
    assert!(server.is_leader());
    server
}

fn send(to: NodeId, message: Message) -> Action<Message> {
    Action::Send { to, message }
}

#[test]
fn a_new_server_waits_for_a_leader() {
    let mut server = server();

    assert_eq!(server.handle(Event::Started), vec![wait_for_leader()]);
    assert_eq!(server.role(), &Role::Follower);
    assert_eq!(server.term(), 0);
}

#[test]
fn a_server_that_hears_nothing_stands_in_a_new_term_and_votes_for_itself() {
    let mut server = server();
    let request = Message::RequestVote { term: 1 };

    assert_eq!(
        server.handle(Event::Woke),
        vec![wait_for_leader(), send(B, request), send(C, request)]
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
    let heartbeat = Message::Heartbeat { term: 1 };

    let actions = server.receive(
        B,
        Message::Vote {
            term: 1,
            granted: true,
        },
    );

    assert!(server.is_leader());
    let expected = vec![
        send(B, heartbeat),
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

    server.receive(
        B,
        Message::Vote {
            term: 1,
            granted: true,
        },
    );
    assert!(!server.is_leader(), "2 of 4 is only half");

    server.receive(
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
        server.receive(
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
    server.receive(
        B,
        Message::Vote {
            term: 1,
            granted: false,
        },
    );
    assert!(!server.is_leader());

    server.handle(Event::Woke);
    assert_eq!(server.term(), 2);
    server.receive(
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
    let request = Message::RequestVote { term: 1 };
    let yes = Message::Vote {
        term: 1,
        granted: true,
    };
    let no = Message::Vote {
        term: 1,
        granted: false,
    };

    assert_eq!(
        server.receive(B, request),
        vec![wait_for_leader(), send(B, yes)]
    );
    assert_eq!(server.receive(C, request), vec![send(C, no)]);
    assert_eq!(server.voted_for(), Some(B));

    // The answer may have been lost, so the same candidate gets the same answer again.
    assert_eq!(
        server.receive(B, request),
        vec![wait_for_leader(), send(B, yes)]
    );
}

#[test]
fn a_new_term_brings_a_new_vote() {
    let mut server = server();
    server.receive(B, Message::RequestVote { term: 1 });
    server.receive(C, Message::RequestVote { term: 2 });

    assert_eq!(server.term(), 2);
    assert_eq!(server.voted_for(), Some(C));
}

#[test]
fn a_request_from_an_older_term_is_refused_with_the_newer_term() {
    let mut server = server();
    server.receive(B, Message::Heartbeat { term: 5 });

    let answer = Message::Vote {
        term: 5,
        granted: false,
    };
    assert_eq!(
        server.receive(C, Message::RequestVote { term: 4 }),
        vec![send(C, answer)]
    );
    assert_eq!(server.voted_for(), None);
}

#[test]
fn a_candidate_gives_way_to_a_leader_of_its_own_term() {
    let mut server = candidate();

    assert_eq!(
        server.receive(B, Message::Heartbeat { term: 1 }),
        vec![wait_for_leader()]
    );
    assert_eq!(server.role(), &Role::Follower);
    assert_eq!(
        server.voted_for(),
        Some(A),
        "its vote must not be forgotten"
    );
}

#[test]
fn a_leader_that_sees_a_newer_term_steps_down_and_waits() {
    let mut server = leader();

    let actions = server.receive(
        B,
        Message::Vote {
            term: 2,
            granted: false,
        },
    );

    assert_eq!(server.role(), &Role::Follower);
    assert_eq!(server.term(), 2);
    assert_eq!(actions, vec![wait_for_leader()]);
}

#[test]
fn a_heartbeat_from_an_older_term_is_ignored() {
    let mut server = candidate();
    server.handle(Event::Woke);

    assert_eq!(server.receive(B, Message::Heartbeat { term: 1 }), vec![]);
    assert!(matches!(server.role(), Role::Candidate { .. }));
}

#[test]
fn a_server_on_its_own_elects_itself() {
    let mut server = cluster(1).swap_remove(0);
    server.handle(Event::Woke);

    assert!(server.is_leader());
}
