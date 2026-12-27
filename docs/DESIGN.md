# FaultLine design

Status: draft 1. Claude drafts it, and Mustakim decides the product questions.

## Problem

A database that keeps copies on several servers must stay correct while servers crash, messages vanish
and disks fail. The bugs that break it depend on rare timing, so ordinary tests seldom find them and
almost never reproduce them.

## Goals

1. A key-value store (`set`, `get`) copied across 3 or 5 servers, which never loses a write it confirmed.
2. A simulator that injects crashes, delays, message loss, network splits and disk faults.
3. The same seed and the same code always give the same run, event for event.
4. A failing run can be shrunk to a few steps and shared as a link.

## Not goals

- Production use, SQL, or beating etcd on speed.
- Malicious servers. Ours crash and fall silent, but they don't lie.

## Shape

```
 browser demo (WebAssembly)      command line
              \                    /
               simulator: seed, clock, event queue, fake network, fake disk
                           |
               node logic: Raft + storage
```

**The key rule:** node logic never touches the real world. It receives an event and returns the actions
it wants, such as "send this" or "wake me in 50 ms". The simulator decides what really happens. This is
why a run can be repeated.

Things that would break repeatability, and are banned inside a simulation: the system clock, operating
system randomness, threads, and looping over a `HashMap`, whose order changes between runs. `clippy.toml`
turns the common ways of using a clock, threads or a `HashMap` into errors.

## Milestones

| | Milestone | Done when |
|---|---|---|
| M1 | Simulator | Two nodes exchange messages, some are lost, and one seed always gives one trace |
| M2 | Raft and crash-safe storage | A cluster survives large numbers of random fault runs |
| M3 | Checker and shrinker | Bugs we plant are caught and cut to a few steps |
| M4 | Browser demo | The same Rust code runs in a web page |
| M5 | Bug museum | Five real consensus bugs can be replayed |
| M6 | Other people's Raft | A confirmed bug is reported, or what we tested is published |

Only the next two sprints are planned in detail. Later milestones change as we learn.

## Prior work

TigerBeetle's simulator (also in a browser), FoundationDB's simulation testing, MadSim and Turmoil for
Rust. We write our own simulator because understanding it is the point.

## Decided

**Simulated time is a `Duration` since the start of the run (FL-102).** It's Rust's standard type for a
length of time, so units can't be mixed up. A plain counter was rejected because timeouts such as "50 ms"
would have no meaning, and a bare number of milliseconds because nothing would stop someone passing seconds.

**Events due at the same moment happen in the order they were scheduled (FL-102).** Without a fixed rule,
two runs of one seed could differ. Choosing at random from the seed would also repeat, and could expose
more bugs, but it makes traces harder to follow. The fake network can shuffle messages with random delays
instead.

**The event queue is a `BTreeMap`, not a `BinaryHeap` (FL-102).** A heap doesn't keep ties in order and
hands out the largest item first, so it needs custom comparison code. The sorted map needs none. If
profiling ever shows the queue is slow, this can change without affecting its users.

**A node returns a list of actions, and never performs them (FL-103).** The alternative was to hand each
node a network object to call. Returning actions keeps nodes free of outside parts, and tests can compare
the list directly instead of using mocks.

**The network has its own random generator, made from the run's seed (FL-104).** With one shared generator, a
node that used one extra random number would change every later message loss, and old failing seeds would
stop showing their bugs. The network also draws the same two numbers for every message, lost or not, so
changing the loss percentage doesn't change the delays.

**Cutting a link stops new messages, and those already on their way still arrive (FL-104).** Real networks can
do either. This is the simpler choice, and loss covers the other case.

**Every run is recorded in full (FL-105).** The trace holds each event, each message with what became of it,
and each link that was cut or restored. Long runs will use a lot of memory this way. If that becomes a
problem in M2, we can keep only the end of a trace and replay the seed for the rest.

**One trace is saved in the repository (FL-105).** Running a seed twice can't show a difference between
machines, or a code change that gives old seeds a new meaning. Comparing with a saved trace shows both.

**A node asks for a random wait, and the simulator picks it (FL-201).** Raft needs random election timeouts.
Giving each node its own generator would work too, but this keeps every random choice in the simulator, and
nodes stay simple. The choices come from their own generator, so they don't disturb message losses.

**Each node has one alarm, and setting it again replaces it (FL-201).** Raft restarts its election timeout at every
heartbeat. A server is either waiting for a leader or being one, so it never needs two alarms at once.

**Raft lives in its own crate and uses only the simulator's `Node` trait (FL-201).** If we ever run it on real
machines, the trait should move to a small crate of its own.

**A crash can come between any two actions of one step (FL-202).** Crashing only between steps would be simpler,
but would hide the worst kind of bug: answering first and saving second.

**A crashed node is rebuilt from its saved state alone (FL-202).** Each kind of node says how, by making a fresh
copy of itself. The other choice, clearing fields one by one, makes it easy to forget one.

**A client's request is an event of its own (FL-301).** Treating it as a message between servers would need a made-up
sender, and nothing would stop a server from sending one. Each kind of node says what can be asked of it.

**Raft copies changes without looking inside them (FL-301, FL-302).** Raft works with any type of change. What `set`
means belongs to the part that holds the data, so either can change without the other.

**A leader sends everything a server hasn't accepted, every time (FL-301).** Keeping track of what's already on its way
would send less, but needs its own handling of lost messages. Repeats do no harm, because adding an entry twice
changes nothing.

**A `get` goes through the log, like a `set` (FL-302).** Answering from the leader's memory is faster, but a leader that
was replaced doesn't know it, and would return old values. Raft has two faster ways that are safe: asking the
others "am I still the leader?" before each read, or trusting clocks for a short time. The first can come later. The
second needs clocks that run at the same speed, which is one more thing to get wrong.

**Repeats are recognised by the data, not by the leader (FL-302).** A leader's memory is lost when it crashes, and that is
exactly when clients repeat requests. The data is the same on every server, so any new leader knows them too.

**Clients are nodes in the simulation (FL-302).** So their requests and answers can be late or lost as well, which is
where repeats come from.

**Tests are compiled with light optimisation (FL-302).** The attack on the database took 22 s without it.

**The storage crate only turns records into bytes and back (FL-401).** It never touches a file. As with nodes, the caller
does the writing and syncing, so the simulator can stop it at any point.

**One sync per record (FL-401).** Syncing several records at once is faster, but then a crash can keep a later record and lose
an earlier one, and that would look like a damaged disk. A caller that wants to save several things at once can put
them in one record.

**Damage in the middle of a log is an error (FL-401).** Many programs drop everything after the first bad record. That is
right after a crash, but after disk damage it throws away data that was confirmed.

**We write our own CRC-32 (FL-401).** It's about ten lines, matches the usual test values, and is worth understanding. If
checksums ever show up in a profile, the `crc32fast` crate is much faster.

**The simulator writes and syncs, and nodes only say what to save (FL-402).** Nodes could have asked for writes and syncs
themselves, but then each kind of node would need the same code to get the order right. A real server would have one
loop that does what the simulator does here.

**A record holds one step's changes, not the whole state (FL-402).** Saving everything each time is simpler, and was what
we did before, but the work grows with the log.

**We turn values into bytes with our own small trait (FL-402).** The usual choice is the `serde` library. Ours has a few
types and is easy to follow. It has no version number in it, so a change to the format can't read old files. That has to
change before anyone keeps real data in it.

**The database adds the blank entry of a new leader, not Raft (FL-403).** Many versions of Raft do it themselves. Here, Raft
would then need an entry that isn't a change, and every user of its log would have to skip it. The database has its
own type for what goes in the log, so one more kind costs little.

**New seeds run at night, and pull requests keep fixed ones (FL-403).** A pull request should fail only because of its own
change. New seeds could make it fail because of an old bug.

**The judge knows only what clients saw (FL-501).** It doesn't depend on our database, so it can judge others too. We kept the
older check that reads the servers' logs, because it also notices bugs before they reach a client.

**Histories use the order of events, not times (FL-501).** A client sends its next request at the very moment it gets an answer.
By the clock those two overlap, and the judge would excuse some wrong answers.

**Attacks are lists of steps (FL-502).** They used to be a loop that made random choices while it ran. A list can be run again with
parts left out. The random choices are made in the same order as before, so every seed still gives the same run.

**We leave out steps, but don't change them (FL-502).** Shorter waits or fewer servers could make failures simpler still. So far
the results are small enough to read.

**Planted bugs are patches that we choose by hand (FL-503).** Tools such as `cargo-mutants` make thousands of small changes by
themselves. That finds more gaps, but each change needs a full test run, and many turn out to be harmless. Our bugs are
real mistakes that people make in Raft, and the list runs in minutes.

**The page is plain React with Vite, not Next.js (FL-601).** Everything runs in the visitor's browser, so a server would have nothing
to do. The result is a folder of files that any host can serve.

**`wasm-bindgen` is our first outside library (FL-601).** Without it, we'd write the code that passes text and objects between Rust
and JavaScript ourselves, and that code can't be checked by the compiler. Only the web crate uses it.

**The page is tested against the built files, in Chrome (FL-601).** That's what visitors get. Other browsers can come later.

**Going back in time replays the run (FL-603).** Saving a copy of everything now and then would make long runs faster to go through, but
every part of the simulation would have to be copyable, and a mistake there would show a past that never happened. We can add
copies if runs ever get long enough to need them.

**A new action in the past drops the old future (FL-603).** Keeping both, as branches, would be more powerful and much harder to show.

**A link holds the run itself, not a number that stands for it (FL-604).** Short links would need a server and a database to look them up, and
they'd stop working when those do. Links like ours work for as long as the page exists.

**Links have no version number (FL-604).** Someone would have to remember to raise it. The fingerprint notices every change that
matters to that run, and none that doesn't.

## Open

None right now.
