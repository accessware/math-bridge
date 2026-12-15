#!/bin/sh
# Builds the library, writes its Swift with UniFFI, and compiles and runs
# main.swift with it. Needs macOS (or Linux with Swift) and Rust.
set -e
cd "$(dirname "$0")/.."
cargo build --release --locked -p math-bridge-uniffi
case "$(uname)" in
	Darwin) library=libmathbridge_uniffi.dylib ;;
	*) library=libmathbridge_uniffi.so ;;
esac
out=target/swift
rm -rf "$out" && mkdir -p "$out"
cargo run --release --locked -p uniffi-bindgen -- generate --library "target/release/$library" \
	--language swift --no-format --out-dir "$out"
# Link the static library, so that the test needs nothing at run time.
swiftc -O -module-name MathBridgeTest -I "$out" -Xcc "-fmodule-map-file=$out/MathBridgeFFI.modulemap" \
	"$out/MathBridge.swift" swift/main.swift target/release/libmathbridge_uniffi.a -o "$out/test"
"$out/test"
