#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"

if ! command -v cargo >/dev/null 2>&1; then
  echo "Error: Rust (cargo) not found. Install from https://rustup.rs/" >&2
  exit 1
fi

if ! command -v wasm-bindgen >/dev/null 2>&1; then
  echo "Error: wasm-bindgen CLI not found." >&2
  echo "Install it with: cargo install wasm-bindgen-cli --version 0.2.130 --locked" >&2
  exit 1
fi

if command -v rustup >/dev/null 2>&1; then
  if ! rustup target list --installed | grep -qx "wasm32-unknown-unknown"; then
    echo "Adding wasm32-unknown-unknown Rust target..."
    rustup target add wasm32-unknown-unknown
  fi
fi

echo "Building Teslatron (Rust -> WebAssembly)..."
cargo build --target wasm32-unknown-unknown --release

echo "Generating wasm-bindgen web bindings in ./pkg..."
wasm-bindgen \
  --target web \
  --out-dir pkg \
  --no-typescript \
  target/wasm32-unknown-unknown/release/teslatron.wasm

echo "Done! Output written to ./pkg/teslatron_bg.wasm"
