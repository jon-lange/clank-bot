use crate::brain::list::Page;
use crate::faults::Step;
use crate::lock;
use crate::robot::{Robot, Shared};
use crate::state::{Phase, Rest, View};
use std::time::Instant;

fn has_room_for_the_list(view: &View) -> bool {
    let covered = view.card.is_some() || view.photo.is_some() || view.line.is_some() || view.trick.is_some();
    view.rest == Rest::Awake && !covered
}

impl Shared {
    pub fn open_notes(&self, now: Instant) -> Option<Page> {
        if !self.notes.is_open() {
            return None;
        }
        let (has_room, talking) = {
            let view = lock(&self.view);
            (has_room_for_the_list(&view), view.phase != Phase::Idle)
        };
        if self.bots.owners.is_stranger() || self.bots.owners.is_with_a_stranger() || self.goes_off() {
            self.notes.wipe();
            return None;
        }
        if !has_room {
            self.notes.close(now);
            return None;
        }
        self.notes.step(talking, now)
    }

    pub fn forget_the_note(&self, now: Instant) {
        let _ = self.faults.blame(Step::Memory, self.notes.forget_it(now));
    }

    pub(super) fn sees_a_stranger(&self, is_there: bool) {
        self.bots.owners.sees_a_stranger(is_there);
        if is_there && self.bots.owners.is_with_a_stranger() {
            self.put_notes_away();
        }
    }

    pub(super) fn put_notes_away(&self) {
        if self.notes.stop_telling() {
            self.stop_talk();
            self.change(|view| view.caption.clear());
        }
        self.notes.wipe();
    }
}

impl Robot {
    pub(super) fn let_the_list_go(&mut self) {
        self.brain.drop_questions();
        self.shared.notes.close(Instant::now());
    }

    pub(super) fn watch(&mut self, talking: bool) {
        let (awake, muted) = {
            let view = lock(&self.shared.view);
            (view.rest == Rest::Awake, view.muted)
        };
        let wanted = self.notice || self.follow && (talking || self.shared.notes.is_open());
        let wanted = wanted && awake && !muted && self.brain.dials.watching();
        if wanted {
            self.eyes.open();
        } else {
            self.eyes.close();
            self.shared.meet(None);
        }
    }
}
