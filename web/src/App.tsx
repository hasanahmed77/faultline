import { useState } from "react";

import { Ring } from "./Ring.tsx";
import { useCluster } from "./useCluster.ts";
import { summary } from "./view.ts";

const FIRST_SEED = 48213;
const SPEEDS = [
  { name: "Normal", value: 1 },
  { name: "Slow", value: 0.2 },
];

export function App() {
  const [seed, setSeed] = useState(FIRST_SEED);
  const [speed, setSpeed] = useState(1);
  const [paused, setPaused] = useState(false);
  const { view, log, crash, restart, startAgain } = useCluster(seed, paused ? 0 : speed);
  if (!view) return null;

  return (
    <>
      <header>
        <h1>Crash a database</h1>
        <p>
          Five servers keep the same data, and one of them leads. Click the leader to crash it, and see who takes over.
        </p>
      </header>

      <main>
        <section className="stage" aria-label="The servers">
          <Ring servers={view.servers} onCrash={crash} onRestart={restart} />
          <p className="summary" role="status">
            {summary(view)}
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
                  Server {server} {text}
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
