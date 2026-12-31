#!/usr/bin/env bash
set -euo pipefail
cd /w
set +u
. "$IDF_PATH/export.sh" >/dev/null
set -u
cp dependencies.lock /tmp/lock
[ -f sdkconfig ] && [ sdkconfig -nt sdkconfig.defaults ] || idf.py set-target esp32s3
ninja -C build -j "${JOBS:-3}" all
idf.py size
./check-binary.sh build/clank-stackchan.elf
cmp dependencies.lock /tmp/lock || { echo "The library versions changed; compare dependencies.lock." >&2 && exit 1; }
