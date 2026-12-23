# Bug drill 1: the answers that didn't count

A bug was planted in a throwaway copy, to see whether our tests would catch it. **All 53 passed.** This is how
it was found and traced. Claude planted it as well as hunting it, so this shows the method and isn't a blind
test.

## 1. Look for a broken rule

We checked a rule that must always hold: **a server's count of answers equals the number of answers it was
given.** The trace shows what it was given, so the two can be compared over many seeds and random networks.

It failed at once: `server 1 counted 9 of 10 answers`. No messages were being lost in that run.

## 2. Make the failure small

We kept message loss at zero, then looked for the seed and length that failed with the fewest events. Seed 36
failed within 1.2 seconds. These are the lines about server 0's first ping:

```text
0.000000000 s  server 0 sent Ping(1) to server 1 (takes 896.589201ms)
0.896589201 s  server 1 received Ping(1) from server 0
0.896589201 s  server 1 sent Pong(1) to server 0 (takes 301.645629ms)
1.000000000 s  server 0 woke up
1.000000000 s  server 0 sent Ping(2) to server 1 (takes 775.622328ms)
1.198234830 s  server 0 received Pong(1) from server 1
```

At the end, server 0 had counted **0** answers.

## 3. Guess, then check

| Guess | What the trace says |
|---|---|
| The answer was lost | No. The last line shows it arriving |
| It came from the wrong server | No. It's from server 1, as expected |
| It was the wrong answer | No. `Pong(1)` answers `Ping(1)` |
| Something changed while it was on its way | **Yes. Server 0 sent `Ping(2)` first** |

**The line that gives it away** is `server 0 sent Ping(2)`, just before `Pong(1)` arrives. Server 0 had moved
on, so it treated the answer as out of date.

## 4. The cause

```rust
// Ignore stale answers.
if number >= self.pings_sent {
    self.pongs_received += 1;
}
```

It looks sensible, and would probably pass a quick review. But an answer to an earlier ping still proves that
the other server is alive. The condition doesn't belong there.

## 5. Why the tests missed it

Every test network answered within 0.4 seconds, and pings go out once a second. An answer was never late
enough to matter. **The tests had many seeds but only one kind of network.**

The new test, `every_answer_that_arrives_is_counted_however_slow_the_network`, also varies the speed. It
fails with the bug and passes without it.
