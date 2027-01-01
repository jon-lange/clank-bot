#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
here="$(rustc -vV | sed -n 's/^host: //p')"
cargo fmt --check
cargo clippy --release --quiet -- -D warnings
cargo test --lib --target "$here" --quiet
