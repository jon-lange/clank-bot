# StackChan as a body for Clank

**Not finished, and never tried on a robot.** This is the software for the robot itself. Clank does the thinking on your
computer. It compiles, and its rules are tested on a computer. Nobody has heard, seen or touched it on a StackChan yet.

## Where it comes from

It starts from [my-botstack](https://github.com/fredericalix/my-botstack) by **Frédéric Alix**, copied from commit
[`074a452`](https://github.com/fredericalix/my-botstack/tree/074a4523df41a2c0b0d44f1c3de762f8e545e397) under the
[MIT license](LICENSE). The face in it comes from bloub by Jérémy Perret; see [the notices](THIRD_PARTY_NOTICES.md).

The first commit here holds his files unchanged. Clank's changes come after it, so the history shows who wrote what.

What came from him stays under the MIT license. Clank's own files and changes are [Apache 2.0](../../LICENSE), like the rest
of Clank.

Left out: his server, the camera, the head motors, updates over Wi-Fi, the second board, his tools and his documentation.

Two sound libraries from Espressif are downloaded when you build. They may be used only on Espressif chips.

## What it is meant to do

- **Touch to talk.** The microphone chip is switched off until someone touches the screen or the head, and again after
  that one talk. Your computer can't switch it on by itself.
- **Only your own computer.** The sound is encrypted. The body trusts one certificate, made by your Clank.
- **No camera.** There is no code for it in the firmware, and the build fails if there is.
- **The motors stay off.** At every start it takes their power away, because M5Stack's software may have left it on.
  If the switch doesn't answer, the screen says **Motors may have power** and it keeps trying.
- **When the link is lost** it closes the microphone, says so, and keeps trying.

[PROTOCOL.md](PROTOCOL.md) has every message, and the pairing file.

## Build it

You need Docker. The first build needs about 13 GB of disk space.

```bash
./build.sh
```

The result is `build/clank-stackchan.bin`. It contains no key, address or password.

## Put it on a robot

**No one has done this yet.** First set up Wi-Fi with M5Stack's own app, because the body uses the Wi-Fi saved there. If the
app or the robot offers an update, say no: it can fill the slot that Clank needs, and then `flash.sh` refuses to write.

Save a copy of the whole robot and check it. It contains your Wi-Fi password, so keep it private. Then write Clank's body.

```bash
esptool --chip esp32s3 --port <port> --after no-reset read-flash 0 0x1000000 robot-backup.bin
esptool --chip esp32s3 --port <port> verify-flash 0 robot-backup.bin
./flash.sh clank <port>
./flash.sh pair <port> <pairing file>
```

M5Stack's software stays in the first slot. `flash.sh` reads the robot first, and writes nothing if anything is
different from what it knows. An update from M5Stack's app may replace Clank's body later.

**Leave the cable in after each `flash.sh`:** for ten seconds after **Not paired yet** appears, and for two minutes after
pairing. The robot keeps Clank's software only once its screen and sound have run, and after pairing also its first try at
Wi-Fi and your computer. No Wi-Fi or no computer is fine. Any restart before that brings M5Stack's software back, after
a crash but also after a pulled cable or a reset. Only an emulator has shown this so far.

Is M5Stack's face back? If you pulled the cable or pressed reset, run the same `flash.sh` command again and wait. If you
did neither, Clank's software crashed: leave M5Stack's on, and [tell us](https://github.com/jon-lange/clank-bot/issues).

To go back to M5Stack's software yourself, run `./flash.sh stackchan <port>`. To put the full copy back, over everything on
the robot:

```bash
esptool --chip esp32s3 --port <port> write-flash 0 robot-backup.bin
```

## Test it without a robot

```bash
./test.sh
./talk.sh
```

The first tests the rules by themselves. The second runs this body's own link code in Docker and lets it talk to
[Clank](../../docs/stackchan.md): encryption, keys, touches, sound packets and the face. Microphone, speaker, screen and
Wi-Fi are pretend ones.
