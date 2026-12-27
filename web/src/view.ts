// What the page knows about the cluster at one moment, copied out of the Rust side.

import { type Cluster, State } from "./wasm/faultline_web.js";

export type Server = {
  id: number;
  state: State;
  term: number;
  /** Whom this server takes for the leader. */
  leader: number | undefined;
};

export type View = { seconds: number; servers: Server[] };

export function look(cluster: Cluster, size: number): View {
  const servers = Array.from({ length: size }, (_, id) => ({
    id,
    state: cluster.state(id),
    term: cluster.term(id),
    leader: cluster.leader(id),
  }));
  return { seconds: cluster.seconds(), servers };
}

/** Says in one sentence how the cluster is doing. */
export function summary({ servers }: View): string {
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
