# Clank on a Windows PC

This is new. The program was built for Windows on a Mac and parts of it were tried in Wine, a program that imitates Windows.
Nobody has tried him on a real PC yet. [Tell us how he does on yours](https://github.com/jon-lange/clank-bot/issues).

You need Windows 10 or 11 and a PC with an Intel or AMD processor.

## Start him

1. Open **PowerShell** from the Start menu and paste this:

   ```powershell
   winget install Git.Git Rustlang.Rustup
   ```

   Rust also needs Microsoft's C++ build tools, which take a few gigabytes. Paste this too and say yes when Windows asks:

   ```powershell
   winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
   ```

2. Close PowerShell, open it again and paste this:

   ```powershell
   cd $HOME
   git clone https://github.com/jon-lange/clank-bot
   cd clank-bot
   copy .env.example .env
   notepad .env
   ```

3. Put in a key for Grok, ChatGPT or Claude, save and close Notepad. Then start him:

   ```powershell
   cargo run --release
   ```

The first start builds him and takes a while. Press the space bar to talk, or say "Hey Clank". Press Esc to quit.

## Your keys and his memories

Keep the folder inside your own user folder, as above. Windows then keeps other accounts on the PC out of it, and that is what
protects the keys in `.env` when you write them there yourself.

Clank also protects each file he writes himself: his memories, the faces he knows, and `.env` after `clank connect`. He
allows only your account to open it. If the drive can't do that, he says so and doesn't save. As on every computer, an
administrator can still get in.

## What is different

- **His own voice**, when the online voice is out of reach or you set `CLANK_VOICE=local`, is the voice that comes with Windows.
- **The webcam** is the first one Windows finds. It stays off until you ask him to look.
- **The [coding helper](coding-agent.md)** doesn't work on Windows yet. `clank coder` says so.
- **iPhone notifications** work only on the robot.

In the other pages, write `target\release\clank` instead of `target/release/clank`. To switch something on for one start, such
as `CLANK_NOTICE=on`, write it in `.env`.

## If something is wrong

Quit him and run the check. It tests every part and says what to do:

```powershell
cargo run --release -- check
```

| What you see | Try this |
|---|---|
| He can't hear you | In Windows Settings, under **Privacy & security**, **Microphone**, allow desktop apps to use it. Under **System**, **Sound**, choose the right microphone |
| He can't use your webcam | In the same place, under **Camera**, allow desktop apps to use it. Close other programs that use it |
| He says he can't keep his files private | Move the folder into your own user folder |
| `link.exe` is not found while building | Microsoft's C++ build tools are missing. See step 1 |
