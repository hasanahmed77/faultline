import { type FormEvent, useState } from "react";

import { Legend } from "./Message.tsx";
import { Ring } from "./Ring.tsx";
import { useCluster } from "./useCluster.ts";
import { summary } from "./view.ts";

const FIRST_SEED = 48213;
const SPEEDS = [
  { name: "Normal", value: 1 },
  { name: "10× slower", value: 1 / 10 },
  { name: "50× slower", value: 1 / 50 },
];

export function App() {
  const [seed, setSeed] = useState(FIRST_SEED);
  const [speed, setSpeed] = useState(1);
  const [paused, setPaused] = useState(false);
  const [balance, setBalance] = useState("100");
  const { view, log, crash, restart, save, read, startAgain } = useCluster(seed, paused ? 0 : speed);
  if (!view) return null;

  function submit(event: FormEvent) {
    event.preventDefault();
    save(balance);
  }

  return (
    <>
      <header>
        <h1>Crash a database</h1>
        <p>
          Five servers keep the same data. Save a balance, click the leader to crash it, and see if your money is still there.
        </p>
      </header>

      <main>
        <section className="stage" aria-label="The servers">
          <Ring view={view} onCrash={crash} onRestart={restart} />
          <p className="summary" role="status" aria-label="The cluster">
            {summary(view)}
          </p>
          <form className="controls" onSubmit={submit}>
            <label>
              Balance
              <input
                type="text"
                inputMode="numeric"
                required
                pattern="[0-9]{1,6}"
                title="A whole number of up to 6 digits"
                value={balance}
                onChange={(event) => setBalance(event.target.value)}
              />
            </label>
            <button type="submit">Save</button>
            <button type="button" onClick={read}>
              Read
            </button>
          </form>
          <p className="answer" role="status" aria-label="Your answer">
            {view.isWaiting ? "Waiting for an answer…" : view.answer ? `You were told: ${view.answer}.` : "Nothing saved yet."}
          </p>
          <div className="controls">
            <button type="button" onClick={() => setPaused(!paused)}>
              {paused ? "Play" : "Pause"}
            </button>
            <button type="button" onClick={startAgain}>
              Same run again
            </button>
            <button type="button" onClick={() => setSeed(Math.floor(Math.random() * 1_000_000))}>
              New run
            </button>
            <fieldset>
              <legend>Speed</legend>
              {SPEEDS.map(({ name, value }) => (
                <label key={name}>
                  <input type="radio" name="speed" checked={speed === value} onChange={() => setSpeed(value)} />
                  {name}
                </label>
              ))}
            </fieldset>
          </div>
          <Legend />
        </section>

        <section className="log" aria-labelledby="log-title">
          <h2 id="log-title">What happened</h2>
          <p className="clock">
            Run {seed}, <span data-testid="clock">{view.seconds.toFixed(1)} s</span>
          </p>
          {log.length === 0 && <p>Nothing yet. The servers are waiting to hear from a leader.</p>}
          <ol>
            {log.map(({ key, seconds, server, text }) => (
              <li key={key}>
                <time>{seconds.toFixed(3)} s</time>
                <span>
                  {server === undefined ? "You" : `Server ${server}`} {text}
                </span>
              </li>
            ))}
          </ol>
        </section>
      </main>

      <footer>
        <p>
          This is the real database code, written in Rust and running inside this page. The network is simulated: it
          delays every message by 10 to 50 ms, and loses 5 in 100. Run {seed} always starts the same way.
        </p>
        <p>
          <a href="https://github.com/hasanahmed77/faultline">Read the code on GitHub</a>
        </p>
      </footer>
    </>
  );
}
