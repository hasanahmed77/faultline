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
  cluster.advance(5 * SECOND);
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
