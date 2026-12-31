#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
usage="usage: flash.sh clank <port> | flash.sh pair <port> <pairing file> | flash.sh stackchan <port>"
mode="${1:-}" port="${2:-}" file="${3:-}"
case "$mode:$#" in
  clank:2 | stackchan:2 | pair:3) ;;
  *) echo "$usage" >&2 && exit 2 ;;
esac
command -v esptool >/dev/null || { echo "esptool is missing. Install it from https://docs.espressif.com/projects/esptool" >&2 && exit 1; }
umask 077
made=$(mktemp -d)
trap 'rm -rf "$made"' EXIT
robot() { esptool --chip esp32s3 --port "$port" --before default-reset "$@"; }
image=build/clank-stackchan.bin
case "$mode" in
  clank)
    python3 robot.py image "$image"
    python3 robot.py start 1 "$made/start"
    ;;
  pair)
    python3 robot.py pairing "$file" "$made/pairing"
    python3 robot.py start 1 "$made/start"
    ;;
  stackchan) python3 robot.py start 0 "$made/start" ;;
esac
robot --after no-reset read-flash 0x8000 0xc00 "$made/table"
robot --after no-reset read-flash 0x20000 0x120 "$made/first"
robot --after no-reset read-flash 0x510000 0x120 "$made/second"
python3 robot.py robot "$made/table" "$made/first" "$made/second" "$mode"
case "$mode" in
  clank)
    robot --after no-reset write-flash 0x510000 "$image"
    robot --after hard-reset write-flash 0xd000 "$made/start"
    ;;
  pair)
    robot --after no-reset write-flash 0x9ff000 "$made/pairing"
    robot --after hard-reset write-flash 0xd000 "$made/start"
    ;;
  stackchan) robot --after hard-reset write-flash 0xd000 "$made/start" ;;
esac
