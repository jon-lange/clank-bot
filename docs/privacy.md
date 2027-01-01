# What goes where

## See it yourself

Each time he sends something of yours, a small line at the bottom of his screen names it for about three seconds, such as
**Words to Grok**, **Photo to Grok**, **Voice text to xAI** or **Job to a Bot**. If it stays on your own network, the line
says **at home**. On a StackChan the line is at the top.

He also keeps a list for two weeks. Ask "what have you sent today?", or run this on his computer:

```bash
target/release/clank sent
```

The list says what kind of thing went out, to whom and when. It never holds your words, a picture, an address, or the name
of a Bot or a person. It counts a thing when he starts to send it, even if it doesn't arrive. **Photo** means the picture
together with your question, the recent conversation and his memories. Older days show only the day. When he is switched off,
the last few seconds may be missing. The answer comes from the list itself, without an AI. People he doesn't know don't get
it.

Some things are only on the list, without a line on the screen:

- connections without any words, called "Hello without words". He opens them early to answer faster, and to see which tools
  your gadgets have. They can carry your key
- the downloads of the first start
- his face on a phone or a StackChan, counted once every ten minutes
- what stays on his own computer, such as words for an AI that runs there

Neither the line nor the list knows what others do afterwards: what an AI company, a Bot, a gadget or your coding agent does
with what it got. They also leave out what other programs on his computer send, such as system updates, Tailscale or
Cloudflare. The coding helper keeps its own list: run `clank sent` on the computer where it works.

## Everything, one by one

| What | Where it goes | How to stop it |
|---|---|---|
| The sound in the room | He listens for his name on his own computer, and forgets it after about a second. Before he asks something about a talk that just ended, he also checks that sound for a voice, so that he doesn't interrupt anyone. That too stays on his own computer | **M** or holding the button switches the microphone and the watching off. `CLANK_WAKE=off` stops it for good |
| What you say to him | Becomes text on his own computer. The text goes to the AI you chose, with the recent conversation and his memories. If that AI stays silent for a few seconds, the same request goes to it once more, with the photo if there was one, and both count in the list of what he sent. If it still doesn't answer, the request goes to the next AI you gave him a key for | Use your own AI server |
| His look back when a talk ends | If someone whose face he knows may have mentioned a lasting fact, what that person said in this talk goes to the AI you chose once more, with his notes. It shows as **Words to Grok**, or the name of your AI. He leaves out passwords, codes and amounts of medicine that he recognizes. The AI only picks among your own sentences, and he keeps none of them without your yes. His camera stays on until he has asked, at most about four seconds. With your own AI server, or on a StackChan, he doesn't look back | `CLANK_CHAT=off`. He then also stops listening after each answer |
| Photos | To the AI you chose. He takes one only when a question needs it, and shows it to you. In the answer to a photo he gives no Bot a job | Don't ask him to look |
| His replies | To xAI to be spoken, or to OpenAI if you have no Grok key | `CLANK_VOICE=local` |
| Your face | On the robot, he looks for a face to notice when you come and go, and to turn to you. On a Mac or Linux PC the camera stays off until you ask him to look or switch this on. If you switch on `CLANK_FIND_TALKER`, he also compares mouths, to turn to the one who is talking. He does this during a talk, and between talks while he sees two or more people up close, so that he knows who said his name. Between talks he only looks at the mouths, he doesn't listen to what you say. He remembers who moved their mouth last, and uses it only if that was within about the last second. This happens on his own computer. No picture is saved or sent, and the screen says **Camera on** | "Hey Clank, stop watching me", or hold the button. For good: `CLANK_NOTICE=off` and `CLANK_FOLLOW=off` |
| Faces he knows | Only of people who said "remember my face" and their name. He keeps numbers that describe the face, not a picture, in `data/`. The AI is told the name | "Hey Clank, forget Sam", or "forget all faces", then "yes" |
| What strangers hear | Once he knows a face, he shares memories, earlier talks, timers, your Bots and messages only while he recognizes someone he knows. He trusts a face for up to two minutes after he last recognized it. With his camera off, muted or asleep he recognizes nobody, so messages wait until he sees you, at most 20 of them, and a restart loses those from other apps. Everyone whose face he knows is trusted alike, so give a private Bot [an owner](grok-bots.md). This is a courtesy, not a lock: a good photo of you may fool him | Until he knows a face, he talks to everyone. If he no longer recognizes you, delete `data/people.json` while he is closed |
| Things on your desk | He writes down what he saw, where and when, for two weeks, in `data/`. The AI gets that list only when you ask where something is | "Forget what you saw on my desk" |
| Gestures | Read on his own computer and forgotten at once. **A wave switches the microphone on**, like saying his name. So does meeting you for the first time, when he introduces himself | "Stop watching me" |
| Your 3D print | Only when you ask him to watch it. He judges it on his own computer. No picture is saved or sent | "Stop watching my print" |
| Your town | Only if you tell him. The town goes to [Open-Meteo](https://open-meteo.com), a free weather service, three times an hour. It is kept in `data/` | Delete `data/place.json` while he is closed |
| Lamps and plugs | Only what you listed, and only when you ask. The order goes straight to your own Home Assistant. The AI is told the names on the list | Leave `CLANK_HOUSE_DEVICES` empty |
| Feature requests | Only after he read one back and you said yes. The helper on your computer fetches it, and your [coding agent](coding-agent.md) works on it in a copy of your project. What it reads goes to its AI company. Its answer comes back to be spoken | Leave `CLANK_CODER_OWNER` empty, or close the helper |
| Gadgets | Only those you listed, and only when you bring them up. The gadget gets what is needed for what you asked, and the AI gets its answer. The AI is told the names of the gadgets and their tools | Remove its lines from `.env` |
| Skills | The AI is told the name and description of each one, and gets the whole text of one while he uses it. [A skill](skills.md) does nothing by itself, and never sees your keys | Delete its folder in `skills/`, on the robot too |
| Chats with another Clank | What the two say goes to the other robot, over your network and not encrypted, and to the AI each of them uses. Nothing he remembers is added. He keeps what the two said with his memories, so you can ask about it | `CLANK_VISITORS=off`, and remove the friend from `.env` |
| His face on a phone | Off unless you switch it on. Then anyone on your Wi-Fi who has the secret address sees what is on his face. It isn't encrypted, so use it only on a network you trust | `CLANK_PHONE_SCREEN=off` |
| A [StackChan](stackchan.md) as his body | Off unless you set it up. Then your voice, his voice, his mood and the words on his face cross your home network, encrypted, between the StackChan and your own computer. The StackChan's microphone is open only while he listens, after you touched it. It has no camera here, and your computer's own microphone and camera stay unused | `clank stackchan cancel NAME`, or `CLANK_STACKCHAN=off` |
| iPhone notifications | Straight from the phone to the screen, after you pair it. Never saved or sent to an AI | **Forget This Device** on the iPhone |
| What he needs to understand speech | On the first start he downloads two files, 34 MB together, from Hugging Face. Nothing about you is sent. After that he turns speech into text without internet | Not possible: he needs them to hear you |
| What he needs to recognize things | On the first start he downloads four files, 83 MB together, from Hugging Face. Nothing about you is sent | `CLANK_NOTICE=off` |
| Your Bots | A Bot gets the job you gave it and what you two said about it before. It may also ask what he is doing, whether he is muted and how many jobs are open | Remove its lines from `.env` |
| The list of what he sent | In `data/sent.json`, on his own computer, for two weeks. Only kinds, receivers, times and counts | Delete it while he is closed |
| The list of what he remembers | Only on his own screen, or in a terminal on his computer. Opening, reading and deleting sends nothing more to the AI than your other questions: the two or three notes he read aloud stay in your recent talk, and the AI gets that with your next question, along with the notes it gets anyway. If you say that a note is wrong, your words and that note go to the AI, to word the new one. A phone that shows his face never gets the list, but it shows the words he speaks, as always. While the list is open, his camera stays on if it was on for your talk, and he compares every face in view with those he knows, on his own computer. He does that in every talk when he sees more than one face, so that he tells no notes beside a stranger. He closes the list when he sees one | Touch **Close**. To hide a note for good, forget it |
| Memories, timers and Bot jobs | In `data/`, on his own computer. With each note he keeps the day, and the name of the person he recognized when it was said, if any. With several people in front of him that name can be wrong. The AI you chose gets the notes with those names and days. He refuses to keep passwords, PINs and codes that he recognizes. One that he kept before stays in `data/memory.json`, but he no longer tells it to an AI | "Hey Clank, forget that I like tea" deletes that note, and the recent talk that quotes it. If there is a `data/memory.damaged`, delete that file too: it is an old copy he could no longer read. What an AI company already got, he can't take back. For everything at once, delete the files while he is closed |
