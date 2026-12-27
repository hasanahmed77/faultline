import { MessageMark } from "./Message.tsx";
import type { View } from "./view.ts";
import { State } from "./wasm/faultline_web.js";

const NAMES: Record<State, string> = {
  [State.Down]: "Crashed",
  [State.Follower]: "Follower",
  [State.Candidate]: "Wants votes",
  [State.Leader]: "Leader",
};

/** Where someone stands, in percent of the width. Server 0 is at the top, and the visitor in the middle. */
function place(id: number, size: number) {
  if (id === size) return { x: 50, y: 50 };
  const angle = (id / size) * 2 * Math.PI - Math.PI / 2;
  return { x: 50 + 37 * Math.cos(angle), y: 50 + 37 * Math.sin(angle) };
}

type Props = {
  view: View;
  onCrash: (server: number) => void;
  onRestart: (server: number) => void;
};

export function Ring({ view, onCrash, onRestart }: Props) {
  const { servers, messages, seconds } = view;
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
        {messages.map((message) => (
          <MessageMark
            key={message.key}
            message={message}
            seconds={seconds}
            from={place(message.from, size)}
            to={place(message.to, size)}
          />
        ))}
      </svg>
      <div className="visitor-spot">You</div>
      {servers.map(({ id, state, term, onDisk }) => {
        const { x, y } = place(id, size);
        const isDown = state === State.Down;
        return (
          <button
            key={id}
            type="button"
            className={`server ${State[state].toLowerCase()}`}
            style={{ left: `${x}%`, top: `${y}%` }}
            onClick={() => (isDown ? onRestart(id) : onCrash(id))}
            aria-label={`Server ${id}: ${NAMES[state]}, term ${term}, ${onDisk === undefined ? "nothing" : `balance ${onDisk}`} on disk. ${isDown ? "Restart" : "Crash"} it`}
          >
            <strong>{id}</strong>
            <span>{NAMES[state]}</span>
            <small>{isDown ? "Restart" : `Term ${term}`}</small>
            {onDisk !== undefined && <span className="disk">{onDisk}</span>}
          </button>
        );
      })}
    </div>
  );
}
