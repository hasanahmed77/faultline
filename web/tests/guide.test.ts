import assert from "node:assert/strict";
import { test } from "node:test";

import { advise, follow, type Progress } from "../src/guide.ts";
import { Topic } from "../src/wasm/faultline_web.js";

const { Saved, Balance, LeaderCrashed, Other } = Topic;
const after = (...topics: Topic[]) => topics.reduce<Progress>(follow, 0);

test("saving, killing the leader and reading finishes the guide", () => {
  assert.equal(after(Other, Saved), 1);
  assert.equal(after(Saved, Other, LeaderCrashed), 2);
  assert.equal(after(Saved, LeaderCrashed, Other, Balance), 3);
  assert.equal(after(Saved, LeaderCrashed, Balance, Saved, LeaderCrashed), 3);
});

test("a step counts only once the ones before it are done", () => {
  assert.equal(after(LeaderCrashed, Balance), 0);
  assert.equal(after(LeaderCrashed, Saved, Balance), 1);
});

test("it points at what to click, but only when that would work", () => {
  const ready = { hasLeader: true, isWaiting: false, isReplay: false };
  const next = ([0, 1, 2, 3] as Progress[]).map((progress) => advise(progress, ready).next);
  assert.deepEqual(next, ["save", "leader", "read", undefined]);
  for (const progress of [0, 1, 2] as Progress[]) {
    assert.equal(advise(progress, { hasLeader: false, isWaiting: false, isReplay: false }).next, undefined);
  }
  for (const progress of [0, 2] as Progress[]) {
    assert.equal(advise(progress, { hasLeader: true, isWaiting: true, isReplay: false }).next, undefined);
  }
});

test("it points at nothing while a run is repeated", () => {
  for (const progress of [0, 1, 2, 3] as Progress[]) {
    const { text, next } = advise(progress, { hasLeader: true, isWaiting: false, isReplay: true });
    assert.equal(next, undefined);
    assert.match(text, /already happened/);
  }
});
