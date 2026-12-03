#!/usr/bin/env bash
# Build the wasm app: cargo (workspace) -> wasm-bindgen --target web -> ./pkg
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --target wasm32-unknown-unknown -p qmatom-web
wasm-bindgen --target web --no-typescript --out-dir web-rs/pkg --out-name qmatom \
  target/wasm32-unknown-unknown/release/qmatom_web.wasm
echo "built web-rs/pkg"
