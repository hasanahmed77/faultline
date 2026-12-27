//! Runs the real program, and checks what a person would see.

use std::process::{Command, Output, Stdio};

fn faultline(line: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_faultline"))
        .args(line.split_whitespace())
        .output()
        .expect("faultline should start")
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).expect("output should be text")
}

#[test]
fn the_same_seed_prints_the_same_run() {
    let first = faultline("run --seed 48213");
    let second = faultline("run --seed 48213");

    assert!(first.status.success());
    assert!(text(&first.stdout).contains("server 0 started"));
    assert_eq!(first, second);
}

#[test]
fn different_seeds_print_different_runs() {
    let first = faultline("run --seed 1");
    let second = faultline("run --seed 2");

    // Compare the runs only. The last line repeats the seed, so it always differs.
    let run = |output: &Output| {
        let (run, _) = text(&output.stdout).split_once("\nTo see").unwrap();
        run.to_string()
    };
    assert_ne!(run(&first), run(&second));
}

#[test]
fn the_loss_option_reaches_the_network() {
    let none = faultline("run --loss 0");
    assert!(!text(&none.stdout).contains("LOST"));

    let all = faultline("run --loss 100");
    assert!(text(&all.stdout).contains("LOST"));
    assert!(!text(&all.stdout).contains("received"));
}

#[test]
fn the_seconds_option_sets_the_length_of_the_run() {
    // One ping at the start, and one more each second, the last included.
    let output = faultline("run --seconds 3");
    assert!(text(&output.stdout).contains("server 0: 4 pings sent"));
}

#[test]
fn the_replay_command_it_prints_gives_the_same_run() {
    let first = faultline("run --seed 7 --loss 50 --seconds 2");
    let (_, command) = text(&first.stdout).split_once("again: faultline ").unwrap();

    assert_eq!(faultline(command), first);
}

#[test]
fn a_mistake_gives_a_message_and_a_failing_exit_code() {
    let output = faultline("run --loss lots");

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(text(&output.stdout), "");
    assert_eq!(
        text(&output.stderr),
        "error: --loss must be a whole number from 0 to 100, not 'lots'\n\nTry 'faultline --help'.\n"
    );
}

#[test]
fn help_explains_every_option() {
    let output = faultline("--help");

    assert!(output.status.success());
    for option in ["--seed", "--loss", "--seconds", "--servers", "--help"] {
        assert!(text(&output.stdout).contains(option), "{option}");
    }
}

#[test]
fn stopping_reading_early_is_not_an_error() {
    // As in `faultline run | head`. The run is long enough that the output can't all be written first.
    let mut child = Command::new(env!("CARGO_BIN_EXE_faultline"))
        .args(["run", "--seconds", "3600"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("faultline should start");
    drop(child.stdout.take());

    let output = child.wait_with_output().expect("faultline should finish");
    assert!(output.status.success());
    assert_eq!(text(&output.stderr), "");
}

/// Finds the first line that contains `what`, and returns its time and the server it's about.
fn moment<'a>(story: &'a str, what: &str) -> (f64, &'a str) {
    let line = story.lines().find(|line| line.contains(what));
    let line = line.unwrap_or_else(|| panic!("no '{what}' in:\n{story}"));
    let (time, rest) = line.split_once(" s  ").unwrap();
    (time.trim().parse().unwrap(), &rest[.."server 0".len()])
}

#[test]
fn a_crashed_leader_is_replaced_and_comes_back_as_a_follower() {
    for seed in 0..40 {
        let output = faultline(&format!("election --seed {seed} --loss 0"));
        assert!(output.status.success(), "seed {seed}");
        let story = text(&output.stdout);

        let (before, after) = story.split_once("CRASHED").unwrap();
        let (_, old_leader) = moment(before, "is the LEADER");
        let (crashed_at, crashed) = moment(story, "CRASHED");
        let (elected_at, new_leader) = moment(after, "is the LEADER");
        assert_eq!(crashed, old_leader, "seed {seed}");
        assert_ne!(new_leader, old_leader, "seed {seed}");
        assert_eq!(moment(story, "restarted").1, old_leader, "seed {seed}");

        let (_, rest) = story.split_once("no leader for ").unwrap();
        let gap: f64 = rest.split_once(" s.").unwrap().0.parse().unwrap();
        let expected = elected_at - crashed_at;
        assert!((gap - expected).abs() < 0.002, "seed {seed}: {gap}");

        let (_, end) = story.split_once("At the end:").unwrap();
        let (_, new_term) = end.split_once("LEADER, term ").unwrap();
        let new_term = new_term.lines().next().unwrap();
        // A server that never came back would still be in the old term.
        let returned = format!("{old_leader}: follower, term {new_term}\n");
        assert!(end.contains(&returned), "{story}");
        assert!(end.contains(&format!("{new_leader}: LEADER")), "{story}");
        assert_eq!(end.matches("LEADER").count(), 1, "{story}");
    }
}

#[test]
fn an_election_can_be_replayed_with_the_command_it_prints() {
    let first = faultline("election --seed 48213 --loss 30 --servers 7");
    let (story, command) = text(&first.stdout).split_once("again: faultline ").unwrap();

    assert!(story.contains("server 6: "));
    assert!(!story.contains("server 7: "));
    assert_eq!(faultline(command), first);

    let other = faultline("election --seed 48214 --loss 30 --servers 7");
    assert!(!text(&other.stdout).starts_with(story));
}

#[test]
fn an_election_says_so_when_no_leader_can_be_elected() {
    let output = faultline("election --loss 100");

    assert!(output.status.success());
    assert!(text(&output.stdout).contains("No leader was elected within 60 s."));
    assert!(!text(&output.stdout).contains("LEADER"));
}

#[test]
fn a_saved_value_can_be_read_after_the_server_that_saved_it_crashes() {
    for (seed, loss) in (0..60).map(|seed| (seed, [0, 0, 40][seed % 3])) {
        let output = faultline(&format!("database --seed {seed} --loss {loss}"));
        assert!(output.status.success(), "seed {seed}");
        let story = text(&output.stdout);

        let (before, after) = story.split_once("CRASHED").unwrap();
        let (_, first) = before.split_once("client is told by ").unwrap();
        let first = &first[.."server 0".len()];
        assert!(before.contains(": saved"), "{story}");
        assert_eq!(moment(story, "CRASHED").1, first, "{story}");
        assert_eq!(moment(story, "restarted").1, first, "{story}");

        // Saved means on 3 of 5, so at least 2 are left, and the next leader must be one of those. It can
        // then copy the value to others, so a leader after that may be anyone.
        let (_, survivors) = after.split_once("still on disk at: ").unwrap();
        let survivors = survivors.lines().next().unwrap();
        assert!(survivors.matches("server").count() >= 2, "{story}");
        assert!(!survivors.contains(first), "{story}");
        let (_, second) = after.split_once("client is told by ").unwrap();
        assert!(second["server 0".len()..].starts_with(": balance is 100"));
        let (_, next_leader) = moment(after, "is the LEADER");
        assert!(survivors.contains(next_leader), "{story}");

        if loss == 0 {
            assert_eq!(story.matches(": balance = 100").count(), 5, "{story}");
        }
    }
}

#[test]
fn the_database_story_can_be_replayed_with_the_command_it_prints() {
    let first = faultline("database --seed 4 --loss 40 --servers 3");
    let (story, command) = text(&first.stdout).split_once("again: faultline ").unwrap();

    assert_eq!(story.matches(": balance = ").count(), 3);
    assert_eq!(faultline(command), first);
    let other = faultline("database --seed 5 --loss 40 --servers 3");
    assert!(!text(&other.stdout).starts_with(story));
}

#[test]
fn nothing_is_called_saved_when_no_message_arrives() {
    let output = faultline("database --loss 100");

    assert!(output.status.success());
    assert!(text(&output.stdout).contains("The client had no answer within 60 s"));
    assert!(!text(&output.stdout).contains(": saved"));
}
