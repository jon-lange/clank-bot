use crate::audio::model::{Model, RATE};
use crate::audio::name::{Spotter, has_gone_quiet, without_name};
use crate::audio::sound::{Meter, Microphone, Room, ThisRoom, loudness, shrink};
use crate::config::Config;
use crate::speech::bare;
use anyhow::{Context, Result};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::ScopedJoinHandle;

const TICK: f32 = 0.1;
const GUESS_AFTER: f32 = 0.2;
const SENTENCE_ENDS: f32 = 0.5;
const SILENCE_ENDS: f32 = 1.0;
const UNFINISHED_ENDS: f32 = 1.3;
const MAY_TALK_AGAIN: f32 = 0.3;
const HALF_A_TICK: f32 = TICK / 2.0;
const KEPT_BEFORE: f32 = 1.5;
const LONGEST: f32 = 20.0;
const OVER_THE_ROOM: f32 = 2.0;
const BESIDE_THE_LOUDEST: f32 = 0.3;
const SURE_AFTER: usize = 2;
const FAINTEST_VOICE: f32 = 0.002;
const MORE_FOLLOWS: [&str; 14] =
    ["and", "but", "or", "so", "because", "the", "a", "an", "to", "of", "with", "for", "um", "uh"];

pub trait Ears: Send {
    fn load(&mut self) -> Result<()>;
    fn hears_name(&mut self) -> Result<bool>;
    fn rest(&mut self);
    fn record(&mut self, patience: f32, stop: &AtomicBool, meter: &Meter) -> Result<Vec<f32>>;
    fn transcribe(&mut self, sound: &[f32]) -> Result<String>;
    fn may_listen(&self) -> bool {
        true
    }
    fn talk_begins(&mut self) {}
    fn talk_ends(&mut self) {}
    fn room_is_quiet(&mut self) -> bool {
        true
    }

    fn record_and_tell(
        &mut self,
        patience: f32,
        stop: &AtomicBool,
        meter: &Meter,
        _: &mut dyn FnMut(&str),
    ) -> Result<Vec<f32>> {
        self.record(patience, stop, meter)
    }
}

fn is_finished(said: &str) -> bool {
    let last = said.split_whitespace().last().map(bare).unwrap_or_default();
    said.ends_with(['.', '!', '?']) && !said.ends_with("...") && !MORE_FOLLOWS.contains(&last.as_str())
}

fn quiet_needed(said: Option<&str>) -> f32 {
    match said {
        None | Some("") => SILENCE_ENDS,
        Some(said) if is_finished(said) => SENTENCE_ENDS,
        Some(_) => UNFINISHED_ENDS,
    }
}

fn goes_on_after_the_name(called: bool, said: Option<&str>, name: &str) -> bool {
    called && said.is_some_and(|said| without_name(said, name).is_empty())
}

fn take_over((microphone, mut sound): (Microphone, Vec<f32>), goes_on: bool) -> (Microphone, Vec<f32>, usize) {
    if goes_on {
        sound.extend(microphone.waiting());
    }
    let judged = if goes_on { sound.len() } else { 0 };
    (microphone, sound, judged)
}

struct Endpoint {
    patience: f32,
    time: f32,
    quiet: f32,
    floor: f32,
    loudest: f32,
    talked: usize,
}

impl Endpoint {
    fn new(patience: f32) -> Self {
        Self { patience, time: 0.0, quiet: 0.0, floor: f32::INFINITY, loudest: 0.0, talked: 0 }
    }

    fn finished(&mut self, level: f32, voice: bool, said: Option<&str>) -> bool {
        self.time += TICK;
        self.floor = (self.floor * 1.02).min(level);
        if voice {
            self.loudest = self.loudest.max(level);
        }
        let room = self.floor * OVER_THE_ROOM;
        let near = room.min(self.loudest * BESIDE_THE_LOUDEST).max(FAINTEST_VOICE);
        if voice && level > near {
            (self.talked, self.quiet) = (self.talked + 1, 0.0);
        } else {
            self.quiet += TICK;
        }
        let needed = match self.heard() {
            true if level > room.max(FAINTEST_VOICE) => quiet_needed(said) + MAY_TALK_AGAIN,
            true => quiet_needed(said),
            false => self.patience,
        };
        self.time >= LONGEST || self.quiet + HALF_A_TICK >= needed
    }

    fn heard(&self) -> bool {
        self.talked >= SURE_AFTER
    }

    fn talking(&self) -> bool {
        self.quiet == 0.0
    }

    fn paused(&self) -> bool {
        self.heard() && self.quiet + HALF_A_TICK >= GUESS_AFTER
    }
}

#[derive(Default)]
struct Guess<'scope> {
    working: Option<ScopedJoinHandle<'scope, Result<String>>>,
    outdated: bool,
    said: Option<String>,
}

impl<'scope> Guess<'scope> {
    fn talked_on(&mut self) {
        (self.outdated, self.said) = (true, None);
    }

    fn collect(&mut self) {
        if let Some(Ok(Ok(said))) = self.working.take().map(ScopedJoinHandle::join)
            && !self.outdated
        {
            self.said = Some(said);
        }
    }

    fn news(&mut self) -> Option<&str> {
        if !self.working.as_ref().is_some_and(ScopedJoinHandle::is_finished) {
            return None;
        }
        self.collect();
        self.said.as_deref()
    }

    fn is_wanted(&self, paused: bool) -> bool {
        paused && self.working.is_none() && self.said.is_none()
    }

    fn work(&mut self, on: ScopedJoinHandle<'scope, Result<String>>) {
        (self.outdated, self.working) = (false, Some(on));
    }

    fn last(mut self) -> Option<String> {
        if !self.outdated {
            self.collect();
        }
        self.said.filter(|said| !said.is_empty())
    }
}

pub struct Listener {
    folder: PathBuf,
    model: Option<Model>,
    name: String,
    spotter: Option<Spotter>,
    room: Box<dyn Room>,
    open: Option<(Microphone, Vec<f32>)>,
    goes_on: bool,
    said: Option<String>,
}

impl Listener {
    pub fn new(config: &Config, name: &str) -> Self {
        Self {
            folder: config.data("models"),
            model: None,
            name: name.into(),
            spotter: None,
            room: Box::new(ThisRoom),
            open: None,
            goes_on: false,
            said: None,
        }
    }

    pub fn within(self, room: Box<dyn Room>) -> Self {
        Self { room, ..self }
    }

    pub fn listen_to(&mut self, microphone: Microphone) {
        self.open = Some((microphone, Vec::new()));
    }
}

impl Ears for Listener {
    fn may_listen(&self) -> bool {
        self.room.may_listen()
    }

    fn talk_begins(&mut self) {
        self.room.talk_begins();
    }

    fn talk_ends(&mut self) {
        self.room.talk_ends();
    }

    fn room_is_quiet(&mut self) -> bool {
        let (Some(model), Some((microphone, sound))) = (&self.model, &self.open) else { return false };
        let tick = (microphone.rate as f32 * TICK) as usize;
        let mut detector = model.detector();
        has_gone_quiet(sound, tick, |now| detector.hears_voice(&shrink(now, microphone.rate, RATE)))
    }

    fn load(&mut self) -> Result<()> {
        if self.model.is_none() {
            self.model = Some(Model::load(&self.folder, &self.name)?);
        }
        Ok(())
    }

    fn hears_name(&mut self) -> Result<bool> {
        if self.spotter.is_none() {
            self.spotter = Some(Spotter::new(&self.name)?);
        }
        if self.open.is_none() {
            self.open = Some((self.room.open()?, Vec::new()));
        }
        self.goes_on = false;
        let (Some(spotter), Some((microphone, before))) = (&mut self.spotter, &mut self.open) else { return Ok(false) };
        let block = match microphone.next() {
            Ok(block) => block,
            Err(problem) => {
                self.rest();
                return Err(problem);
            }
        };
        before.extend(&block);
        before.drain(..before.len().saturating_sub((microphone.rate as f32 * KEPT_BEFORE) as usize));
        Ok(spotter.hears(&block, microphone.rate))
    }

    fn rest(&mut self) {
        self.open = None;
        self.goes_on = false;
        if let Some(spotter) = &mut self.spotter {
            spotter.forget();
        }
    }

    fn record(&mut self, patience: f32, stop: &AtomicBool, meter: &Meter) -> Result<Vec<f32>> {
        self.record_and_tell(patience, stop, meter, &mut |_| {})
    }

    fn record_and_tell(
        &mut self,
        patience: f32,
        stop: &AtomicBool,
        meter: &Meter,
        tell: &mut dyn FnMut(&str),
    ) -> Result<Vec<f32>> {
        self.said = None;
        self.load()?;
        let (Some(model), name) = (&self.model, &self.name) else { return Ok(Vec::new()) };
        let (called, goes_on) = (self.open.is_some(), std::mem::take(&mut self.goes_on));
        let (microphone, mut sound, mut judged) = match self.open.take() {
            Some(open) => take_over(open, goes_on),
            None => (self.room.open()?, Vec::new(), 0),
        };
        let rate = microphone.rate;
        let tick = (rate as f32 * TICK) as usize;
        let (mut end, mut detector) = (Endpoint::new(patience), model.detector());
        let said = std::thread::scope(|scope| -> Result<Option<String>> {
            let mut guess = Guess::default();
            while !stop.load(Ordering::Relaxed) {
                sound.extend(microphone.next()?);
                let mut finished = false;
                while sound.len() - judged >= tick {
                    let now = &sound[judged..judged + tick];
                    let (level, voice) = (loudness(now), detector.hears_voice(&shrink(now, rate, RATE)));
                    meter.set(level * 12.0, voice);
                    let said = guess.said.as_deref().map(|said| without_name(said, name));
                    finished |= end.finished(level, voice, said);
                    judged += tick;
                    if end.talking() {
                        guess.talked_on();
                    }
                }
                if finished {
                    break;
                }
                if let Some(said) = guess.news()
                    && is_finished(without_name(said, name))
                {
                    tell(said);
                }
                if guess.is_wanted(end.paused()) {
                    let so_far = shrink(&sound, rate, RATE);
                    guess.work(scope.spawn(move || model.words(&so_far)));
                }
            }
            meter.heard_all();
            Ok(guess.last())
        })?;
        if goes_on_after_the_name(called && !stop.load(Ordering::Relaxed), said.as_deref(), name) {
            let last = sound.len().saturating_sub((rate as f32 * MAY_TALK_AGAIN) as usize);
            (self.open, self.goes_on) = (Some((microphone, sound[last..].to_vec())), true);
        }
        self.said = said;
        println!("quiet for {:.1}s, loudest voice {:.4}", end.quiet, end.loudest);
        Ok(if end.heard() { shrink(&sound, rate, RATE) } else { Vec::new() })
    }

    fn transcribe(&mut self, sound: &[f32]) -> Result<String> {
        if let Some(said) = self.said.take() {
            return Ok(said);
        }
        self.load()?;
        self.model.as_ref().context("the speech model is missing")?.words(sound)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listening_ends_a_second_after_speech() {
        let mut end = Endpoint::new(6.0);
        let ticks = [[(0.001, false); 5].as_slice(), &[(0.1, true); 10], &[(0.001, false); 30]].concat();
        assert_eq!(ticks.into_iter().position(|(level, voice)| end.finished(level, voice, None)), Some(24));
    }

    #[test]
    fn working_out_the_words_starts_once_the_last_word_has_faded() {
        let mut end = Endpoint::new(6.0);
        let paused = [true, true, false, false].map(|voice| {
            end.finished(0.1, voice, None);
            end.paused()
        });
        assert_eq!(paused, [false, false, false, true]);
    }

    #[test]
    fn a_voice_that_starts_again_is_not_cut_off_before_the_detector_knows() {
        let mut end = Endpoint::new(6.0);
        let pause =
            [[(0.1, true); 9].as_slice(), &[(0.001, false); 9], &[(0.05, false); 2], &[(0.05, true); 3]].concat();
        assert!(!pause.into_iter().any(|(level, voice)| end.finished(level, voice, None)));
    }

    #[test]
    fn a_noise_after_speech_does_not_keep_the_microphone_open() {
        let mut end = Endpoint::new(6.0);
        let ticks = [[(0.1, true); 9].as_slice(), &[(0.001, false); 5], &[(0.05, false); 30]].concat();
        assert_eq!(ticks.into_iter().position(|(level, voice)| end.finished(level, voice, None)), Some(21));
    }

    #[test]
    fn an_early_guess_without_words_is_not_the_answer() {
        let last = |said: &str| Guess { said: Some(said.into()), ..Guess::default() }.last();
        assert_eq!([last("Stop."), last("")], [Some("Stop.".into()), None]);
    }

    #[test]
    fn after_only_his_name_the_microphone_stays_open_for_the_order() {
        let goes_on = |called, said| goes_on_after_the_name(called, said, "Clank");
        assert!(goes_on(true, Some("Hey Clank.")) && goes_on(true, Some("Hey Clank!")));
        assert!(!goes_on(false, Some("Hey Clank.")), "a talk that a touch began closes the microphone each time");
        assert!(!goes_on(true, Some("Hey Clank, remember that I like coffee.")) && !goes_on(true, None));
    }

    #[test]
    fn a_chime_between_his_name_and_the_order_is_kept_but_never_taken_for_a_voice() {
        for (goes_on, judged) in [(true, 5), (false, 0)] {
            let (blocks, microphone) = std::sync::mpsc::sync_channel(8);
            blocks.send(vec![0.2; 3]).unwrap();
            let open = (Microphone::pretend(microphone, 48000), vec![0.1; 2]);
            let (_, sound, from) = take_over(open, goes_on);
            assert_eq!((from, sound.starts_with(&[0.1, 0.1])), (judged, true));
        }
    }

    #[test]
    fn silence_ends_without_hearing_anything() {
        let mut end = Endpoint::new(6.0);
        assert_eq!((0..200).position(|_| end.finished(0.001, false, None)), Some(59));
        assert!(!end.heard());
    }

    #[test]
    fn a_quiet_voice_is_heard_even_when_it_starts_at_once() {
        let mut end = Endpoint::new(6.0);
        assert!([[true; 10], [false; 10]].concat().into_iter().any(|voice| end.finished(0.004, voice, None)));
        assert!(end.heard());
    }

    #[test]
    fn a_fan_that_starts_while_he_listens_does_not_keep_the_microphone_open() {
        let mut end = Endpoint::new(6.0);
        let fan = [[0.001; 5].as_slice(), &[0.05; 195]].concat();
        assert_eq!(fan.into_iter().position(|level| end.finished(level, false, None)), Some(59));
        assert!(!end.heard());
    }

    #[test]
    fn a_soft_voice_beside_a_fan_is_not_cut_off() {
        let mut end = Endpoint::new(6.0);
        let fan_and_voice = [[(0.02, false); 5], [(0.06, true); 5], [(0.03, true); 5], [(0.03, true); 5]].concat();
        assert!(!fan_and_voice.into_iter().any(|(level, voice)| end.finished(level, voice, Some("Stop."))));
    }

    #[test]
    fn the_soft_end_of_a_word_is_heard_in_a_quiet_room() {
        let mut end = Endpoint::new(6.0);
        let word = [[(0.001, false); 5], [(0.1, true); 5], [(0.02, true); 5]].concat();
        assert!(!word.into_iter().any(|(level, voice)| end.finished(level, voice, Some("Stop."))));
        assert!(end.talking());
    }

    #[test]
    fn a_far_television_does_not_keep_the_microphone_open() {
        let mut end = Endpoint::new(6.0);
        let ticks = [[(0.015, true); 5].as_slice(), &[(0.1, true); 10], &[(0.015, true); 40]].concat();
        assert_eq!(ticks.into_iter().position(|(level, voice)| end.finished(level, voice, None)), Some(24));
    }

    #[test]
    fn a_finished_sentence_ends_sooner_than_an_unfinished_one() {
        let quiet_after = |said: Option<&str>| {
            let mut end = Endpoint::new(6.0);
            assert!((0..10).all(|_| !end.finished(0.1, true, None)));
            (1..30).find(|_| end.finished(0.001, false, said)).unwrap()
        };
        let after = |said: &str| quiet_after(Some(without_name(said, "Clank")));
        assert_eq!(quiet_after(None), 10);
        assert_eq!(["Hey Clank, what time is it?", "Stop!", "Yes."].map(after), [5, 5, 5]);
        assert_eq!(["Hey Clank.", ""].map(after), [10, 10]);
        assert_eq!(["Tell Sam that", "I went to the...", "Buy milk and.", "Well,"].map(after), [13; 4]);
    }
}
