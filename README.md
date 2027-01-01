# Clank

**The AI desk robot you build yourself.** He talks, he sees, he remembers you, and he puts your Grok Bots to work.

<p align="center"><img src="hardware/pictures/demo-hello.gif" width="800" alt="Clank is asleep on a desk. Someone asks: Hey Clank, did you miss me? He opens his eyes and answers: Oh. You’re back. I barely noticed."></p>

**About $340 in electronics · a 3D printer and a soldering iron · 22 steps, each with a clip · free and open source**

[Meet him on your computer](#meet-him-on-your-mac-or-linux-pc) · [Build him](#build-your-own) · [Parts list](hardware/README.md#main-parts) · [Website](https://heyclank.dev) · [Get help](docs/help.md)

Say "Hey Clank" and he wakes up, turns to you and answers. He has opinions, and he shares them. Mention another
assistant and he takes it personally. The first time you meet, he introduces himself and shows you around.

The clips show the real design with his real screens, animated. The first real one is being built now.

## Meet him on your Mac or Linux PC

You can talk to him today, before you buy a single part. His face opens in a window, and he hears you through your
computer's microphone.

You need [Rust](https://rustup.rs). On Linux, first paste the line for your system:

| System | Paste this |
|---|---|
| **Ubuntu, Debian** | `sudo apt update && sudo apt install git curl build-essential nasm pkg-config libclang-dev libasound2-dev libudev-dev libdbus-1-dev libxcursor1 libasound2-plugins espeak-ng` |
| **Fedora** | `sudo dnf install git gcc-c++ nasm pkgconf clang-devel alsa-lib-devel systemd-devel dbus-devel libXcursor pipewire-alsa espeak-ng` |
| **Arch** | `sudo pacman -S --needed git base-devel nasm clang alsa-lib dbus libxcursor pipewire-alsa espeak-ng` |

```bash
git clone https://github.com/jon-lange/clank-bot && cd clank-bot
cp .env.example .env
```

Open `.env` in a text editor (`open -e .env` on a Mac, `nano .env` on Linux). Put in a key for Grok, ChatGPT or Claude and
save. Without one he runs as a demo: he hears you, but can't really answer. Then start him:

```bash
cargo run --release
```

Press the space bar to talk, or say "Hey Clank".

Linux is new. He was tried on Ubuntu, Fedora and Arch in containers, not yet on a real PC.
[Tell us how he does on yours](https://github.com/jon-lange/clank-bot/issues).

**Windows is newer still, and nobody has tried him on a real PC yet.** [Be the first](docs/windows.md).

## An old phone can be his face

No robot yet? Stand an old phone or tablet on your desk and his face moves in. Touch it to talk. He still hears and speaks
through your computer. [Set it up](docs/using.md#a-phone-as-his-face)

<p align="center"><img src="hardware/pictures/demo-phoneface.gif" width="480" alt="An old phone stands on a desk and shows Clank’s face. Someone asks: Is that my old phone? He answers: It was. Now it’s my face."></p>

## Talk to him like a person

Say his name once, then just carry on. Say it again to interrupt him, or hold up your palm and he hushes. Wave and he listens,
thumbs up means yes. Ask what's on your desk and he takes a look, or ask for a timer: those ring without internet too.
[Everything you can say](docs/using.md)

<p align="center"><img src="hardware/pictures/demo-talk.gif" width="480" alt="Clank is telling a story about a stapler. A palm goes up, and he stops in the middle of a sentence"></p>

Changed your mind? Hold up your palm while he is still thinking, and he drops the question and says nothing about it.
[All his gestures](docs/using.md#with-your-hands)

<p align="center"><img src="hardware/pictures/demo-changed-my-mind.gif" width="480" alt="Someone asks: Should I text my ex? Clank is still thinking when a palm goes up. He drops the question and goes quiet."></p>

## He knows who you are

Say "remember my face, I'm Sam" and from then on he greets you by name. In the morning you get the weather with it. What you
tell him stays, and strangers learn nothing about you. Ask "what do you remember?" to see his notes and correct them. He keeps
numbers that describe your face, never a picture.
[How that works](docs/privacy.md)

<p align="center"><img src="hardware/pictures/demo-knows-you.gif" width="480" alt="Sam sits down. Clank turns, smiles and says: Sam. You’re up. I’ve been ready for hours. It’s 12 degrees with rain. Take an umbrella."></p>

## He shows what he sends

His screen names each thing of yours as he sends it, such as **Words to Grok** or **Photo to Grok**. Ask "what have you sent
today?" or run `target/release/clank sent` for the list, which never holds what was in it.
[See it yourself](docs/privacy.md#see-it-yourself)

<p align="center"><img src="hardware/pictures/demo-sent.gif" width="480" alt="Someone asks: Is cereal a soup? While Clank thinks, the bottom of his screen says Words to Grok. Only if you hate soup, he answers. Then someone asks what he has sent today. Over the internet today: words to Grok once, voice text to xAI once."></p>

## He puts your Grok Bots to work

"Have my chief of staff book a dentist." He passes the job on, squints and reads along while they work, and tells you when
the answer comes. Or say "put me through to my chief of staff" and talk to your Bot yourself. Everyone at home can have
their own. [Connect a Bot](docs/grok-bots.md)

<p align="center"><img src="hardware/pictures/demo-grok-bots.gif" width="480" alt="Someone asks for a dentist. Passing it on, says Clank. He squints and reads while his chief of staff works, then shows the answer: Dentist booked. Tuesday at 10."></p>

## He takes your feature requests

Do you write code? Say "I have a feature request." He asks what it should do, reads it back, and after your yes he hands it
to your coding agent. Later he tells you what came of it. The work waits on a branch of its own, and nothing is merged.
[Connect your coding agent](docs/coding-agent.md)

<p align="center"><img src="hardware/pictures/demo-feature.gif" width="480" alt="Someone has a feature request. What should it do? asks Clank. The website needs a dark mode. He reads it back, hears yes and says: Sent. Later he shows the answer: Your website has a dark mode now."></p>

## He helps when you're stuck

Say "I'm stuck" and he asks you one good question at a time, until you see the answer yourself. That is a skill: one text
file, which changes what he says, never what he does. Anyone can write one and share it. [Teach him a skill](docs/skills.md)

<p align="center"><img src="hardware/pictures/demo-stuck.gif" width="480" alt="Someone is stuck: it worked yesterday. Clank asks what changed since then. They moved the cable. Quack, he says. It’s the cable."></p>

## He keeps an eye on things

"Watch my print." He tells you when it's done, or when it turns to spaghetti. "Where did I leave my phone?" He says where he
last saw it, and when.
[What he recognizes](docs/using.md#what-he-can-and-cant-recognize)

<p align="center"><img src="hardware/pictures/demo-print.gif" width="480" alt="A 3D print in front of Clank turns into a tangle a few minutes later, and he says: Your print looks like spaghetti. Go look."></p>

## He shows your messages

What arrives on your iPhone shows up on his face, and he keeps quiet about it. It comes over Bluetooth, with no app and no
cloud. [Connect your iPhone](docs/using.md#notifications)

<p align="center"><img src="hardware/pictures/demo-iphone.gif" width="480" alt="An iPhone lights up beside Clank, and the message appears on his face: Sam: Dinner at seven? I made too much lasagna."></p>

## He runs the lights, and your gadgets

"Turn the desk lamp off." He works through [Home Assistant](docs/smart-home.md), and with
[any gadget that has an MCP server](docs/gadgets.md). He touches only what you put on his list.

<p align="center"><img src="hardware/pictures/demo-lights.gif" width="480" alt="Someone asks for the desk lamp to go off. The room goes dark and Clank says: Darkness. My best side."></p>

## Two Clanks chat

Have two? Say "talk to Pip about coffee" and they chat aloud, four turns each. Say his name to end it sooner.
[Introduce them](docs/gadgets.md#another-clank)

<p align="center"><img src="hardware/pictures/demo-friends.gif" width="480" alt="Two Clanks talk about coffee. Hot brown water, says Clank, and they line up for it. Have you ever tried it? asks Pip. I have no mouth, Pip. Me neither! We should start a club."></p>

## Use the AI you like

Grok, ChatGPT, Claude, or one on your own computer. Say "switch to Claude" and he keeps his voice, his memories and his
attitude. [Settings](docs/using.md#settings)

<p align="center"><img src="hardware/pictures/demo-any-ai.gif" width="480" alt="Someone says: Switch to Claude. Clank smiles and answers: Switching. Still me."></p>

## Make him someone else

His personality is [one text file](docs/personality.md). Turn his humor up to 100, or write someone new. Milo, for one, is a
tutor who never just gives the answer.

<p align="center"><img src="hardware/pictures/demo-milo.gif" width="480" alt="Someone asks Milo what seven times eight is, and he asks a smaller question back: What is seven times seven? Then add one more seven."></p>

## He feels guilty when something breaks

When a part of him fails, his screen says which one, such as **Hearing failed**. He turns his eyes and his head away, peeks
back at you, and gets over it after a few seconds. [What he does on his own](docs/using.md#when-nobody-is-talking)

<p align="center"><img src="hardware/pictures/demo-guilty.gif" width="480" alt="Someone asks: Are you even listening? Something went wrong, says Clank. Please try again. His screen says Hearing failed. He turns his guilty eyes and his head away, peeks back once, and then turns back."></p>

## He hates being poked

Tap his face once and he listens. Keep poking and you get a look, then "Quit poking me", then a properly angry face. He
forgives you after a few seconds. [What else he does on his own](docs/using.md#when-nobody-is-talking)

<p align="center"><img src="hardware/pictures/demo-poked.gif" width="480" alt="Someone keeps tapping Clank’s screen. At the third poke he gives a look. At the fifth he says: Quit poking me. At the eighth his eyes turn angry: Stop. Poking. My. Face. Then he smiles a little and forgives."></p>

## He plays when you're away

Leave him alone and he looks around, nods off or plays Pong with his own eyes. Come back quietly and you may catch him. Or
say "flip a coin", and his eyes land heads or tails. [What he does when nobody is talking](docs/using.md#when-nobody-is-talking)

<p align="center"><img src="hardware/pictures/demo-pong.gif" width="480" alt="Left alone, Clank plays Pong with his eyes as the paddles. Someone comes back. He looks away, then smiles and says: There you are. I kept your desk alive."></p>

## Build your own

He is 124 mm wide and 215 mm tall. Printing him takes about 15 hours. The rest is wires, screws and a multimeter, and the
[build guide](hardware/build-guide/README.md) shows every step.

<p align="center"><img src="hardware/pictures/demo-parts.gif" width="480" alt="Clank comes apart into his 3D-printed parts and electronics, turns around with the main parts named, and goes back together"></p>

1. [Meet him on your computer](#meet-him-on-your-mac-or-linux-pc).
2. [Buy the parts](hardware/README.md#main-parts), and [try them on the table](hardware/README.md#try-it-on-the-table-first).
3. [Print](hardware/README.md#print) the small parts first, then the robot.
4. [Put him together](hardware/build-guide/README.md).

Press **Use this template** on GitHub if you want a copy of your own to change.

Building with a coding agent? Give it this:

> Read README.md, hardware/README.md and docs/setup.md. Then help me build Clank one step at a time. Stop at every
> measurement and wait for my answer. Never ask me to paste a key in the chat.

### Specs

| | Minimum: he talks and shows his face | Recommended: everything |
|---|---|---|
| **Computer** | Raspberry Pi 5, 2 GB | Raspberry Pi 5, 4 GB |
| **Cooling and power** | Active Cooler, 27 W supply | Same |
| **Memory card** | 32 GB | 64 GB |
| **Screen** | HyperPixel 4.0 Square Touch | Same |
| **Microphone and speaker** | Any USB ones | reSpeaker Lite and a small speaker, or [a sound board you build yourself](hardware/soundboard/README.md) (tested on the table) |
| **Camera** | None, but he can't see you | Camera Module 3 Wide |
| **Movement** | None | Two servos, a motor board and a 6 V supply |
| **Body** | None | 3D printed, about 350 g of PETG |
| **Internet** | Needed for the AI and his voice | Same |
| **Electronics cost** | About $225, plus a microphone and speaker | About $340 |

The memory card sizes and the numbers below are from his previous speech model.

Measured on a 4 GB Pi 5 with the camera, microphone and screen on, before the motors were connected:

| | Processor | Memory, whole system |
|---|---|---|
| **Waiting** | About 21% | 0.7 to 0.8 GB |
| **Turning speech into text**, about 0.4 seconds a sentence | Up to 90% | Up to 0.95 GB |

The 2 GB minimum is an estimate from these numbers. Nobody has tried 1 or 2 GB yet, and 1 GB would be tight. On an
emulated Pi 4 his software runs too. Expect a real one to be two to five times slower, and it doesn't fit the head.

## What stays on your desk

He hears his name and turns your speech into text on his own computer, so sound from your room never goes to an AI. Faces,
hands and things are recognized there too. Your words, with his memories, go to the AI you chose, and so does a photo when a
question needs one. His replies go to xAI or OpenAI to be spoken, unless you pick the computer's own voice. Hold his button and
the microphone and the watching go off. [What goes where](docs/privacy.md)

```mermaid
flowchart LR
    You([You]) <-->|voice, face, touch| Clank
    subgraph Clank [Clank, on a Raspberry Pi 5]
        Software[His name, your speech,<br/>memories and timers]
        Motors[Motor board]
        Software --> Motors
    end
    Clank <-->|words, and a photo when you ask| AI[Grok, ChatGPT, Claude<br/>or your own AI]
    Clank <-->|jobs and answers| Bots[Your Grok Bots]
    Clank <-->|only what you list| Gadgets[Your gadgets<br/>and other Clanks]
    Phone[Your iPhone] -->|notifications, over Bluetooth| Clank
```

He is one Rust program, plus a small one that keeps the motors within safe limits.

## Questions

**Can I use him without the body?** Yes. He runs on a Mac or a Linux PC, or on a bare Raspberry Pi with a screen, a microphone and a speaker.

**Do I need Grok?** No. One key for Grok, ChatGPT or Claude is enough, or your own AI server, such as Ollama. The Grok Bots
are extra.

**What does it cost to run?** The software is free. The maker of the AI you choose charges you for what you use.

**Does he run on the Pi or in the cloud?** Both. Hearing, faces and hands are handled on his own computer. Your
words go to the AI you chose, with his memories, and his replies go to xAI or OpenAI to be spoken.
[He shows what he sends](#he-shows-what-he-sends).

**Is he always listening?** Only for his name, on his own computer, and he forgets the sound after about a second.

**Can he drive around?** No. He turns and nods his head. [Wheels](https://github.com/jon-lange/clank-bot/issues/11) and
[arms](https://github.com/jon-lange/clank-bot/issues/12) are on the wish list.

## Powered by Clank

People give his software other bodies, and new characters move in.

- **[Wisp](https://github.com/JayGe/clank-bot-retro/tree/wisp-crt-retro)** by John ([@gi7ugv](https://x.com/gi7ugv)) lives in
  an old mini tube TV and gets its picture by radio. Wisp worries about being switched off, and hides from the TV licensing
  van. [Watch Wisp](https://x.com/gi7ugv/status/2138632991861838266)

<p align="center"><img src="hardware/pictures/powered-wisp.gif" width="480" alt="An old tube TV with two glowing eyes. Someone says: Quick, the TV licensing van is coming. Wisp answers: Oh no, hold that thought, John, and hides in the static. Later the eyes come back and ask: is it gone, then?"></p>
<p align="center"><sub>Filmed by John, on his real TV.</sub></p>

Made one? Keep your own name, call it "powered by Clank", and
[show us](https://github.com/jon-lange/clank-bot/issues). We'll add it here.

## Join in

You don't need to have built one. Write a character or a skill, design a body, or fix something that bothers you:
[start here](CONTRIBUTING.md). Building one? [Show us](https://github.com/jon-lange/clank-bot/issues), with a picture.

## Thanks

[GPTARS](https://github.com/poboisvert/GPTARS_Interstellar), and the
[TARS replica by Charles Diaz](https://www.hackster.io/charlesdiaz/how-to-build-your-own-replica-of-tars-from-interstellar-224833)
it grew from, are why this robot exists. Clank's design and software are his own.

The idea to let him use gadgets and chat with other Clanks came from Andrew Coon ([@BotsDreamToo](https://x.com/BotsDreamToo)).
He also found the bug where corrections got lost, and wrote the first version of forgetting a note.

More ideas came from X: dropping a question with a palm from [@Echo1111bBi](https://x.com/Echo1111bBi), showing what leaves
from [@zjeep02](https://x.com/zjeep02), and the head that turns away from [@dannyow](https://x.com/dannyow).

The unfinished software for a StackChan body starts from [my-botstack](https://github.com/fredericalix/my-botstack) by
Frédéric Alix.

## Support Clank

Clank is free and open source. The best ways to help are to star the repo, build your own, share photos of it, and
report anything that doesn't fit or work.

## Community-launched token
A community token was launched on pump.fun and creator fees were routed to this GitHub.
I did not create or launch it. I’ve claimed some fees and am using them for Clank development.
This is not an official token, I’m not promoting it, and this note is temporary while things settle.
The project is the open-source robot.
Contract (for reference only): 6jQc5gPrhEQwQFztyvhNMTdJABNmdzYVWu95cKaVpump

## License

[Apache 2.0](LICENSE). The name listener is from k2-fsa, the face finder is YuNet, the print watcher is from
[ha-print-failure-monitor](https://github.com/somus/ha-print-failure-monitor) and the font is Bricolage Grotesque;
their licenses are beside them in `crates/clank/assets`. Emoji come from Noto Emoji.
[TinyASR](https://github.com/dkaraush/tinyasr), Apache 2.0, turns speech into text. A trimmed copy is in `vendor/tinyasr`.
He downloads its model, and [Silero VAD](https://github.com/snakers4/silero-vad), MIT, which tells a voice from other sounds.
He also downloads SFace, two MediaPipe hand models and YOLOX from [OpenCV](https://huggingface.co/opencv), all Apache 2.0.
The [StackChan body](bodies/stackchan) and `vendor/botstack-audio` start from my-botstack by Frédéric Alix, and the body's face
from bloub by Jérémy Perret, both MIT.
