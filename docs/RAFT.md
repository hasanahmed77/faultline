# Raft: the rules, and how we check them

Raft keeps several servers in agreement. We follow the [Raft paper](https://raft.github.io/raft.pdf) and build
it in parts. **Leader election and copying changes work.** Answering clients comes next.

## Leader election in short

- Time is divided into **terms**, numbered 1, 2, 3 and so on. Each term has at most one leader.
- A leader sends **heartbeats** to say that it's still there.
- A server that hears nothing for a while starts a new term, votes for itself and asks the others to vote.
- Each server votes once per term. A candidate with votes from **more than half of all servers** leads.
- Every message carries its sender's term. A server that sees a newer term moves to it, and stops being
  leader or candidate. Messages from an older term are never acted on.

## Copying changes in short

- Every server keeps a **log**: a numbered list of changes, each with the term of the leader that received it.
- Clients send changes to the leader, which adds them to its log and sends them to the others.
- A server saves the new entries, and only then answers. Once **more than half of all servers** have an entry, it's
  **confirmed**: it will never be lost or altered. In the code this is called *committed*, as in the paper.
- The leader says which entry comes right before the ones it sends. A server that doesn't have that entry refuses,
  and the leader goes further back until they agree. From there, the leader's log replaces the server's.
- Everything not yet accepted is sent again with each heartbeat, so lost messages need no special care.
- A server votes only for a candidate whose log is **at least as up to date** as its own: a last entry from a newer
  term, or from the same term and at least as far along.

**Why no confirmed change is lost:** more than half the servers have it, and a new leader needs votes from more
than half. Those two groups share a server, and it refuses to vote for anyone who might not have the change.

### The famous trap

A new leader may find an entry from an *earlier* term on more than half the servers. It must **not** confirm it for
that reason alone. A server that led in between may hold a different entry with a newer term, win a later election
and replace it. So a leader only confirms an entry from its own term, and everything before it is then safe too.
This is section 5.4.2 and Figure 8 of the paper. With the check removed, seed 661 of the attack on leaders that soon
fail loses a confirmed change.

## Rules that must always hold

The tests check these after every single event, over many seeds with random faults.

| Rule | Why |
|---|---|
| **Never two leaders in one term**, even at different times | Two leaders could give one place in the list to two different changes |
| **A server's term never goes down** | Old messages could come back to life |
| **A server never votes for two servers in one term**, going by the votes it really sent | It could help elect two leaders |
| **A confirmed change is on more than half the servers**, on disk | A crash could lose it |
| **No server ever confirms a different change in the same place** | Servers would hold different data |
| **Every new leader has every change confirmed in earlier terms** | It would replace them |
| **The same place and term always mean the same change, after the same history** | Comparing one entry would say nothing about the rest |

An old leader may still *believe* it leads for a while after a newer one is elected. That's allowed: its term is
older, and it can't get more than half the servers to accept anything.

## What a server must remember

A crash wipes a server's memory. Three things are saved to disk, and they are saved **before** the server
answers anyone:

- **its term**, or it could act on messages from the past;
- **its vote**, or it could vote again in the same term;
- **its log**, or it could lose a change that it promised to keep.

Being leader isn't saved, and neither is which entries are confirmed. A restarted server is always a follower, and
learns the rest from the leader.

We planted a bug that forgets the vote. Seed 107 then gave two leaders in term 16: a server voted for one
candidate, crashed, came back, and voted for the other.

## Things that should happen eventually

Once every server is up and the network is healthy, all servers agree on one leader, and a new change brings them all
to the same data. This can't be checked after every event,
so the tests give the cluster a fixed amount of simulated time to settle.

## Timing

| Setting | Value | Why |
|---|---|---|
| Heartbeat | every 200 ms | Several can be lost before anyone reacts |
| Election timeout | random, 1 to 2 s | If all servers waited equally long, they'd all stand at once and split the vote |

## Not built yet

Clients aren't told when their change is confirmed, and can't read anything back (FL-302). After an election,
changes from earlier terms wait for the next new change before they're confirmed. That needs solving there too.

The whole log is saved again for every change, and never gets shorter. The storage part of M2 has to fix the first.

A simulated save either happens completely or not at all. Real disks can stop halfway through a write, and
the storage part of M2 has to deal with that.
