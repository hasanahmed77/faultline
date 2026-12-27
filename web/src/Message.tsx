import { type Message, type Point, travel } from "./view.ts";
import { Kind } from "./wasm/faultline_web.js";

type Look = "vote" | "change" | "beat" | "visitor";

const LOOKS: Record<Kind, Look> = {
  [Kind.VoteRequest]: "vote",
  [Kind.Vote]: "vote",
  [Kind.Heartbeat]: "beat",
  [Kind.Progress]: "beat",
  [Kind.Change]: "change",
  [Kind.Request]: "visitor",
  [Kind.Answer]: "visitor",
};

const LEGEND: [Look | "lost", string][] = [
  ["vote", "Asking for a vote, and voting"],
  ["change", "A change for the log"],
  ["beat", "“I'm still here”, and replies"],
  ["visitor", "You, asking and being answered"],
  ["lost", "Lost on the way"],
];

/** Each look has its own shape, so that nobody has to tell them apart by colour. */
function Shape({ look }: { look: Look | "lost" }) {
  switch (look) {
    case "vote":
      return <circle className="vote" r="1.5" />;
    case "change":
      return <rect className="change" x="-1.7" y="-1.7" width="3.4" height="3.4" />;
    case "beat":
      return <circle className="beat" r="0.8" />;
    case "visitor":
      return <path className="visitor" d="M0 -2.1 L2.1 0 L0 2.1 L-2.1 0 Z" />;
    case "lost":
      return <path className="lost" d="M-1.4 -1.4 L1.4 1.4 M-1.4 1.4 L1.4 -1.4" />;
  }
}

export function MessageMark(props: { message: Message; seconds: number; from: Point; to: Point }) {
  const { message, seconds, from, to } = props;
  const { x, y, opacity } = travel(message, seconds, from, to);
  const isLost = message.arrives === undefined;
  return (
    <g transform={`translate(${x} ${y})`} opacity={opacity} data-kind={Kind[message.kind]} data-lost={isLost}>
      <Shape look={LOOKS[message.kind]} />
      {isLost && <Shape look="lost" />}
    </g>
  );
}

export function Legend() {
  return (
    <ul className="legend" aria-label="Kinds of message">
      {LEGEND.map(([look, name]) => (
        <li key={look}>
          <svg viewBox="-2.5 -2.5 5 5" aria-hidden="true">
            <Shape look={look} />
          </svg>
          {name}
        </li>
      ))}
    </ul>
  );
}
