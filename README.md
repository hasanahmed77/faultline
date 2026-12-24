# FaultLine

A replicated database in Rust, and a simulator that tries to make it lose data.

Every server, network link, disk and clock runs inside one program, driven by one seed. When a run
fails, the same seed replays exactly the same failure.

> **Status: early.** The simulator works, and any run can be replayed from its seed. Servers can elect a
> leader with Raft and replace it when it crashes or is cut off. They don't store any data yet.

## Run it

Needs Rust 1.93 or newer.

```bash
cargo run -- run --seed 48213 --loss 30 --seconds 1
```

```text
    0.000000000 s  server 0 started
    0.000000000 s  server 0 sent Ping(1) to server 1 (LOST)
    0.000000000 s  server 1 started
    0.000000000 s  server 1 sent Ping(1) to server 0 (takes 139.915488ms)
    0.139915488 s  server 0 received Ping(1) from server 1
    0.139915488 s  server 0 sent Pong(1) to server 1 (takes 129.683155ms)
    0.269598643 s  server 1 received Pong(1) from server 0
    1.000000000 s  server 0 woke up
    1.000000000 s  server 0 sent Ping(2) to server 1 (takes 178.192607ms)
    1.000000000 s  server 1 woke up
    1.000000000 s  server 1 sent Ping(2) to server 0 (takes 196.151778ms)

server 0: 2 pings sent, 0 answered
server 1: 2 pings sent, 1 answered

To see this run again: faultline run --seed 48213 --loss 30 --seconds 1
```

The same command prints exactly the same thing every time. `cargo run -- --help` lists the options.

```bash
cargo run --example election       # five servers elect a leader, lose it and elect another
cargo run --example ping_pong      # what happens when the link is cut and restored
cargo run --example event_order    # events coming out in time order
cargo test                         # every check
```

## Find your way around

| Path | What it is |
|---|---|
| [docs/DESIGN.md](docs/DESIGN.md) | What we're building, why, and the open questions |
| [docs/RAFT.md](docs/RAFT.md) | How Raft works, and the rules it must never break |
| [docs/WORKFLOW.md](docs/WORKFLOW.md) | How a story goes from idea to merged |
| [docs/LEARNING.md](docs/LEARNING.md) | Each Rust and systems idea, explained where it was first used |
| [docs/sprints/](docs/sprints/) | One page per sprint |
| [docs/drills/](docs/drills/) | Bugs planted on purpose, and how they were traced |
| [crates/sim](crates/sim) | The simulator |
| [crates/raft](crates/raft) | The Raft algorithm |
| [crates/cli](crates/cli) | The `faultline` command |

The backlog lives in GitHub issues, and nowhere else.
