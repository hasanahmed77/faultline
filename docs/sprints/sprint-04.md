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

**Goal met.** `faultline database` saves a value, crashes the server that saved it the moment the client hears "saved",
and reads the value back from the next leader. All three stories are done, 12 points.

No confirmed change was lost in 2,000 runs of Raft under attack, and about 71,000 client operations always fitted one
consistent history. This is evidence, not proof: the attacks only find what they can reach.

## Retrospective

- **Keep:** writing the check first, and running it against something broken before trusting it.
- **Change:** look at *which* test catches a planted bug, not only whether one does. That showed that the first attack
  never reached the trap in Figure 8, and that the test for old values wasn't testing them.
- **Try:** compare the number of tests before and after each story. A new crate that wasn't in the workspace passed
  "all tests" without being compiled.
