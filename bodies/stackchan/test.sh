#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
made=$(mktemp -d)
trap 'rm -rf "$made"' EXIT
c++ -std=c++20 -Wall -Wextra -Werror -fsanitize=address,undefined -fno-sanitize-recover=all -Icomponents/botstack \
  -o "$made/host" tests/host.cpp components/botstack/net/{talk,pairing}.cpp components/botstack/audio/echo_delay.cpp \
  components/botstack/face/words.cpp
"$made/host" "$PWD"
python3 tests/test_robot.py
