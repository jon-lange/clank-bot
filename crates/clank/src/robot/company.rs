use crate::faults::Step;
use crate::mcp::Line;
use crate::robot::Robot;
use crate::robot::shared::Visit;
use crate::state::{Mood, Phase};
use crate::{Plain, lock};
use anyhow::Result;
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::time::Duration;

const ROUNDS: usize = 4;
const LOOK_UP: Duration = Duration::from_millis(50);
const TOO_LATE: Duration = Duration::from_secs(10);

impl Robot {
    fn had_enough(&self) -> bool {
        self.mind.interrupted
            || !self.voice.is_there()
            || self.shared.leaving()
            || self.shared.stop.load(Ordering::Relaxed)
            || lock(&self.shared.view).muted
    }

    pub(super) fn chat_with(&mut self, friend: &str, topic: &str) -> Result<()> {
        let line = self.brain.friends.find(friend);
        let line = line.ok_or_else(|| Plain::error(format!("But I don't know a robot called {friend}.")))?;
        let (mut heard, mut talk): (Option<String>, _) = (None, Vec::new());
        for round in 1..=ROUNDS {
            self.begin(Phase::Thinking);
            if self.had_enough() {
                break;
            }
            let mine = match &heard {
                None => self.brain.open_chat(friend, topic),
                Some(words) => self.brain.chat_back(friend, words, round == ROUNDS),
            };
            if self.brain.errand.is_dropped() {
                break;
            }
            let mine = self.shared.faults.check(Step::Thinking, mine)?;
            let _ = self.shared.present(|view| view.mood = mine.mood);
            self.speak(&mine.text, &mine.spoken);
            if self.had_enough() {
                break;
            }
            let Some(answer) = self.wait_for(&line, &mine.text) else { break };
            match answer {
                Ok(words) => {
                    let words = crate::speech::plain(&words);
                    self.shared.change(|view| view.caption = format!("{friend}: {words}"));
                    talk.push((mine.text, words.clone()));
                    heard = Some(words);
                }
                Err(problem) if heard.is_none() => {
                    eprintln!("{friend}: {problem:#}");
                    return Err(Plain::error(format!("But {friend} can't talk right now.")));
                }
                Err(_) => break,
            }
        }
        self.brain.banter.end();
        self.brain.keep_chat(friend, &talk)
    }

    fn wait_for(&mut self, line: &Arc<dyn Line>, words: &str) -> Option<Result<String>> {
        let (done, answer) = sync_channel(1);
        let (line, name) = (line.clone(), self.brain.character.name.clone());
        let words = words.to_owned();
        std::thread::spawn(move || {
            let with = json!({"from": name, "words": words}).as_object().cloned().unwrap_or_default();
            let _ = done.send(line.call("chat", with));
        });
        self.shared.change(|view| view.phase = Phase::Listening);
        let mut listening = self.wake;
        let heard = loop {
            match answer.recv_timeout(if listening { Duration::ZERO } else { LOOK_UP }) {
                Ok(answer) => break Some(answer),
                Err(RecvTimeoutError::Disconnected) => break None,
                Err(RecvTimeoutError::Timeout) if self.had_enough() => break None,
                Err(RecvTimeoutError::Timeout) => {}
            }
            if listening {
                match self.ears.hears_name() {
                    Ok(called) => self.mind.interrupted |= called,
                    Err(_) => listening = false,
                }
            }
        };
        if !self.mind.interrupted {
            self.ears.rest();
        }
        heard
    }

    pub(super) fn visited(&mut self, visit: &Visit) -> Result<()> {
        if visit.came.elapsed() > TOO_LATE || lock(&self.shared.view).muted {
            return Ok(());
        }
        self.begin(Phase::Thinking);
        self.shared.present(|view| {
            view.mood = Mood::Curious;
            view.caption = format!("{}: {}", visit.from, visit.words);
        })?;
        let mine = self.brain.chat_back(&visit.from, &visit.words, false)?;
        self.shared.settle(|view| view.mood = mine.mood)?;
        self.speak(&mine.text, &mine.spoken);
        if !self.had_enough() {
            let _ = visit.answer.send(mine.text);
        }
        Ok(())
    }
}
