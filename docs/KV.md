# The database: how `set` and `get` stay correct

The database in [crates/kv](../crates/kv) is built on [Raft](RAFT.md). To its clients it should look like **one server
that never fails**, however many servers crash behind it. The usual name for this promise is *linearizable*.

## A request, start to finish

1. A client sends its request to the server that it thinks leads. Any other server refuses, and says who leads if it
   knows.
2. The leader adds the request to Raft's log, and does **not** answer yet.
3. Once more than half the servers have the entry on disk, it's confirmed. Every server then carries out the request
   on its own data, in the order of the log.
4. The leader sends the answer.
5. A client that hears nothing for 500 ms sends the same request to the next server.

## The traps

**Answering too early.** A leader that answers before the entry is confirmed can crash, and the change is gone after
the client was told "saved".

**Old values.** A leader that was cut off doesn't know that it was replaced. If it answered a `get` from memory, it could
return a value that has since changed. So a `get` goes through the log too: an old leader can't get it confirmed, and
stays silent.

**Repeats.** When an answer is lost, the client can't know whether its request was carried out, so it asks again. The
log may then hold the request twice. Each request has the client's id and a number, and the data remembers the last
number and answer of each client. A repeat gets the same answer, and changes nothing. Without this, a late repeat of
`set x old` would undo a `set x new` that came in between.

**A new leader and old changes.** A leader can confirm changes from earlier terms only along with one of its own. If no client
asks for anything, that could take forever, so every new leader starts by adding a blank entry. We first left this out, and
[a postmortem](postmortems/01-last-change-left-waiting.md) tells how it was found.

## How it's checked

Several clients use the same few keys while servers crash, are cut off and lose messages. Afterwards, the test compares
what the clients saw with the log:

- carrying out each request once, in the order of the log, gives exactly the answers that clients got;
- if one operation finished before another began, it also comes first in the log;
- every server has the same data.

This check knows the order from the log. Before it runs, [the judge](JUDGE.md) decides the same question using only what clients
saw.

## Limits

- A `get` costs as much as a `set`. Raft has faster ways to read safely, which can come later if it matters.
- Data isn't saved to disk, only the log is. A restarted server carries out the whole log again.
- The last answer to every client is kept forever.
- A client that crashes must come back under a new id, because it has forgotten its last number.
