# How the web page works

The page runs the same Rust code that the tests attack. Nothing about Raft is written in JavaScript.

```text
 crates/web (Rust)                               web/ (React)
 ┌───────────────────────────────┐   advance()   ┌──────────────────────────┐
 │ simulator, Raft, database     │ <──────────── │ asks for time to pass    │
 │ decides everything            │ crash(3)      │ passes on clicks         │
 │                               │ ────────────> │ draws what it finds      │
 └───────────────────────────────┘   state(3)    └──────────────────────────┘
        compiled to WebAssembly
```

## Who decides what

| Rust | React |
|---|---|
| Who leads, who votes, which messages are lost | When time moves, and how fast |
| What a crash destroys, and what is still on disk | Which server the visitor clicked |
| Every random choice in a run | The seed of a new run |

So a mistake in the page can draw something wrong, but it can't make Raft look better or worse than it is.

## The same run everywhere

A seed must give the same run in a browser as in a Rust test. Otherwise, a link to a failure would show something else.
The risk is real: `usize` is 64 bits wide on a laptop and 32 bits in WebAssembly.

`Cluster::fingerprint` turns everything that happened into a short code. A Rust test and a test in WebAssembly play the same 20
runs, with crashes, and compare their codes with [the same file](../crates/web/tests/fingerprints.txt). When a run is meant to
change, the Rust test prints the new file.

How often the page draws makes no difference either. A thousand short steps give the same run as one long step.

## Messages

Rust reports each message once, at the moment it's sent: from whom, to whom, what kind, and when it will arrive, if ever. The page
works out where to draw it at any later moment. So the browser gets a few objects per message and not a few per frame.

A lost message has no arrival time. The page moves it halfway and lets it fade, which is only a picture: in the simulator it was
gone from the start.

The blue number under a server is what its **disk** holds, confirmed or not. That's why a crashed server still shows it.

## The guide

Three steps lead a visitor to the point: save some money, kill the leader, see that it's still there.

- **Which step is next follows from the news** that Rust sends, not from which buttons were clicked. So a step is done only once the
  database has really done it, and going back in time takes the guide back too.
- **The next thing to click stands out,** but only when clicking it would work. During an election, the guide says what to wait for.
- **Time slows down to a twentieth** while a message is on its way that the visitor should notice. Heartbeats don't count, and neither do
  the changes that a leader keeps sending to a crashed server, or it would rarely speed up again.

Everything that the three steps don't need is under "More to try".

## A run as a link

```text
…/faultline/#run=48213.1534000s100.2088000c3.3326000r.3940000.9e601cc1ccf76cea
                 seed  save 100    crash 3   read     the end fingerprint
```

Times are in microseconds. That's all, because everything else follows from the seed.

- **It stays on the visitor's side.** Browsers don't send what's behind the `#` to the server.
- **Anyone can write a link,** so `crates/web/src/link.rs` checks every part, and allows 300 actions and one hour at most. A damaged link gives
  a new run and says why.
- **Code changes.** After a change to the database, an old link may go differently. The fingerprint shows that, and the page says so.

## Publishing

Every push to `main` publishes the page on GitHub Pages, but only after all checks passed, and with exactly the files that the browser tests used
(`publish` in `.github/workflows/ci.yml`).

## Going back in time

No past state is stored. The run is kept as its **seed** and a **list of what the visitor did, and when**. To go back, we start again
from the seed and repeat everything up to the chosen moment. Ten minutes of simulated time take about 10 ms on a laptop, so
this is quick enough to do while the slider is being dragged.

- **Playing on from there** repeats what the visitor did next, at the same moments.
- **Doing something new** drops whatever came after, like typing after an undo.

A replay is right only if it goes exactly the same way. Two things could break that:

| Danger | What we do |
|---|---|
| Frames fall at other moments than the first time | Nothing in a run depends on them |
| The visitor does two things while the page is paused. If an event that is due right then runs in between on one occasion and not on the other, the runs differ | While time stands still, no event runs |

A test does random things in hundreds of runs, jumps back and forth, and compares everything the page can see.

## Cutting servers off

Servers that are cut off can reach each other, but not the rest. So any split into two groups is possible. The visitor can reach
everyone, which shows that a leader without a majority can't save anything, even if someone asks it to.

## Every frame

1. The browser calls us about 60 times a second. We work out how much time has passed, and let the simulation catch up.
2. We copy what the page needs into React's state, because React can't notice changes inside Rust.
3. React draws it.

## Limits

- The simulator records everything that happens, so memory grows for as long as the page is open. Going back also
  takes longer in a longer run.
- If the Rust code panics, the browser only says `unreachable`. Run the same steps in a Rust test to see why.
