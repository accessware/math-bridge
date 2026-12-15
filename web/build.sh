#!/bin/sh
# Builds the page into site/. See README.md.
set -e
cd "$(dirname "$0")"
cargo build --release --locked --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir site/pkg target/wasm32-unknown-unknown/release/math_bridge_web.wasm
