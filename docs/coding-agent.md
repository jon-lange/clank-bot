# Give your coding agent a feature request

> "Hey Clank, I have a feature request." "What should it do?" "The website needs a dark mode."
> "Shall I send this to the coder: Add a dark mode to the website?" "Yes." "Sent."

Later he tells you what came of it. The work waits on a branch of its own in your project. Nothing is merged.

He reads back every task and every answer, word for word, and sends it only after your yes. If the agent has a question,
he asks you. Then say "Hey Clank, tell the coder", and your answer. "Stop the coder" ends the job.

## Set it up

You need Clank's code, [Rust](https://rustup.rs) and [Claude Code](https://code.claude.com), signed in, on the computer with
your project. It was tried on a Mac. Update the robot first.

**1. On the robot,** say "Remember my face, I'm Sam". Then add this to `.env` and start him again. Only Sam can use the coder:

```
CLANK_CODER_OWNER=Sam
```

**2. On your computer,** make a key that can fetch Clank's jobs but can't log in to the robot:

```bash
ssh-keygen -t ed25519 -N "" -f ~/.ssh/clank-coder
(printf 'restrict,port-forwarding,permitopen="127.0.0.1:8765",permitlisten="127.0.0.1:1",command="/bin/false" '; cat ~/.ssh/clank-coder.pub) |
  ssh clank@clank.local 'mkdir -p -m 700 ~/.ssh && cat >> ~/.ssh/authorized_keys'
```

Add this to `~/.ssh/config`:

```
Host clank-coder
  HostName clank.local
  User clank
  IdentityFile ~/.ssh/clank-coder
  IdentitiesOnly yes
```

**3. In `.env` on your computer,** name one project, with its whole path:

```
CLANK_CODER_FOLDER=/Users/sam/website
CLANK_CODER_WITH=claude
CLANK_CODER_ROBOT=clank-coder
```

If Clank himself runs on this computer, skip step 2, leave `CLANK_CODER_ROBOT` empty and add `CLANK_NOTICE=on`. He needs
that, and a camera, to see that it's you.

The helper needs a Mac or a Linux PC. It doesn't work on Windows yet.

**4. Start the helper** and leave its window open:

```bash
cargo run --release -- coder
```

If the computer sleeps, the job waits, for a day at most. Run only one helper for each robot.

## Look at the work

Ask your own coding agent: "Show me the newest Clank branch." Then "merge it" or "delete it". By hand, use
`git diff main...` with the name of the branch.

**Reading a branch is safe. Checking it out, testing it or opening it in an editor means trusting it.** The commit names
changed files that can run by themselves, such as `package.json` or `.vscode`. Files your project's `.gitignore` leaves out
are not saved.

## What the agent can do

- It works in a fresh copy of your last commit, in `~/clank-jobs`. Changes you haven't committed are not in it.
- Claude can change that copy and run commands in it, without internet. So everything your project needs to build must
  already be on the computer.
- It can't read the rest of your home folder or push. It can read your project's git history and settings, so keep no
  token in a remote's address. It can read files outside your home folder that you can read.
- When a job ends, the helper stops what the agent started. A program that breaks away on purpose and leaves the copy can go
  on running, inside Claude's sandbox.
- One job at a time, 45 minutes of work and three questions per job, ten jobs a day.

These walls are Claude Code's own sandbox. They limit damage and are no guarantee. What the agent reads goes to its AI
company, as always.

## Good to know

- He takes a job, tells the result and obeys "stop the coder" only if he saw the owner's face in the last two minutes. With
  his camera off, stop the agent with Control-C in the helper's window.
- A good photo of you may fool him. And anyone he knows can say "forget Sam", after which another face can become Sam. The
  read-back, the sandbox and your own look at the branch are the real protection.
- `data/coder.log` on your computer lists each job with its number, time and result. The branch starts with the same four
  characters as the number. What the agent writes appears only in the helper's window.
- A project with git filters of its own is refused, because saving would run them outside the sandbox. Git LFS is fine.
- Claude Code's sign-in ends now and then. If jobs break off at once, run `claude auth login`.

## Another coding agent

Write a command with its whole path instead of `claude`. The words for the agent take the place of `{task}`, as one argument:

```
CLANK_CODER_WITH=/Users/sam/my-agent.sh {task}
```

**Your command has only the limits you give it.** It must end by itself, with exit code 0 and one last line that starts with
`DONE:`, `QUESTION:` or `STOPPED:`. The words explain that to the agent.
