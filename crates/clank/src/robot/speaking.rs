use crate::audio::sound::chime;
use crate::faults::Step;
use crate::robot::answering::Mouth;
use crate::robot::shared::{Event, title};
use crate::robot::{Robot, Start};
use crate::state::{Card, Mood, Phase, Rest, Sender};
use crate::{Plain, lock};
use anyhow::Result;
use std::sync::atomic::Ordering;
use std::time::Instant;

const RINGS: usize = 3;
const AWAY: &str = "While my body was away: ";

#[derive(PartialEq, Eq)]
enum Delivered {
    Heard,
    Waits,
    CutOffAgain,
}

impl Robot {
    pub(super) fn show_what_waited(&mut self) {
        if self.voice.is_there() {
            for event in self.mind.unheard() {
                self.shared.tell(event);
            }
        }
        let awake = lock(&self.shared.view).rest == Rest::Awake;
        if awake && self.mind.holds() && !self.shared.bots.owners.is_stranger() {
            self.wake_up();
        }
    }

    pub(super) fn ring(&mut self, words: &str) {
        let card = Card { title: words.into(), text: String::new(), from: Sender::Clank };
        self.shared.change(|view| {
            (view.card, view.photo, view.mood) = (Some(card), None, Mood::Surprised);
            view.caption.clear();
        });
        let words_alone = words.strip_prefix(AWAY).unwrap_or(words);
        for _ in 0..RINGS {
            if self.shared.stop.load(Ordering::Relaxed) {
                break;
            }
            self.chime(true);
            match self.deliver(words_alone, words) {
                Delivered::Heard => {}
                Delivered::Waits => {
                    self.mind.say_later(Event::Ring(format!("{AWAY}{words_alone}")));
                    return;
                }
                Delivered::CutOffAgain => return,
            }
        }
        self.mind.forget_cut_off(words_alone);
    }

    pub(super) fn excuse(&mut self, done: Result<()>) {
        let Err(problem) = done else { return };
        if self.brain.errand.is_dropped() {
            return self.brain.take_back();
        }
        eprintln!("Clank had a problem: {problem:#}");
        let words = problem.downcast_ref::<Plain>().map(Plain::to_string);
        let words = words.unwrap_or_else(|| "Something went wrong. Please try again.".into());
        self.shared.change(|view| (view.caption, view.mood) = (words.clone(), Mood::Sad));
        self.speak(&words, &words);
    }

    pub(super) fn own_up(&mut self) {
        let passed = self.mind.guilt_passed();
        let mut view = lock(&self.shared.view);
        let free = view.rest == Rest::Awake && !view.muted && view.card.is_none() && view.line.is_none();
        view.guilt.take_if(|_| passed || !free);
        if free && view.guilt.is_none() {
            view.guilt = self.shared.faults.next();
            self.mind.guilty = view.guilt.map(|_| Instant::now());
        }
    }

    pub(super) fn greet(&mut self, name: Option<&str>) {
        let hello = &self.brain.character.hello;
        let words = hello.get(self.mind.greeted % hello.len().max(1)).cloned().unwrap_or_default();
        let words = name.map(|name| format!("{name}. {words}")).unwrap_or(words);
        self.mind.greeted += 1;
        self.shared.change(|view| view.mood = Mood::Happy);
        self.speak(&words, &words);
    }

    pub(super) fn good_morning(&mut self, name: Option<&str>) {
        let morning = &self.brain.character.morning;
        let line = morning.get(self.mind.greeted % morning.len().max(1)).cloned().unwrap_or_default();
        let name = name.map(|name| format!("{name}. ")).unwrap_or_default();
        let words = format!("{name}{line} {}", self.brain.weather.sentence());
        self.mind.greeted += 1;
        self.shared.change(|view| view.mood = Mood::Happy);
        self.speak(words.trim(), words.trim());
    }

    pub(super) fn point_out(&mut self, words: &str) {
        let card = Card { title: words.into(), text: String::new(), from: Sender::Clank };
        self.shared.change(|view| {
            (view.card, view.photo, view.mood) = (Some(card), None, Mood::Curious);
            view.caption.clear();
        });
        self.chime(true);
        self.speak("", words);
    }

    pub(super) fn chime(&self, rising: bool) {
        if self.chimes {
            let _ = self.shared.faults.blame(Step::Speaking, chime(rising, self.brain.dials.volume()));
        }
    }

    pub(super) fn speak(&mut self, shown: &str, spoken: &str) {
        self.is_heard(shown, spoken);
    }

    fn deliver(&mut self, message: &str, spoken: &str) -> Delivered {
        let there = self.voice.is_there();
        if self.is_heard("", spoken) {
            Delivered::Heard
        } else if there && self.mind.was_cut_off_before(message) {
            Delivered::CutOffAgain
        } else {
            Delivered::Waits
        }
    }

    fn is_heard(&mut self, shown: &str, spoken: &str) -> bool {
        self.brain.drop_questions();
        self.speak_on(shown, spoken)
    }

    pub(super) fn speak_on(&mut self, shown: &str, spoken: &str) -> bool {
        if self.shared.leaving() {
            return true;
        }
        if self.shared.settle(|view| (view.phase, view.caption) = (Phase::Speaking, shown.into())).is_err() {
            return true;
        }
        let (volume, shared) = (self.brain.dials.volume(), &self.shared);
        let (voice, ears) = (self.voice.as_mut(), self.ears.as_mut());
        let mouth = Mouth { voice, ears, shared, volume, wake: self.wake };
        let (said, called) = mouth.say(std::iter::once(spoken.to_owned()));
        self.mind.interrupted |= called;
        let lost = said.as_ref().is_err_and(Plain::is_refusal) && !shared.stop.load(Ordering::Relaxed);
        self.could_not_speak(said, if shown.is_empty() { spoken } else { shown });
        !lost
    }

    pub(super) fn could_not_speak(&self, said: Result<()>, words: &str) {
        let Err(problem) = self.shared.faults.check(Step::Speaking, said) else { return };
        let why = problem.downcast_ref::<Plain>().map_or("I can't speak right now.".into(), Plain::to_string);
        self.shared.change(|view| view.caption = format!("{why} {}", crate::speech::plain(words)));
    }

    pub(super) fn show_card(&mut self, card: Card, aloud: bool, job: Option<&str>) -> Result<()> {
        let line = lock(&self.shared.view).line.clone();
        let expected = self.mind.was_expecting(job) && line.is_some();
        let mut words = if expected && line.is_some_and(|bot| title(&bot) == card.title) {
            card.text.clone()
        } else {
            format!("{}. {}", card.title, card.text)
        };
        self.shared.change(|view| {
            (view.card, view.photo, view.mood) = (Some(card.clone()), None, Mood::Curious);
            view.caption.clear();
        });
        if let Some(job) = job {
            words += &self.brain.how_to_answer(job);
        }
        self.mind.shown = (!aloud).then(Instant::now);
        if aloud && !self.mind.hushed {
            let message = format!("{}. {}", card.title, card.text);
            let delivered = self.deliver(&message, &crate::speech::plain(&words));
            if delivered != Delivered::Heard {
                let aloud = delivered == Delivered::Waits;
                self.mind.say_later(Event::Card { card, aloud, job: job.map(Into::into) });
                return Ok(());
            }
            self.mind.forget_cut_off(&message);
            self.mind.hushed = self.shared.stop.load(Ordering::Relaxed);
        }
        if let Some(job) = job {
            self.brain.bots.told(job)?;
        }
        if aloud && expected && self.may_chat() { self.converse(Start::Chat) } else { Ok(()) }
    }
}
