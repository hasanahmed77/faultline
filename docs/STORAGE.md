# Storage: a log that survives half-finished writes

[crates/storage](../crates/storage) turns records into bytes for a file, and works out after a crash which of them are
whole. Every simulated server keeps its votes and changes in such a file.

## What a program knows about a write

When a program writes to a file, the bytes usually go to memory first, and reach the disk later. Only a **sync** (`fsync`)
waits until they're there. If the power fails before that, the new bytes may be:

- all there, or all missing;
- cut off somewhere in the middle;
- partly there, with zeros or nonsense in between, because a disk writes in sectors and not always in order.

This is called a **torn write**. The simulator's disk ([disk.rs](../crates/sim/src/disk.rs)) does all of these.

## The format

Each record is stored as:

| Length | Checksum | Record |
|---|---|---|
| 4 bytes | 4 bytes | as many bytes as the length says |

The **checksum** is a number calculated from the record and its place in the file. When the file is read, it's
calculated again. If it differs, those aren't the bytes that were written.

The place is included because a client may store any bytes, even a copy of a log. Such a copy has the wrong place, so it
can't be taken for real records.

## Opening a log after a crash

Records are read from the start until one is bad or the file ends. What happens then depends on what follows:

| After the bad record | Meaning | What we do |
|---|---|---|
| No good record | The last write was never synced, so nobody was told that it's safe | Drop it, and continue from there |
| A good record | A later record is written only after a sync, so the bad one was good once. **The disk damaged it** | Stop with an error |

Dropping the second kind silently would lose data that someone was told is safe.

## What a server writes

Each step of a server adds at most one record: its term, its vote, how much of its log stays as it was, and the entries
that come after that. For example, a vote and two changes give:

| Record | Term | Vote | Keep | New entries |
|---|---|---|---|---|
| 1 | 1 | server 2 | 0 | none |
| 2 | 1 | server 2 | 0 | `set balance 100` |
| 3 | 1 | server 2 | 1 | `set name zary` |

If a new leader replaces the second change, the next record says "keep 1", followed by the new entry. Nothing in the file is
ever overwritten.

**Why one record per step?** It's all there after a crash, or not at all. Two records could leave the new term without the
entries that came with it.

## Who does what

A server only says what it wants saved. The simulator adds the record, syncs the file, and only then carries out what the
server asked for next, such as sending an answer. It can crash the server at any point in between, also after the write
and before the sync. Then the disk decides what is left of the record.

If the sync is skipped, the attacks lose data within a few seconds of simulated time. If the answer is sent before the save,
a server votes twice.

## Rules for the caller

1. Sync each record before adding the next, and before telling anyone that it's safe.
2. After opening, cut the file at the end of the last good record, and **sync the cut** before adding to it. Otherwise, a second
   crash can mix the dropped bytes with the new ones and bring the dropped record back
   ([postmortem 2](postmortems/02-dropped-record-came-back.md)). The simulator's disk refuses to add anything before that sync.

## What it can't notice

- **Damage to the very last record** looks the same as a torn write, so it's dropped. Nothing in the file can tell them
  apart.
- **A checksum that matches by accident**, about once in four billion damaged records.
- **A disk that says a sync is done when it isn't.** Some do.

The simulator's disk assumes that writing part of a sector never damages the bytes next to it. Many databases rely on the
same thing.
