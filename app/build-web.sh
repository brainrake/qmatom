#!/usr/bin/env bash
# Build the unified egui app for the browser: cargo -> wasm-bindgen -> app/pkg
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --target wasm32-unknown-unknown -p qmatom
wasm-bindgen --target web --no-typescript --out-dir app/pkg --out-name qmatom \
  target/wasm32-unknown-unknown/release/qmatom.wasm
echo "built app/pkg"
