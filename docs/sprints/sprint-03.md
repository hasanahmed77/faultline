# Sprint 3: electing a leader

**Goal:** a group of servers picks one leader, and replaces it when it fails.

**Demo:** crash the leader from the command line, and watch another server take over.

| Story | Points | Order |
|---|---|---|
| FL-201 Leader election | 5 | 1 |
| FL-202 Crash and restart servers | 3 | 2 |
| FL-203 Watch an election from the command line | 2 | 3 |

**Main risk:** a bug that needs rare timing. The rules in [RAFT.md](../RAFT.md) are checked after every event, over
many seeds, sizes and network conditions.

## Review

_Filled in at the end: what was shown, and what was learned._

## Retrospective

_Keep one thing, change one thing, try one thing._
