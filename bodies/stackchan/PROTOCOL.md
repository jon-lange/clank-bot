# What the body and the computer say to each other

This is `botstack/v1` from [my-botstack](https://github.com/fredericalix/my-botstack/blob/074a4523df41a2c0b0d44f1c3de762f8e545e397/docs/protocol.md),
with fewer messages and stricter rules. **It has never run on a robot.**

## Pairing

Clank makes a pairing file. `flash.sh pair` writes it to the robot over the USB cable. It is plain text with `\n` line
ends, under 4096 bytes, and nothing after it:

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
- Anyone who has the robot and a cable can read the key. The computer must be able to cancel a body. It then answers 401
  or 403, and the screen says **Your computer doesn't know me**.

## Connecting

The body opens a WebSocket over **TLS 1.2** (it has no 1.3) and sends two headers:

```
Device-Id: 02:00:00:00:00:01
Authorization: Bearer <64 hex digits>
```

The body speaks first, with `hello`. The computer answers `hello` within 6 seconds. The body pings every 2 seconds, and
gives up when it hears nothing for 7 seconds. It then closes the microphone, says so on the screen, and tries again after
1, 2, 4 and then every 8 seconds, for as long as it takes.

Text messages are JSON with a `type`. A binary message is one Opus packet of 60 ms: 16 kHz mono from the body, 24 kHz mono
to the body.

## From the body

| Type | Fields | When |
|---|---|---|
| `hello` | `protocol`, `firmware`: `clank-stackchan`, `build`, `mic`, `speaker`, `features` | First |
| `talk` | `action`: `start` or `stop` | Someone touched the screen or the head |
| `interrupt` | | Someone touched it while he spoke. The body is already silent |
| `played` | | The speaker finished after `speech` `end` or `cancel` |
| `status` | `rssi`, `heap_internal`, `heap_psram`, `uptime_s`, `reset_reason`, `head`: `none`, `camera`: `none` | After `hello`, then every minute |

## From the computer

| Type | Fields | What the body does |
|---|---|---|
| `hello` | `protocol`: `botstack/v1` | Is ready |
| `state` | `value`: `idle`, `listening`, `thinking` or `speaking`. `mic`: true or false | Shows it. Opens or closes the microphone, by the rules below. No `mic` means closed |
| `speech` | `action`: `start`, `end` or `cancel` | Packets play after `start`. `cancel` is silent at once |
| `mood` | `value`: one of Clank's own names, like `happy` | Changes the face |
| `caption` | `text` | Shows about two lines of 25 letters. Empty clears it |
| `sign` | `value` | `muted` closes the microphone and shows **Muted**. Any other value ends that |
| `animation` | `value`: `notify`, `wink`, `alert`, `exclaim`, `sleep`, `wake` or `wide` | Plays it once |

The body ignores everything else. `sign` may also be `listening` or `lost`, but the body shows those by itself, from its
real microphone and its real link.

## When the microphone opens

1. It is closed, and its chip is switched off, until someone touches this body.
2. After a touch, the computer has 10 seconds to answer with a `state` other than `idle`. From then on `mic` true opens the
   microphone.
3. The talk ends at `idle`, at a touch that stops it, or when the link is lost. The microphone closes. The next one needs
   a new touch.
4. Without such a talk, `mic` true does nothing.
5. **Microphone on** is on the screen whenever the chip is on, or did not confirm that it is off.

Each time it opens, the body measures the echo again. Until it knows it, after 2 to 3 seconds of speech, it sends
silence while he speaks. So nobody can interrupt his first sentence by voice. A touch always works.
