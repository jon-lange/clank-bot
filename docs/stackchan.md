# A StackChan as his body

**New, and never tried on a robot.** The [software for the robot](../bodies/stackchan/README.md) and Clank talk to each
other on a computer. Nobody has heard, seen or touched it on a StackChan yet.

Clank keeps running on your computer. A small [StackChan](https://github.com/m5stack/StackChan) becomes his face,
microphone and speaker.

## What it does

- You touch the body and talk. Touch it while he speaks and he stops. Touch it while he listens and he stops too, without
  an answer. If you had already paused, your first words may be on their way to the AI.
- Petting his head or a double tap is one touch. To stop him from listening, lift your finger for half a second first.
- The microphone is open only while he listens, in a talk that a touch on the body started. He doesn't listen for
  "Hey Clank" here, so only a touch interrupts him.
- The body also closes the microphone by itself, even if your computer hangs or asks for more: after it was open for a
  minute without him speaking, and an hour after your last touch in any case. Then only a new touch opens it. He listens
  for 20 seconds at most, so you never notice this in a normal talk.
- He never uses your computer's own microphone, speaker or camera in this mode. If the body is away, he waits for it.
- There is no camera and nothing moves. If he knows your face from another body, he can't recognize you here, and
  treats everyone as a stranger.
- The body shows what he sends, such as **Words to Grok**, at the top of its screen.
- To switch him off, press Control-C where he runs. There is no mute button here: holding a finger on the screen does nothing, and between
  talks nothing listens. His face on a phone is off in this mode.

## Set it up

You need [CMake](https://cmake.org/download/) to build the sound format the body uses. In Clank's folder:

```bash
cargo build --release --features stackchan
target/release/clank stackchan pair desk
```

The second command writes a small file and shows where it is. It holds the address, the body's secret key and Clank's
certificate. [`flash.sh pair`](../bodies/stackchan/README.md#put-it-on-a-robot) copies it to the body over the USB cable.
Give it to nobody else.

Then write this in `.env`, in place of `CLANK_STACKCHAN=off` if that is there, and start him as usual:

```bash
CLANK_STACKCHAN=on
```

If `.env` can't be read, a Clank setting in it is misspelled, or a later line switches the StackChan off again, he
doesn't start and your computer's own microphone stays closed. He names the line, if it is one.

A Mac that goes to sleep takes him along. To keep it awake, start him with `caffeinate -i target/release/clank`.

To lock a body out, also while it is connected: `clank stackchan cancel desk`. `clank stackchan` lists the bodies.
Pairing a body again gives it a new key, and the old one stops working.

If your computer gets another address on your network, pair the body again. `CLANK_STACKCHAN_PORT` changes the port,
which is 8769. One body can be connected at a time. Someone on your Wi-Fi can keep the body out by opening many connections,
but can't hear or say anything.

## How the two talk

The link is always encrypted. The body trusts only the one certificate that Clank made, and Clank only a body whose key he
knows. [PROTOCOL.md](../bodies/stackchan/PROTOCOL.md) has every message and limit.

A lost link ends the talk, and the body has to be touched again. Timers and the last 20 messages wait while it is away, and
he says them when it is back. If the link breaks again while he says a message, it is only on the screen the
next time. An answer that was cut off is not said again: touch him and ask.

## Try it without a robot

With Clank running in this mode, this plays a recorded question as if you had touched the body and talked:

```bash
cargo run --release --features stackchan --example pretend_body -- 127.0.0.1:8769 PAIRING-FILE answer.pcm question.wav
```

## Credit

The link and the sound shaping come from [my-botstack](https://github.com/fredericalix/my-botstack) by **Frédéric
Alix**, under the MIT license. His sound code is in [`vendor/botstack-audio`](../vendor/botstack-audio/README.md), and
the pretend body is modeled on his `fake_robot.rs`. The robot's software starts from his too.
