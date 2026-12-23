# Sprint 1: time and chance

**Goal:** simulated events come out in the same order every time.

**Demo:** schedule events out of order, run them, and get the same ordered list on every run.

| Story | Points | Order |
|---|---|---|
| FL-001 Set up Rust and tour the project | 1 | 1 |
| FL-101 Seeded random numbers | 2 | 2 |
| FL-102 Simulated clock and event queue | 5 | 3 |

**Main risk:** an ordering rule that looks fixed but isn't, which would quietly break every replay.

## Review

**Goal met.** `cargo run --example event_order` schedules five events out of order, and they happen in time
order. Two runs give identical output, and a test repeats this for 100 seeds with 1,000 events each.

All three stories are done, 8 points. This doesn't predict later sprints: Raft will be much harder.

## Retrospective

- **Keep:** planting bugs to test the tests. All three planted in the queue were caught.
- **Change:** a test that compares two runs can't notice an order that is wrong in the same way both times.
  Every rule also needs a test that states the expected answer.
- **Try:** compare against a readable, recorded trace once FL-105 adds one.
