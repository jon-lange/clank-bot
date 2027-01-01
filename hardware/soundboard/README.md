# Build the sound board yourself

Clank's ears and voice, made from two small boards and ten push-on wires. No soldering. Plugged into USB, the two boards
act as one sound card with two microphones and a speaker.

This is the other way to do it. The [main guide](../README.md#main-parts) uses a ready-made reSpeaker Lite. You need only
one of the two.

**Tested on the robot, 1 January 2027, with the boards still outside the base.** Plugged into Clank's own computer, it heard a
question and he answered out loud. Before that the wiring test passed all five parts: 48,000 samples a second, both microphones
working, and a beep from the speaker that the microphones and a person heard. Then it showed up on a Mac as a USB sound card
called "Clank sound", and it played and recorded speech. Not tried yet: for many hours, and
inside the closed base.

## What you need

| Part | Need | Check |
|---|---|---|
| Raspberry Pi Pico 2 W **with header pins** | 1 | The pins must be soldered on already. Without them you have to solder |
| Seeed ReSpeaker 2-Mics Pi HAT **V2.0** | 1 | The back must say V2.0. The older V1 has another sound chip and doesn't work |
| Jumper wires, socket on one end and pin on the other, 10 to 20 cm | 11 | Ten stay. One is a test lead |
| Micro USB **data** cable | 1 | Some cables only charge. Use one cable from the first test to the finished robot |
| Small **8 ohm**, 3 W speaker with a PH2.0 plug | 1 | Not 4 ohm: this board's amplifier is not made for it |
| Multimeter that can beep | 1 | **Not optional.** It finds a wrong wire before the power does |
| A Mac or Linux computer | 1 | You read the test on it. We used a Mac. Nobody has tried Windows |
| The printed holder, [holder.3mf](holder.3mf) | 1 | About 47 minutes and 10 g of PETG, no support |
| M2 x 6 screws | 2 | The same two the reSpeaker Lite would use |
| Foam tape, about 1 mm thick | a little | Under the Pico |

The Pico 2 W is the small computer. The sound board is the green one with two microphones. Boards that sit on a Raspberry Pi
are called HATs, so that name is printed on it.

## Four rules

1. **Never add, move or pull a wire while USB is plugged in.**
2. **Never plug a cable into the sound board's own POWER socket.** Power comes through the Pico.
3. **5 volts on a wrong pin destroys the board.** Count twice, then do the beep checks.
4. **A check gives another answer than here? Don't plug in USB.** Find the wire first.

## The ten wires

The colors are the ones in the pictures. Yours may differ: write them down. Count as the boards lie in step 1.

| Wire | On the Pico | In the sound board |
|---|---|---|
| Black, ground | Left, 3rd from the bottom (pin 23, GND) | Left column, 4th from the bottom (pin 34) |
| Black, ground | Left, 3rd from the top (pin 38, GND) | Left column, 3rd from the top (pin 6) |
| White, 3.3 volts | Left, 5th from the top (pin 36, 3V3) | Right column, top (pin 1) |
| Red, 5 volts | Left, top (pin 40, VBUS) | Left column, top (pin 2) |
| Blue, control | Right, 4th from the top (pin 4, GP2) | Right column, 2nd from the top (pin 3) |
| Green, control | Right, 5th from the top (pin 5, GP3) | Right column, 3rd from the top (pin 5) |
| Purple, clock | Left, 5th from the bottom (pin 25, GP19) | Right column, 3rd from the bottom (pin 35) |
| Grey, microphones | Left, 6th from the bottom (pin 26, GP20) | Left column, 2nd from the bottom (pin 38) |
| Brown, speaker | Left, 7th from the bottom (pin 27, GP21) | Left column, bottom (pin 40) |
| Orange, clock | Left, 4th from the bottom (pin 24, GP18) | Left column, 6th from the top (pin 12) |

## Find out which way round the board is

### 1. Lay both boards down

![Both boards upside down: the Pico with its pins up and USB at the top, the sound board with its black socket on the left and the silver edge at the top](01-lay-them-down.png)

1. Nothing plugged in. Lay them on wood or paper, not on metal.
2. Turn the Pico over, pins up, its USB socket at the top.
3. Turn the sound board over, so you see the writing. The long black socket lies on the left.
4. The silver edge of the sound board's POWER socket is at the top.

Keep them like this. Left, right, top and bottom always mean this view.

### 2. Find the hole that beeps

![One probe on the silver edge, the other in a wire from the left column, third hole from the top: beep](02-this-hole-beeps.png)

1. Turn the multimeter to beep. Touch the two probes together: it beeps.
2. Push the pin of a spare wire into the left column, 3rd hole from the top.
3. Hold one probe on the silver edge at the top. Touch the other one inside the free end of the wire.
4. It must beep. This hole is ground, the shared minus of both boards.

### 3. Two holes that stay silent

![The top row, left and then right: both must stay silent](03-these-stay-silent.png)

1. Move the spare wire to the top row, left hole. It must stay silent.
2. Then the top row, right hole. Silent too.
3. One very short blip counts as silent.

Is it different? Then the board lies the other way round, or you counted from the wrong end. Check all eight holes:

![The eight holes that beep: left column 3, 7, 10, 15 and 17, right column 5, 13 and 20, counted from the top](03-all-the-beeping-holes.png)

Only these eight beep: left 3, 7, 10, 15 and 17, right 5, 13 and 20. Don't go on until yours match.

## Ground and power

Every wire goes the same way: the **pin** end into the sound board, the **socket** end onto the Pico.

### 4. First ground wire

![Black wire from the left column, 4th hole from the bottom, to the Pico's left pins, 3rd from the bottom](04-first-ground-wire.png)

1. Pin end: left column, 4th hole from the bottom.
2. Before you go on, one probe on the silver edge, the other inside the free end. It must beep.
3. Socket end: the Pico's left pins, 3rd from the bottom.

### 5. Second ground wire

![Black wire from the left column, 3rd hole from the top, to the Pico's left pins, 3rd from the top](05-second-ground-wire.png)

1. Pin end: left column, 3rd hole from the top. The free end must beep to the silver edge.
2. Socket end: the Pico's left pins, 3rd from the top.

### 6. The 3.3 volt wire

![White wire from the right column, top hole, to the Pico's left pins, 5th from the top](06-3-volt-wire.png)

1. Pin end: **right** column, top hole.
2. Socket end: the Pico's left pins, 5th from the top. It says 3V3 beside it, not 3V3_EN. That one is the 4th and stays empty.

### 7. The 5 volt wire

![Red wire from the left column, top hole, to the very top of the Pico's left pins](07-5-volt-wire.png)

1. Pin end: **left** column, top hole.
2. Socket end: the Pico's left pins, the very top one.

> **5 volts on a wrong pin destroys the board.** Red goes left, white goes right. Look once more.

### 8. Check the 5 volt wire and the ground wire

![Test lead in the left column, 2nd hole from the top. On the chip side of the Pico, the top right dot beeps and the 5th stays silent. The silver edge stays silent too](08-check-the-5-volt-wire.png)

1. USB stays out. Push your spare wire into the left column, 2nd hole from the top. This is now the test lead.
2. Turn the Pico over, chip side up, USB at the top. The wires stay on. You touch the solder dots on its right edge.
3. Hold one probe inside the free end of the test lead.
4. Other probe on the top dot: beep.
5. On the 5th dot: silent.
6. On the silver edge of the sound board: silent.

Now the ground wire:

![One probe on the silver edge. On the Pico's right edge only the 3rd dot beeps. The 2nd and the 4th stay silent](08-check-the-ground-wire.png)

7. Take the probe out of the test lead. Hold it on the silver edge.
8. Other probe on the 3rd dot: beep.
9. On the 2nd dot: silent.
10. On the 4th dot: silent.

> The 2nd or the 4th dot beeps? **Don't plug in USB.** The second black wire is one pin off. Put it on the Pico's 3rd pin from the top and do this step again.
>
> Another line different? Don't plug in either. Look at the red wire first.

### 9. Move the test lead

![Test lead in the right column, 9th hole from the top. To the silver edge it stays silent](09-put-in-the-test-lead.png)

1. Move the test lead to the right column, 9th hole from the top.
2. One probe on the silver edge, one inside the free end. It must stay silent.

### 10. Check the 3.3 volt wire

![Test lead in the right column, 9th hole. The 5th dot on the Pico's right edge beeps, the top one stays silent](10-check-the-3-volt-wire.png)

1. One probe stays inside the free end of the test lead.
2. 5th dot on the Pico's right edge: beep.
3. Top dot: silent.

> One line different? **Don't plug in USB.** Most likely the red and the white wire are swapped, or one pin off.

### 11. First power

![Black probe on the silver edge, red probe inside the free end of the test lead: the meter shows 3.3](11-measure-3-volts.png)

1. Lay the Pico pins up again. No bare wire end may touch anything.
2. Turn the multimeter to V with the straight line.
3. Plug the USB cable into the **Pico** and your computer. Never into the sound board's POWER socket.
4. Black probe on the silver edge, red probe inside the free end. About 3.3 is right.
5. **Unplug USB.**

> Something warm, a smell or another number? Unplug at once and check the four wires.
>
> A new Pico may show a drive called RP2350 on your computer. Leave it for now.

## The six signal wires

USB is out. The test lead stays in.

### 12. Blue and green

![Blue and green wires from the Pico's right pins, 4th and 5th from the top, to the right column, 2nd and 3rd holes](12-blue-and-green.png)

1. Blue: right column, 2nd from the top. Then the Pico's **right** pins, 4th from the top.
2. Green: right column, 3rd from the top. Then the Pico's right pins, 5th from the top.

### 13. Purple, grey and brown

![Purple, grey and brown wires from the Pico's left pins, 5th, 6th and 7th from the bottom, to the three holes at the bottom of the sound board](13-purple-grey-brown.png)

Count from the **bottom** on both boards.

1. Purple: right column, 3rd. Then the Pico's left pins, 5th.
2. Grey: left column, 2nd. Then the Pico's left pins, 6th.
3. Brown: left column, the last hole. Then the Pico's left pins, 7th.

The Pico's 4th pin from the bottom is still empty.

### 14. Orange

![Orange wire from the left column, 6th hole from the top, to the Pico's left pins, 4th from the bottom](14-orange-wire.png)

1. Pin end: left column, 6th hole from the **top**.
2. Socket end: the Pico's left pins, 4th from the **bottom**. That is the empty one.

### 15. The last beep check

![The Pico, chip side up. Six green dots: left 4th and 5th from the top, right 4th to 7th from the bottom. Three red dots: right 1st, 3rd and 5th from the top](15-last-beep-check.png)

1. USB is out. Turn the Pico over, chip side up, USB at the top. Meter on beep.
2. One probe on the top right dot, 5 volts. Touch the six green dots with the other probe. All silent.
3. The same from the 3rd dot, ground. All silent.
4. The same from the 5th dot, 3.3 volts. All silent.
5. Do step 10 once more. It must still be right.

> A beep means a signal wire sits on power or ground. Don't plug in. Find it first.

### 16. Pull out the test lead

![The test lead comes out of the right column, 9th hole. Ten wires stay](16-pull-the-test-lead.png)

1. Pull out the test lead.
2. Count: ten wires stay.

## Test it, then load the program

### 17. Load the test

![Hold the BOOTSEL button while you plug in USB, then drag clank-sound-check.uf2 onto the drive called RP2350](17-load-the-test.png)

1. Download [clank-sound-check.uf2](firmware/clank-sound-check.uf2).
2. Hold the white BOOTSEL button on the Pico. Keep holding it and plug USB into the **Pico**. Then let go.
3. A drive called RP2350 appears. Drag the file onto it.
4. The drive goes away by itself and the test starts. Your computer may complain about the drive. That is fine.

### 18. Read the test

![A good test: parts 1 to 4 say ok, and in part 5 the microphones hear the beep](18-read-the-test.png)

1. On a Mac, open Terminal and type `cat /dev/cu.usbmodem*`. On Linux, type `cat /dev/ttyACM*`.
2. Linux says "Permission denied"? Type `sudo cat /dev/ttyACM*` and then your computer's password.
3. The test has five parts and starts again every five seconds.
4. Without a speaker, part 5 says that the microphones did not hear the beep. That comes next.
5. Press Control and C to stop reading. **Unplug USB before you touch a wire.**

It says STOP when something is wrong, and names the wire:

| It says | Look at |
|---|---|
| GP2 and GP3 are both low | White and black, then red |
| GP2 is low | Blue |
| GP3 is low | Green |
| The sound chip does not answer | Red. Then see if blue and green are swapped |
| This is the older V1 board | No wire helps. You need V2.0 |
| No clock arrives | Orange and purple |
| GP18 is still | Orange |
| GP19 is still | Purple |
| GP18 and GP19 are swapped | Orange and purple |
| GP20 and GP21 are swapped | Grey and brown |

These don't stop the test:

| It says | Look at |
|---|---|
| NOTHING ARRIVES, in part 4 | Grey |
| the left one is silent, or the right one is silent | Push the grey wire in again at both ends. Still there? Then that microphone on the sound board doesn't work |
| its output does not start | Red |
| The microphones did not hear it, with the speaker in | The speaker plug and brown |

Nothing on the screen at all? Try another USB cable. Many only charge.

### 19. Plug in the speaker

![The speaker goes into the short white socket with 2 pins, next to the round black headphone socket. Not into the two with 4 pins](19-plug-in-the-speaker.png)

The photo shows the sound board standing in its printed holder. That comes later. Yours still lies on the table.

1. **USB is out.** Turn the multimeter to Ω. That measures resistance. If there are several Ω settings, take 200.
2. Hold one probe on each contact of the speaker's plug. About 6 to 9 is right. Lower? Don't use this speaker here.
3. Turn the sound board over, so you see the microphones and the white sockets. The wires stay in.
4. Find the round black headphone socket. Next to it is a short white socket with **2** pins.
5. Push the speaker's plug in there. It fits one way only.
6. Not into the two sockets with 4 pins. They carry power.
7. Look at all ten wires. None slipped off?
8. Plug in USB and read the test again, as in step 18. You hear one soft beep, and part 5 says `the microphones heard it`.

> A wire slipped off? Leave USB out. Pull out the speaker's plug and lay the boards down as in step 1. Put the wire back. Then do steps 8, 9, 15 and 16 again.
>
> No speaker wire may touch ground or bare metal.

### 20. Load the real program

![Sound settings with Clank sound picked as output and as input](20-clank-sound.png)

1. Download [clank-sound.uf2](firmware/clank-sound.uf2).
2. Unplug USB. Hold BOOTSEL, plug in, let go, and drag the file onto RP2350, as in step 17.
3. Open the sound settings of your computer. Pick **Clank sound** as output and as input.
4. Play something, then record your voice.

The same command as in step 18 now shows one line a second. `codec found, ready` means all is well.

> It says `The sound board stopped answering`? A wire is loose. Unplug USB before you touch it.

## Plug it into Clank

1. Take the cable that worked on your computer. Another one may only charge, and then nothing shows up.
2. Plug it into the **Pico** and straight into one of Clank's USB sockets, not into a hub. Never into the sound board's POWER socket.
3. Unplug any other USB microphone or speaker.
4. Log in and run `cd clank && deploy/setup.sh && sudo reboot` once, so he uses it.
5. Say "Hey Clank, tell me a joke."

Too quiet? Say "Set your volume to 100." This speaker is small.

> Nothing happens? Look at the cable first: is it the same one, and is it in the Pico?

## Put both boards in the holder

Print [holder.3mf](holder.3mf) in PETG, flat side down, as the file opens. It was made for a Bambu P1S, like
[the other parts](../README.md#print).

### 21. The Pico and the speaker wire

![The holder from above: the Pico's USB end points to the two small rectangular holes, its far end sits under the two hooks. Foam tape in three places. The speaker's plug comes up through the triangle](21-speaker-wire.png)

1. Unplug USB and the speaker.
2. Put foam tape on the three yellow places. Keep it off the Pico's solder dots.
3. Lay the Pico in, pins up. Its USB socket points to the end with the two small rectangular holes.
4. Slide its far end under the two small hooks.
5. Bring the speaker's plug up from below, through the triangle.
6. Plug it into the same 2-pin socket.

### 22. The sound board, the right way round

![Right: the wires point in over the Pico, the white sockets face out at the bottom, two screws in the top corners. Below: the grooves at the foot of the two posts](22-right-way-round.png)

1. Wires point **in**, over the Pico.
2. White sockets face **out**, at the bottom edge.
3. The end with the headphone socket sits on the same side as the Pico's USB plug.
4. Set the lower corners into the two grooves at the foot of the tall posts.
5. Two M2 x 6 screws, one in each top corner. Just snug.

If you see the white sockets from the Pico's side, turn the board over:

![Wrong: the white sockets face the Pico](22-wrong-way-round.png)

6. Look at all ten wires. All on? Then you are done.

> Did one slip off? **Don't plug in USB.** Pull out the speaker's plug and take both boards out of the holder. Lay them down as in step 1. Put the wire back. Then do steps 8, 9, 15 and 16 again, and come back to step 21.

On the base, this holder takes the place of the sound board holder and the fuse tray in
[step 14](../build-guide/README.md#14-fit-the-ears-and-the-fuse). It uses the same two M2.5 x 6 screws and the same two raised
bumps on the deck. The sound board hides one of the two screw holes, so lift it out first:

![Find the two raised posts on the deck, then set the holder on them and put in two M2.5 x 6 screws](22-holder-on-the-base.png)

1. Unplug USB. Take out the sound board's two screws and lift it out of its grooves. The wires stay on.
2. Lay the speaker's wire flat, so nothing pinches it.
3. Set the holder on the two raised posts. Two M2.5 x 6 screws, just snug.
4. Put the sound board back, as in step 22, and look at all ten wires.

The fuse goes on the holder's flat front with foam tape. Nobody has closed the base over it yet.

## The program

`firmware/` holds the source, in Rust, under the [Apache 2.0 license](../../LICENSE) like the rest. With
[Rust](https://rustup.rs) installed, `firmware/build.sh` runs the tests and makes both `.uf2` files. `firmware/test.sh` only
checks. [holder.part.txt](holder.part.txt) is the holder's 3D model.
