# Sprint 5: crash-safe storage

**Goal:** servers keep their data through crashes that stop a write halfway.

**Demo:** crash servers in the middle of writes, over many seeds, and lose nothing that was confirmed.

| Story | Points | Order |
|---|---|---|
| FL-401 A write-ahead log that survives a crash in the middle of a write | 5 | 1 |
| FL-402 Servers keep their data in the write-ahead log | 5 | 2 |
| FL-403 Fault runs every night | 2 | 3 |

**Main risk:** a fake disk that is kinder than a real one. It must be able to lose, cut and scramble anything that wasn't
synced.

## Review

_Filled in at the end: what was shown, and what was learned._

## Retrospective

_Keep one thing, change one thing, try one thing._
