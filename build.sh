#!/usr/bin/env bash
set -euo pipefail

echo "Building Teslatron (Rust -> WebAssembly)..."
cargo build --target wasm32-unknown-unknown --release

echo "Generating wasm-bindgen web bindings in ./pkg..."
wasm-bindgen \
  --target web \
  --out-dir pkg \
  --no-typescript \
  target/wasm32-unknown-unknown/release/teslatron.wasm

echo "Done! Output written to ./pkg/teslatron_bg.wasm"
