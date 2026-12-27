import type { Server } from "./view.ts";
import { State } from "./wasm/faultline_web.js";

const NAMES: Record<State, string> = {
  [State.Down]: "Crashed",
  [State.Follower]: "Follower",
  [State.Candidate]: "Wants votes",
  [State.Leader]: "Leader",
};

/** Where a server stands on the ring, in percent of its width. Server 0 is at the top. */
function place(id: number, size: number) {
  const angle = (id / size) * 2 * Math.PI - Math.PI / 2;
  return { x: 50 + 37 * Math.cos(angle), y: 50 + 37 * Math.sin(angle) };
}

type Props = {
  servers: Server[];
  onCrash: (server: number) => void;
  onRestart: (server: number) => void;
};

export function Ring({ servers, onCrash, onRestart }: Props) {
  const size = servers.length;
  return (
    <div className="ring">
      {/* A line from each server to the one it takes for its leader. */}
      <svg viewBox="0 0 100 100" aria-hidden="true">
        {servers.map(({ id, leader }) => {
          if (leader === undefined || leader === id) return null;
          const from = place(id, size);
          const to = place(leader, size);
          return <line key={id} x1={from.x} y1={from.y} x2={to.x} y2={to.y} />;
        })}
      </svg>
      {servers.map(({ id, state, term }) => {
        const { x, y } = place(id, size);
        const isDown = state === State.Down;
        return (
          <button
            key={id}
            type="button"
            className={`server ${State[state].toLowerCase()}`}
            style={{ left: `${x}%`, top: `${y}%` }}
            onClick={() => (isDown ? onRestart(id) : onCrash(id))}
            aria-label={`Server ${id}: ${NAMES[state]}, term ${term}. ${isDown ? "Restart" : "Crash"} it`}
          >
            <strong>{id}</strong>
            <span>{NAMES[state]}</span>
            <small>{isDown ? "Restart" : `Term ${term}`}</small>
          </button>
        );
      })}
    </div>
  );
}
