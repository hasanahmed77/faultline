# FaultLine

**A database that keeps your money when a server dies, and a simulator that tries hard to prove it wrong.**

### [▶ Try it in your browser](https://hasanahmed77.github.io/faultline/)

Save some money, kill the server in charge, and see if the money is still there. It takes 15 seconds.

[![Five servers in a ring. The leader has crashed, another server has taken over, and the balance of 100 is still there.](docs/images/web.png)](https://hasanahmed77.github.io/faultline/)

## What it is

- **A replicated database, written from scratch in Rust.** Five servers keep the same data. They elect a leader with the
  [Raft](docs/RAFT.md) algorithm, and "saved" means that more than half of them have it on disk.
- **A simulator that attacks it.** Servers crash halfway through a write, messages get lost, the network splits. All of it runs in one
  program from one random seed, so **every failure can be replayed exactly**.
- **A web page that runs the same Rust code**, compiled to WebAssembly. You can crash servers, go back in time, and share
  what happened as a link.

FoundationDB and TigerBeetle are tested in this way too. It's called deterministic simulation testing.

## How do we know it works?

| Question | Answer |
|---|---|
| Does it lose data? | Hundreds of attacks on every change, and [new ones every night](.github/workflows/nightly.yml). A [judge](docs/JUDGE.md) checks every answer that clients got |
| Would the tests notice a bug? | We [plant 32 bugs](bugs/), one at a time. The tests catch all 32 |
| Aren't those bugs that the tests were written for? | Many are. So we also tried 7 real bugs that no test had been written for: 6 were caught, and the seventh now has a test |
| Has it found real bugs? | Yes, in our own code. [One showed up in about 1 of 2,300 runs](docs/postmortems/01-last-change-left-waiting.md) |
| What happens when an attack succeeds? | About 200 steps are cut down to the few that cause it |

## Run it

Needs Rust 1.93 or newer. Save a value, crash the server that saved it, and read the value back:

```bash
cargo run -- database --seed 48213
```

```text
  1.533 s  server 3 is the LEADER of term 1
  ...
  2.686 s  client is told by server 3: saved (after asking 7 times)
  2.686 s  server 3 CRASHED
           still on disk at: server 0, server 1, server 2, server 4
  ...
  3.914 s  server 4 is the LEADER of term 2
  4.976 s  client is told by server 4: balance is 100 (after asking 7 times)
```

The same seed prints exactly the same thing every time.

<details>
<summary>More commands</summary>

```bash
cargo run -- --help                # every option
cargo run -- election --seed 48213 # five servers elect a leader, lose it and elect another
cargo run -- run --seed 48213      # every message between two servers on a bad network
cargo test                         # every Rust test
scripts/attack.sh 1000000 5        # attack the database with new seeds for 5 minutes
scripts/plant-bugs.sh              # plant the 32 bugs, and see whether the tests notice
cd web && npm install && npm run dev # the web page (needs Node 23.6; the first start takes a few minutes)
```

</details>

## What it isn't

It's not a database to use for real. The servers run only inside the simulator, not on separate machines. There's one simple kind of data, the log
on disk is never shortened, and servers can't be added while it runs.

## If you have five minutes

1. [How a simulator found a 1-in-2,300 bug](docs/postmortems/01-last-change-left-waiting.md)
2. [How a file survives a crash in the middle of a write](docs/STORAGE.md)
3. [The decisions, and what we decided against](docs/DESIGN.md)
4. [The Raft code](crates/raft/src/lib.rs)

<details>
<summary>Everything else</summary>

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

The backlog lives in GitHub issues, and nowhere else.

</details>

## How it was built

By Mustakim Ahmed Hasan with [Claude Code](https://claude.com/claude-code), which wrote the code. The work went in small stories, each with tests and a
review in its [pull request](https://github.com/hasanahmed77/faultline/pulls?q=is%3Apr+is%3Amerged).

## Licence

[MIT](LICENSE)
