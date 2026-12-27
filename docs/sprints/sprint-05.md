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

**Goal met.** Servers keep their data in a write-ahead log, on a disk that can stop a write halfway. The attacks crash servers
in the middle of thousands of saves, and no confirmed change was lost. All three stories are done, 12 points.

The first run with new seeds found [a real bug](../postmortems/01-last-change-left-waiting.md) that had been on `main` since
Sprint 4. It could delay the last change on some servers, and lost nothing.

## Retrospective

- **Keep:** counting what the attacks really do. Only 762 crashes came in the middle of a save until we looked.
- **Change:** when a document says that a known step of the paper isn't needed, a test has to show it.
- **Try:** look at the nightly result before starting a story.
