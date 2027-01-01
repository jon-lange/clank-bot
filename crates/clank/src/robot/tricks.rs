use crate::bots::Status;
use crate::brain::Reply;
use crate::lock;
use crate::robot::mind::Welcome;
use crate::robot::shared::{Event, minds_a_poke};
use crate::robot::{Robot, Shared, is_night};
use crate::state::{Mood, Phase, Poke, Trick};
use crate::store::random;
use anyhow::Result;
use jiff::ZonedDateTime;
use std::sync::atomic::Ordering;
use std::time::Instant;

const UP_IT_GOES: &str = "Up it goes.";

impl Shared {
    pub fn tap(&self) {
        if self.is_poked_again() {
            self.stop_talk();
            self.change(|view| view.caption.clear());
            self.tell(Event::Poked);
        } else {
            self.touch();
        }
    }

    #[cfg(test)]
    pub fn finger_taps(&self, count: usize) {
        for _ in 0..count {
            self.finger_rests();
            self.tap();
        }
    }

    #[cfg(test)]
    pub fn finger_rests(&self) {
        lock(&self.pokes).wait(std::time::Duration::from_millis(120));
    }

    fn is_poked_again(&self) -> bool {
        let (minds, phase) = {
            let view = lock(&self.view);
            (minds_a_poke(&view) && !view.caption.ends_with('?'), view.phase)
        };
        let a_bot_asks = self.bots.open_jobs().iter().any(|job| matches!(job.status, Status::Asking(_)));
        let mut pokes = lock(&self.pokes);
        if !minds || a_bot_asks || self.goes_off() || self.asks_something.load(Ordering::Relaxed) {
            pokes.forget();
            return false;
        }
        let words = matches!(phase, Phase::Listening | Phase::Thinking) && self.meter.has_heard_a_voice();
        pokes.tap(Instant::now(), words)
    }
}

impl Robot {
    pub(super) fn note_what_he_asks(&self) {
        let meets = self.mind.welcome != Welcome::Done || self.mind.touring;
        let asks = meets || self.mind.asked_to_turn_off || self.brain.awaits_an_answer();
        self.shared.asks_something.store(asks, Ordering::Relaxed);
    }

    pub(super) fn is_fed_up(&self) -> Option<Poke> {
        let quiet = is_night(self.quiet, ZonedDateTime::now().time());
        let minds = minds_a_poke(&lock(&self.shared.view));
        if quiet || !minds { None } else { lock(&self.shared.pokes).complains(Instant::now()) }
    }

    pub(super) fn complain(&mut self, poke: Poke) {
        let mad = poke == Poke::Mad;
        let lines = if mad { &self.brain.character.mad } else { &self.brain.character.poked };
        let turn = &mut self.mind.complaints[usize::from(mad)];
        let words = lines.get(*turn % lines.len().max(1)).cloned().unwrap_or_default();
        *turn += 1;
        if lock(&self.shared.pokes).hand_is_gone(Instant::now()) {
            self.speak(&words, &words);
        }
        lock(&self.shared.pokes).complained(Instant::now());
    }

    pub(super) fn perform(&mut self, trick: Trick, said: &str) -> Result<()> {
        self.brain.drop_questions();
        self.shared.settle(|view| view.mood = Mood::Neutral)?;
        match trick {
            Trick::Faces | Trick::Pong | Trick::Corner => self.speak("", "Watch."),
            Trick::Staring => self.speak("", "Go."),
            Trick::Game => self.speak("", "This."),
            Trick::Toss | Trick::Landed { .. } => return self.flip_a_coin(said),
        }
        if let Some(name) = trick.word() {
            self.brain.keep_words(said, &format!("Watch. [play: {name}]"))?;
        }
        self.shared.change(|view| view.trick = Some(trick));
        Ok(())
    }

    pub(super) fn plays(&self, reply: &Reply) -> bool {
        let leaves = reply.sleep || reply.off || reply.call.is_some() || reply.friend.is_some();
        let is_stopped = self.shared.stop.load(Ordering::Relaxed);
        let trick = reply.plays.filter(|_| !leaves && !is_stopped && !self.brain.awaits_an_answer());
        if trick.is_some() {
            self.shared.change(|view| {
                view.trick = trick;
                if view.caption == reply.text {
                    view.caption.clear();
                }
            });
        }
        trick.is_some()
    }

    fn flip_a_coin(&mut self, said: &str) -> Result<()> {
        let heads = random()? < 0.5;
        self.shared.change(|view| view.trick = Some(Trick::Toss));
        self.speak(UP_IT_GOES, UP_IT_GOES);
        self.shared.change(|view| view.trick = Some(Trick::Landed { heads }));
        let result = if heads { "Heads." } else { "Tails." };
        self.speak(result, result);
        self.brain.keep_words(said, result)
    }
}
