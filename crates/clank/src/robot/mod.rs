mod answering;
mod company;
mod eyes;
mod mind;
mod phrases;
pub mod power;
mod senses;
pub mod shared;
mod speaking;
mod tricks;
mod welcome;

use crate::audio::ears::Ears;
use crate::audio::name::without_name;
use crate::audio::voice::Voice;
use crate::brain::Brain;
use crate::brain::topics::{asks_for_a_tour, is_yes, trick_in};
use crate::errand::Errand;
use crate::faults::{STEADY, Step};
use crate::lock;
pub use crate::robot::eyes::Eyes;
pub use crate::robot::mind::Mind;
use crate::robot::mind::Welcome;
use crate::robot::phrases::{is_enough, is_for_him, is_goodbye, is_noise};
use crate::robot::shared::title;
pub use crate::robot::shared::{Event, Shared, Visit};
use crate::state::{Card, Company, Mood, Phase, Rest, Sender, View};
use anyhow::Result;
use jiff::ZonedDateTime;
use jiff::civil::Time;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use tiny_skia::{Pixmap, PremultipliedColorU8};

const PATIENCE: f32 = 6.0;
const CHAT_PATIENCE: f32 = 4.0;
const TRY_MICROPHONE_AGAIN: Duration = Duration::from_secs(10);
const LOOK_AROUND: Duration = Duration::from_millis(300);
const BACK_AGAIN: &str = "It's me again.";

#[derive(Clone, Copy)]
enum Start {
    Pressed,
    Called,
    OnlyName,
    Chat,
}

fn picture(photo: &image::RgbImage) -> Option<Pixmap> {
    let mut picture = Pixmap::new(photo.width(), photo.height())?;
    for (to, from) in picture.pixels_mut().iter_mut().zip(photo.pixels()) {
        *to = PremultipliedColorU8::from_rgba(from[0], from[1], from[2], 255)?;
    }
    Some(picture)
}

pub struct Robot {
    pub brain: Brain,
    pub ears: Box<dyn Ears>,
    pub voice: Box<dyn Voice>,
    pub eyes: Eyes,
    pub shared: Arc<Shared>,
    pub chimes: bool,
    pub wake: bool,
    pub chat: bool,
    pub follow: bool,
    pub notice: bool,
    pub quiet: Option<(Time, Time)>,
    pub power_off: Box<dyn FnMut() -> Result<()> + Send>,
    pub mind: Mind,
}

fn is_night(quiet: Option<(Time, Time)>, now: Time) -> bool {
    quiet.is_some_and(|(from, to)| if from <= to { from <= now && now < to } else { from <= now || now < to })
}

impl Robot {
    pub fn run(mut self, events: &Receiver<Event>) {
        self.shared.change(|view| view.caption = "Waking up. The first time takes a few minutes.".into());
        let awake = self.shared.faults.check(Step::Hearing, self.ears.load());
        self.shared.change(|view| (view.caption.clear(), view.mood = Mood::Happy).1);
        self.excuse(awake);
        if self.is_new() {
            self.mind.welcome = Welcome::Due;
        }
        while self.live(events) {}
    }

    fn live(&mut self, events: &Receiver<Event>) -> bool {
        while let Some(event) = self.next(events)
            && !self.shared.leaving()
        {
            if !matches!(event, Event::Called) {
                self.ears.rest();
            }
            self.handle(event);
        }
        self.obeys_the_panel()
    }

    fn next(&mut self, events: &Receiver<Event>) -> Option<Event> {
        let mut deaf: Option<Instant> = None;
        loop {
            if let Some(ring) = self.keep_time() {
                return Some(ring);
            }
            self.watch(false);
            self.show_what_waited();
            if self.may_welcome() {
                return Some(Event::Welcome);
            }
            while let Ok(event) = events.try_recv() {
                self.mind.queue(event);
            }
            let showing = lock(&self.shared.view).card.is_some();
            if let Some(event) = self.mind.next(showing) {
                return Some(event);
            }
            self.own_up();
            let listening = self.wake && !lock(&self.shared.view).muted;
            if !listening {
                self.ears.rest();
                self.mind.hearing = None;
            }
            let listening = listening && deaf.is_none_or(|since| since.elapsed() > TRY_MICROPHONE_AGAIN);
            let pause = if listening { Duration::ZERO } else { LOOK_AROUND };
            match events.recv_timeout(pause) {
                Ok(event) => {
                    self.mind.queue(event);
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return None,
                Err(RecvTimeoutError::Timeout) if !listening => continue,
                Err(RecvTimeoutError::Timeout) => {}
            }
            match self.ears.hears_name() {
                Ok(true) => return Some(Event::Called),
                Ok(false) => {
                    deaf = None;
                    if self.mind.hearing.get_or_insert_with(Instant::now).elapsed() >= STEADY {
                        self.shared.faults.worked(Step::Hearing);
                    }
                }
                Err(problem) => {
                    self.mind.hearing = None;
                    if deaf.replace(Instant::now()).is_none() {
                        self.shared.faults.failed(Step::Hearing, &problem);
                    }
                }
            }
        }
    }

    fn may_welcome(&self) -> bool {
        let view = lock(&self.shared.view);
        let here = view.company == Company::Here && view.rest == Rest::Awake && !view.muted;
        self.mind.welcome == Welcome::Due && here
    }

    fn show_what_waited(&mut self) {
        let awake = lock(&self.shared.view).rest == Rest::Awake;
        if awake && self.mind.holds() && !self.shared.bots.owners.is_stranger() {
            self.wake_up();
        }
    }

    fn keep_time(&mut self) -> Option<Event> {
        let now = ZonedDateTime::now();
        let night = is_night(self.quiet, now.time());
        if self.mind.line_went_quiet() {
            self.mind.expect(None);
            self.shared.change(|view| view.line = None);
        }
        let (rest, showing) = {
            let view = lock(&self.shared.view);
            (view.rest, view.card.is_some() || view.photo.is_some())
        };
        if self.mind.words_passed(&lock(&self.shared.view).caption) {
            self.shared.change(|view| view.caption.clear());
        }
        if self.mind.mood_passed() {
            self.shared.change(|view| view.mood = Mood::Neutral);
        }
        if self.mind.trick_passed() {
            self.shared.change(|view| view.trick = None);
        }
        match rest {
            Rest::Awake if night && self.mind.should_sleep(rest, showing) => {
                self.shared.change(|view| view.rest = Rest::Night)
            }
            Rest::Night if !night => self.wake_up(),
            _ => {}
        }
        self.due().map(Event::Ring)
    }

    fn due(&mut self) -> Option<String> {
        let due = self.brain.timers.due(&ZonedDateTime::now());
        self.shared.faults.blame(Step::Memory, due).ok().flatten()
    }

    fn wake_up(&mut self) {
        self.shared.change(|view| view.rest = Rest::Awake);
        for event in self.mind.release() {
            self.shared.tell(event);
        }
    }

    pub fn handle(&mut self, event: Event) {
        self.shared.stop.store(self.shared.leaving(), Ordering::Relaxed);
        self.shared.called.store(matches!(event, Event::Called), Ordering::Relaxed);
        self.shared.change(|view| (view.guilt, view.trick) = (None, None));
        let stranger = self.put_private_things_away();
        let rest = lock(&self.shared.view).rest;
        let resting = rest != Rest::Awake;
        self.mind.acted = Some(Instant::now());
        if matches!(event, Event::Card { .. }) {
            self.shared.card_taken();
        } else {
            self.mind.hushed = false;
        }
        let done = match event {
            Event::Card { job: Some(job), .. } if !self.shared.may_tell(&job) => Ok(()),
            Event::Card { job: None, .. } | Event::Noticed { urgent: false, .. } if stranger => {
                self.mind.hold(event);
                Ok(())
            }
            Event::Card { .. } if resting => {
                self.mind.hold(event);
                Ok(())
            }
            Event::Ring(words) if resting => {
                self.shared.change(|view| view.rest = Rest::Awake);
                self.ring(&words);
                self.shared.change(|view| view.rest = rest);
                Ok(())
            }
            Event::Back(_) | Event::Morning(_) | Event::Visit(_) if resting => Ok(()),
            event => {
                self.wake_up();
                self.act(event)
            }
        };
        self.excuse(done);
        while std::mem::take(&mut self.mind.interrupted) && !self.shared.leaving() {
            self.shared.stop.store(false, Ordering::Relaxed);
            self.wake_up();
            let done = self.converse(Start::Called);
            self.excuse(done);
        }
        self.shared.rest();
        self.brain.take_on(Errand::default());
        self.mind.rested = Some(Instant::now());
        if !stranger && self.shared.bots.owners.is_stranger() {
            self.shared.change(|view| view.caption.clear());
        }
        self.watch(false);
    }

    fn put_private_things_away(&mut self) -> bool {
        let stranger = self.shared.bots.owners.is_stranger();
        if stranger {
            let card = {
                let mut view = lock(&self.shared.view);
                view.photo = None;
                view.card.take_if(|card| card.from != Sender::Clank)
            };
            if let Some(card) = card {
                self.mind.hold(Event::Card { card, aloud: false, job: None });
            }
        }
        stranger
    }

    fn act(&mut self, event: Event) -> Result<()> {
        match event {
            Event::Quit => Ok(()),
            Event::Welcome => self.welcome(),
            Event::Back(_) | Event::Morning(_) if self.mind.just_met() => Ok(()),
            Event::Talk => self.converse(Start::Pressed),
            Event::Called => self.converse(Start::Called),
            Event::Ring(words) => {
                self.ring(&words);
                Ok(())
            }
            Event::Visit(visit) => self.visited(&visit),
            Event::Noticed { words, .. } => {
                self.point_out(&words);
                Ok(())
            }
            Event::Back(name) => {
                self.greet(name.as_deref());
                Ok(())
            }
            Event::Morning(name) => {
                self.good_morning(name.as_deref());
                Ok(())
            }
            Event::Card { card, aloud, job } => self.show_card(card, aloud, job.as_deref()),
        }
    }

    fn converse(&mut self, start: Start) -> Result<()> {
        let mut next = Ok(Some(start));
        while let Ok(Some(start)) = next {
            let first = self.mind.welcome != Welcome::Done;
            if first && matches!(start, Start::Pressed | Start::OnlyName) && !lock(&self.shared.view).muted {
                return self.welcome();
            }
            if let Some(words) = self.due() {
                self.ring(&words);
            }
            next = self.exchange(start);
        }
        self.mind.asked_to_turn_off = false;
        next.map(drop)
    }

    fn exchange(&mut self, start: Start) -> Result<Option<Start>> {
        match start {
            Start::Pressed | Start::Called => self.mind.person_began(),
            Start::OnlyName => {}
            Start::Chat if self.mind.may_go_on() => {}
            Start::Chat => return Ok(None),
        }
        if lock(&self.shared.view).muted {
            return Ok(None);
        }
        self.shared.change(|view| match start {
            Start::Chat => view.phase = Phase::Listening,
            Start::Pressed | Start::Called | Start::OnlyName => {
                *view = View {
                    phase: Phase::Listening,
                    muted: view.muted,
                    line: view.line.take(),
                    mood: view.mood,
                    watching: view.watching,
                    company: view.company,
                    ..View::default()
                };
            }
        });
        self.begin(Phase::Listening);
        if matches!(start, Start::Pressed | Start::OnlyName) {
            self.chime(true);
        }
        let patience = if matches!(start, Start::Chat) { CHAT_PATIENCE } else { PATIENCE };
        self.brain.follows_up = matches!(start, Start::Chat);
        self.watch(true);
        self.shared.take_nod();
        let sound = self.listen(patience, matches!(start, Start::Called))?;
        if lock(&self.shared.view).muted || self.shared.leaving() {
            return Ok(None);
        }
        let nodded = self.shared.take_nod() && !self.mind.asked_to_turn_off && !self.brain.needs_a_spoken_yes();
        if matches!(start, Start::Chat) && !nodded && (sound.is_empty() || self.shared.stop.load(Ordering::Relaxed)) {
            return Ok(None);
        }
        self.shared.begin_thinking()?;
        let began = Instant::now();
        let heard = if nodded { "Yes.".into() } else { self.transcribe(&sound)? };
        self.brain.errand.check()?;
        println!("heard in {:.2}s", began.elapsed().as_secs_f32());
        let name = &self.brain.character.name;
        let said = if matches!(start, Start::Called) { without_name(&heard, name) } else { heard.as_str() };
        match start {
            Start::Called if said.is_empty() => return Ok(Some(Start::OnlyName)),
            Start::Chat if said.is_empty() => return Ok(None),
            Start::Chat | Start::Called if is_enough(said) => {
                self.brain.drop_offer();
                return Ok(None);
            }
            Start::Chat if is_noise(said) && !self.mind.asked_to_turn_off && !self.brain.agrees_to_the_offer(said) => {
                return Ok(None);
            }
            _ => {}
        }
        if said.is_empty() {
            self.shared.settle(|view| (view.caption, view.mood) = ("I didn't catch that.".into(), Mood::Curious))?;
            return Ok(None);
        }
        self.mind.talked = Some(Instant::now());
        self.shared.present(|view| {
            view.caption = format!("You: {said}");
            (view.card, view.photo) = (None, None);
        })?;
        if std::mem::take(&mut self.mind.asked_to_turn_off) && is_yes(said) {
            self.shared.settle(|view| view.mood = Mood::Neutral)?;
            return self.turn_off().map(|()| None);
        }
        let waiting = self.route(said, matches!(start, Start::Called))?;
        Ok((!waiting && self.may_chat()).then_some(Start::Chat))
    }

    fn route(&mut self, said: &str, called: bool) -> Result<bool> {
        let line = lock(&self.shared.view).line.clone();
        let name = &self.brain.character.name;
        match line {
            Some(_) if is_goodbye(said, name) => {
                self.shared.settle(|view| (view.line, view.mood) = (None, Mood::Happy))?;
                self.speak(BACK_AGAIN, BACK_AGAIN);
            }
            Some(line) if !called && !is_for_him(said, name) => {
                if !self.brain.is_ai(&line) {
                    let job = self.brain.pass_on(&line, said)?;
                    self.mind.expect(Some(job));
                    return Ok(true);
                }
                let words = self.shared.faults.check(Step::Thinking, self.brain.talk_to(&line, said))?;
                self.shared.settle(|view| view.mood = Mood::Neutral)?;
                self.speak(&words, &words);
            }
            _ if asks_for_a_tour(said) && !self.shared.bots.owners.is_stranger() => self.welcome()?,
            _ => match trick_in(said) {
                Some(trick) => return self.perform(trick, said).map(|()| true),
                None => return self.respond(said),
            },
        }
        Ok(false)
    }

    fn begin(&mut self, phase: Phase) {
        self.brain.take_on(self.shared.begin(phase));
    }

    fn may_chat(&self) -> bool {
        (self.chat || self.mind.asked_to_turn_off)
            && lock(&self.shared.view).rest == Rest::Awake
            && !self.shared.stop.load(Ordering::Relaxed)
            && !lock(&self.shared.view).muted
    }

    fn watch(&mut self, talking: bool) {
        let (awake, muted) = {
            let view = lock(&self.shared.view);
            (view.rest == Rest::Awake, view.muted)
        };
        let wanted = self.notice || talking && self.follow;
        let wanted = wanted && awake && !muted && self.brain.dials.watching();
        if wanted {
            self.eyes.open();
        } else {
            self.eyes.close();
            self.shared.meet(None);
        }
    }

    fn show_card(&mut self, card: Card, aloud: bool, job: Option<&str>) -> Result<()> {
        let line = lock(&self.shared.view).line.clone();
        let expected = self.mind.was_expecting(job) && line.is_some();
        let mut words = if expected && line.is_some_and(|bot| title(&bot) == card.title) {
            card.text.clone()
        } else {
            format!("{}. {}", card.title, card.text)
        };
        self.shared.change(|view| {
            (view.card, view.photo, view.mood) = (Some(card), None, Mood::Curious);
            view.caption.clear();
        });
        if let Some(job) = job {
            words += &self.brain.how_to_answer(job);
            self.brain.bots.told(job)?;
        }
        self.mind.shown = (!aloud).then(Instant::now);
        if aloud && !self.mind.hushed {
            self.speak("", &crate::speech::plain(&words));
            self.mind.hushed = self.shared.stop.load(Ordering::Relaxed);
        }
        if aloud && expected && self.may_chat() { self.converse(Start::Chat) } else { Ok(()) }
    }
}

#[cfg(test)]
mod answering_tests;
#[cfg(test)]
mod attack_tests;
#[cfg(test)]
mod greeting_tests;
#[cfg(test)]
mod guilt_tests;
#[cfg(test)]
mod keep_tests;
#[cfg(test)]
mod palm_tests;
#[cfg(test)]
mod power_tests;
#[cfg(test)]
mod stranger_tests;
#[cfg(test)]
pub mod tests;
#[cfg(test)]
mod trick_tests;
#[cfg(test)]
mod welcome_tests;
