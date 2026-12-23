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
    for option in ["--seed", "--loss", "--seconds", "--help"] {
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
