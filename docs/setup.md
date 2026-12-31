# Put the software on the robot

Do this before you print or wire anything. You need the Pi with its cooler, its 27 W power supply, a memory card and your
own computer. This is step 2 of the [build guide](../hardware/build-guide/README.md); the camera and the screen come after it.

On your computer, get this folder and make your settings file:

```bash
git clone https://github.com/jon-lange/clank-bot && cd clank-bot
```

```bash
[ -f .env ] || cp .env.example .env
```

Already have the folder from trying him on your computer? Skip the first command and open a terminal in that folder. These
commands are for a Mac or Linux; on Windows, use WSL. To try Clank himself on Windows, [read this](windows.md).

Open `.env` in a text editor (on a Mac: `open -e .env`) and put in the key of one AI. Then:

1. Install **Raspberry Pi OS Lite (64-bit)** with Raspberry Pi Imager. In its settings, name the computer and the user
   `clank`, choose a password, add your Wi-Fi and switch on SSH. Put the card in the Pi, plug in the USB microphone and
   speaker if you have them, and connect the power. The first start takes a few minutes.
2. Put the program on the motor board: connect it to your computer with a Micro USB cable, hold **BOOT**, tap **RESET**,
   let go, and copy `firmware/clank-motors.uf2` onto the drive called RPI-RP2.
3. In this folder on your computer, copy everything to the Pi and set it up:

```bash
rsync -a --exclude target --exclude node_modules --exclude data --exclude .git --exclude .env ./ clank@clank.local:clank/
```

```bash
scp .env clank@clank.local:clank/
```

```bash
ssh -t clank@clank.local 'cd clank && deploy/setup.sh && sudo reboot'
```

It says Done and restarts. Without a screen you see nothing yet, and that is fine.

Added or changed the microphone or speaker later? Run the last command again, so he uses the new one.

With a screen, microphone and speaker, Clank starts by himself and introduces himself. Say "Hey Clank", or your
character's name; with `CLANK_WAKE=off`, press the button. To update him later, repeat the first and last command of point
3: the Pi keeps its own settings. Before you go back to an older version, copy `data/memory.json`: a version that keeps only
100 notes deletes the rest without asking.

On the first start he downloads two files for understanding speech, 34 MB together. A robot set up before he used TinyASR still has
the old one, `data/models/ggml-base.en-q8_0.bin`. He doesn't use it anymore, so you can delete it.

## Test every part

Stop him first with `sudo systemctl stop clank`. In the `clank` folder on the Pi, run `target/release/clank check`. The motors
have their own test, `target/release/clank motors try`, for when they are wired. A part you haven't connected yet says PROBLEM. That is normal. If something else is wrong,
[look here](help.md).

## Turn him off

Hold a finger on his screen for two seconds and touch **Turn off**, or say "turn yourself off", then "yes". Or log in and
type `sudo poweroff`. Wait until the light on the Pi turns red. Is his head closed? Wait until the words on his screen are
gone, then 30 more seconds. The screen itself may keep glowing. Then unplug him: cutting the power while he runs can
damage the memory card. To start him again, plug him back in.
