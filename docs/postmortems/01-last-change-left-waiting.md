# Postmortem 1: the last change was left waiting

**Reached `main` in:** FL-302. **Found by:** the first run of FL-403 with new seeds. **Data lost:** none.

## What happened

After all clients had their answers and the network was given 20 quiet seconds, some servers still didn't have the last
change. They would have stayed behind until a client asked for something else.

In seed 5030564:

1. Server 2 confirmed the last request and answered the client at 33.1 s.
2. Server 0 stood for election before it heard of that. The new term ended server 2's time as leader.
3. Server 1 became leader. It had the change in its log, but didn't know that it was confirmed.
4. A leader may confirm an older leader's entries only along with one of its own (the trap in [RAFT.md](../RAFT.md)). No
   client was asking for anything, so there never was one.

## Why it got through

- **The design was wrong.** `docs/KV.md` said that nothing special was needed, because a waiting client asks again. That
  forgets the case where the client already has its answer. The Raft paper covers this in section 8.
- **It's rare.** It took about 2,300 runs of the attack to see it once, and the suite has 600, always the same ones.

## What changed

- Every new leader now adds a blank entry of its own, which confirms everything before it.
- A new test crashes the leader right after its last answer, for 50 seeds. Without the fix it fails on the first.
- The six new seeds that failed in the next 23 rounds all pass with the fix.
- New seeds now run every night.

## What to remember

A fixed set of seeds keeps old bugs from coming back. It doesn't find new ones.
