# A StackChan as his body

**New, and never tried on a robot.** So far only a pretend body on the same computer has talked to this. The software
for the robot itself is a separate piece of work.

Clank keeps running on your computer. A small [StackChan](https://github.com/m5stack/StackChan) becomes his face,
microphone and speaker.

## What it does

- You touch the body and talk. Touch it while he speaks and he stops.
- The microphone is open only while he listens, in a talk that a touch on the body started. He doesn't listen for
  "Hey Clank" here, so only a touch interrupts him.
- He never uses your computer's own microphone, speaker or camera in this mode. If the body is away, he waits for it.
- There is no camera and nothing moves. If he knows your face from another body, he can't recognize you here, and
  treats everyone as a stranger.

## Set it up

You need [CMake](https://cmake.org/download/) to build the sound format the body uses. In Clank's folder:

```bash
cargo build --release --features stackchan
target/release/clank stackchan pair desk
```

The second command writes a small file and shows where it is. It holds the address, the body's secret key and Clank's
certificate. It goes to the body over the USB cable. Give it to nobody else.

Then add this to `.env` and start him as usual:

```bash
CLANK_STACKCHAN=on
```

To lock a body out, also while it is connected: `clank stackchan cancel desk`. `clank stackchan` lists the bodies.
Pairing a body again gives it a new key, and the old one stops working.

If your computer gets another address on your network, pair the body again. `CLANK_STACKCHAN_PORT` changes the port,
which is 8769. One body can be connected at a time.

## How the two talk

This is `botstack/v1` from my-botstack: a WebSocket at `/botstack/v1`, short JSON messages, and Opus sound in packets
of 60 ms, 16 kHz to Clank and 24 kHz back. Clank changed these things:

- **Encryption.** The link is always TLS. The body trusts only the one certificate that Clank made, for the fixed name
  `clank.local-body`. The address isn't checked, because it can change.
- **Keys.** Each body has its own random key of 32 bytes, sent as `Authorization: Bearer KEY`. A wrong or cancelled key
  gets 401. A second body gets 409. If the same body connects again, the new link replaces the old one.
- **The pairing file.** Line 1 is `clank-body 1`, line 2 the address, line 3 the key, and the certificate follows. It
  must stay under 4096 bytes.
- **The microphone.** After `{"type":"talk","action":"start"}`, Clank answers with
  `{"type":"state","value":"listening","mic":true}`. The body ignores `mic` outside a talk it asked for. Clank drops
  sound that comes while `mic` is false.
- **The face.** `{"type":"mood","value":"happy"}` uses Clank's own mood names. `{"type":"caption","text":"..."}` has up
  to 300 letters. `{"type":"sign","value":"listening"}` can also be `muted` or `none`. The body shows by itself that the
  link is lost.
- **Limits.** A message over 4096 bytes ends the link. So do 20 seconds of silence, so the body should ping more often.
  Unknown messages are ignored.

A lost link ends the talk, and the body has to be touched again. Timers and messages can't be heard while it is away.

## Try it without a robot

With Clank running in this mode, this plays a recorded question as if you had touched the body and talked:

```bash
cargo run --release --features stackchan --example pretend_body -- 127.0.0.1:8769 PAIRING-FILE answer.pcm question.wav
```

## Credit

The link and the sound shaping come from [my-botstack](https://github.com/fredericalix/my-botstack) by **Frédéric
Alix**, under the MIT license. His sound code is in [`vendor/botstack-audio`](../vendor/botstack-audio/README.md), and
the pretend body is modeled on his `fake_robot.rs`.
