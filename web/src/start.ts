// How a run starts: from a number, or from a link that someone shared.
//
// The link is kept behind the "#" of the address. Browsers don't send that part to the server.

import { Cluster } from "./wasm/faultline_web.js";

export type Start = { seed: number } | { link: string };

const FIRST_SEED = 48213;
const PREFIX = "#run=";

/** Reads how to start from the "#" part of an address. */
export function startOf(hash: string): Start {
  return hash.startsWith(PREFIX) ? { link: hash.slice(PREFIX.length) } : { seed: FIRST_SEED };
}

export function hashOf(link: string): string {
  return PREFIX + link;
}

/** Starts a cluster, and says so if a link couldn't do what it promised. */
export function begin(start: Start, servers: number, lossPercent: number): { cluster: Cluster; problem?: string } {
  if ("seed" in start) return { cluster: new Cluster(start.seed, servers, lossPercent) };

  const cluster = Cluster.open(start.link, servers, lossPercent);
  if (!cluster) {
    return {
      cluster: new Cluster(FIRST_SEED, servers, lossPercent),
      problem: "That link is damaged, so this is a new run. Maybe the end of it got lost?",
    };
  }
  if (cluster.isExact()) return { cluster };
  return {
    cluster,
    problem: "The database has changed since this link was made, so the run may go differently now.",
  };
}
