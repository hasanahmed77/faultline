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

_Filled in at the end: what was shown, and what was learned._

## Retrospective

_Keep one thing, change one thing, try one thing._
