# If something is wrong

On the robot, log in with `ssh clank@clank.local`, stop him with `sudo systemctl stop clank`, type `cd clank` and run
`target/release/clank check`. On a Mac or Linux PC, quit him and run the same check in your `clank-bot` folder. It tests every
part and says what to do. On the robot, `journalctl -u clank -n 50`
shows what went wrong.

When something in him breaks, he looks guilty for a few seconds and his screen names the step, such as "Thinking failed".
Look for the same words in the window or in `journalctl`: the reason is on that line or just above it.

| What you see | Try this |
|---|---|
| "Hey Clank" does nothing | Is the microphone off? Press **M**, or hold the button. On a Mac, allow the microphone for your terminal |
| He hears the wrong words | Come closer, or turn down the music. Press to talk instead of calling him |
| He can't hear or speak on Linux | Is the right microphone and speaker chosen in your sound settings? Did you paste the [install line](../README.md#meet-him-on-your-mac-or-linux-pc) for your system? |
| He can't use your webcam | Close other programs that use it. On Linux he takes the first camera, `/dev/video0`, and needs an Intel or AMD processor |
| He talks with a computer voice | He can't reach the online voice. Check your key, its credit and the internet |
| He can't hear, speak or see on Windows | [What to check on Windows](windows.md#if-something-is-wrong) |
| He uses another AI than you chose | Yours gave an error or stalled, so he took the next one. If no words come, or they stop in the middle, he asks the same AI once more on a new connection: after about 3 seconds, or 10 for a photo, for Claude or for a model that thinks first. Whichever answers first wins. If he had already said a sentence, he says "Let me start again." He gives up after about 10 seconds without a word, or 30 for the slower ones. Your own AI server gets a minute, and only one request. The window or `journalctl` says why |
| He doesn't know you | Sit within about a meter, with light on your face, and ask him again to remember it. `clank see` shows what he sees |
| A Bot never answers | Run `clank link`. Without Tailscale the address changes at each start, so give the Bot the new one |
| He doesn't use a skill | Run `clank skills`. It says what is wrong with the file. Then start him again |
| The head doesn't move | Check the 6 V adapter, the fuse and the motor board's USB cable |
| The head moves the wrong way | Set `CLANK_PAN_BACKWARDS=on` or `CLANK_TILT_BACKWARDS=on` in `.env` |
| He restarts, or the Pi reports low power | Use the 27 W power supply. The motors need their own 6 V adapter |
| He doesn't start, or the robot's screen stays black after you changed `.env` | A line in `.env` has a mistake. `clank check` or `journalctl` names its number. Write each setting as `NAME=value`, as in `.env.example` |
| The screen stays black | Its maker says it is [not fully compatible with recent Raspberry Pi OS versions](https://shop.pimoroni.com/products/hyperpixel-4-square) yet. Your old settings are in `/boot/firmware/config.txt.before-clank` |

Still stuck? [Open an issue](https://github.com/jon-lange/clank-bot/issues), with a picture.
