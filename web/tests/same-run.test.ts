// Checks that WebAssembly runs a seed exactly as Rust does on its own. `crates/web/tests/cluster.rs` does the
// same steps and compares with the same file.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { Cluster, initSync } from "../src/wasm/faultline_web.js";

const SECOND = 1_000_000;
const SERVERS = 5;

const file = (path: string) => readFileSync(new URL(path, import.meta.url));

function visit(seed: number): string {
  const cluster = new Cluster(seed, SERVERS, 5);
  cluster.save("100");
  cluster.advance(4 * SECOND);
  cluster.save("250 €");
  for (const server of [seed % SERVERS, (seed + 1) % SERVERS]) {
    cluster.crash(server);
    cluster.advance(3 * SECOND);
  }
  cluster.restart(seed % SERVERS);
  cluster.read();
  cluster.cutOff((seed + 2) % SERVERS);
  cluster.advance(5 * SECOND);
  cluster.reconnect((seed + 2) % SERVERS);
  cluster.seek(6.5);
  cluster.advance(9 * SECOND);
  return cluster.fingerprint();
}

test("a seed gives the same run in WebAssembly as in Rust", () => {
  initSync({ module: file("../src/wasm/faultline_web_bg.wasm") });
  const saved = file("../../crates/web/tests/fingerprints.txt").toString().trim().split("\n");
  assert.equal(saved.length, 20);
  for (const line of saved) {
    const [seed, fingerprint] = line.split(" ");
    assert.equal(visit(Number(seed)), fingerprint, `seed ${seed}`);
  }
});

test("going back in a long run is quick enough to drag a slider", () => {
  const cluster = new Cluster(1, SERVERS, 5);
  for (let minute = 0; minute < 10; minute++) cluster.advance(60 * SECOND);
  const start = performance.now();
  cluster.seek(599);
  const took = performance.now() - start;
  console.log(`ten minutes replayed in ${took.toFixed(0)} ms`);
  // Far more than it should take, so that a busy computer doesn't fail this.
  assert.ok(took < 1000, `${took} ms`);
});
