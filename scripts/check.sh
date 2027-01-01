#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.local/bin:$PATH" CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-8}"
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --quiet -- -D warnings
cargo clippy --package clank --quiet -- -D warnings
cargo test --workspace --all-features --quiet
scripts/firmware-build.sh --current
bodies/stackchan/test.sh
hardware/soundboard/firmware/test.sh
cd firmware
cargo fmt --check
cargo clippy --release --quiet -- -D warnings
