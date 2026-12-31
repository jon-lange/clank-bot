# Clank on a Windows PC

**Nobody has tried him on a real PC yet.** The program was built for Windows on another computer, and parts of it were
tried in Wine, a program that imitates Windows. Something may go wrong.
Either way, [tell us](#tell-us-how-it-went).

You need:

- Windows 10 or 11, and a PC with an Intel or AMD processor
- a microphone and a speaker. A laptop has both. A webcam is optional
- the internet, about 20 GB of free space, and perhaps an hour, most of it waiting

You type nothing difficult. You copy each gray box below and paste it into a window called PowerShell.

## 1. Open PowerShell

Press the Windows key, type `powershell` and press **Enter**. A window opens with a line that ends in `>`. That is where you
paste. Copy a box, click in the window, press **Ctrl+V**, then **Enter**. When the line with `>` comes back, that step is
done. If Windows warns that you are pasting several lines, choose **Paste anyway**.

Don't choose "Run as administrator".

## 2. Install what builds him

Paste these three one at a time, and wait for each to finish. If Windows asks whether you agree, type `Y` and press
**Enter**. If it asks whether a program may make changes, choose **Yes**.

Git, which fetches Clank:

```powershell
winget install -e --id Git.Git
```

Microsoft's C++ build tools. This is the big one, a few gigabytes. A window shows how far it is:

```powershell
winget install -e --id Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

Rust, the language he is written in:

```powershell
winget install -e --id Rustlang.Rustup
```

If Windows asks to restart, do that. Otherwise **close PowerShell and open it again**, or it won't find what you just installed.

## 3. Get Clank

```powershell
cd $HOME
git clone https://github.com/jon-lange/clank-bot
cd clank-bot
```

He is now in the folder `clank-bot` inside your own user folder. Leave him there: Windows keeps other people's accounts on
the PC out of it.

## 4. Give him a key

Clank thinks with an AI you choose, and a key is how that AI knows you. You make one on its website, and its maker charges you for
what you use:

| AI | Where to make a key | The line it goes on |
|---|---|---|
| Grok | [console.x.ai](https://console.x.ai) | `XAI_API_KEY=` |
| ChatGPT | [platform.openai.com](https://platform.openai.com/api-keys) | `OPENAI_API_KEY=` |
| Claude | [platform.claude.com](https://platform.claude.com/settings/keys) | `ANTHROPIC_API_KEY=` |

One is enough. With Grok or ChatGPT he also gets his good voice. With only Claude he uses the voice that comes with Windows.

This makes his settings file, unless you already have one, and opens it in Notepad:

```powershell
if (!(Test-Path .env)) { copy .env.example .env }
notepad .env
```

Find the line of your AI and paste your key right after the `=`, with no space. Change nothing else. Press **Ctrl+S** and close
Notepad. Never show this file to anyone.

No key yet? Skip this. He then runs as a demo: he hears you, but can't really answer.

## 5. Start him

```powershell
cargo run --release
```

The first time, this builds him, and many lines go by. It can take half an hour or more on an older PC. Then a window opens with his
face. He also downloads what he needs to understand speech, 34 MB, so give him another minute.

Now say **"Hey Clank"**. He wakes up, introduces himself and asks your name. Or click his face, or press the space bar, and
talk.

Press **Esc** in his window to quit.

## 6. First checks

Quit him and run this. It tests every part and prints one line for each. The webcam takes one photo and throws it away:

```powershell
cargo run --release -- check
```

| Line | What you want |
|---|---|
| Microphone | `ok`, and more than 0.0 percent |
| Speaker | `ok`, and you heard a chime and "This is my voice." |
| Hearing, Vision | `ok` |
| Camera | `ok`, or `PROBLEM` if you have no webcam |
| The name of your AI | `ok`. In the demo it says `PROBLEM` |
| Motors, Grok Bots | `PROBLEM`. That is normal: you have no robot body and no Bot connected |

Then start him again with `cargo run --release` and try these:

1. Does the whole window fit on your screen?
2. Say "Hey Clank" from where you sit. Does he hear his name and the right words?
3. Ask "What's on my desk?" Does he take a photo and answer?
4. Press **M**. He should no longer react to his name. Press **M** again.
5. Press **Esc**. Does the window close, and does the line with `>` come back?
6. Paste `icacls data\link-key.txt`. Only your own account should be listed, with `(F)` after it. That shows he keeps his files private.

## Tell us how it went

[Open an issue](https://github.com/jon-lange/clank-bot/issues), also if everything worked. You need a free GitHub account. Say
which Windows and which PC you have, and paste what the check printed. Never paste `.env` or a key.

## Next time

Open PowerShell and paste this. It starts within seconds, because he is already built:

```powershell
cd $HOME\clank-bot
cargo run --release
```

To get his newest version first, paste `git pull` between those two lines.

## If something is wrong

| What you see | Try this |
|---|---|
| `winget` is not recognized | Update **App Installer** in the Microsoft Store, then open PowerShell again |
| `git` or `cargo` is not recognized | Close PowerShell and open it again. Still there? Do step 2 again |
| `link.exe` is not found | The C++ build tools are missing. Paste their line from step 2 again |
| "An Application Control policy has blocked this file" | Smart App Control in Windows 11 stops programs that were built on your own PC. Switching it off makes the PC less safe, and on some PCs it can't be switched on again without reinstalling Windows. We don't advise that for Clank. Use another computer |
| `could not find Cargo.toml` | You are in another folder. Paste `cd $HOME\clank-bot` first |
| "Line 12 of .env isn't a setting Clank knows" | Paste `notepad .env` and go to that line. Write it as `NAME=value`, as in `.env.example` |
| "a letter that isn't UTF-8 text" | In Notepad choose **File**, **Save as**, set **Encoding** to **UTF-8** and save over the old file |
| He can't hear you | In Windows Settings, under **Privacy & security**, **Microphone**, let desktop apps use it. On Windows 10 that is under **Privacy**. Under **System**, **Sound**, choose the right microphone |
| He can't use your webcam | In the same place, under **Camera**, let desktop apps use it. Close other programs that use it |
| He says he can't keep his files private | Move the folder into your own user folder |

Something else? [Look here](help.md), or [open an issue](https://github.com/jon-lange/clank-bot/issues).

## What is different on Windows

- **The voice of the computer**, when the online voice is out of reach or you set `CLANK_VOICE=local`, is the one that comes with Windows.
- **The webcam** is the first one Windows finds. It stays off until you ask him to look.
- **The [coding helper](coding-agent.md)** doesn't work on Windows yet. `clank coder` says so.
- **A [StackChan](stackchan.md) as his body** hasn't been tried with Windows either. Its `flash.sh` needs a Mac or Linux.
- **iPhone notifications** work only on the robot.

In the other pages, write `target\release\clank` instead of `target/release/clank`. To switch something on for one start, such
as `CLANK_NOTICE=on`, write it in `.env`.

Clank protects each file he writes himself: his memories, the faces he knows, and `.env` after `clank connect`. He allows only
your account to open it. If the drive can't do that, he says so and doesn't save. The `.env` you write yourself is protected by
being in your user folder. As on every computer, an administrator can still get in.
