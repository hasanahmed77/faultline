import { type FormEvent, useState } from "react";

import { advise } from "./guide.ts";
import { Guide } from "./Guide.tsx";
import { Legend } from "./Message.tsx";
import { Ring } from "./Ring.tsx";
import { useCluster } from "./useCluster.ts";
import { leaderOf, type Server, summary } from "./view.ts";
import { State } from "./wasm/faultline_web.js";

const FIRST_SEED = 48213;
const SPEEDS: { name: string; value: number | "auto" }[] = [
  { name: "Slow when it matters", value: "auto" },
  { name: "Normal", value: 1 },
  { name: "50× slower", value: 1 / 50 },
];

export function App() {
  const [seed, setSeed] = useState(FIRST_SEED);
  const [speed, setSpeed] = useState<number | "auto">("auto");
  const [paused, setPaused] = useState(false);
  const [balance, setBalance] = useState("100");
  const [cuts, setCuts] = useState(false);
  const { view, log, progress, crash, restart, cutOff, reconnect, seek, save, read, startAgain } = useCluster(seed, paused ? 0 : speed);
  if (!view) return null;

  function submit(event: FormEvent) {
    event.preventDefault();
    save(balance);
  }

  /** What a click on a server does. */
  function action({ id, state, isCutOff }: Server) {
    if (cuts) {
      return isCutOff ? { name: "Reconnect", run: () => reconnect(id) } : { name: "Cut off", run: () => cutOff(id) };
    }
    return state === State.Down
      ? { name: "Restart", run: () => restart(id) }
      : { name: "Crash", run: () => crash(id) };
  }

  function goTo(seconds: number) {
    setPaused(true);
    seek(seconds);
  }

  const { text, next } = advise(progress, { hasLeader: leaderOf(view) !== undefined, isWaiting: view.isWaiting });

  return (
    <>
      <header>
        <h1>Crash a database</h1>
        <p>This is one database, kept on five servers. Kill the one in charge, and see if your money survives.</p>
      </header>

      <main>
        <section className="stage" aria-label="The servers">
          <Guide progress={progress} text={text} />
          <Ring view={view} action={action} pointAtLeader={next === "leader" && !cuts} />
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
            <button type="submit" className={next === "save" ? "next" : undefined}>
              Save
            </button>
            <button type="button" className={next === "read" ? "next" : undefined} onClick={read}>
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
              Start over
            </button>
          </div>
          <Legend />

          <details>
            <summary>More to try</summary>
            <div className="timeline">
              <label htmlFor="time">Time</label>
              <input
                id="time"
                type="range"
                min={0}
                max={view.end}
                step={0.01}
                value={view.seconds}
                aria-valuetext={`${view.seconds.toFixed(2)} of ${view.end.toFixed(2)} seconds`}
                onChange={(event) => goTo(event.target.valueAsNumber)}
              />
              <output htmlFor="time">{view.seconds.toFixed(2)} s</output>
            </div>
            <p className="past">
              {view.seconds < view.end
                ? "You're in the past. Press Play to watch it again, or do something new to change what follows."
                : "Drag to go back in time, as in a video."}
            </p>
            <fieldset className="choice">
              <legend>Click a server to</legend>
              <label>
                <input type="radio" name="click" checked={!cuts} onChange={() => setCuts(false)} />
                kill it
              </label>
              <label>
                <input type="radio" name="click" checked={cuts} onChange={() => setCuts(true)} />
                cut its connection
              </label>
            </fieldset>
            <fieldset className="choice">
              <legend>Speed</legend>
              {SPEEDS.map(({ name, value }) => (
                <label key={name}>
                  <input type="radio" name="speed" checked={speed === value} onChange={() => setSpeed(value)} />
                  {name}
                </label>
              ))}
            </fieldset>
            <div className="controls">
              <button type="button" onClick={() => setSeed(Math.floor(Math.random() * 1_000_000))}>
                New run
              </button>
            </div>
          </details>
        </section>

        <section className="log" aria-labelledby="log-title">
          <h2 id="log-title">What happened</h2>
          <p className="clock">
            Run {seed}, <span data-testid="clock">{view.seconds.toFixed(1)} s</span>
          </p>
          {log.length === 0 && <p>Nothing yet.</p>}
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
