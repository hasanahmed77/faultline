import assert from "node:assert/strict";
import { test } from "node:test";

import { summary } from "../src/view.ts";
import { State } from "../src/wasm/faultline_web.js";

const { Down, Follower, Candidate, Leader } = State;

function say(...states: [State, number][]): string {
  const servers = states.map(([state, term], id) => ({ id, state, term, leader: undefined }));
  return summary({ seconds: 0, servers });
}

test("it names the leader", () => {
  assert.equal(say([Follower, 2], [Leader, 2], [Down, 1]), "Server 1 leads, in term 2.");
});

test("of two leaders, the one with the latest term counts", () => {
  assert.equal(say([Leader, 3], [Leader, 1], [Follower, 3]), "Server 0 leads, in term 3.");
  assert.equal(say([Leader, 1], [Leader, 3], [Follower, 3]), "Server 1 leads, in term 3.");
});

test("it says when there's no leader yet", () => {
  assert.equal(say([Follower, 0], [Candidate, 1], [Follower, 0]), "No leader. Someone will soon ask for votes.");
});

test("it explains why too few servers can't do anything", () => {
  assert.equal(
    say([Down, 1], [Candidate, 5], [Down, 1]),
    "Nobody can lead: only 1 of 3 servers is up, and it takes 2. Restart one.",
  );
  assert.equal(
    say([Down, 1], [Leader, 1], [Down, 1], [Follower, 1], [Down, 1]),
    "Server 1 still leads, but can't save anything: only 2 of 5 servers are up, and it takes 3.",
  );
});
