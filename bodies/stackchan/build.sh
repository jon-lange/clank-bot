#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
image=espressif/idf:v5.5.4@sha256:b9f2d6ea1c19e0c9f7959bdb74a9e3c775642f9d0f3b841937c5fa3363db892b
mkdir -p build/copy
rsync -a --delete --exclude build --exclude managed_components --exclude 'sdkconfig' --exclude 'sdkconfig.old' ./ build/copy/
docker run --rm --name "clank-stackchan-${CLANK_BUILD_NAME:-build}" --cap-drop ALL --user "$(id -u):$(id -g)" --env HOME=/tmp \
  --env JOBS="${JOBS:-3}" --volume "$PWD/build/copy:/w" "$image" bash /w/build-inside.sh
cp build/copy/build/clank-stackchan.bin build/clank-stackchan.bin
python3 robot.py image build/clank-stackchan.bin
