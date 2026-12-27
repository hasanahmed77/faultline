#!/usr/bin/env bash
# Compiles the web crate to WebAssembly, and writes the JavaScript that loads it to web/src/wasm.
#
# The wasm-bindgen tool must have exactly the same version as the wasm-bindgen crate. The first time, or
# after the crate was updated, this installs the right one in target/tools, which takes a few minutes.

set -euo pipefail
cd "$(dirname "$0")/.."

version=$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/[^0-9.]/, ""); print }' Cargo.lock)
tool=target/tools/bin/wasm-bindgen
if [[ $("$tool" --version 2>/dev/null || true) != "wasm-bindgen $version" ]]; then
  cargo install wasm-bindgen-cli --version "$version" --locked --root target/tools
fi

cargo build --package faultline-web --release --locked --target wasm32-unknown-unknown
"$tool" --target web --out-dir web/src/wasm target/wasm32-unknown-unknown/release/faultline_web.wasm
