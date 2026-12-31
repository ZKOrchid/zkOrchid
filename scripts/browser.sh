#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="${CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS:-} --remap-path-prefix=$HOME=/build"
cargo build --lib --target wasm32-unknown-unknown --release --locked
wasm-bindgen --target web --out-dir web/runtime target/wasm32-unknown-unknown/release/zkorchid.wasm
