#!/bin/sh
# Builds the page into site/. See README.md.
set -e
cd "$(dirname "$0")"
cargo build --release --locked --target wasm32-unknown-unknown
# The names of functions are for debugging, and were about a quarter of the file.
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section --out-dir site/pkg target/wasm32-unknown-unknown/release/math_bridge_web.wasm
