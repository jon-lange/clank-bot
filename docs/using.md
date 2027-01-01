# Talk to him

The first time he sees you, or when you call him by name, he introduces himself. He asks your name, whether he may learn
your face, your town, and how funny he should be, then tells you how to use him. Answer "skip" to any question.

After that, say "Hey Clank" and carry on. He listens a few seconds more after each answer.

| Say | What happens |
|---|---|
| "Hey Clank, what's on my desk?" | He takes a photo, shows it and answers |
| "Show me around." | He introduces himself again and asks the same questions |
| "Hey Clank, stop." | His name interrupts him while he talks |
| "Remind me at three to call the dentist." | Timers ring without internet, and survive a restart |
| "Set your humor to 60." | So do honesty and volume, from 0 to 100. At 0 he never jokes, at 100 every answer has one. A nod to TARS |
| "Be 60 percent funnier." | He goes up from where he is. "A bit less honest" works too |
| "Use the 12-hour clock." | He shows and says 1:45 PM instead of 13:45. "Use the 24-hour clock" changes it back. "American time" and "military time" work too |
| "I live in Portland, Oregon." | From then on the weather is on his screen, next to the time |
| "How many of these pills can I take?" | He gives no amounts of medicine. He points you to the package, a pharmacist or a doctor, and to emergency services or poison control if someone took too much |
| "Forget that I like tea." | He deletes that note, and the recent talk that quotes it. If he isn't sure which note you mean, he reads it back and waits for a yes that you say: a nod doesn't count. If he finds none that fits, he says that he deleted nothing. "Forget everything" is about notes too, and they go a few at a time |
| "Remember that I like tea." | He keeps it at once. "Note down", "keep in mind" and "don't forget that" work too. If he isn't sure that you told him to, he reads it back and asks. If you only mention a lasting fact about yourself, he may ask first: "Want me to remember that you like tea?" Any ordinary yes will do, such as "of course" or "go ahead". If you talk about something else first, he asks once more, then lets it go |
| "I'm vegan, what can I cook?" | When the talk is over, he looks back at it once and asks: "Want me to remember this: I'm vegan?" He asks about two things at most, and keeps them only if you say yes. If you say no, he doesn't ask you about that again until he restarts. He asks nothing about what he already asked or kept in that talk, and nothing after "stop", "leave me alone", a raised palm, "good night" or angry pokes. He asks only while he sees somebody in front of him. While somebody speaks he waits, and after about four seconds he lets it go. He does this only with people whose face he knows, and only if he keeps listening after an answer (`CLANK_CHAT=on`). He leaves it out on a StackChan, and with your own AI server, because one that takes one request at a time would keep you waiting for your next answer |
| "Remember I live in Denver now." | He keeps the new note, and asks whether to forget the old one. The newer note counts either way. He keeps 300 notes. When they are full, he reads you the one that hasn't come up for the longest time and asks whether it may go. Notes on health, and on what someone can't eat or have, come last. Without your yes he keeps the old one, not the new one |
| "What do you remember?" | He says how many notes he has, reads the newest two and offers to show the list. "What do you know about me?" and "What do you remember about Rome?" pick the notes that fit, by their words: a note about Rome doesn't turn up when you ask about Italy. If no note fits, or a note only shares a word with your question, he answers like any other question, so "What do you remember about the French Revolution?" gets you history. Counting, picking and deleting is done by his own computer, not by the AI. [More about the list](#what-he-remembers) |
| "Remember my password." | He keeps no passwords, PINs or codes |
| "Will it rain tomorrow?" | He knows today and tomorrow where you live, and today anywhere else |
| "Switch to Claude." | Or to Grok or ChatGPT. He stays himself, with the same voice and memories |
| "Ask ChatGPT if tea is better than coffee." | He passes on its answer |
| "Put me through to Claude." | You talk to that AI itself, until you say "goodbye" |
| "Remember my face, I'm Sam." | Without a name, he asks for one. Look at him for about five seconds and turn your head a little. From then on he greets you by name, and tells strangers nothing about you. "Forget Sam" undoes it. A name stays with its face, so nobody else can become Sam before that. "Forget all faces" needs your yes first |
| "This is Alex. Remember this face as Alex." | Ask while he sees you, then let Alex sit in front of him alone. Strangers can't introduce themselves |
| "Where did I leave my phone?" | He says where he last saw it, and when |
| "Tell me when my print is done." | He watches until the machine has stopped moving for a minute, then says so. Point his camera at it |
| "Watch my print." | He says when it is done, and also when it turns to spaghetti. Point his camera at it, so that the print fills much of the picture. He looks every 20 seconds and speaks up after a few minutes of bad looks. In 140 test pictures of one printer he recognized 51 of 69 failures and raised no false alarm, so he can miss one. He can't stop the printer |
| "Tell me when Sam comes in." | Or when anyone comes or goes, or when a cup or a cat appears or disappears |
| "Stop watching me." | He stops noticing people, until you ask him to watch again |
| "I'm stuck." | He asks you one question at a time until you find the answer. That is [a skill](skills.md), and you can add more |
| "Flip a coin." | Heads or tails, by a real random number and not by the AI. His eyes land the way he says. Say his name again to flip once more |
| "What do you do when you're bored?" | He shows you |
| "Play one of your bored games." | He picks one and plays it with his own eyes, and you watch. Ask in any words. If you want to play against him, he says that he plays both sides himself |
| "Play Pong.", "Hit the corner.", "Make faces.", "Staring contest!" | He starts that one at once, without asking his AI. Other words work too, such as "Can we see some Pong?", and take about as long as an answer. One try in three goes right into the corner |
| "I have a feature request." | He asks what it should do, reads it back and, after your yes, gives it to [your coding agent](coding-agent.md) |
| "What have you sent today?" | He counts what went out and to whom, such as "words to Grok 12 times". [More about that](privacy.md) |
| "Good night." | He sleeps, shows the time and keeps your messages until you talk to him |
| "Turn yourself off", then "yes" | He shuts down |

Your Grok Bots work the same way: [connect one](grok-bots.md). So do your lamps: [connect your home](smart-home.md). He can also use
[other gadgets, and chat with another Clank](gadgets.md), and [learn new skills](skills.md).

## What he remembers

Say "show me your notes", or "yes" when he offers the list. It opens on his own screen: newest first, three notes to a page,
each with who said it and the day.

| Do this | What happens |
|---|---|
| Touch **Older** or **Newer**, or say "next page" | The page turns. With more than ten pages there are also **+10** and **−10** |
| Touch a note | You see all of it, with **Keep it** and **Forget it**. Nothing goes before you touch **Forget it** |
| "Read number two." | He reads that note aloud, also one about health, but never a password. The numbers are those on the page you see |
| "Forget the second one." | He reads that note back and waits for a yes that you say. The number is the one on the page you see. If the page turned while you spoke, he asks again. Say "yes, number three" when he read you another one, and he reads number three and asks again. He takes one note at a time. He doesn't read a password or a note about health back: he says its number, and the list shows it |
| "Number two is wrong, it's Denver." or "Number two: it's Denver now." | The AI words the new note. He reads the new and the old one to you, and changes nothing without your yes. The note stays under the name of the person who said it. Wrong number? Say "no, number three", and your correction moves there. "Never mind" leaves it as it was |
| Touch **Close**, say "close the list", or ask something else | His face is back. It also closes by itself after a minute without a touch or a word, and for a card, a call, a photo or sleep. The numbers still count for a minute |

A note about health shows only as "About health" until you touch it, because anyone who passes your desk can read his
screen. He reads such notes aloud only if you ask for them: "What do you remember about my health?" He spots them by their words, so
he can miss one. Passwords he kept by mistake are never shown or read.

He tells and shows his notes only to people whose face he knows. If a stranger joins, the list closes, and he stops
reading notes aloud. His camera checks every face about twice a second while the list is open, and in a talk when he sees more than one face. That should take one to two
seconds, and about three if a stranger takes your place alone. It hasn't been timed on the robot yet. If you turn your head far away while someone
he knows sits next to you, he can take you for a stranger and close it too. Until he knows a face, he shows the list to everyone.

The list isn't on a phone that shows his face, and not on a StackChan. There, and anywhere else, use a terminal on the computer
he runs on. It shows notes about health too:

```bash
target/release/clank notes
target/release/clank notes forget 3
```

The second one shows you note 3 and deletes it only if you type "yes".

## When nobody is talking

He looks around now and then. When you sit down he turns to you, and if you were gone for half an hour he has something
to say about it. The first time each morning he says good morning, by name if he knows your face, with the weather. After 15 minutes without anyone he nods off, and
every few minutes he plays a short game with his own eyes. Come back quietly and you may catch him. He stops at once for his
name, a face, a touch, a message, a timer or a fault. He plays only while his camera is watching: without it, he can't know
that you are gone. He also has a few secrets. A greeting never switches the microphone on, except the first time: he introduces himself, and listens to your answers.

When something in him breaks, he feels guilty. He turns his eyes and his head away from you and a little down, and peeks
back at you. It passes after a few seconds, or when you touch his screen.

Keep poking his face and he gets annoyed. One or two taps work as always. From the third quick one he gives you a look, then
he complains, then he is properly mad for a few seconds, and then he forgives you. A tap stops his complaint, and none of
these taps opens the microphone. After four complaints in ten minutes he only pulls the face, and in quiet hours too. He
puts up with it while he is muted, asleep, in a call or waiting for an answer.

## With your hands

| Do this | What happens |
|---|---|
| Wave | He wakes up and listens |
| Hold up an open palm | He stops talking. While he is still thinking, he drops your question: he says nothing about it, forgets it, and leaves undone whatever he had not started yet. The same happens if you stop him in his first sentence, while the rest of his answer is still on its way: a timer he just promised may not be set, so ask again. To stop him again, lower your hand first |
| Thumbs up, while he listens | Yes |

He sees your hands only while he can see your face. While he takes a photo, for about a second, he can't see your palm: press
the button or touch the screen instead. What is already on its way can't be called back: your question to the AI, a message
to a Bot or an order to a lamp. It stays on the list of what he sent.

## What he can and can't recognize

He knows [80 everyday things](../crates/clank/src/sight/things.rs), such as a cup, a phone, a book, a laptop, scissors and a
cat. Keys, glasses and wallets are not among them: ask "what's on my desk?" for those, and he takes a photo. He looks for
things every 20 seconds, and can miss small ones or mix them up. He may take someone who looks like you for you, so don't use
him as a lock.

To see what he sees, run `target/release/clank see`.

To try the noticing on a Mac or Linux PC, start him with its camera:

```bash
CLANK_NOTICE=on cargo run --release
```

`CLANK_LIVELY=off` keeps his head still between talks, also when he feels guilty, and he plays no games on his own.

## When several people talk to him

He looks at the nearest face. With `CLANK_FIND_TALKER=on` in `.env` he looks at the one who is talking: while he hears a
voice, he compares how much each mouth moves. It takes him one to three seconds to choose, and until then he looks at the
nearest face. Then he stays with that person until someone else clearly talks, someone comes or goes, or the talk ends. He
compares only people within about a meter. On a Mac or Linux PC, set `CLANK_FOLLOW=on` too.

When someone says his name, he turns at once to the one whose mouth just moved. If no mouth clearly moved more than the
others in the last second or so, he starts with the nearest face. For this his camera must be on between talks. On the robot
it is, unless you set `CLANK_NOTICE=off`. On a Mac or Linux PC, set `CLANK_NOTICE=on`.

This is off because it was tried only on drawn faces, not on people. Try it with a friend first: run
`target/release/clank see talker`, sit side by side about a meter away, and take turns talking. It uses only the camera, so
it judges the mouths even in silence.

## Buttons and keys

| On the robot | What it does |
|---|---|
| Press the button | Talk. Press again to finish early, to interrupt, or to drop your question while he thinks, as with a palm |
| Hold the button | Microphone and watching off or on |
| Touch the screen | Press what you touch on the list of his notes, or put a card or a guilty look away. Otherwise the same as the button. From the third quick tap on, he gets annoyed instead |
| Hold a finger on the screen for two seconds | **Turn off** and **Cancel** appear. It works without microphone, internet or AI, and closes by itself after ten seconds. Only his own screen has it, not a phone that shows his face |

| On a Mac or Linux PC | What it does |
|---|---|
| Space, or click | Talk. Press again to finish early, to interrupt, or to drop your question while he thinks, as with a palm |
| Hold the mouse button for two seconds | **Turn off** and **Cancel** appear. This closes Clank, and your computer stays on |
| M | Microphone and watching off or on |
| Arrows | Move the head |
| C | Clear the card or photo |
| Esc | Quit |

## A phone as his face

No screen yet? Use an old phone or tablet on the same Wi-Fi. Write `CLANK_PHONE_SCREEN=on` in `.env`, start him, and run:

```bash
cargo run --release -- screen
```

Scan the code with the phone. Touch the face to talk. He still hears, sees and speaks through the computer he runs on.

Any other screen works too, if its computer has a browser: a small monitor, an old laptop or a tube TV on a Raspberry Pi. Open
the same address there and make the browser full screen. His face fills the height, sits in the middle and needs no touch.
Below about 480 pixels his eyes are clear, but his words get small.

## Notifications

**From your iPhone,** over Bluetooth, with no app and no cloud. Run this on the robot and follow it:

```bash
target/release/clank phone
```

He then shows each new notification, silently. Think about who can see your desk: that includes messages and codes. Stop
it with **Forget This Device** on the iPhone. Android isn't supported.

**From any program on the same computer:**

```bash
target/release/clank notify "Laundry" "The machine is done."
```

Add `loud` at the end and he reads it aloud. Programs can also post to him:

```bash
curl http://127.0.0.1:8765/notify --json '{"title": "Laundry", "text": "Done.", "aloud": true}'
```

## Settings

They are all in `.env`, each with an explanation. Two worth knowing:

- `CLANK_QUIET=22:30-07:00` lets him sleep at night. He keeps your messages until morning.
- The `CLANK_OWN_` lines connect your own AI server, such as Ollama or LM Studio.
