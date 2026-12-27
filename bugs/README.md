# Planted bugs

Each patch here breaks the database in one small way. They show whether the tests would notice.

```bash
scripts/plant-bugs.sh                              # all of them, about 6 minutes on a MacBook Air M2
scripts/plant-bugs.sh bugs/raft-forgets-vote.patch # just one
```

It works in temporary copies, so the project itself is never changed. It also runs every night, and every pull request checks
that the patches still fit the code.

## What the score means

A bug that is caught shows that some test notices **that** bug. It says nothing about bugs that aren't here. Most of these were
planted while the tests were being written, so a full score is expected, and a lower one means that something got worse.

The fairer question is how many **new** bugs are caught at the first try. Last time, we planted 8 that no test had been
written for:

- 6 were caught.
- 1 got away, and showed that a test was missing: a leader that counts copies from an earlier term. It now has a test.
- 1 turned out not to be a bug. A new leader that answers requests which an earlier leader received is still right, it only sends
  more messages. So it isn't in the list.

## Adding one

1. Change the code so that it's wrong in one way.
2. Write one line that says what is wrong, then an empty line, then the output of `git diff`, to `bugs/<part>-<what>.patch`.
3. Undo the change, and run the script with the new patch.

If it gets away, either a test is missing, or the change isn't a bug. Find out which.
