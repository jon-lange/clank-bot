#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
here="$(rustc -vV | sed -n 's/^host: //p')"
cargo test --lib --target "$here" --quiet
cargo build --release --quiet
for name in clank-sound clank-sound-check; do
  cargo run --quiet --example uf2 --target "$here" -- "target/thumbv8m.main-none-eabihf/release/$name" "$name.uf2"
done
