# FaultLine design

Status: draft 1. Mustakim owns this document. Sections marked **Open** are theirs to decide.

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
system randomness, threads, and looping over a `HashMap`, whose order changes between runs.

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

## Open

- **Q1.** What is one unit of simulated time: a millisecond, a microsecond, or just a counter? (FL-102)
- **Q2.** If two events are due at the same time, which goes first, and why must that be fixed? (FL-102)
- **Q3.** Should every node share one random generator, or have its own? What happens to old seeds when
  a node starts using more random numbers? (FL-104)
