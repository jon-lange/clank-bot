use crate::lock;
use crate::robot::{Robot, Start};
use crate::state::Mood;
use anyhow::Result;
use std::sync::atomic::Ordering;
use std::time::Instant;

impl Robot {
    pub(super) fn pause(&mut self) -> Result<Option<Start>> {
        let view = lock(&self.shared.view);
        self.shared.let_go.store(false, Ordering::Relaxed);
        let is_stopped = view.muted || self.shared.stop.load(Ordering::Relaxed) || self.mind.asked_to_turn_off;
        self.mind.paused = !is_stopped && view.line.is_none();
        Ok(None)
    }

    pub(super) fn end_the_talk(&mut self) {
        self.ears.talk_ends();
        self.brain.stop_looking_back();
        let is_paused = std::mem::take(&mut self.mind.paused) && !self.shared.let_go.load(Ordering::Relaxed);
        if is_paused && self.ears.may_listen() {
            self.brain.look_back();
        }
    }

    fn should_let_go(&self) -> bool {
        let is_poked = lock(&self.shared.pokes).shown(Instant::now()).is_some();
        is_poked || self.shared.let_go.load(Ordering::Relaxed) || self.shared.stop.load(Ordering::Relaxed)
    }

    pub(super) fn has_something_to_ask(&mut self) -> bool {
        if self.should_let_go() {
            self.brain.stop_looking_back();
        }
        let may_ask = self.brain.has_found_something() && self.eyes.senses.sees_somebody();
        may_ask && (!self.wake || self.ears.room_is_quiet())
    }

    pub(super) fn ask_about_the_talk(&mut self) -> Result<()> {
        if self.should_let_go() || !self.may_chat() || lock(&self.shared.view).line.is_some() {
            return Ok(());
        }
        let Some(question) = self.brain.ask_about_the_talk() else { return Ok(()) };
        self.shared.change(|view| view.mood = Mood::Curious);
        self.speak_on(&question.text, &question.spoken);
        let listens = !self.mind.interrupted && self.may_chat();
        self.mind.person_began();
        let done = if listens { self.converse(Start::Chat) } else { Ok(()) };
        self.brain.stop_waiting_for_a_yes();
        done
    }
}

#[cfg(test)]
mod tests;
