# FaultLine

A replicated database in Rust, and a simulator that tries to make it lose data.

Every server, network link, disk and clock runs inside one program, driven by one seed. When a run
fails, the same seed replays exactly the same failure.

> **Status: early.** The simulator works, and any run can be replayed from its seed. Servers can elect a
> leader with Raft and replace it when it crashes. Clients can `set` and `get` values, which survive crashes. All of it
> runs in the simulator, and there's no command for the database yet.

## Run it

Needs Rust 1.93 or newer.

Watch five servers elect a leader, lose it in a crash, and elect another:

```bash
cargo run -- election --seed 48213
```

```text
  1.462 s  server 3 asks for votes in term 1
  1.473 s  server 1 votes for server 3 in term 1
  1.491 s  server 4 votes for server 3 in term 1
  1.494 s  server 2 votes for server 3 in term 1
  1.499 s  server 0 votes for server 3 in term 1
  1.506 s  server 3 is the LEADER of term 1

  3.506 s  server 3 CRASHED
  4.801 s  server 0 asks for votes in term 2
  4.817 s  server 4 votes for server 0 in term 2
  4.825 s  server 1 votes for server 0 in term 2
  4.835 s  server 2 votes for server 0 in term 2
  4.863 s  server 0 is the LEADER of term 2

  6.863 s  server 3 restarted
  7.084 s  server 3 joins term 2

At the end:
  server 0: LEADER, term 2
  server 1: follower, term 2
  server 2: follower, term 2
  server 3: follower, term 2
  server 4: follower, term 2

server 0 replaced server 3, and leads term 2.
There was no leader for 1.357 s. A crashed leader can't say goodbye, so the others
ask for votes 1 to 2 s after they last heard from it. Lost or split votes add more.

To see this run again: faultline election --seed 48213 --loss 5 --servers 5
```

The same command prints exactly the same thing every time. `cargo run -- --help` lists the options.

```bash
cargo run -- run --seed 48213      # every message between two servers on a bad network
cargo run --example ping_pong      # what happens when the link is cut and restored
cargo run --example event_order    # events coming out in time order
cargo test                         # every check
```

## Find your way around

| Path | What it is |
|---|---|
| [docs/DESIGN.md](docs/DESIGN.md) | What we're building, why, and the open questions |
| [docs/RAFT.md](docs/RAFT.md) | How Raft works, and the rules it must never break |
| [docs/KV.md](docs/KV.md) | How `set` and `get` stay correct when servers fail |
| [docs/WORKFLOW.md](docs/WORKFLOW.md) | How a story goes from idea to merged |
| [docs/LEARNING.md](docs/LEARNING.md) | Each Rust and systems idea, explained where it was first used |
| [docs/sprints/](docs/sprints/) | One page per sprint |
| [docs/drills/](docs/drills/) | Bugs planted on purpose, and how they were traced |
| [crates/sim](crates/sim) | The simulator |
| [crates/raft](crates/raft) | The Raft algorithm |
| [crates/kv](crates/kv) | The database, and its clients |
| [crates/cli](crates/cli) | The `faultline` command |

The backlog lives in GitHub issues, and nowhere else.
