# Sprint 2: two nodes and a bad network

**Goal:** two nodes exchange messages, a seed decides which are lost, and the same seed gives the same trace.

**Demo:** run one seed from the command line twice, and get the same trace, lost messages included.

| Story | Points | Order |
|---|---|---|
| FL-103 Nodes as pure state machines | 3 | 1 |
| FL-104 A network that delays and loses messages | 3 | 2 |
| FL-105 Prove that one seed gives one trace | 2 | 3 |
| FL-106 Run a simulation from the command line | 2 | 4 |
| FL-107 Bug drill 1 | 1 | 5 |

**Main risk:** the network and the nodes share random numbers in a way that makes old seeds useless after
small changes. FL-104 has to settle this (Q3 in the design).

## Review

**Goal met, and milestone M1 is reached.** `faultline run --seed 48213` prints the same trace every time, lost
messages included. A trace saved on a Mac also matches on Linux in CI.

All five stories are done, 11 points. The [bug drill](../drills/01-late-answers.md) found a gap in the tests.

## Retrospective

- **Keep:** planting bugs. It found three weak spots this sprint: messages with the wrong sender, rounded
  times in the trace, and slow networks.
- **Change:** many seeds aren't enough if the settings never change. Tests over many seeds should also vary
  the delays, the loss and the timing of faults.
- **Try:** for Raft, write down the rules that must always hold before writing the code, and check them after
  every event.
