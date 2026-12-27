//! The `faultline` command. Run `faultline --help` to see what it does.

mod args;
mod database;
mod election;

use std::io::{self, BufWriter, ErrorKind, Write};
use std::process::ExitCode;
use std::time::Duration;

use args::{Command, HELP, RunOptions};
use faultline_sim::network::NetworkConfig;
use faultline_sim::node::NodeId;
use faultline_sim::ping_pong::PingPong;
use faultline_sim::simulation::Simulation;

/// The usual exit code for a command that was typed wrongly.
const USAGE_ERROR: u8 = 2;

fn main() -> ExitCode {
    let words = std::env::args_os()
        .skip(1)
        .map(|word| word.to_string_lossy().into_owned());

    let command = match args::parse(words) {
        Ok(command) => command,
        Err(problem) => {
            eprintln!("error: {problem}\n\nTry 'faultline --help'.");
            return ExitCode::from(USAGE_ERROR);
        }
    };

    let output = BufWriter::new(io::stdout().lock());
    let result = match command {
        Command::Help => print_help(output),
        Command::Run(options) => run(&options, output),
        Command::Database(options) => database::run(&options, output),
        Command::Election(options) => election::run(&options, output),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        // The reader has seen enough, as in `faultline run | head`.
        Err(error) if error.kind() == ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: could not write the output: {error}");
            ExitCode::FAILURE
        }
    }
}

fn print_help(mut output: impl Write) -> io::Result<()> {
    write!(output, "{HELP}")?;
    output.flush()
}

fn run(options: &RunOptions, mut output: impl Write) -> io::Result<()> {
    let config = NetworkConfig {
        min_delay: Duration::from_millis(10),
        max_delay: Duration::from_millis(200),
        loss_percent: options.loss_percent,
    };
    let ids = [NodeId(0), NodeId(1)];
    let nodes = vec![PingPong::new(ids[1]), PingPong::new(ids[0])];
    let mut simulation = Simulation::new(options.seed, config, nodes);
    simulation.run_until(Duration::from_secs(options.seconds));

    for entry in simulation.trace() {
        writeln!(output, "{entry}")?;
    }

    writeln!(output)?;
    for id in ids {
        let node = simulation.node(id);
        let (sent, answered) = (node.pings_sent(), node.pongs_received());
        writeln!(output, "{id}: {sent} pings sent, {answered} answered")?;
    }
    writeln!(
        output,
        "\nTo see this run again: faultline run --seed {} --loss {} --seconds {}",
        options.seed, options.loss_percent, options.seconds
    )?;
    output.flush()
}
