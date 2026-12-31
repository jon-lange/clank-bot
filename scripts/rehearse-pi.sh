#!/usr/bin/env bash
set -euo pipefail
[ -e /.dockerenv ] && [ "$(uname -m)" = aarch64 ] || { echo "Run scripts/rehearse.sh instead. It starts this in a throwaway container."; exit 1; }
step() { printf '\n== %s\n' "$*"; }
fail() { echo "FAILED: $*"; tail -n 20 /tmp/*.log 2>/dev/null || true; exit 1; }
within() { local tries="$1"; shift; for _ in $(seq "$tries"); do "$@" >/dev/null 2>&1 && return; sleep 1; done; return 1; }

if [ "$(id -u)" = 0 ]; then
  step "Make a stand-in Raspberry Pi with the real Raspberry Pi packages"
  export DEBIAN_FRONTEND=noninteractive
  apt-get update -qq
  apt-get install -y -qq --no-install-recommends ca-certificates curl sudo git grim imagemagick nodejs procps socat >/dev/null
  pool=https://archive.raspberrypi.com/debian
  curl --retry 5 --retry-delay 5 -fsSLo /tmp/keyring.deb "$pool/pool/main/r/raspberrypi-archive-keyring/raspberrypi-archive-keyring_2025.1+rpt1_all.deb"
  apt-get install -y -qq /tmp/keyring.deb >/dev/null
  key="$(dpkg -L raspberrypi-archive-keyring | grep -E '\.(gpg|pgp)$' | head -n 1)"
  echo "deb [signed-by=$key] $pool trixie main" >/etc/apt/sources.list.d/raspi.list
  mkdir -p /boot/firmware
  printf '[all]\ndtparam=audio=on\n' >/boot/firmware/config.txt
  for tool in raspi-config systemctl; do
    printf '#!/bin/sh\necho "%s $*" >>/tmp/asked.txt\n' "$tool" >"/usr/local/bin/$tool"
    chmod +x "/usr/local/bin/$tool"
  done
  groupadd -f render
  groupadd -f input
  useradd -m -s /bin/bash clank
  echo 'clank ALL=(ALL) NOPASSWD:ALL' >/etc/sudoers.d/clank
  install -m 666 /dev/null /tmp/asked.txt
  mkdir -p /home/clank/clank
  tar -C /source --exclude ./target --exclude ./firmware/target --exclude ./data --exclude ./.env -cf - . |
    tar -C /home/clank/clank -xf -
  chown -R clank: /home/clank
  exec sudo -u clank -H env CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}" bash /home/clank/clank/scripts/rehearse-pi.sh
fi

cd /home/clank/clank
step "Run the real setup"
deploy/setup.sh >/tmp/setup.log 2>&1 || fail "the setup stopped"
step "Run it again, as people do"
deploy/setup.sh >/tmp/again.log 2>&1 || fail "a second setup stopped"
[ "$(grep -c hyperpixel4sq /boot/firmware/config.txt)" = 1 ] || fail "the screen must be set exactly once"
grep -q 'dtparam=audio=on' /boot/firmware/config.txt.before-clank || fail "the old settings were not kept"
[ "$(stat -c %a .env)" = 600 ] || fail "others can read .env"
sudo -n -l | grep -q "systemctl poweroff" || fail "he could not turn himself off"
cp .env /tmp/good.env
echo 'export CLANK_WAKE=on' >>.env
! deploy/setup.sh >/tmp/wrong.log 2>&1 || fail "the setup said nothing about a mistake in .env"
grep -q "Line $(wc -l <.env) of .env" /tmp/wrong.log || fail "the mistake in .env was not named"
cp /tmp/good.env .env
service=/etc/systemd/system/clank.service
! grep -q 'CLANK_' "$service" || fail "the service still has blanks in it"
pointer="$(sed -n 's/^Environment=XCURSOR_PATH=//p' "$service")"
[ -s "$pointer/default/cursors/left_ptr" ] || fail "a mouse pointer would sit on his face"
grep -q 'systemctl enable clank.service' /tmp/asked.txt || fail "Clank would not start with the Pi"

step "Start him the way the Pi does"
sed -i 's/^CLANK_AI=.*/CLANK_AI=demo/' .env
export CLANK_ROBOT=on
export XDG_RUNTIME_DIR=/tmp/run WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
mkdir -p -m 700 "$XDG_RUNTIME_DIR"
start="$(sed -n 's/^ExecStart=//p' "$service")"
$start >/tmp/clank.log 2>&1 &
cage=$!
within 30 target/release/clank notify "Rehearsal" "Hello from the pretend Pi." || fail "Clank did not start"
picture() { WAYLAND_DISPLAY=wayland-0 grim "$1"; }
sleep 2
picture /tmp/card.png || fail "there is no picture"
[ "$(stat -c %s /tmp/card.png)" -gt 8000 ] || fail "the screen is empty"
upside_down() {
  picture /tmp/turned.png
  [ "$(convert /tmp/turned.png -format '%[fx:p{930,650}.intensity>0.3&&p{350,70}.intensity<0.2]' info:)" = 1 ]
}
within 60 upside_down || fail "his face must be upside down, like his screen"
step "Send a job to a pretend Bot and get its answer back"
"$HOME/.cargo/bin/cargo" build --release --example pretend_bot >/tmp/build.log 2>&1 || fail "the pretend Bot did not build"
printf 'GROK_BOT_STAFF_URL=http://127.0.0.1:9767/routine\nGROK_BOT_STAFF_KEY=pretend\n' >>.env
sleep infinity | target/release/examples/pretend_bot 9767 http://127.0.0.1:8766 data/link-key.txt >/tmp/bot.log 2>&1 &
sleep 1
timeout 30 target/release/clank bots try staff | tee /tmp/job.txt
grep -q 'It works. The Bot said: Hello from your pretend Bot.' /tmp/job.txt || fail "the answer never came back"
sleep 3
picture /tmp/answer.png
cmp -s /tmp/card.png /tmp/answer.png && fail "the answer is not on the screen"

step "Move the head: the real program, the real motor program, an emulated chip"
board="node firmware/emulator/live.mjs firmware/clank-motors.uf2 firmware/emulator/node_modules/boot.ts /tmp/moved.json"
socat PTY,link=/tmp/motors,raw,echo=0,wait-slave EXEC:"$board" 2>/tmp/board.log &
sleep 2
(sleep 6; pkill -USR1 -x node) &
CLANK_MOTORS_PORT=/tmp/motors timeout 40 target/release/clank motors try | tee /tmp/motors.txt
cat /tmp/moved.json; echo
node -e '
  const { pan, tilt } = JSON.parse(require("fs").readFileSync("/tmp/moved.json"));
  const near = (got, wanted) => Math.abs(got - wanted) <= 12;
  if (!near(pan[0], 1222) || !near(pan[1], 1778) || !near(tilt[0], 1433) || !near(tilt[1], 1611)) process.exit(1);
' || fail "the motors did not go where they were told"
grep -q 'button: tap' /tmp/motors.txt || fail "the button was not heard"

step "Test his parts, with none connected"
target/release/clank check >/tmp/check.txt 2>&1 || fail "the check itself broke"
cat /tmp/check.txt
grep -q '^PROBLEM  Motors: No motor board' /tmp/check.txt || fail "a missing motor board was not explained"
grep -q "^PROBLEM  Speaker: I can't find a working speaker" /tmp/check.txt || fail "a missing speaker was not explained"
grep -q "can't show phone notifications" /tmp/clank.log || fail "missing Bluetooth was not explained"
! target/release/clank phone >/tmp/phone.txt 2>&1 || fail "it paired a phone without Bluetooth"
grep -q 'needs a Raspberry Pi with Bluetooth on' /tmp/phone.txt || fail "pairing without Bluetooth was not explained"
! grep -qi 'panicked' /tmp/check.txt /tmp/clank.log || fail "something crashed"
step "Stop him the way the Pi does"
kill "$cage"
gone() { ! pgrep -x clank; }
within 10 gone || fail "Clank kept running"
[ ! -d /out ] || sudo cp /tmp/card.png /tmp/answer.png /out/
step "Everything worked"
