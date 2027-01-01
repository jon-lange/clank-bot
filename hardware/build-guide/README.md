# Build guide

You have the parts and the printed pieces. This takes you from there to a finished Clank, one step at a time. You need no
experience.

**These steps are drafts.** The clips are made from the part files and still show the older, lower head. Nobody has
finished this version yet. If a step is wrong or unclear, [tell us](https://github.com/jon-lange/clank-bot/issues).

Still need the parts? See [parts, tools and printing](../README.md).

## Three rules

1. **6 volts goes to the motors only.** Never to the Pi, never to a power pin on the motor board.
2. **Unplug everything before you move a wire.**
3. **Follow the order.** Some screws cannot be reached later.

**The brain:** [1. Fit the cooler](#1-fit-the-cooler) · [2. Install his software](#2-install-his-software) · [3. Connect the camera](#3-connect-the-camera) · [4. Press on the screen](#4-press-on-the-screen) · [5. Melt in the brass inserts](#5-melt-in-the-brass-inserts) · [6. Put the brain into his head](#6-put-the-brain-into-his-head)

**Wires and motors:** [7. Solder the pins on](#7-solder-the-pins-on) · [8. Make the wires](#8-make-the-wires) · [9. Check the 6 volts](#9-check-the-6-volts) · [10. Plug in the motor board](#10-plug-in-the-motor-board) · [11. Try the motors on the table](#11-try-the-motors-on-the-table)

**The base and body:** [12. Weigh down the base](#12-weigh-down-the-base) · [13. Fit the speaker](#13-fit-the-speaker) · [14. Fit the ears and the fuse](#14-fit-the-ears-and-the-fuse) · [15. Fit the neck and turning motor](#15-fit-the-neck-and-turning-motor) · [16. Put the body together](#16-put-the-body-together) · [17. Bring the cables up the neck](#17-bring-the-cables-up-the-neck)

**The head:** [18. Fit the nodding motor](#18-fit-the-nodding-motor) · [19. Build up the head frame](#19-build-up-the-head-frame) · [20. Join the head front to the frame](#20-join-the-head-front-to-the-frame) · [21. Plug in the head](#21-plug-in-the-head) · [22. Close him up](#22-close-him-up)

## 1. Fit the cooler

**You need:** Raspberry Pi 5, Active Cooler.

![Fit the cooler](01-fit-the-cooler.gif)

1. Nothing plugged in. Take the backing off the pads under the cooler.
2. Press both white pins at the same time until they click.
3. Push the fan plug into the socket marked FAN, by the USB sockets. It fits one way only.

> Touch bare metal, such as a radiator, before you pick up the Pi. Don't take the cooler off again: that damages its pins and pads.

## 2. Install his software

**You need:** The Pi, memory card, its 27 W power supply, your computer with a card reader, Wi-Fi, the motor board and its Micro USB cable. A USB microphone and speaker if you have them.

![Install his software](02-install-his-software.gif)

1. On your computer, put Raspberry Pi OS Lite (64-bit) on the card, as in point 1 of the [setup guide](../../docs/setup.md).
2. Slide the card into the slot under the Pi, gold contacts facing the board.
3. Got a USB microphone and speaker? Plug them in now.
4. Connect the Pi's own power supply. Never the 6 V adapter.
5. On your computer, follow the rest of the [setup guide](../../docs/setup.md) until it says Done. It also puts his program on the motor board.
6. He restarts by himself. Wait two minutes, log in with `ssh clank@clank.local`, then type `sudo poweroff`. Wait until the light on the Pi turns red, then unplug.

> He needs no screen or camera for this. Stand the Pi where no metal touches it.

## 3. Connect the camera

**You need:** Camera Module 3 Wide, the 300 mm camera cable (Standard to Mini).

![Connect the camera](03-connect-the-camera.gif)

1. Is there a cable in the camera already? Pull its clip out gently and take the cable out. It doesn't fit this Pi.
2. Wide end into the camera: the metal lines face the camera's own board. Push it in straight, then close the clip.
3. On the Pi, find the two sockets marked CAM/DISP. Use the one next to the network socket and lift its clip.
4. Narrow end into the Pi: the metal lines face the network socket. Close the clip.
5. Lay the camera on paper, connect power and log in with `ssh clank@clank.local`. `rpicam-hello --list-cameras` must show `imx708`.
6. Type `sudo poweroff`, wait for the red light, then unplug.

> Test it now: the screen covers this socket next. No `imx708`? Unplug and check both ends of the cable.

## 4. Press on the screen

**You need:** HyperPixel 4.0 Square Touch, with its four black posts and extra 40-pin header.

![Press on the screen](04-press-on-the-screen.gif)

1. The back of the screen has four metal rings. Peel off the small orange dots that cover them, if there are any, and screw a black post into each ring by hand.
2. Push the extra header all the way into the socket on the back.
3. Lead the camera cable out over the middle of the edge with the power socket, between two posts. It must not cross a corner hole: a screw goes through there later. It leaves its socket pointing at the memory card, so turn it with one soft diagonal fold, like a ribbon. Don't press the fold flat, and keep the cable off the fan.
4. Line up all 40 pins, with the posts over the four corner holes. Hold the screen by its edges and press it on gently and straight.
5. Look from the side. All four posts must touch the Pi, and the cooler must touch nothing. Daylight under a post? Press the pins fully in. Never close the gap with screws.
6. Pull the clear film and its tab off the glass. Then measure from the front of the glass to the back of the Pi's board, near all four corners. That picks your [screen rings](../README.md#screen-rings-and-pi-feet). No calipers? Step 6 finds them too.
7. Connect power. After a minute or two his face appears. Then shut him down, wait for the red light and unplug.

> Never press on the glass. Do the posts sit beside the holes? You are a row of pins off: lift the screen and try again.
>
> The screen stays on from here. Still black after a few minutes? [Look here](../../docs/help.md).

## 5. Melt in the brass inserts

**You need:** Body, crown, head frame, head front, neck post, 16 M3 brass inserts up to 4 mm long, 9 M2.5 brass inserts (M2.5 x 3.5 x 4), soldering iron, two blocks of wood. Then the foot, the large white base ring and super glue.

![Melt in the brass inserts](05-melt-in-the-brass-inserts.gif)

1. Stand an insert in its hole, narrow end down.
2. Iron at about 230 °C. Rest it straight on the brass and let it sink. Do not force it. Can't set yours? It runs far hotter: touch the brass for two seconds, lift, look, and touch again.
3. Stop when it is level. Let it cool before you touch it.
4. 16 big ones (M3): four each in body, crown, frame and head front. The frame goes flat side up. An ear sticks out 20 mm below it, so rest it on two equal blocks of wood, at least 25 mm high, with the ear between them. Its holes go right through, so stop when the brass is level.
5. 9 small ones (M2.5): four in the crown, four in the body, one in the neck. The pictures below show every hole.
6. Now the white base ring. The iron is off and in its stand, and the body is cool. Stand the body upside down and lay the ring on its bottom edge. Set the foot in loosely, only to center the ring. It fits one way only. Hold the ring still and lift the foot out again.
7. Hold the ring with 6 to 8 tiny dots of super glue, on the inside where it meets the body. No glue on the foot: it must come off again.
8. Let the glue dry, then try the foot once more. It must drop in and lift out freely. Is a dot in its way? Scrape it off.

![Body: big inserts in 1 to 4, small ones in 5 to 8, none in the four holes with a red cross](05-inserts-body.png)

![Crown upside down: big inserts in 1 to 4, small ones in 5 to 8, none in the two holes with a red cross. Neck post: one small insert, 9](05-inserts-crown-neck.png)

![Head frame: big inserts in 1 to 4. Head front: big inserts in 5 to 8. No insert in the holes with a red cross](05-inserts-head.png)

![White base ring: center it with the foot, take the foot out, then glue the ring to the body](05-base-ring.png)

> **Hot iron:** put it back in its stand every time, and open a window.
>
> **Super glue:** wear plastic gloves, never cotton, or watch your fingers. Work in moving air and keep children away.
>
> Keep the Pi, screen and camera away from the iron and the glue. Try one insert in a spare print first. The model has 4.2 mm holes for M3 and 3.2 mm holes for M2.5, and inserts differ between sellers. In the body, two small ones hold the button plate and two hold the power socket plate.

## 6. Put the brain into his head

**You need:** Head front, head frame, the Pi with its screen and camera, the three screen rings, four Pi feet, a little double-sided tape, one M2.5 x 6, four M2 x 6 and four M2.5 x 8 screws.

> Is your head front 123 mm tall? That is the old one, and the screen does not fit. [Print the new one](../README.md#print), 133 mm tall.

![Put the brain into his head](06-put-the-brain-into-his-head.gif)

1. Everything unplugged. Take the memory card out, so it can't get knocked. Is the clear film off the glass? Its tab does not fit in the head.
2. Lay the head front face down on a soft cloth. Lay your screen rings in its square, the thickest first. They fit any way round. A dot of thin tape on each side keeps them there. Didn't measure? Start without a ring and leave the camera screws for last.
3. Lower the whole block in, glass down. The edge with the power socket goes first, with the memory card side a little ahead. Slide that edge under the two upper columns, then lay the USB side down flat.
4. Camera over its hole: four M2 x 6 screws. Not too tight. You reach the upper two through the round holes in the slope of the roof, with a screwdriver shaft up to 4 mm.
5. Push the memory card back in through the opening in the side.
6. On the table, turn an M2.5 x 6 into the outer hole of each foot once, then take it out. It cuts its own thread. Without this, the screws in step 20 don't grab. An M2.5 x 8 must slide freely through the other hole.
7. Set a foot on each corner hole of the Pi, small round pad down. The pocket goes over the white cooler pin. Use only feet with this pocket, and the same number of grooves on all four. Fix each one with an M2.5 x 8, down into the screen's post. Not tight yet.
8. Turn the arms, seen from the back with his top up: top left points down, bottom left up, bottom right outward to the right, top right down and slightly left.
9. Lay the bare frame on, without screws. It must lie flat on all four columns of the front, and each foot must meet its hole. A gap between the feet and the frame? That gap is about the ring you need, or two rings together. Between two sizes, take the thinner one.
10. Need another ring? Lift off the frame, take out the memory card, the camera screws and the feet, then lift the block out. Lay the ring in and start again at point 3.
11. All good? Lift the frame off and tighten the four feet, a little each. Fit the camera screws if you left them out.

![A real one: the Pi and the camera in the head front, with all four feet on. The upper two camera screws are still missing here](06-pi-in-the-head.png)

> It is a close fit. If the block catches, lift it out and tilt it again. Don't force it. Hold it by the edges of the screen.
>
> The frame rocks or stands off? The rings are too thick: use a thinner one, as in [the table](../README.md#screen-rings-and-pi-feet). The screen moves when you tilt the head? Use a thicker one. Never pull a gap closed with screws.
>
> Want him running before he has a neck? Plug in the Pi's power cable first and lead it out through the large opening at the bottom. Then hold the frame with four M3 x 12. It comes off again for step 19.
>
> Feel for 6 turns in each post. Do not force it further. If a screw gets stiff sooner, stop: put M3 washers under its head, as in [the measuring table](../README.md#before-the-big-plates).

## 7. Solder the pins on

**You need:** Motor board (ItsyBitsy), its two pin rows, breadboard, pliers, soldering iron, flux core solder for electronics, multimeter.

![Solder the pins on](07-solder-the-pins-on.gif)

1. Each row needs 14 pins. Longer? Snap the extra ones off with pliers. Wear eye protection.
2. Push both rows into a breadboard, long side down.
3. Lay the board on the short pins. The USB socket, chips and two small buttons face up. The side with the big logo faces down.
4. Hold the tip on the pin and its gold ring together for two seconds.
5. Keep it there and feed in a little solder from the other side, until it makes a small shiny cone.
6. Do the corners first, then all 28. Let each one cool.
7. No solder may touch two pins. If it does, melt it and wipe it away.
8. Multimeter on beep. G to the metal of the USB socket must beep. G to BAT and G to USB must stay silent. Don't plug the board in before that.

![One pin up close, right and wrong](one-pin.png)

> Solder balls up on the pin? The ring is too cold, or the solder has no flux inside. Never use plumbing or acid core solder.

> The tip is about 350 °C. Put the iron back in its stand every time, and open a window.

## 8. Make the wires

**You need:** Power socket and its printed plate, 3 A fuse holder, the button, red and black wire, thin wire in four colors, small 2-pin and 3-pin plugs, four jumper wires, heat-shrink, soldering iron, multimeter.

![Make the wires](08-make-the-wires.gif)

1. Push the socket through its plate and screw the nut on the back.
2. Turn the multimeter to beep. Plus is the tab that beeps with the pin in the middle.
3. Slide heat-shrink onto the wires first. Then solder red to plus and black to minus.
4. Slide the tubing over each joint and warm it until it grips.
5. Put the half of a 2-pin plug that has **holes** at the end, so no bare pin is ever live. Mark it 6 V. This lead goes through a hole in the body, so the fuse can't be on it.
6. Second lead: the half with pins, then the 3 A fuse in the red wire.
7. Split both wires after the fuse: red and black for the turning motor, red and black up to the head. Add one thin black wire for the button.
8. Button: a wire on each of its two tabs, ending in the plug half with **pins**, so the 6 volt plug cannot fit it. Mark it BUTTON. Its other half stays in the base: one side to minus, one to the button wire of the neck.
9. Neck: four wires, marked at both ends. 6 V and minus are the red and black for the head from point 7. The other two are the turn signal and the button.
10. At the head end, split minus in two: one for G, one for the nodding motor.
11. Jumper sockets at the head end: on the G half of minus, on the turn signal (9) and on the button (11). One more jumper goes from 10 to the nodding motor.
12. Each motor gets a 3-pin plug that matches its own: red to 6 V, brown to minus, orange to its signal wire. The turning motor's is in the base, the nodding motor's in the head.

![The real power socket in its printed plate, seen from the back: the nut is on, the wires are not soldered yet](08-power-socket.png)

> **Never put a loose jumper socket on a 6 V wire.** It would fit straight onto the motor board.
>
> Before you solder a plug onto a neck wire, check that it fits up through the crown.
>
> Slide the tubing on before you solder. It does not fit over the joint afterwards. Cover every 6 volt joint. The adapter stays unplugged.

## 9. Check the 6 volts

**You need:** Multimeter, 6 V adapter, the wires from step 8.

![Check the 6 volts](09-check-the-6-volts.gif)

1. Unplug everything. Turn the dial to beep.
2. Join the two leads. One probe on a red end, the other on a black end. It must stay silent: a beep means a short circuit.
3. Turn the dial to V with the straight line.
4. Plug in only the 6 V adapter. No motors yet. Red probe on red, black on black.
5. About 6.0 is right. Above 6.3, stop: do not use that adapter.
6. A minus sign means plus and minus are swapped. Fix that first.
7. Black probe on minus, red probe on the ends for G, 9, 10 and 11, one by one. Each must show 0. Anything else? Unplug and find the mistake before you go on.

> Do this before you connect a motor. A wrong adapter breaks both motors at once.

## 10. Plug in the motor board

**You need:** Motor board, the wires from step 8, thin jumper wires.

![Plug in the motor board](10-plug-in-the-motor-board.gif)

1. Hold it with the USB socket on your right.
2. Start at the USB end and count along the row nearest you: BAT, G, USB, 13, 12, 11, 10, 9.
3. Minus goes on G. Check it twice: its neighbors carry power.
4. 11 is the button.
5. 10 is the nodding motor, in his head.
6. 9 is the turning motor, in his body.
7. Only thin signal wires and minus go here. Never the 6 volts.

> Count twice. One pin too far is a power pin.

## 11. Try the motors on the table

**You need:** Both motors, the wires from step 8, the motor board, Micro USB cable, 6 V adapter, the Pi in his head front with its power supply.

![Try the motors on the table](11-try-the-motors-on-the-table.gif)

1. Everything unplugged. Both motors bare: no arms on them yet.
2. Plus: socket, then fuse, then the red wire of both motors.
3. Minus: socket to the brown wire of both motors, and to G.
4. Orange is the signal: turning motor to 9, nodding motor to 10.
5. 6 volts goes to the motors only. Never to this board, never to the Pi.
6. USB from the motor board to the Pi. Start the Pi, then plug in the 6 V. Run the motor test.
7. He ends in the middle. Pull the 6 V plug, type `sudo poweroff`, wait for the red light, then unplug the rest. Don't turn the shafts until their arms are on.
8. Buzzing, hot or nothing? Pull the 6 V plug, then check each wire.

> A motor's plug can go in backwards. Before you give it power, check that brown meets black.
>
> Log in with `ssh clank@clank.local`. Stop the software first: `sudo systemctl stop clank`. Then `cd clank` and `target/release/clank motors try`. Fingers away from the gears.

## 12. Weigh down the base

**You need:** Foot, deck, 40 to 56 steel wheel weights of 7 g, four M2.5 x 6 screws, eight rubber feet.

![Weigh down the base](12-weigh-down-the-base.gif)

1. Measure one weight, then stick in two layers as in the picture. About 16 x 19 mm: 22 in a layer, 44 in all. 17 x 20 mm: 20 in a layer, 40 in all. 15 x 17 mm: 24 to 28 in a layer. The long, narrow kind in the clip, 19 x 12 mm: 28 in a layer, 56 in all. Another size? Two layers of as many as fit.
2. Lay the deck on top, raised bumps up. It fits one way only. If the steel can rattle, put strips of card on it first.
3. Press on the deck near each screw hole. It must lie flat on all four small posts and not rock. Does it rock? A weight or the card stands too high: fix that first.
4. Screw it down: four M2.5 x 6 screws.
5. Turn it over and stick on eight rubber feet. Keep the four screw holes free.

![Where the weights go: 22 in a layer at 16 x 19 mm, 20 in a layer at 17 x 20 mm](12-weights.png)

![A real first layer: 22 weights, with all the screw posts free](12-first-layer.png)

![The deck: four screws, and no gap between the deck and the posts](12-deck.png)

> Pack the steel tight, right up to the deck. It keeps him from tipping over.

## 13. Fit the speaker

**You need:** Speaker, its hood and clamp, foam tape, four M2.5 x 5 screws, multimeter.

![Fit the speaker](13-fit-the-speaker.gif)

1. Speaker unplugged, multimeter on Ω. One probe on each metal contact of its plug. About 7 to 9 is right for an 8 ohm speaker, about 3 to 5 for a 4 ohm one. Both work with the sound board.
2. Screw the speaker hood onto the edge of the deck, its short tunnel facing out: two M2.5 x 5 screws.
3. Stick foam tape round its opening. Keep the speaker cone free.
4. Set the speaker against the foam, cone facing the hood.
5. Slide the clamp against its back and tighten its two screws.

> Nothing may touch the speaker cone.
>
> No reading, or close to 0? Touch the contacts again. Still the same: use another speaker.

## 14. Fit the ears and the fuse

**You need:** Sound board (reSpeaker Lite), its holder, fuse tray, the fuse from step 8, two M2 x 6 and two M2.5 x 6 screws, foam tape.

![Fit the ears and the fuse](14-fit-the-ears-and-the-fuse.gif)

1. Screw the sound board to its holder: two M2 x 6 screws.
2. Set it over the two raised bumps on the deck, with its microphones facing out.
3. Put the fuse tray on its foot. Two M2.5 x 6 screws hold both.
4. Stick the fuse on top with foam tape.
5. Push the speaker plug into its socket. It fits one way only.

> Before you give it power, check that no metal screw head touches a part or a solder point on the sound board. Use your smallest M2 heads here.
>
> Using a USB microphone and speaker for now? Skip the sound board and fit only the fuse tray.
>
> Building the sound board yourself instead? Follow [its own guide](../soundboard/README.md). It has another holder, which also carries the fuse.

## 15. Fit the neck and turning motor

**You need:** Crown, neck post, turning motor, its carrier, its arm and the arm's own screw, five M2.5 x 8 screws, a screwdriver with a shaft up to 4 mm.

![Fit the neck and turning motor](15-fit-the-neck-and-turning-motor.gif)

1. Turn the neck sideways and lower it into the crown.
2. Now turn it to face front. The crown holds it down.
3. Fit the stop screw (M2.5 x 8) from above, with a thin screwdriver.
4. Drop the motor into its carrier. No screws in its ears.
5. Screw its arm on, pointing to the front. Do not twist the motor.
6. Slide it into the crown and fix it with four M2.5 x 8 screws.

> Let the motor test put the motor in the middle before you fit the arm. After that, never twist it by hand.

## 16. Put the body together

**You need:** Body, button and its plate, power socket and its plate, crown, four crown sleeves, four M2.5 x 6 and four M3 x 12 screws.

![Put the body together](16-put-the-body-together.gif)

1. Push the button through its plate and tighten its nut.
2. Fit it from inside, pushing outward. Two M2.5 x 6 screws.
3. The power socket goes in from outside, wires first. Two M2.5 x 6 screws hold its plate.
4. Set the crown on top. The neck faces the button side.
5. Slide a printed sleeve onto each of four M3 x 12 screws.
6. Push them in from below, sleeve and all, and tighten.

> **Never leave out the crown sleeves.** Without them the screws are 3 mm too long and push into the top of the crown.
>
> The upper button screw is hard to reach. You need a screwdriver shorter than 80 mm.

## 17. Bring the cables up the neck

**You need:** Neck cover, Pi power cable, sound cable, the four neck wires from step 8, the base, four M3 x 12 screws.

![Bring the cables up the neck](17-bring-the-cables-up-the-neck.gif)

1. Pi power cable: in at the low opening, then up through the crown.
2. Send the sound cable down: its small USB-C end goes into the base.
3. Then four thin wires: 6 V, minus, turn signal and button.
4. Slip the cables into the gap in the cover, then press it down.
5. Leave about 5 cm of loose cable. Do not turn the neck by hand: that turns the motor.
6. Join the plugs in the base and match the marks: turning motor, button, neck 6 V to the red wire after the fuse, neck minus to black, then power and sound USB.
7. Close the base: four M3 x 12 screws from below.

> Everything unplugged. A motor's plug can go in backwards: brown must meet black. Cover every 6 volt joint with heat-shrink.

## 18. Fit the nodding motor

**You need:** Nodding motor, its holder, its arm and its own bag of screws.

![Fit the nodding motor](18-fit-the-nodding-motor.gif)

1. Slide the second motor into its holder from the front, then across.
2. Two small screws from its own bag hold it by the ears.
3. Screw its arm on, pointing straight down. Do not twist it.
4. Push it sideways onto the neck. The arm drops into its slot.

> Same as the first motor: middle position first, then the arm, then no twisting.

## 19. Build up the head frame

**You need:** Head frame, motor board tray and one of its two bars, cable spool, six M2.5 x 8, one M2.5 x 6 and one M2 x 12 screw, foam tape.

![Build up the head frame](19-build-up-the-head-frame.gif)

1. Bring the frame in from the front.
2. One M2.5 x 8 screw on the free side: he nods on this.
3. Two M2.5 x 8 screws fix it to the motor holder.
4. Cable spool in front: one M2.5 x 8 in its lower hole.
5. Motor board tray behind: one M2 x 12 through its long arm into the spool, one M2.5 x 6 in its lower hole.
6. Motor board on foam tape, pins forward. Fit only the bar nearer the middle for now: two M2.5 x 8.
7. Plug in only the 6 V adapter and repeat the 0 volt check from step 9 on the ends for G, 9, 10 and 11. Unplug it again.
8. Push the wires onto the pins from the front: G, 11, 10 and 9. From here the USB socket is on your right, and the row from step 10 is the **top** one. Check each wire against the names printed on the board.

> The holes for the bars and the spool are drawn, not yet tried on real parts.
>
> Printed the tray before 30 December? The lower screw's head may sit on its lip. Cut a 6 mm wide gap in the lip above that hole.

## 20. Join the head front to the frame

**You need:** The second motor board bar, four M3 x 12, four M2.5 x 6 and two M2.5 x 8 screws.

![Join the head front to the frame](20-join-the-head-front-to-the-frame.gif)

1. Hold the front close and coil the spare cable on the spool.
2. Push the front straight on by hand. No cable may get pinched.
3. No screws yet: the frame must lie flat on all four columns of the front. If it rocks or stands off, the screen rings are too thick. Go back to step 6.
4. Four M3 x 12 screws hold the front. One goes through the motor board tray, one through the motor holder.
5. Now fit the second motor board bar: two M2.5 x 8.
6. Four M2.5 x 6 screws go through the sunk holes into the Pi's feet. Tighten them a little each. They don't grab? Cut the threads first, as in step 6.

> **Try the Pi's power plug first.** Can it tilt in from behind at the top edge? If it is too long, plug it in now, with the other end out of the wall.
>
> **Never pull a gap closed with the screws.** That would press on the glass or bend the Pi.
>
> The foot screw just under the motor board tray may catch on its edge. Loosen the tray's lower screw a little, then try again.
>
> **To open his head again:** take off the head back and the outer motor board bar, then these eight screws. The front comes off with the screen, Pi and camera in it.
>
> Head of the upper right M3 screw wider than 6 mm? It touches a post of the motor board tray. Shave a little off that post.

## 21. Plug in the head

**You need:** Micro USB cable, the cables from the neck, the USB ear, one small white ring.

![Plug in the head](21-plug-in-the-head.gif)

1. Pi power: tilt the plug in from behind at the top edge, then push it down.
2. Micro USB into the motor board. Leave its other end loose for now.
3. Slip a small white ring onto the USB ear from its peg side. Then bring the motor board's and the sound board's cable out through the USB ear. Click the ear on.
4. Both USB plugs go in at the side, on the left when you look at his face: motor board and sound.
5. Nodding motor: orange to the wire from 10, red to 6 volts, brown to minus.
6. 6 volts must not touch the Pi or the motor board. Look once more.
7. Now switch him on and try everything before you close him up.
8. All good? Type `sudo poweroff`, wait for the red light, then unplug both plugs.

> He is still open here on purpose. Try the screen, camera, sound, button and both motors before step 22.
>
> **Before you tune the motors in `.env`, check for play.** Pull the 6 V plug and rock his head very gently by hand, left and right, then up and down. Does it move a little before you feel the motor? Then the motor's arm sits loose in its printed slot. Go back to step 15 for left and right, or step 18 for up and down, and put a strip of tape around the arm so it fits snugly. Stop as soon as you feel the motor, because pushing further turns it.
>
> Is the sound board new since you installed his software? Log in and run `cd clank && deploy/setup.sh && sudo reboot` once more, so he uses it.
>
> Watch the cables while he turns. Nothing may pull tight.
>
> Always fit the ear first and pull the plugs before you take it off. Leave the cables loose: the plugs swing about 8 cm to each side when he turns.
>
> USB microphone and speaker for now? They take both sockets. Plug the motor board and one of them into a small USB hub outside.

## 22. Close him up

**You need:** Head back, two side caps, white lines and rings, four M3 x 12 screws, a little white craft glue.

![Close him up](22-close-him-up.gif)

1. Put the back on. No cable may stick out.
2. Four M3 x 12 screws.
3. Slip a small white ring onto each side cap from the side with the pegs. It does not fit on later.
4. Click on the caps. Two pegs: memory card side. Five pegs: USB side, with the single peg at the bottom. They pull off again. The USB ear stays on in place of the USB cap.
5. Press the other thin white lines into place with a little glue. The base ring is on since step 5. Use no glue on the USB ear, so its ring can move to the closed cap.
6. Glue the camera ring flat on the front, centered round the lens. It has no groove.
7. Plug him in and say: Hey Clank.

> If the back does not close by itself, a cable is in the way. Do not press.
>
> Super glue instead? Its fumes leave a white haze on the lens and the glass. Robot off, lens covered, tiny dabs, moving air.
>
> The Pi's power button is now out of reach. To turn him off, hold a finger on his face for two seconds and touch **Turn off**, or say "turn yourself off", then "yes".
