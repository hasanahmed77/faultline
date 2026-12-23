# Raft: the rules, and how we check them

Raft keeps several servers in agreement. We follow the [Raft paper](https://raft.github.io/raft.pdf) and build
it in parts. **Leader election is the only part so far.**

## Leader election in short

- Time is divided into **terms**, numbered 1, 2, 3 and so on. Each term has at most one leader.
- A leader sends **heartbeats** to say that it's still there.
- A server that hears nothing for a while starts a new term, votes for itself and asks the others to vote.
- Each server votes once per term. A candidate with votes from **more than half of all servers** leads.
- Every message carries its sender's term. A server that sees a newer term moves to it, and stops being
  leader or candidate. Messages from an older term are never acted on.

## Rules that must always hold

The tests check these after every single event, over many seeds with random faults.

| Rule | Why |
|---|---|
| **Never two leaders in one term**, even at different times | Two leaders could give one place in the list to two different changes |
| **A server's term never goes down** | Old messages could come back to life |
| **A server never changes its vote within a term** | It could help elect two leaders |

An old leader may still *believe* it leads for a while after a newer one is elected. That's allowed: its term is
older, and it can't get more than half the servers to accept anything.

## Things that should happen eventually

Once the network is healthy again, all servers agree on one leader. This can't be checked after every event,
so the tests give the cluster a fixed amount of simulated time to settle.

## Timing

| Setting | Value | Why |
|---|---|---|
| Heartbeat | every 200 ms | Several can be lost before anyone reacts |
| Election timeout | random, 1 to 2 s | If all servers waited equally long, they'd all stand at once and split the vote |

## Not built yet

Servers can't crash yet, so nothing is saved to disk (FL-202). There is no data to copy, so a server votes
without checking whether the candidate's data is up to date. Copying data will need that check.
