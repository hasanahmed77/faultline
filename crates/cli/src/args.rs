//! Turns the words typed after `faultline` into a command.

pub const HELP: &str = "\
Runs a simulation of two servers on a bad network, and prints everything that happens.
The same options always give exactly the same run.

Usage: faultline run [options]

Options:
  --seed <number>      Decides everything left to chance (default: 1)
  --loss <percent>     How many messages in 100 are lost, 0 to 100 (default: 20)
  --seconds <number>   How much simulated time to run, 1 to 3600 (default: 5)
  -h, --help           Show this help
";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Help,
    Run(RunOptions),
}

#[derive(Debug, PartialEq, Eq)]
pub struct RunOptions {
    pub seed: u64,
    pub loss_percent: u64,
    pub seconds: u64,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            seed: 1,
            loss_percent: 20,
            seconds: 5,
        }
    }
}

/// Reads a command, or explains what is wrong with it.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut args = args.into_iter();
    match args.next().as_deref() {
        None => return Err("no command given".to_string()),
        Some("-h" | "--help") => return Ok(Command::Help),
        Some("run") => {}
        Some(other) => return Err(format!("unknown command '{other}'")),
    }

    let mut options = RunOptions::default();
    while let Some(name) = args.next() {
        match name.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "--seed" => options.seed = number(&name, args.next(), 0, u64::MAX)?,
            "--loss" => options.loss_percent = number(&name, args.next(), 0, 100)?,
            "--seconds" => options.seconds = number(&name, args.next(), 1, 3_600)?,
            _ => return Err(format!("unknown option '{name}'")),
        }
    }
    Ok(Command::Run(options))
}

fn number(name: &str, value: Option<String>, min: u64, max: u64) -> Result<u64, String> {
    let value = value.ok_or_else(|| format!("{name} needs a value"))?;
    value
        .parse()
        .ok()
        .filter(|number| (min..=max).contains(number))
        .ok_or_else(|| format!("{name} must be a whole number from {min} to {max}, not '{value}'"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_words(line: &str) -> Result<Command, String> {
        parse(line.split_whitespace().map(String::from))
    }

    #[test]
    fn options_can_be_left_out() {
        assert_eq!(
            parse_words("run"),
            Ok(Command::Run(RunOptions {
                seed: 1,
                loss_percent: 20,
                seconds: 5,
            }))
        );
    }

    #[test]
    fn options_can_be_given_in_any_order() {
        assert_eq!(
            parse_words("run --seconds 9 --seed 48213 --loss 0"),
            Ok(Command::Run(RunOptions {
                seed: 48213,
                loss_percent: 0,
                seconds: 9,
            }))
        );
    }

    #[test]
    fn the_largest_and_smallest_values_are_accepted() {
        for line in [
            "run --seed 0 --loss 100 --seconds 3600",
            "run --seed 18446744073709551615 --loss 0 --seconds 1",
        ] {
            assert!(parse_words(line).is_ok(), "{line}");
        }
    }

    #[test]
    fn help_can_be_asked_for_anywhere() {
        for line in ["--help", "-h", "run --help", "run --seed 3 -h"] {
            assert_eq!(parse_words(line), Ok(Command::Help), "{line}");
        }
    }

    #[test]
    fn mistakes_are_explained() {
        for (line, expected) in [
            ("", "no command given"),
            ("fly", "unknown command 'fly'"),
            ("run --speed 3", "unknown option '--speed'"),
            ("run --seed", "--seed needs a value"),
            (
                "run --loss 101",
                "--loss must be a whole number from 0 to 100, not '101'",
            ),
            (
                "run --loss -1",
                "--loss must be a whole number from 0 to 100, not '-1'",
            ),
            (
                "run --seconds 0",
                "--seconds must be a whole number from 1 to 3600, not '0'",
            ),
            (
                "run --seconds 3601",
                "--seconds must be a whole number from 1 to 3600, not '3601'",
            ),
            (
                "run --seed abc",
                "--seed must be a whole number from 0 to 18446744073709551615, not 'abc'",
            ),
        ] {
            assert_eq!(parse_words(line), Err(expected.to_string()), "{line}");
        }
    }
}
