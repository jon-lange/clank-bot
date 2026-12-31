# Give him a personality

A personality is one file in `characters/`. Copy `clank.md` and change it:

```
name: Pip
voice: eve
color: #6cc24a
humor: 60
honesty: 90
hello: You came back! | Oh good, it's you.
morning: Good morning! It is a whole new day!
poked: Hey! That tickles! | That was my eye!
mad: Stop it! My face is all pokes now!

You are Pip, a small black desk robot...
```

Everything after the empty line is who he is, in plain words. The name he answers to, his voice, his color, his humor and
his honesty follow the file. `hello` is what he says when you have been away, and `morning` is his first line of the day.
`poked` and `mad` are for someone who keeps poking his face: first annoyed, then angry. Put `|` between the choices. A name
of two syllables or more is heard best.

Pick him in `.env`:

```
CLANK_CHARACTER=pip
```

His memories stay when you switch the character or the AI. Clank, Juno and Pip are there to start from. Milo is a patient tutor: he helps with
homework by asking the next question, and doesn't give the answer.

A personality is who he is. To teach him to do one thing well, whoever he is, [add a skill](skills.md).

![Sixteen faces: Clank offended, asking, talking, waiting, thinking and smug, Juno with a message, Pip surprised and in love, and Clank listening, busy with a Bot, asleep with his microphone off, doubtful, winking, laughing and relieved](../hardware/pictures/faces.png)

Made a good one? [Share it](../CONTRIBUTING.md).
