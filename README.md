# FaultLine

A replicated database in Rust, and a simulator that tries to make it lose data.

Every server, network link, disk and clock runs inside one program, driven by one seed. When a run
fails, the same seed replays exactly the same failure.

> **Status: just started.** Sprint 1 is building the simulator's clock and random numbers. There is no
> database yet.

## Run it

Needs Rust 1.93 or newer, with `rustfmt` and `clippy`.

```bash
cargo test                 # everything that should pass today
cargo test -- --ignored    # exercises for the current story, which fail until it's done
```

## Find your way around

| Path | What it is |
|---|---|
| [docs/DESIGN.md](docs/DESIGN.md) | What we're building, why, and the open questions |
| [docs/WORKFLOW.md](docs/WORKFLOW.md) | How a story goes from idea to merged |
| [docs/LEARNING.md](docs/LEARNING.md) | Which Rust and systems ideas each story teaches |
| [docs/lessons/](docs/lessons/) | One short lesson per story |
| [docs/sprints/](docs/sprints/) | One page per sprint |
| [crates/sim](crates/sim) | The simulator |

The backlog lives in GitHub issues, and nowhere else.
