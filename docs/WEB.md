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

## Every frame

1. The browser calls us about 60 times a second. We work out how much time has passed, and let the simulation catch up.
2. We copy what the page needs into React's state, because React can't notice changes inside Rust.
3. React draws it.

## Limits

- The simulator records everything that happens, so memory grows for as long as the page is open.
- If the Rust code panics, the browser only says `unreachable`. Run the same steps in a Rust test to see why.
