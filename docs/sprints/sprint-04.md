# Sprint 4: copying data

**Goal:** a change that the cluster confirms survives any crash of fewer than half the servers.

**Demo:** save a value, crash the leader, and read the value back from the new one.

| Story | Points | Order |
|---|---|---|
| FL-301 Copy changes to every server | 5 | 1 |
| FL-302 `set` and `get` for clients | 5 | 2 |
| FL-303 Watch data survive a crash from the command line | 2 | 3 |

**Main risk:** losing a confirmed change in a rare case that the tests don't reach. The check for lost data is
written first, and is tried against bugs planted on purpose.

## Review

_Filled in at the end: what was shown, and what was learned._

## Retrospective

_Keep one thing, change one thing, try one thing._
