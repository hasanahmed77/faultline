import assert from "node:assert/strict";
import { test } from "node:test";

import { isOnItsWay, pace, summary, travel } from "../src/view.ts";
import { Kind, State } from "../src/wasm/faultline_web.js";

const { Down, Follower, Candidate, Leader } = State;

function say(states: [State, number][], cut: number[] = []): string {
  const servers = states.map(([state, term], id) => ({ id, state, term, leader: undefined, onDisk: undefined, isCutOff: cut.includes(id) }));
  return summary({ servers });
}

test("it names the leader", () => {
  assert.equal(say([[Follower, 2], [Leader, 2], [Down, 1]]), "Server 1 is the leader.");
});

test("of two leaders, the one with the latest term counts", () => {
  assert.equal(say([[Leader, 3], [Leader, 1], [Follower, 3]]), "Server 0 is the leader.");
  assert.equal(say([[Leader, 1], [Leader, 3], [Follower, 3]]), "Server 1 is the leader.");
});

test("it says when there's no leader yet", () => {
  const states: [State, number][] = [[Follower, 0], [Candidate, 1], [Follower, 0]];
  assert.equal(say(states), "No leader. Someone will soon ask for votes.");
});

test("it explains why too few servers can't do anything", () => {
  assert.equal(
    say([[Down, 1], [Candidate, 5], [Down, 1]]),
    "Nobody can lead: only 1 of 3 servers is up, and it takes 2.",
  );
  assert.equal(
    say([[Down, 1], [Leader, 1], [Down, 1], [Follower, 1], [Down, 1]]),
    "Server 1 still leads, but can't save anything: only 2 of 5 servers are up, and it takes 3.",
  );
});

test("a leader that is cut off counts only if enough others are with it", () => {
  const states: [State, number][] = [[Leader, 1], [Follower, 1], [Follower, 1], [Follower, 1], [Follower, 1]];
  assert.equal(
    say(states, [0]),
    "Server 0 still believes that it leads, but it can't reach enough others to save anything.",
  );
  assert.equal(say(states, [0, 1, 2]), "Server 0 is the leader.");
  // The new leader of the others counts, even if the old one has got further in terms.
  assert.equal(say([[Leader, 9], [Leader, 2], [Follower, 2], [Follower, 2], [Follower, 2]], [0]), "Server 1 is the leader.");
});

test("it says when no group is large enough", () => {
  const states: [State, number][] = [[Follower, 1], [Follower, 1], [Follower, 1], [Follower, 1], [Down, 1]];
  assert.equal(say(states, [0, 1]), "Nobody can lead: only 2 of 5 servers can reach each other, and it takes 3.");
});

const message = { key: 0, from: 0, to: 1, kind: Kind.Heartbeat, sent: 2, arrives: 2.04 };

const from = { x: 10, y: 80 };
const to = { x: 50, y: 0 };

test("a message moves from its sender to its receiver", () => {
  assert.deepEqual(travel(message, 2, from, to), { ...from, opacity: 1 });
  const { x, y, opacity } = travel(message, 2.01, from, to);
  assert.deepEqual([x.toFixed(6), y.toFixed(6), opacity], ["20.000000", "60.000000", 1]);
  assert.deepEqual(travel(message, 2.04, from, to), { ...to, opacity: 1 });
  assert.equal(isOnItsWay(message, 2.039), true);
  assert.equal(isOnItsWay(message, 2.04), false);
});

test("a lost message fades and never gets there", () => {
  const lost = { ...message, arrives: undefined };
  assert.deepEqual(travel(lost, 2, from, to), { ...from, opacity: 1 });
  assert.deepEqual(travel(lost, 3, from, to), { x: 30, y: 40, opacity: 0 });
  assert.equal(isOnItsWay(lost, 2.04), false);
});

test("time slows down for messages that matter, and not for heartbeats", () => {
  const progress = { ...message, kind: Kind.Progress };
  const nobody = () => false;
  assert.equal(pace([], nobody), 1);
  assert.equal(pace([message, progress], nobody), 1);
  for (const kind of [Kind.VoteRequest, Kind.Vote, Kind.Change, Kind.Request, Kind.Answer]) {
    assert.ok(pace([message, { ...message, kind }], nobody) < 0.1);
  }
});

test("time doesn't slow down for what is sent to a crashed server", () => {
  const change = { ...message, kind: Kind.Change };
  assert.equal(pace([change], (receiver) => receiver === change.to), 1);
  assert.ok(pace([change], (receiver) => receiver === change.from) < 0.1);
});
