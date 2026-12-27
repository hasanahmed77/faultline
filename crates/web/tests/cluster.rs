//! Checks what a page sees, and that these runs are the ones a browser gets.

use faultline_sim::rng::Rng;
use faultline_sim::seeds::seeds;
use faultline_web::{Cluster, Kind, State, Topic};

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
    news.filter(|news| news.server == Some(server))
        .map(|news| news.text)
        .collect()
}

/// Everything a visitor can do, in a fixed order. `web/tests/same-run.test.ts` does exactly the same.
fn visit(seed: u32) -> Cluster {
    let mut cluster = Cluster::new(seed, SERVERS, 5);
    cluster.save("100".to_string());
    cluster.advance(4 * SECOND);
    cluster.save("250 €".to_string());
    for server in [seed % SERVERS, (seed + 1) % SERVERS] {
        cluster.crash(server);
        cluster.advance(3 * SECOND);
    }
    cluster.restart(seed % SERVERS);
    cluster.read();
    cluster.cut_off((seed + 2) % SERVERS);
    cluster.advance(5 * SECOND);
    cluster.reconnect((seed + 2) % SERVERS);
    cluster.seek(6.5);
    cluster.advance(9 * SECOND);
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

/// Runs until the visitor has every answer, and returns the last one.
fn wait_for_answer(cluster: &mut Cluster) -> String {
    for _ in 0..600 {
        if !cluster.is_waiting() {
            return cluster.answer().unwrap();
        }
        cluster.advance(SECOND / 10);
    }
    panic!("no answer after {} s", cluster.seconds());
}

#[test]
fn a_saved_balance_outlives_the_leader() {
    for seed in 0..50 {
        let mut cluster = Cluster::new(seed, SERVERS, 5);
        assert_eq!(cluster.answer(), None);
        cluster.advance(1);
        cluster.save("100".to_string());
        cluster.advance(1);
        assert!(cluster.is_waiting());
        assert_eq!(wait_for_answer(&mut cluster), "saved");

        let copies =
            (0..SERVERS).filter(|server| cluster.on_disk(*server).as_deref() == Some("100"));
        assert!(copies.count() > 2, "seed {seed}");

        let first = wait_for_leader(&mut cluster);
        cluster.crash(first);
        assert_eq!(
            cluster.on_disk(first).as_deref(),
            Some("100"),
            "it's still on its disk"
        );
        cluster.take_news();
        cluster.read();
        cluster.advance(1);
        assert_eq!(wait_for_answer(&mut cluster), "the balance is 100");

        let news = cluster.take_news().into_iter();
        let mine: Vec<_> = news.filter(|news| news.server.is_none()).collect();
        assert_eq!(mine.len(), 2, "seed {seed}: {mine:?}");
        assert_eq!(mine[0].text, "ask for the balance");
        assert!(mine[1].text.ends_with(": the balance is 100"));
    }
}

#[test]
fn an_answer_that_comes_twice_is_news_once() {
    // On a bad network, a slow request is often sent and answered more than once.
    for seed in 0..300 {
        let mut cluster = Cluster::new(seed, SERVERS, 40);
        cluster.save("100".to_string());
        cluster.advance(20 * SECOND);
        let news = cluster.take_news().into_iter();
        let answers = news.filter(|news| news.text.ends_with(": saved")).count();
        assert!(answers <= 1, "seed {seed}: told {answers} times");
    }
}

#[test]
fn the_newest_balance_is_the_one_shown() {
    let mut cluster = Cluster::new(1, SERVERS, 0);
    cluster.read();
    cluster.advance(1);
    assert_eq!(wait_for_answer(&mut cluster), "no balance was ever saved");
    cluster.save("1".to_string());
    cluster.save("2".to_string());
    cluster.advance(5 * SECOND);
    for server in 0..SERVERS {
        assert_eq!(cluster.on_disk(server).as_deref(), Some("2"));
    }
}

#[test]
fn every_message_is_shown_once_with_its_fate() {
    let mut cluster = Cluster::new(5, SERVERS, 20);
    cluster.save("100".to_string());
    let mut messages = Vec::new();
    for _ in 0..100 {
        cluster.advance(SECOND / 10);
        messages.extend(cluster.take_messages());
    }
    assert!(cluster.take_messages().is_empty());
    assert!(messages.is_sorted_by_key(|message| message.sent));

    let lost = messages.iter().filter(|message| message.arrives.is_none());
    let percent = lost.count() * 100 / messages.len();
    assert!((10..30).contains(&percent), "{percent}% were lost");
    for message in &messages {
        if let Some(arrives) = message.arrives {
            assert!((0.0099..0.0501).contains(&(arrives - message.sent)));
        }
        // Only the visitor, who is number 5, asks and is answered.
        assert_eq!(message.from == 5, message.kind == Kind::Request);
        assert_eq!(message.to == 5, message.kind == Kind::Answer);
    }
    for kind in [
        Kind::VoteRequest,
        Kind::Vote,
        Kind::Heartbeat,
        Kind::Change,
        Kind::Progress,
    ] {
        assert!(
            messages.iter().any(|message| message.kind == kind),
            "{kind:?}"
        );
    }
}

/// Lets some time pass, does something at random, or several things at the same moment, and lets more time pass.
fn wander(cluster: &mut Cluster, rng: &mut Rng) {
    cluster.advance(1 + rng.below(u64::from(SECOND)) as u32);
    for _ in 0..rng.below(3) {
        let server = rng.below(SERVERS.into()) as u32;
        match rng.below(6) {
            0 => cluster.save(rng.below(1000).to_string()),
            1 => cluster.read(),
            2 => cluster.crash(server),
            3 => cluster.restart(server),
            4 => cluster.cut_off(server),
            _ => cluster.reconnect(server),
        }
        // A page that is paused still asks for no time to pass, once per frame.
        if rng.chance(50) {
            cluster.advance(0);
        }
    }
    cluster.advance(1 + rng.below(u64::from(SECOND)) as u32);
}

/// Everything that a page can see of a cluster at one moment.
fn everything(cluster: &Cluster) -> String {
    let servers: Vec<_> = (0..SERVERS)
        .map(|server| {
            let id = (cluster.state(server), cluster.leader(server));
            (
                id,
                cluster.term(server),
                cluster.on_disk(server),
                cluster.is_cut_off(server),
            )
        })
        .collect();
    let mine = (cluster.is_waiting(), cluster.answer(), cluster.seconds());
    format!("{} {servers:?} {mine:?}", cluster.fingerprint())
}

#[test]
fn going_back_and_forward_again_gives_the_same_run() {
    for seed in seeds(0..300) {
        let mut rng = Rng::new(seed);
        let mut cluster = Cluster::new(seed as u32, SERVERS, 20);
        let mut moments = vec![(cluster.seconds(), everything(&cluster))];
        for _ in 0..15 {
            wander(&mut cluster, &mut rng);
            moments.push((cluster.seconds(), everything(&cluster)));
        }
        let end = cluster.end();
        let news = cluster.take_news();

        for _ in 0..6 {
            let index = rng.below(15) as usize;
            cluster.seek(moments[index].0);
            assert_eq!(everything(&cluster), moments[index].1, "seed {seed}");
            // Go on from there, at another pace than the first time.
            let (next, expected) = &moments[index + 1];
            while cluster.seconds() < *next {
                let left = ((next - cluster.seconds()) * 1e6).round() as u32;
                cluster.advance(left.min(1 + rng.below(300_000) as u32));
            }
            assert_eq!(everything(&cluster), *expected, "seed {seed}");
            assert_eq!(cluster.end(), end);
        }
        cluster.seek(end);
        assert_eq!(everything(&cluster), moments[15].1, "seed {seed}");
        assert_eq!(
            cluster.take_news(),
            news,
            "seed {seed}: all the news is told again"
        );
    }
}

#[test]
fn doing_something_in_the_past_replaces_what_came_after() {
    let mut cluster = Cluster::new(1, SERVERS, 5);
    cluster.advance(3 * SECOND);
    cluster.save("1".to_string());
    cluster.advance(3 * SECOND);
    assert_eq!(cluster.answer().as_deref(), Some("saved"));

    cluster.seek(2.0);
    assert_eq!((cluster.seconds(), cluster.end()), (2.0, 6.0));
    assert_eq!(cluster.answer(), None);
    cluster.save("2".to_string());
    assert_eq!(cluster.end(), 2.0);
    cluster.advance(10 * SECOND);
    let news = cluster.take_news().into_iter();
    let asked: Vec<_> = news
        .filter(|news| news.text.starts_with("ask to save"))
        .map(|news| news.text)
        .collect();
    assert_eq!(asked, ["ask to save 2"]);
    assert_eq!(cluster.on_disk(0).as_deref(), Some("2"));
}

#[test]
fn a_run_cannot_be_moved_outside_itself() {
    let mut cluster = Cluster::new(1, SERVERS, 5);
    cluster.advance(2 * SECOND);
    for (to, expected) in [(99.0, 2.0), (-1.0, 0.0), (f64::NAN, 0.0), (1.25, 1.25)] {
        cluster.seek(to);
        assert_eq!(cluster.seconds(), expected);
    }
    assert_eq!(cluster.end(), 2.0);
}

#[test]
fn after_a_jump_only_messages_that_may_still_be_on_their_way_are_told() {
    let mut cluster = Cluster::new(1, SERVERS, 0);
    cluster.advance(5 * SECOND);
    let mut seen = false;
    for step in 0..50 {
        cluster.seek(4.0 + f64::from(step) / 100.0);
        let messages = cluster.take_messages();
        assert!(
            messages
                .iter()
                .all(|message| message.sent > cluster.seconds() - 0.05)
        );
        seen |= !messages.is_empty();
    }
    assert!(seen);
}

#[test]
fn a_leader_that_is_cut_off_cannot_save_and_is_replaced() {
    for seed in 0..50 {
        let mut cluster = Cluster::new(seed, SERVERS, 5);
        let first = wait_for_leader(&mut cluster);
        cluster.cut_off(first);
        cluster.advance(10 * SECOND);
        // It hears from nobody, so it still believes that it leads.
        assert_eq!(cluster.state(first), State::Leader);
        let second = (0..SERVERS)
            .find(|server| *server != first && cluster.state(*server) == State::Leader)
            .expect("the other four can elect a leader");
        assert!(cluster.term(second) > cluster.term(first));

        cluster.save("100".to_string());
        cluster.advance(1);
        assert_eq!(wait_for_answer(&mut cluster), "saved");
        cluster.advance(SECOND);
        assert_ne!(cluster.state(first), State::Down);

        cluster.reconnect(first);
        cluster.advance(5 * SECOND);
        assert_eq!(
            cluster.on_disk(first).as_deref(),
            Some("100"),
            "seed {seed}"
        );
        let leaders = (0..SERVERS).filter(|server| cluster.state(*server) == State::Leader);
        assert_eq!(leaders.count(), 1, "seed {seed}");
    }
}

#[test]
fn servers_that_are_cut_off_can_still_reach_each_other() {
    let mut cluster = Cluster::new(2, SERVERS, 0);
    let others = |leader: u32| (1..SERVERS).map(move |step| (leader + step) % SERVERS);
    let first = wait_for_leader(&mut cluster);
    // Three on one side are more than half, so they get along without the old leader.
    for server in others(first).take(3) {
        cluster.cut_off(server);
    }
    cluster.advance(10 * SECOND);
    assert!(
        others(first)
            .take(3)
            .any(|server| cluster.state(server) == State::Leader)
    );
    assert!(
        others(first)
            .take(3)
            .all(|server| cluster.is_cut_off(server))
    );
}

#[test]
fn news_says_what_it_is_about() {
    let mut cluster = Cluster::new(1, SERVERS, 5);
    let first = wait_for_leader(&mut cluster);
    cluster.crash((first + 1) % SERVERS);
    cluster.save("100".to_string());
    cluster.advance(1);
    wait_for_answer(&mut cluster);
    cluster.crash(first);
    cluster.read();
    cluster.advance(1);
    wait_for_answer(&mut cluster);

    let topics = cluster.take_news().into_iter().map(|news| news.topic);
    let topics: Vec<_> = topics.filter(|topic| *topic != Topic::Other).collect();
    // The first server to crash was only a follower.
    assert_eq!(topics, [Topic::Saved, Topic::LeaderCrashed, Topic::Balance]);
}
