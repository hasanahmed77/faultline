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

**Goal met.** `faultline election` crashes the leader, shows another server winning the votes, and shows the old
leader coming back as a follower. All three stories are done, 10 points.

The rules in RAFT.md held in every run. With one vote forgotten on purpose, two leaders were elected in the same
term, so the tests can see the disaster they are there to prevent.

## Retrospective

- **Keep:** checking the rules after every event, and going by what servers really sent, not what they remember.
- **Change:** a test aimed at one bug has to be tried against that bug. The one for "answers, then saves" missed
  it at first.
- **Try:** for copying data, write the check for lost data before the code that copies it.
