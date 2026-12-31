use crate::audio::sound::{Microphone, Room};
use crate::{Plain, lock};
use anyhow::Result;
use botstack_audio::{UPLINK_FRAME, UPLINK_RATE};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

pub const LOST: &str = "I lost the link to my body.";
const CANNOT_HEAR: &str = "I can't hear my body. Touch it to try again.";
const NOT_TOUCHED: &str = "I listen only after a touch on my body.";
const A_TOUCH_LASTS: Duration = Duration::from_secs(5);
const MOST_BLOCKS: usize = 256;
const GLANCE: Duration = Duration::from_millis(20);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Talk {
    #[default]
    No,
    Touched(Instant),
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speech {
    Start,
    End,
    Cancel,
}

pub enum Out {
    Speech(Speech),
    Sound(Vec<u8>),
}

#[derive(Default)]
struct State {
    seat: u64,
    name: Option<String>,
    ready: bool,
    talk: Talk,
    opened: u64,
    microphone: Option<SyncSender<Vec<f32>>>,
    voice: VecDeque<Out>,
    played: bool,
}

#[derive(Default)]
pub struct Line {
    state: Mutex<State>,
    news: Condvar,
}

impl State {
    fn leave(&mut self) {
        *self = Self { seat: self.seat + 1, opened: self.opened, ..Self::default() };
    }
}

pub struct Seat {
    line: Arc<Line>,
    number: u64,
}

struct Closing(Arc<Line>, u64);

impl Drop for Closing {
    fn drop(&mut self) {
        let mut state = lock(&self.0.state);
        if state.opened == self.1 {
            state.microphone = None;
        }
    }
}

impl Line {
    pub fn sit(self: &Arc<Self>, name: &str) -> Option<Seat> {
        let mut state = lock(&self.state);
        if state.name.as_ref().is_some_and(|here| here != name) {
            return None;
        }
        *state = State { seat: state.seat + 1, name: Some(name.into()), opened: state.opened, ..State::default() };
        self.news.notify_all();
        Some(Seat { line: self.clone(), number: state.seat })
    }

    pub fn microphone_is_open(&self) -> bool {
        lock(&self.state).microphone.is_some()
    }

    pub fn begin_speech(&self) -> Result<u64> {
        let mut state = lock(&self.state);
        if !state.ready {
            return Err(Plain::refusal(LOST));
        }
        state.voice.push_back(Out::Speech(Speech::Start));
        Ok(state.seat)
    }

    pub fn say(&self, seat: u64, packet: Vec<u8>) {
        let mut state = lock(&self.state);
        if state.seat == seat && state.ready {
            state.voice.push_back(Out::Sound(packet));
        }
    }

    pub fn end_speech(&self, seat: u64, how: Speech) {
        let mut state = lock(&self.state);
        if state.seat != seat || !state.ready {
            return;
        }
        if how == Speech::Cancel {
            state.voice.retain(|out| !matches!(out, Out::Sound(_)));
        }
        state.played = false;
        state.voice.push_back(Out::Speech(how));
    }

    pub fn was_played(&self, seat: u64) -> Result<()> {
        let mut state = lock(&self.state);
        if state.seat == seat && state.played {
            return Ok(());
        }
        if state.seat == seat {
            state.leave();
        }
        Err(Plain::refusal(LOST))
    }

    pub fn is_ready(&self) -> bool {
        lock(&self.state).ready
    }

    pub fn wait(&self, seat: u64, until: Instant, stop: &AtomicBool, enough: impl Fn(bool) -> bool) -> Result<()> {
        let mut state = lock(&self.state);
        loop {
            if state.seat != seat || !state.ready {
                return Err(Plain::refusal(LOST));
            }
            if enough(state.played) || stop.load(Ordering::Relaxed) || Instant::now() >= until {
                return Ok(());
            }
            let left = until.saturating_duration_since(Instant::now()).min(GLANCE);
            state = self.news.wait_timeout(state, left).unwrap_or_else(PoisonError::into_inner).0;
        }
    }
}

impl Seat {
    fn mine<T>(&self, change: impl FnOnce(&mut State) -> T) -> Option<T> {
        let mut state = lock(&self.line.state);
        let changed = (state.seat == self.number).then(|| change(&mut state));
        self.line.news.notify_all();
        changed
    }

    pub fn is_taken(&self) -> bool {
        self.mine(|_| ()).is_none()
    }

    pub fn ready(&self) {
        self.mine(|state| state.ready = true);
    }

    pub fn touched(&self) {
        self.mine(|state| {
            if state.talk != Talk::Open {
                state.talk = Talk::Touched(Instant::now());
            }
        });
    }

    pub fn let_go(&self) {
        self.mine(|state| {
            state.talk = Talk::No;
            state.microphone.as_ref().map(|microphone| microphone.try_send(vec![0.0; UPLINK_FRAME]))
        });
    }

    pub fn hears(&self, sound: Vec<f32>) {
        self.mine(|state| state.microphone.as_ref().map(|microphone| microphone.try_send(sound)));
    }

    pub fn wants_sound(&self) -> bool {
        self.mine(|state| state.microphone.is_some()).unwrap_or(false)
    }

    pub fn played(&self) {
        self.mine(|state| state.played = true);
    }

    pub fn next(&self) -> Option<Out> {
        self.mine(|state| state.voice.pop_front()).flatten()
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        self.mine(State::leave);
    }
}

pub struct FarRoom(pub Arc<Line>);

impl Room for FarRoom {
    fn open(&self) -> Result<Microphone> {
        let mut state = lock(&self.0.state);
        if !state.ready {
            return Err(Plain::refusal(LOST));
        }
        if state.talk != Talk::Open {
            return Err(Plain::refusal(NOT_TOUCHED));
        }
        let (sender, blocks) = sync_channel(MOST_BLOCKS);
        state.opened += 1;
        state.microphone = Some(sender);
        Ok(Microphone::far(blocks, UPLINK_RATE, Box::new(Closing(self.0.clone(), state.opened)), CANNOT_HEAR))
    }

    fn may_listen(&self) -> bool {
        lock(&self.0.state).talk == Talk::Open
    }

    fn talk_begins(&self) {
        let mut state = lock(&self.0.state);
        state.talk = match state.talk {
            Talk::Touched(when) if when.elapsed() < A_TOUCH_LASTS => Talk::Open,
            _ => Talk::No,
        };
    }

    fn talk_ends(&self) {
        let mut state = lock(&self.0.state);
        if state.talk == Talk::Open {
            state.talk = Talk::No;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_microphone_opens_only_in_a_talk_that_a_fresh_touch_began() {
        let line = Arc::new(Line::default());
        let room = FarRoom(line.clone());
        let words = |room: &FarRoom| room.open().err().map(|problem| problem.to_string());
        assert_eq!(words(&room), Some(LOST.into()));
        let seat = line.sit("desk").unwrap();
        seat.ready();
        room.talk_begins();
        assert_eq!(words(&room), Some(NOT_TOUCHED.into()), "a talk began without a touch");
        seat.touched();
        room.talk_ends();
        assert_eq!(words(&room), Some(NOT_TOUCHED.into()));
        room.talk_begins();
        let microphone = room.open().unwrap();
        seat.hears(vec![0.5]);
        assert_eq!(microphone.next().unwrap(), [0.5]);
        drop(microphone);
        assert!(!line.microphone_is_open() && !seat.wants_sound());
        assert!(room.open().is_ok(), "the talk goes on");
        room.talk_ends();
        assert_eq!(words(&room), Some(NOT_TOUCHED.into()), "the talk went on after its end");
        lock(&line.state).talk = Talk::Touched(Instant::now().checked_sub(A_TOUCH_LASTS).unwrap());
        room.talk_begins();
        assert!(!room.may_listen(), "an old touch opened the microphone");
    }

    #[test]
    fn a_body_that_goes_takes_the_talk_along_and_another_must_wait_its_turn() {
        let line = Arc::new(Line::default());
        let room = FarRoom(line.clone());
        let desk = line.sit("desk").unwrap();
        desk.ready();
        desk.touched();
        room.talk_begins();
        let microphone = room.open().unwrap();
        assert!(line.sit("shelf").is_none());
        let again = line.sit("desk").unwrap();
        assert!(desk.is_taken() && !again.is_taken() && !room.may_listen());
        assert!(Plain::is_refusal(&microphone.next().unwrap_err()));
        drop(desk);
        assert!(!again.is_taken());
        drop(again);
        assert!(line.sit("shelf").is_some());
    }

    #[test]
    fn stopping_drops_every_sound_that_still_waits() {
        let line = Arc::new(Line::default());
        let desk = line.sit("desk").unwrap();
        assert!(line.begin_speech().is_err());
        desk.ready();
        let seat = line.begin_speech().unwrap();
        line.say(seat, vec![1]);
        line.say(seat, vec![2]);
        line.end_speech(seat, Speech::Cancel);
        let left: Vec<_> = std::iter::from_fn(|| desk.next()).collect();
        assert!(matches!(left[..], [Out::Speech(Speech::Start), Out::Speech(Speech::Cancel)]));
    }
}
