use crate::brain::memory::{Memory, Note};
use crate::lock;
use anyhow::Result;
use jiff::ToSpan;
use jiff::civil::Date;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const ON_A_PAGE: usize = 3;
const STAYS: Duration = Duration::from_secs(60);
const NUMBERS_LAST: Duration = Duration::from_secs(60);
const READ_AGAIN: Duration = Duration::from_millis(500);
const A_WORD_LASTS: Duration = Duration::from_secs(4);
const GONE: &str = "It's gone.";
const KEPT: &str = "I kept it.";

pub fn from_whom(note: &Note, today: Date) -> String {
    let day = note.day.as_ref().map(|day| match day.parse::<Date>() {
        Ok(date) if date == today => "today".into(),
        Ok(date) if date.checked_add(1.day()).is_ok_and(|next| next == today) => "yesterday".into(),
        Ok(date) if date.year() == today.year() => date.strftime("%-d %B").to_string(),
        Ok(date) => date.strftime("%-d %B %Y").to_string(),
        Err(_) => day.clone(),
    });
    let who = note.who.as_ref().map(|who| format!("from {who}"));
    [who, day].into_iter().flatten().collect::<Vec<_>>().join(", ")
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub rows: Vec<Note>,
    pub at: usize,
    pub pages: usize,
    pub fits: usize,
    pub total: usize,
    pub picked: Option<Note>,
    pub word: Option<&'static str>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Numbers {
    Unknown,
    Changed,
    Are(Vec<Note>),
}

struct Open {
    path: PathBuf,
    known: Vec<Note>,
    rows: Vec<Note>,
    at: usize,
    picked: Option<Note>,
    word: Option<(Instant, &'static str)>,
    used: Instant,
    read: Instant,
}

impl Open {
    fn pages(&self) -> usize {
        self.rows.len().div_ceil(ON_A_PAGE).max(1)
    }

    fn shown(&self) -> Vec<Note> {
        self.rows.iter().skip(self.at * ON_A_PAGE).take(ON_A_PAGE).cloned().collect()
    }

    fn follow(&mut self, notes: Vec<Note>) {
        self.rows.retain(|row| notes.contains(row));
        let fresh: Vec<_> = notes.iter().rev().filter(|note| !self.known.contains(note)).cloned().collect();
        self.rows.splice(0..0, fresh);
        self.picked.take_if(|picked| !notes.contains(picked));
        self.at = self.at.min(self.pages() - 1);
        self.known = notes;
    }
}

#[derive(Default)]
struct State {
    open: Option<Open>,
    last: Option<(Instant, Vec<Note>)>,
    heard: Option<Vec<Note>>,
    asked_aloud: Option<Note>,
    telling: bool,
}

impl State {
    fn numbered(&self, now: Instant) -> Option<Vec<Note>> {
        let last = self.last.as_ref().filter(|(since, _)| now.duration_since(*since) <= NUMBERS_LAST);
        self.open.as_ref().map(Open::shown).or_else(|| last.map(|(_, rows)| rows.clone()))
    }
}

#[derive(Default)]
pub struct NoteList {
    has_a_screen: AtomicBool,
    state: Mutex<State>,
}

impl NoteList {
    pub fn show_on_his_own_screen(&self) {
        self.has_a_screen.store(true, Ordering::Relaxed);
    }

    pub fn has_a_screen(&self) -> bool {
        self.has_a_screen.load(Ordering::Relaxed)
    }

    pub fn open(&self, path: &Path, known: &[Note], rows: Vec<Note>, now: Instant) {
        let (path, known) = (path.to_owned(), known.to_vec());
        let open = Open { path, known, rows, at: 0, picked: None, word: None, used: now, read: now };
        *lock(&self.state) = State { open: Some(open), ..State::default() };
    }

    pub fn is_open(&self) -> bool {
        lock(&self.state).open.is_some()
    }

    pub fn close(&self, now: Instant) {
        let mut state = lock(&self.state);
        if let Some(open) = state.open.take() {
            state.last = Some((now, open.shown()));
        }
    }

    pub fn wipe(&self) {
        *lock(&self.state) = State::default();
    }

    pub fn step(&self, talking: bool, now: Instant) -> Option<Page> {
        let mut state = lock(&self.state);
        let open = state.open.as_mut()?;
        if talking {
            open.used = now;
        }
        if now.duration_since(open.used) >= STAYS {
            drop(state);
            self.close(now);
            return None;
        }
        if now.duration_since(open.read) >= READ_AGAIN {
            open.read = now;
            if let Some(notes) = Memory::notes_in(&open.path) {
                open.follow(notes);
            }
        }
        open.word.take_if(|(since, _)| now.duration_since(*since) >= A_WORD_LASTS);
        let word = open.word.map(|(_, word)| word);
        Some(Page {
            rows: open.shown(),
            at: open.at,
            pages: open.pages(),
            fits: open.rows.len(),
            total: open.known.len(),
            picked: open.picked.clone(),
            word,
        })
    }

    pub fn turn_to(&self, page: usize, now: Instant) {
        let mut state = lock(&self.state);
        state.asked_aloud = None;
        if let Some(open) = &mut state.open {
            (open.at, open.used, open.picked) = (page.min(open.pages() - 1), now, None);
        }
    }

    pub fn turn(&self, older: bool, now: Instant) -> usize {
        let at = lock(&self.state).open.as_ref().map_or(0, |open| open.at);
        self.turn_to(if older { at + 1 } else { at.saturating_sub(1) }, now);
        lock(&self.state).open.as_ref().map_or(1, |open| open.at + 1)
    }

    pub fn pick(&self, note: &Note, now: Instant) {
        if let Some(open) = &mut lock(&self.state).open {
            (open.picked, open.used) = (Some(note.clone()), now);
        }
    }

    pub fn picked(&self) -> Option<Note> {
        lock(&self.state).open.as_ref().and_then(|open| open.picked.clone())
    }

    pub fn leave_another_than(&self, note: &Note) {
        if let Some(open) = &mut lock(&self.state).open {
            open.picked.take_if(|picked| picked != note);
        }
    }

    pub fn keep_it(&self, now: Instant) {
        let mut state = lock(&self.state);
        state.asked_aloud = None;
        if let Some(open) = &mut state.open {
            (open.picked, open.word, open.used) = (None, Some((now, KEPT)), now);
        }
    }

    pub fn forget_it(&self, now: Instant) -> Result<()> {
        let mut state = lock(&self.state);
        state.asked_aloud = None;
        let Some(open) = &mut state.open else { return Ok(()) };
        let Some(note) = open.picked.take() else { return Ok(()) };
        open.used = now;
        Memory::open(open.path.clone())?.forget(&note)?;
        open.rows.retain(|row| *row != note);
        open.known.retain(|known| *known != note);
        open.at = open.at.min(open.pages() - 1);
        open.word = Some((now, GONE));
        Ok(())
    }

    pub fn ask_aloud(&self, note: &Note, now: Instant) {
        lock(&self.state).asked_aloud = Some(note.clone());
        self.reads_aloud();
        self.pick(note, now);
    }

    pub fn reads_aloud(&self) {
        lock(&self.state).telling = true;
    }

    pub fn is_asking(&self) -> bool {
        lock(&self.state).asked_aloud.is_some()
    }

    pub fn still_asks_about(&self, text: &str) -> bool {
        lock(&self.state).asked_aloud.as_ref().is_some_and(|note| note.text == text)
    }

    pub fn stop_asking(&self) {
        let mut state = lock(&self.state);
        if state.asked_aloud.take().is_some()
            && let Some(open) = &mut state.open
        {
            open.picked = None;
        }
    }

    pub fn listen(&self, now: Instant) {
        let mut state = lock(&self.state);
        state.heard = state.numbered(now);
    }

    pub fn numbers(&self, now: Instant) -> Numbers {
        let mut state = lock(&self.state);
        let Some(rows) = state.numbered(now) else { return Numbers::Unknown };
        let is_as_heard = state.heard.take().is_none_or(|heard| heard == rows);
        if is_as_heard { Numbers::Are(rows) } else { Numbers::Changed }
    }

    pub fn rows(&self, now: Instant) -> Option<Vec<Note>> {
        lock(&self.state).numbered(now)
    }

    pub fn has_numbers(&self, now: Instant) -> bool {
        self.rows(now).is_some()
    }

    pub fn tell(&self, told: Vec<Note>, now: Instant) {
        let mut state = lock(&self.state);
        state.telling = !told.is_empty();
        if state.open.is_none() {
            (state.last, state.heard) = (Some((now, told)).filter(|(_, told)| !told.is_empty()), None);
        }
    }

    pub fn stop_telling(&self) -> bool {
        std::mem::take(&mut lock(&self.state).telling)
    }
}

#[cfg(test)]
mod tests;
