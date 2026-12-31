#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
image=espressif/idf:v5.5.4@sha256:b9f2d6ea1c19e0c9f7959bdb74a9e3c775642f9d0f3b841937c5fa3363db892b
if [ "${1:-}" = body ]; then
  exec docker run --rm --interactive --name "clank-stackchan-talk-$$" --cap-drop ALL --volume "$PWD/build/talk:/w:ro" \
    --entrypoint /w/tests/talk/build/pretend-stackchan.elf "$image"
fi
mkdir -p build/talk
rsync -a --delete --exclude tests/talk/build --exclude tests/talk/managed_components --exclude tests/talk/sdkconfig \
  --exclude tests/talk/dependencies.lock components tests build/talk/
docker run --rm --name clank-stackchan-talk-build --cap-drop ALL --user "$(id -u):$(id -g)" --env HOME=/tmp \
  --volume "$PWD/build/talk:/w" --workdir /w/tests/talk "$image" bash -c '
    . "$IDF_PATH/export.sh" >/dev/null
    [ -f sdkconfig ] || idf.py --preview set-target linux
    idf.py build'
cargo test --package clank --features stackchan --lib real_body -- --ignored --test-threads 2
