# Postmortem 2: a dropped record came back

**What happened.** On 27 December 2026, the attack found seed 4000151591, where a log held a record that had been dropped after an
earlier crash.

**Who was affected.** Nobody. The servers in the simulator sync at the right moment. But the rules in STORAGE.md didn't ask for it, so
anyone who followed them could have had this bug.

## How it went

1. A crash left most of a small record. Opening the log dropped it and cut the file, but the cut wasn't synced.
2. A new record was written in the same place, and a second crash interrupted that.
3. The disk ended up with a mix of both writes, in which the first record happened to be whole again. Its checksum was right,
   because it was the real record.

## Why nothing caught it

- The test skipped the sync half of the time, on purpose. It assumed that this was allowed, and it had passed more than 100,000 runs with
  other seeds.
- The rule was never written down. The simulator followed it without saying why.

## What changed

- STORAGE.md and `Wal::open` say that the cut must be synced.
- The simulator's disk panics if anything is added after a cut that wasn't synced. Breaking the rule now fails every time, and not
  once in about 100,000 runs.
- The test follows the rule, and crashes during the clean-up instead.

## Lesson

When a mistake shows only once in many thousands of runs, don't wait for luck. Check for the mistake itself.
