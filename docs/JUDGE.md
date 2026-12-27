# The judge: was the database right?

The judge in [crates/judge](../crates/judge) gets a list of what clients asked for and what they were told. From that alone, it
decides whether the database behaved correctly. It knows nothing about servers, logs or Raft, so it can judge any
key-value database.

## What "right" means

Each operation must seem to happen at **one moment between its request and its answer**. This is called *linearizable*. In
practice:

- If one operation finished before another began, it also happened first.
- If they overlapped, either may have happened first.
- A `get` gives the value of the last `set` before it.

So the judge looks for an order of all operations that follows these rules and explains every answer. If there is one, the
database is right, whatever really happened inside. If there is none, it's wrong.

## An example

```text
client 1   |--- set x = new ---------------|
client 2        |- get x: new -|
client 3                          |- get x: old -|
```

Client 2 saw `new`, so the `set` had happened by then. Client 3 began after that, and saw `old`. No order explains both, even
though the `set` was still running.

## How it searches

It puts operations in order one by one. The next one must have begun before every answer that is still waiting for its
place. When it gets stuck, it goes back and tries something else.

There can be a huge number of orders, and two things keep the search small:

- **It remembers where it has been.** What can come next depends only on which operations are done and what the value is now.
  If it reaches the same point in another way, it stops there.
- **It judges each key separately.** If every key makes sense on its own, so does everything together. This is a proven
  property of linearizable systems.

This is the algorithm of Wing and Gong, with the memory that Lowe added.

## Operations without an answer

If a client never got an answer to a `set`, it may have happened, may still happen, or may never happen. The judge allows all
three. A `get` without an answer told nobody anything, so it's ignored.

## When it says no

It names the **first** answer that can't be explained. A history that is wrong stays wrong whatever happens later, so that
answer can be found by halving.

## Who judges the judge?

A judge that is too kind would hide bugs, and all tests would stay green. So it's compared with a check that follows the
definition word for word and tries every order. That's far too slow for real runs, but fine for 10,000 small histories.

## What it can't see

It sees only what reached a client. A server that forgets its vote breaks a rule of Raft, but as long as no client gets a
wrong answer, the judge has nothing to object to. We planted that bug, and in 42,600 runs no client noticed. The Raft tests,
which check the rules inside the servers, find it at once. So we keep both.

It's also slow if very many operations overlap on one key. Our attacks have at most four clients.
