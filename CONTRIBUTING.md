# Helping out

You don't need to have built one. Useful right now:

- **Build it and tell us what was wrong.** A photo and a measurement beat a long description.
- **Share a character.** One file in `characters/`. Give it a name of your own, not one from a film or a real person.
- **Share a skill.** One folder in `skills/`, with a `SKILL.md`. [How to write one](docs/skills.md).
- **Share a body.** Any shape is welcome. Keep the screen, the camera and the motor limits working, and say what you printed
  it with.
- **Fix something.** The rules are short and in [AGENTS.md](AGENTS.md). Run `scripts/check.sh` before you send it.

## Find your way

| Folder | What is in it |
|---|---|
| `characters` | Personalities, one file each |
| `skills` | What he can be taught, one folder each |
| `crates/clank` | The robot's software, one folder per feature |
| `crates/clank-motion` | How the head moves and where it must stop, shared with the motor board |
| `firmware` | The motor board's program, and an emulated chip to test it on |
| `hardware` | Parts, wiring, 3D model and print files |
| `hardware/soundboard` | The sound board you build yourself: guide, holder and its program |
| `deploy` | Setup for the Raspberry Pi |
| `docs` | How to use him, set him up and fix him |

## Test it

| Test | What it proves |
|---|---|
| `scripts/check.sh` | Every part by itself, and whole talks with a pretend Bot and a pretend StackChan. Needs CMake. Run it before each commit |
| `scripts/try-on-linux.sh` | The finished program on a Linux PC, with a pretend screen, microphone and speaker. Linux only |
| `scripts/firmware-try.sh` | The motor board's program, in an emulated chip |
| `scripts/rehearse.sh` | The finished robot on a pretend Raspberry Pi: setup, start, screen, Bot, motors and button. Needs Docker or OrbStack |

## Before you send it

By sending something you agree that it is shared under the [Apache 2.0 license](LICENSE), software and hardware files alike.
Found a way to reach someone's camera, microphone or keys? Please use **Report a vulnerability** on the Security tab
instead of an issue.
