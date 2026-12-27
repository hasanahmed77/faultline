# FaultLine

**[Try it in your browser](https://hasanahmed77.github.io/faultline/):** kill a database server, and see if your money survives.

A replicated database in Rust, and a simulator that tries to make it lose data.

Every server, network link, disk and clock runs inside one program, driven by one seed. When a run
fails, the same seed replays exactly the same failure.

> **Status: early.** The simulator works, and any run can be replayed from its seed. Servers can elect a
> leader with Raft and replace it when it crashes. Clients can `set` and `get` values, which survive crashes. All of it
> runs inside the simulator, not on real machines yet.

## Run it

Needs Rust 1.93 or newer.

Save a value, crash the server that saved it, and read the value back:

```bash
cargo run -- database --seed 48213
```

```text
  0.000 s  client asks server 0: set balance 100
  1.533 s  server 3 is the LEADER of term 1
  2.600 s  server 3 has it on disk (1 of 5)
  2.616 s  server 1 has it on disk (2 of 5)
  2.642 s  server 4 has it on disk (3 of 5)
  2.644 s  server 0 has it on disk (4 of 5)
  2.644 s  server 2 has it on disk (5 of 5)
  2.686 s  client is told by server 3: saved (after asking 7 times)

  2.686 s  server 3 CRASHED
           still on disk at: server 0, server 1, server 2, server 4

  2.686 s  client asks server 3: get balance
  3.914 s  server 4 is the LEADER of term 2
  4.976 s  client is told by server 4: balance is 100 (after asking 7 times)

  4.976 s  server 3 restarted

At the end:
  server 0: balance = 100
  server 1: balance = 100
  server 2: balance = 100
  server 3: balance = 100
  server 4: balance = 100

server 3 saved the value and crashed. server 4 took over, and answered: balance is 100.
That's no accident. "Saved" means that more than half the servers have it, and a server
without it can't get the votes of more than half to become leader.

To see this run again: faultline database --seed 48213 --loss 5 --servers 5
```

The same command prints exactly the same thing every time. `cargo run -- --help` lists the options.

```bash
cargo run -- election --seed 48213 # five servers elect a leader, lose it and elect another
cargo run -- run --seed 48213      # every message between two servers on a bad network
cargo run --example ping_pong      # what happens when the link is cut and restored
cargo run --example event_order    # events coming out in time order
cargo test                         # every check
scripts/attack.sh 1000000 5        # attack the database with new seeds for 5 minutes
scripts/plant-bugs.sh              # break the code in 32 ways, and see whether the tests notice
```

In a web page, where you save a balance, crash the leader, watch every message and drag time back (needs Node 23.6 or newer; the first start takes a few minutes):

```bash
cd web && npm install && npm run dev
```

![Five servers in a ring. The leader has crashed, another server has taken over, and the balance of 100 is still there.](docs/images/web.png)

## Find your way around

| Path | What it is |
|---|---|
| [docs/DESIGN.md](docs/DESIGN.md) | What we're building, why, and the open questions |
| [docs/RAFT.md](docs/RAFT.md) | How Raft works, and the rules it must never break |
| [docs/KV.md](docs/KV.md) | How `set` and `get` stay correct when servers fail |
| [docs/STORAGE.md](docs/STORAGE.md) | How a log on disk survives half-finished writes |
| [docs/JUDGE.md](docs/JUDGE.md) | How to tell from the outside whether a database was right |
| [docs/WEB.md](docs/WEB.md) | How the web page runs the Rust code |
| [docs/WORKFLOW.md](docs/WORKFLOW.md) | How a story goes from idea to merged |
| [docs/LEARNING.md](docs/LEARNING.md) | Each Rust and systems idea, explained where it was first used |
| [docs/sprints/](docs/sprints/) | One page per sprint |
| [docs/drills/](docs/drills/) | Bugs planted on purpose, and how they were traced |
| [docs/postmortems/](docs/postmortems/) | Bugs that reached `main`, and what changed because of them |
| [bugs/](bugs/) | Bugs we plant on purpose, to test the tests |
| [crates/sim](crates/sim) | The simulator |
| [crates/raft](crates/raft) | The Raft algorithm |
| [crates/storage](crates/storage) | The write-ahead log that servers keep their data in |
| [crates/kv](crates/kv) | The database, and its clients |
| [crates/judge](crates/judge) | Decides whether a database behaved correctly |
| [crates/cli](crates/cli) | The `faultline` command |
| [crates/web](crates/web) | The Rust side of the web page |
| [web](web) | The web page, in React |

Every night, [a job](.github/workflows/nightly.yml) attacks the database with seeds that were never tried before.

The backlog lives in GitHub issues, and nowhere else.
