#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
folder="$PWD"
[ "$(id -u)" != 0 ] || { echo "Run this as your normal user, without sudo."; exit 1; }
[ "$(uname -m)" = aarch64 ] || { echo "This needs a Raspberry Pi with the 64-bit system."; exit 1; }

case "$folder" in *[!A-Za-z0-9/._-]*) echo "Move this folder to a place without spaces or signs in its name."; exit 1 ;; esac
[ ! -f .env ] || chmod 600 .env

sudo -v
while sleep 60; do sudo -n -v; done 2>/dev/null &
keep_sudo=$!
trap 'kill "$keep_sudo"' EXIT

sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  build-essential pkg-config libasound2-dev libudev-dev libssl-dev libdbus-1-dev bluez \
  libx11-6 libxcursor1 xwayland cage rpicam-apps-lite alsa-utils espeak-ng curl ca-certificates

settings=/boot/firmware/config.txt
screen=dtoverlay=vc4-kms-dpi-hyperpixel4sq
if ! grep -qx "$screen" "$settings"; then
  sudo cp "$settings" "$settings.before-clank"
  sudo raspi-config nonint do_i2c 1
  sudo raspi-config nonint do_spi 1
  printf '\n[all]\n%s\n' "$screen" | sudo tee -a "$settings" >/dev/null
fi

usb_card() {
  for card in /proc/asound/card[0-9]*; do
    [ -f "$card/usbid" ] || continue
    compgen -G "$card/pcm*$1" >/dev/null && cat "$card/id" && return
  done
}
microphone="$(usb_card c || true)"
speaker="$(usb_card p || true)"
if [ -n "$microphone" ] && [ -n "$speaker" ]; then
  [ ! -f /etc/asound.conf ] || [ -f /etc/asound.conf.before-clank ] || sudo cp /etc/asound.conf /etc/asound.conf.before-clank
  printf 'pcm.!default {\n  type asym\n  playback.pcm "plughw:CARD=%s"\n  capture.pcm "plughw:CARD=%s"\n}\nctl.!default {\n  type hw\n  card %s\n}\n' \
    "$speaker" "$microphone" "$speaker" | sudo tee /etc/asound.conf >/dev/null
else
  echo "Clank needs a USB microphone and a USB speaker, or one USB sound board. Plug them in, then run this again."
fi
sudo usermod -aG audio,bluetooth,video,render,input,dialout "$USER"

may_turn_off="$(mktemp)"
printf '%s ALL=(root) NOPASSWD: /usr/bin/systemctl poweroff\n' "$USER" >"$may_turn_off"
sudo visudo -cqf "$may_turn_off"
sudo install -m 0440 "$may_turn_off" /etc/sudoers.d/clank-power-off
rm -f "$may_turn_off"

command -v cargo >/dev/null || [ -x "$HOME/.cargo/bin/cargo" ] ||
  curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
export PATH="$HOME/.cargo/bin:$PATH"
CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-3}" cargo build --release

[ -f .env ] || cp .env.example .env
chmod 600 .env
target/release/clank help >/dev/null
sed -e "s|CLANK_USER|$USER|" -e "s|CLANK_FOLDER|$folder|" deploy/clank.service | sudo tee /etc/systemd/system/clank.service >/dev/null
sudo systemctl daemon-reload
sudo systemctl enable clank.service
echo "Done. Put your keys in $folder/.env, then restart with: sudo reboot"
