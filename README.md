# FaultLine

A replicated database in Rust, and a simulator that tries to make it lose data.

Every server, network link, disk and clock runs inside one program, driven by one seed. When a run
fails, the same seed replays exactly the same failure.

> **Status: just started.** Simulated servers can talk over a network that delays, loses and blocks
> messages. Every run is recorded, and the same
> seed gives the same recording. A command-line tool comes next. There is no database yet.

## Run it

Needs Rust 1.93 or newer, with `rustfmt` and `clippy`.

```bash
cargo test                         # run every check
cargo run --example event_order    # watch events come out in time order
cargo run --example ping_pong      # watch two servers cope with a bad network
```

## Find your way around

| Path | What it is |
|---|---|
| [docs/DESIGN.md](docs/DESIGN.md) | What we're building, why, and the open questions |
| [docs/WORKFLOW.md](docs/WORKFLOW.md) | How a story goes from idea to merged |
| [docs/LEARNING.md](docs/LEARNING.md) | Each Rust and systems idea, explained where it was first used |
| [docs/sprints/](docs/sprints/) | One page per sprint |
| [crates/sim](crates/sim) | The simulator |

The backlog lives in GitHub issues, and nowhere else.
