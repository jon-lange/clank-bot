# StackChan as a body for Clank

**Not finished, and never tried on a robot.** This is the software for the robot itself. Clank does the thinking on your
computer. It compiles, and its rules are tested on a computer. Nobody has heard, seen or touched it on a StackChan yet.

## Where it comes from

It starts from [my-botstack](https://github.com/fredericalix/my-botstack) by **Frédéric Alix**, copied from commit
[`074a452`](https://github.com/fredericalix/my-botstack/tree/074a4523df41a2c0b0d44f1c3de762f8e545e397) under the
[MIT license](LICENSE). The face in it comes from bloub by Jérémy Perret; see [the notices](THIRD_PARTY_NOTICES.md).

The first commit here holds his files unchanged. Clank's changes come after it, so the history shows who wrote what.

Left out: his server, the camera, the head motors, updates over Wi-Fi, the second board, his tools and his documentation.

Two sound libraries from Espressif are downloaded when you build. They may be used only on Espressif chips.

## What it is meant to do

- **Touch to talk.** The microphone chip is switched off until someone touches the screen or the head, and again after
  that one talk. Your computer can't switch it on by itself.
- **Only your own computer.** The sound is encrypted. The body trusts one certificate, made by your Clank.
- **No camera.** There is no code for it in the firmware, and the build fails if there is.
- **The motors stay off.** At every start it takes their power away, because M5Stack's software may have left it on.
- **When the link is lost** it closes the microphone, says so, and keeps trying.

[PROTOCOL.md](PROTOCOL.md) has every message, and the pairing file.

## Build it

You need Docker. The first build needs about 13 GB of disk space.

```bash
./build.sh
```

The result is `build/clank-stackchan.bin`. It contains no key, address or password.

## Put it on a robot

**No one has done this yet.** First set up Wi-Fi with M5Stack's own app, because the body uses the Wi-Fi saved there. Then
save a copy of the whole robot. It contains your Wi-Fi password, so keep it private.

```bash
esptool --chip esp32s3 --port <port> read-flash 0 0x1000000 robot-backup.bin
./flash.sh clank <port>
./flash.sh pair <port> <pairing file>
```

M5Stack's software stays in the first slot. `flash.sh` reads the robot first, and writes nothing if anything is
different from what it knows. To go back, hold the screen for 3 seconds, or run `./flash.sh stackchan <port>`. An update
from M5Stack's app may replace Clank's body.

## Test it without a robot

```bash
./test.sh
./talk.sh
```

The first tests the rules by themselves. The second runs this body's own link code in Docker and lets it talk to
[Clank](../../docs/stackchan.md): encryption, keys, touches, sound packets and the face. Microphone, speaker, screen and
Wi-Fi are pretend ones.
