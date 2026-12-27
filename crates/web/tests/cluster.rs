//! Checks what a page sees, and that these runs are the ones a browser gets.

use faultline_web::{Cluster, State};

const SECOND: u32 = 1_000_000;
const SERVERS: u32 = 5;

fn leader(cluster: &Cluster) -> Option<u32> {
    (0..SERVERS).find(|server| cluster.state(*server) == State::Leader)
}

/// Runs until there's a leader, and returns it.
fn wait_for_leader(cluster: &mut Cluster) -> u32 {
    for _ in 0..600 {
        if let Some(leader) = leader(cluster) {
            return leader;
        }
        cluster.advance(SECOND / 10);
    }
    panic!("no leader after {} s", cluster.seconds());
}

fn texts(cluster: &mut Cluster, server: u32) -> Vec<String> {
    let news = cluster.take_news().into_iter();
    news.filter(|news| news.server == server)
        .map(|news| news.text)
        .collect()
}

/// Everything a visitor can do, in a fixed order. `web/tests/same-run.test.ts` does exactly the same.
fn visit(seed: u32) -> Cluster {
    let mut cluster = Cluster::new(seed, SERVERS, 5);
    cluster.advance(4 * SECOND);
    for server in [seed % SERVERS, (seed + 1) % SERVERS] {
        cluster.crash(server);
        cluster.advance(3 * SECOND);
    }
    cluster.restart(seed % SERVERS);
    cluster.advance(5 * SECOND);
    cluster
}

#[test]
fn a_run_is_the_same_as_in_the_browser() {
    let runs: String = (48213..48233)
        .map(|seed| format!("{seed} {}\n", visit(seed).fingerprint()))
        .collect();
    let saved = include_str!("fingerprints.txt");
    assert!(
        runs == saved,
        "If runs were meant to change, put this in crates/web/tests/fingerprints.txt:\n{runs}"
    );
}

#[test]
fn a_fingerprint_changes_with_the_run() {
    let mut cluster = visit(1);
    let before = cluster.fingerprint();
    assert_eq!(before, visit(1).fingerprint());
    assert_ne!(before, visit(2).fingerprint());
    cluster.advance(SECOND);
    assert_ne!(before, cluster.fingerprint());
}

#[test]
fn how_often_a_page_draws_changes_nothing() {
    let mut fast = Cluster::new(7, SERVERS, 5);
    let mut slow = Cluster::new(7, SERVERS, 5);
    for _ in 0..1000 {
        fast.advance(SECOND / 100);
    }
    slow.advance(10 * SECOND);
    assert_eq!(fast.fingerprint(), slow.fingerprint());
    assert_eq!(fast.take_news(), slow.take_news());
}

#[test]
fn another_server_takes_over_from_a_crashed_leader() {
    for seed in 0..50 {
        let mut cluster = Cluster::new(seed, SERVERS, 5);
        let first = wait_for_leader(&mut cluster);
        assert_eq!(cluster.leader(first), Some(first));
        let term = cluster.term(first);
        cluster.take_news();

        cluster.crash(first);
        assert_eq!(cluster.state(first), State::Down);
        assert_eq!(cluster.leader(first), None);
        assert_eq!(texts(&mut cluster, first), ["crashed"]);

        let second = wait_for_leader(&mut cluster);
        assert_ne!(first, second, "seed {seed}");
        assert!(cluster.term(second) > term);
        let news = format!("is the leader of term {}", cluster.term(second));
        assert!(texts(&mut cluster, second).contains(&news), "seed {seed}");

        cluster.restart(first);
        assert_eq!(cluster.state(first), State::Follower);
        assert_eq!(texts(&mut cluster, first), ["restarted"]);
    }
}

#[test]
fn without_more_than_half_the_servers_nobody_can_lead() {
    let mut cluster = Cluster::new(3, SERVERS, 5);
    let leader = wait_for_leader(&mut cluster);
    for server in [leader, (leader + 1) % SERVERS, (leader + 2) % SERVERS] {
        cluster.crash(server);
    }
    for _ in 0..300 {
        cluster.advance(SECOND / 10);
        assert_eq!(self::leader(&cluster), None);
    }
    cluster.restart(leader);
    wait_for_leader(&mut cluster);
}

#[test]
fn crashing_or_restarting_twice_changes_nothing() {
    let mut cluster = Cluster::new(1, SERVERS, 5);
    cluster.crash(0);
    cluster.crash(0);
    cluster.restart(0);
    cluster.restart(0);
    assert_eq!(texts(&mut cluster, 0), ["crashed", "restarted"]);
}

#[test]
#[should_panic(expected = "5 is a client, not a server")]
fn the_client_cannot_be_crashed() {
    Cluster::new(1, SERVERS, 5).crash(5);
}
