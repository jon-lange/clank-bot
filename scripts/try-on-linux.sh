#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[ "$(uname -s)" = Linux ] || { echo "This needs Linux."; exit 1; }
for tool in Xvfb import pulseaudio pactl paplay espeak-ng; do
  command -v "$tool" >/dev/null || { echo "Install these first: xvfb imagemagick pulseaudio pulseaudio-utils libasound2-plugins espeak-ng"; exit 1; }
done
room="$(mktemp -d)"
step() { printf '\n== %s\n' "$*"; }
fail() { echo "FAILED: $*"; tail -n 20 "$room"/*.log; exit 1; }
within() { local tries="$1"; shift; for _ in $(seq "$tries"); do "$@" >/dev/null 2>&1 && return; sleep 1; done; return 1; }
trap 'kill $(jobs -p) 2>/dev/null || true; wait; rm -rf "$room"' EXIT

cargo build --quiet --bin clank
program="$(cargo metadata --format-version 1 --no-deps | sed 's/.*"target_directory":"\([^"]*\)".*/\1/')/debug/clank"
cp -r characters skills "$room/"
cp .env.example "$room/.env"
printf 'pcm.!default { type pulse }\nctl.!default { type pulse }\n' >"$room/.asoundrc"
export HOME="$room" CLANK_HOME="$room" CLANK_PORT=8965 CLANK_LINK_PORT=8966
export XDG_RUNTIME_DIR="$room/run" PULSE_SERVER="unix:$room/run/pulse/native"
unset CLANK_ROBOT WAYLAND_DISPLAY
mkdir -m 700 "$XDG_RUNTIME_DIR"

step "Give him a pretend screen, microphone and speaker"
Xvfb -displayfd 3 -screen 0 720x720x24 3>"$room/display" 2>"$room/screen.log" &
within 10 test -s "$room/display" || fail "there is no pretend screen"
DISPLAY=":$(cat "$room/display")"
export DISPLAY
pulseaudio --daemonize=no --exit-idle-time=-1 -n -L "module-native-protocol-unix" \
  -L "module-null-sink sink_name=room" -L "module-null-sink sink_name=speaker" 2>"$room/sound.log" &
within 10 pactl set-default-source room.monitor || fail "there is no pretend sound"
pactl set-default-sink speaker

step "Start him with a new settings file"
"$program" --screen >"$room/clank.log" 2>&1 &
clank=$!
within 30 "$program" notify "Upright" "Hello from Linux" || fail "Clank did not start"
green_at() { import -window root "$room/face.png" && [ "$(convert "$room/face.png" -format "%[fx:p{$1,$1}.g>0.5&&p{$1,$1}.r<0.6]" info:)" = 1 ]; }
camera_off() {
  ! grep Watching "$room/clank.log" || fail "he tried to use the camera"
  ! ls -l "/proc/$clank/fd" | grep /dev/video || fail "the camera is on"
}
shown() { green_at 70 || green_at 650; }
within 60 shown || echo "His card is not on the screen."
camera_off
green_at 70 || fail "his face is not the right way up"

step "Say his name and wait for his answer"
espeak-ng -v en-us -s 140 -g 5 -w "$room/words.wav" "Hey Clank, what is the time?"
answered() { paplay -d room "$room/words.wav"; within 20 grep -q "answered and spoken" "$room/clank.log"; }
within 5 answered || fail "he did not answer"
camera_off
! grep "Speaking failed" "$room/clank.log" || fail "his voice had trouble"
step "Everything worked"
