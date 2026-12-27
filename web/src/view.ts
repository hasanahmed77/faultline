// What the page knows about the cluster at one moment, copied out of the Rust side.

import { type Cluster, Kind, State } from "./wasm/faultline_web.js";

export type Server = {
  id: number;
  state: State;
  term: number;
  /** Whom this server takes for the leader. */
  leader: number | undefined;
  /** The newest balance on its disk. */
  onDisk: string | undefined;
  /** Whether it can reach only the visitor, and others that are cut off too. */
  isCutOff: boolean;
};

export type Message = {
  key: number;
  from: number;
  to: number;
  kind: Kind;
  sent: number;
  /** When it arrives, or nothing if it's lost. */
  arrives: number | undefined;
};

export type View = {
  seed: number;
  seconds: number;
  /** The latest moment that this run ever got to. It's later than `seconds` after going back in time. */
  end: number;
  servers: Server[];
  /** The messages that are on their way. */
  messages: Message[];
  isWaiting: boolean;
  answer: string | undefined;
};

/** A lost message is drawn for this many seconds, about as long as others take to arrive. */
const LOST_AFTER = 0.03;

const end = (message: Message) => message.arrives ?? message.sent + LOST_AFTER;

export function look(cluster: Cluster, size: number, messages: Message[]): View {
  const servers = Array.from({ length: size }, (_, id) => ({
    id,
    state: cluster.state(id),
    term: cluster.term(id),
    leader: cluster.leader(id),
    onDisk: cluster.onDisk(id),
    isCutOff: cluster.isCutOff(id),
  }));
  return {
    seed: cluster.seed(),
    seconds: cluster.seconds(),
    end: cluster.end(),
    servers,
    messages,
    isWaiting: cluster.isWaiting(),
    answer: cluster.answer(),
  };
}

export function isOnItsWay(message: Message, seconds: number): boolean {
  return seconds < end(message);
}

export type Point = { x: number; y: number };

/** Says where to draw a message. A lost one gets no further than halfway, and fades on the way there. */
export function travel(message: Message, seconds: number, from: Point, to: Point): Point & { opacity: number } {
  const passed = (seconds - message.sent) / (end(message) - message.sent);
  const share = Math.min(Math.max(passed, 0), 1);
  const isLost = message.arrives === undefined;
  const progress = isLost ? share / 2 : share;
  return {
    x: from.x + (to.x - from.x) * progress,
    y: from.y + (to.y - from.y) * progress,
    opacity: isLost ? 1 - share : 1,
  };
}

const EVERYDAY: Kind[] = [Kind.Heartbeat, Kind.Progress];

/**
 * How fast time should pass, where 1 is real time. A message takes 10 to 50 ms, too short to see. So this slows
 * down while one is on its way that the visitor should notice. That's not the constant "I'm still alive", and not
 * the changes that a leader keeps sending to a crashed server.
 */
export function pace(messages: Message[], isDown: (receiver: number) => boolean): number {
  return messages.some(({ kind, to }) => !EVERYDAY.includes(kind) && !isDown(to)) ? 1 / 20 : 1;
}

/** Says who leads, if that server can really get anything done. */
export function leaderOf({ servers }: Pick<View, "servers">): Server | undefined {
  const needed = Math.floor(servers.length / 2) + 1;
  // An old leader can go on believing that it leads. The latest term is the one that counts.
  const leaders = servers.filter((server) => server.state === State.Leader).sort((a, b) => b.term - a.term);
  return leaders.find((server) => groupOf(server, servers) >= needed);
}

/** How many running servers can work together with this one, itself included. */
function groupOf(server: Server, servers: Server[]): number {
  return servers.filter((other) => other.state !== State.Down && other.isCutOff === server.isCutOff).length;
}

/** Says in one sentence how the cluster is doing. */
export function summary({ servers }: Pick<View, "servers">): string {
  const needed = Math.floor(servers.length / 2) + 1;
  const up = servers.filter((server) => server.state !== State.Down);
  const leader = leaderOf({ servers });
  if (leader) return `Server ${leader.id} is the leader.`;

  const largest = Math.max(0, ...up.map((server) => groupOf(server, servers)));
  const believer = up.find((server) => server.state === State.Leader);
  if (largest >= needed) {
    return believer
      ? `Server ${believer.id} still believes that it leads, but it can't reach enough others to save anything.`
      : "No leader. Someone will soon ask for votes.";
  }
  const counts =
    up.length < needed
      ? `${up.length} of ${servers.length} servers ${up.length === 1 ? "is" : "are"} up`
      : `${largest} of ${servers.length} servers can reach each other`;
  return believer
    ? `Server ${believer.id} still leads, but can't save anything: only ${counts}, and it takes ${needed}.`
    : `Nobody can lead: only ${counts}, and it takes ${needed}.`;
}
