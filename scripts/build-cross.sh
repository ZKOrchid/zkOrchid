#!/bin/sh
# Run with the relevant Rust targets and platform linkers configured.
set -eu
cd "$(dirname "$0")/.."
sh scripts/browser.sh
remap="--remap-path-prefix=$HOME=/build"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="${CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS:-} $remap"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_RUSTFLAGS="${CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_RUSTFLAGS:-} $remap"
RUSTFLAGS="${RUSTFLAGS:-} $remap" cargo build --locked --release --bin zkorchid
cargo build --locked --release --bin zkorchid --target x86_64-unknown-linux-musl
cargo build --locked --release --bin zkorchid --target x86_64-pc-windows-gnullvm
