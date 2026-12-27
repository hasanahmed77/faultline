# Sprint 6: the judge

**Goal:** decide from the outside whether a database behaved correctly, and shrink a failure to a few steps.

**Demo:** plant a bug in the database, let the judge find it, and show the few steps that cause it.

| Story | Points | Order |
|---|---|---|
| FL-501 Judge a database by what its clients saw | 5 | 1 |
| FL-502 Shrink a failure to a few steps | 5 | 2 |
| FL-503 Measure how many planted bugs are caught | 3 | 3 |

**Main risk:** a judge that is wrong. If it's too kind, it hides bugs, and nobody would notice. So it's compared with a slow check
that tries every possible order.

## Review

**Goal met.** The judge decides from what clients saw whether a database was right, and a failure of about 200 steps shrinks to
a handful. All three stories are done, 13 points.

We also know how good the tests are at finding bugs they weren't written for: 6 of 7 at the first try. The seventh now has a test.

## Retrospective

- **Keep:** checking the checker. The judge is compared with a slow version, and the tests with planted bugs.
- **Change:** count only bugs that are new to the tests. 24 of 24 looked perfect, and said little.
- **Try:** let a tool such as `cargo-mutants` choose the bugs once, and compare what it finds.
