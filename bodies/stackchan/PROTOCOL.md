# What the body and the computer say to each other

This is `botstack/v1` from [my-botstack](https://github.com/fredericalix/my-botstack/blob/074a4523df41a2c0b0d44f1c3de762f8e545e397/docs/protocol.md),
with fewer messages and stricter rules. Clank's side is in [`crates/clank/src/stackchan`](../../crates/clank/src/stackchan).
`./talk.sh` lets the two talk for real, with this body's own link code on a computer. **It has never run on a robot.**

## Pairing

`clank stackchan pair NAME` makes a pairing file. `flash.sh pair` writes it to the robot over the USB cable. It is plain
text with `\n` line ends, under 4096 bytes, and nothing after it:

```
clank-body 1
wss://<your computer>:<port>/botstack/v1
<the key of this body: 32 random bytes as 64 hex digits>
-----BEGIN CERTIFICATE-----
...
-----END CERTIFICATE-----
```

- There is exactly one certificate. The body trusts that one and no other, not even public ones.
- The certificate's name must be `clank.local-body`. The body checks that name, not the address.
- One self-made certificate, with a P-256 key, is enough. It needs no authority above it.
- The body has no clock, so it doesn't check when the certificate ends.
- Anyone who has the robot and a cable can read the key. `clank stackchan cancel NAME` locks a body out, also while it is
  connected.

## Connecting

The body opens a WebSocket over **TLS 1.2** (it has no 1.3) and sends two headers. Clank looks only at the key:

```
Device-Id: 02:00:00:00:00:01
Authorization: Bearer <64 hex digits>
```

| Clank answers | When | The screen says |
|---|---|---|
| 401 | The key is wrong or cancelled | **Your computer doesn't know me** |
| 409 | Another body is connected. If the same body comes back, its new link replaces the old one | **Another robot is connected** |

The body speaks first, with `hello`. The computer answers `hello`. Both give up 6 seconds after the start. The
body pings every 2 seconds, and gives up when it hears nothing for 7 seconds. It then closes the microphone, says so on
the screen, and tries again after 1, 2, 4 and then every 8 seconds, for as long as it takes.

Text messages are JSON with a `type`. A binary message is one Opus packet of 60 ms: 16 kHz mono from the body, 24 kHz mono
to the body.

Clank ends the link after a message over 4096 bytes, or when he hears nothing for 20 seconds. He drops sound that comes
while `mic` is false. Each side ignores what it doesn't know.

## From the body

| Type | Fields | When |
|---|---|---|
| `hello` | `protocol`, `firmware`: `clank-stackchan`, `build`, `mic`, `speaker`, `features` | First |
| `talk` | `action`: `start` or `stop` | Someone touched the screen or the head. Also `stop` when the body closed a microphone that was open too long |
| `interrupt` | | Someone touched it while he spoke. The body is already silent. Like `stop`, it ends the talk |
| `played` | | The speaker finished after `speech` `end` or `cancel`. Clank waits for it after `end`. If it doesn't come within 10 seconds of the last sound, nobody heard him: he ends the link, and the body can connect again. A slow network is no problem, because the body itself gives up after 7 silent seconds |

## From the computer

| Type | Fields | What the body does |
|---|---|---|
| `hello` | `protocol`: `botstack/v1` | Is ready |
| `state` | `value`: `idle`, `listening`, `thinking` or `speaking`. `mic`: true or false | Shows it. Opens or closes the microphone, by the rules below. No `mic` means closed |
| `speech` | `action`: `start`, `end` or `cancel` | Packets play after `start`. `cancel` is silent at once. Clank sends about two seconds ahead, so a pause of a second and a half in the Wi-Fi isn't heard |
| `mood` | `value`: one of Clank's own names, like `happy` | Changes the face |
| `caption` | `text` | At most 200 letters. Shows about two lines of 25. Empty clears it |
| `sign` | `value` | `muted` closes the microphone and shows **Muted**. `listening` and `none` end that |
| `sending` | `text`, such as `Words to Grok` | Shows it at the top, next to the other signs. Empty clears it |

The body shows by itself that it listens or that the link is lost, from its real microphone and its real link. It also
says **Sound doesn't start** and **Motors may have power** when one of its own chips doesn't answer, and keeps trying to
switch the microphone and the motors off.

## When the microphone opens

1. It is closed, and its chip is switched off, until someone touches this body.
2. After a touch, the computer has 10 seconds to answer with a `state` other than `idle`. From then on `mic` true opens the
   microphone. Clank himself starts no talk for a touch older than 5 seconds.
3. The talk ends at `idle`, at a touch that stops it, or when the link is lost. The microphone closes. A touch closes an
   open one at once, without waiting for the computer. The next one needs a new touch. Clank doesn't answer what he heard before a touch
   stopped him.
4. Without such a talk, `mic` true does nothing.
5. A finger that comes back within 0.4 seconds after it lifted is still the same touch, so petting his head starts a talk
   and doesn't end it. Whoever taps on without such a pause ends the talk after 3 seconds. A touch that silences him
   always counts, at once.
6. The body doesn't rely on the computer to end a talk. It closes the microphone itself once it was open for 60 seconds
   without Clank speaking in between, pauses not counted. An hour after the last touch that counted, it closes the
   microphone in any case. Then only a new touch opens it, whatever the computer says and however often. Clank listens
   for 20 seconds at most, and answers at most 21 times in one talk, so a normal talk never gets there.
7. **Microphone on** is on the screen whenever the chip is on, or did not confirm that it is off.

Clank keeps `mic` false while he speaks, so only a touch interrupts him.
