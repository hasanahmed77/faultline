// What the page knows about the cluster at one moment, copied out of the Rust side.

import { type Cluster, type Kind, State } from "./wasm/faultline_web.js";

export type Server = {
  id: number;
  state: State;
  term: number;
  /** Whom this server takes for the leader. */
  leader: number | undefined;
  /** The newest balance on its disk. */
  onDisk: string | undefined;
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
  seconds: number;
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
  }));
  return {
    seconds: cluster.seconds(),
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

/** Says in one sentence how the cluster is doing. */
export function summary({ servers }: Pick<View, "servers">): string {
  const up = servers.filter((server) => server.state !== State.Down).length;
  const needed = Math.floor(servers.length / 2) + 1;
  // An old leader can go on believing that it leads. The latest term is the one that counts.
  const leader = servers
    .filter((server) => server.state === State.Leader)
    .reduce<Server | undefined>((best, server) => (best && best.term > server.term ? best : server), undefined);

  if (up < needed) {
    const counts = `${up} of ${servers.length} servers ${up === 1 ? "is" : "are"} up, and it takes ${needed}`;
    return leader
      ? `Server ${leader.id} still leads, but can't save anything: only ${counts}.`
      : `Nobody can lead: only ${counts}. Restart one.`;
  }
  return leader ? `Server ${leader.id} leads, in term ${leader.term}.` : "No leader. Someone will soon ask for votes.";
}
