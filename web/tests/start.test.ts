import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { begin, hashOf, startOf } from "../src/start.ts";
import { Cluster, initSync } from "../src/wasm/faultline_web.js";

initSync({ module: readFileSync(new URL("../src/wasm/faultline_web_bg.wasm", import.meta.url)) });

test("a run survives the trip through an address", () => {
  const cluster = new Cluster(7, 5, 5);
  cluster.advance(2_500_000);
  cluster.save("250");
  cluster.crash(3);
  cluster.advance(4_000_000);
  const link = cluster.link();
  assert.ok(link);
  // Browsers leave such an address exactly as it is.
  const address = new URL(hashOf(link), "https://example.com/faultline/");
  const opened = begin(startOf(address.hash), 5, 5);
  assert.equal(opened.problem, undefined);
  opened.cluster.advance(6_500_000);
  assert.equal(opened.cluster.fingerprint(), cluster.fingerprint());
});

test("without a link, it starts the usual run", () => {
  for (const hash of ["", "#", "#other"]) {
    const { cluster, problem } = begin(startOf(hash), 5, 5);
    assert.equal(cluster.seed(), 48213);
    assert.equal(problem, undefined);
  }
});

test("a damaged link still gives a page that works", () => {
  const { cluster, problem } = begin(startOf("#run=48213.15"), 5, 5);
  assert.match(problem ?? "", /damaged/);
  cluster.advance(1_000_000);
});

test("a link made by an older version says so", () => {
  const { cluster, problem } = begin(startOf("#run=48213.3000000.0000000000000000"), 5, 5);
  assert.match(problem ?? "", /changed/);
  assert.equal(cluster.end(), 3);
});
