use super::{Brain, Reply, has_a_word};
use crate::brain::beside::is_about_health;
use crate::brain::harm::holds_a_secret;
use crate::brain::keeping::consents;
use crate::brain::list::{NoteList, Numbers, from_whom};
use crate::brain::memory::{Note, is_same};
use crate::brain::offers::Offer;
use crate::brain::orders::asks_to_remember;
use crate::brain::topics::{asks_to_forget, is_question, is_yes};
use crate::speech::quoted;
use crate::state::Mood;
use hints::{Hint, in_its_words};
use jiff::civil::Date;
use matching::{Row, Topic, corrects, fitting, forgets, topic_of};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod hints;
mod matching;

const A_QUESTION_LASTS: Duration = Duration::from_secs(60);
const LONGEST_ALOUD: usize = 140;
const MANY: usize = 5;
const NO_NOTES: &str = "I have no notes yet. Say \"remember\", and I'll keep what you tell me.";
const ONLY_FOR_FRIENDS: &str = "What I remember, I tell only to people whose face I know.";
const NOT_IN_COMPANY: &str =
    "Somebody I don't know is here too, so I keep my notes to myself. Ask me again when they're gone.";
const LOOK_AT_ME: &str = "If that's you, look at me and ask again.";
const WATCH_FIRST: &str = "If that's you, say \"start watching\" first, and look at me.";
const WANT_THE_LIST: &str = "Want to see the list?";
const WANT_ALL: &str = "Want to see them all?";
const IN_A_TERMINAL: &str = "To read them all, type \"clank notes\" on the computer I run on.";
const HERE_IT_IS: &str = "Here it is. Tap a note to forget it, or say its number.";
const AS_YOU_LIKE: &str = "As you like.";
const KEPT: &str = "I kept it.";
const CLOSED: &str = "Closed.";
const WHICH: &str = "Which one? Say its number and what is right, such as: number two is wrong, it's Denver.";
const ONE_AT_A_TIME: &str = "One at a time, please. I changed nothing.";
const NOT_THERE: &str = "I have no such number in front of you, so I changed nothing.";
const A_SECRET: &str = "A password or code. Hidden.";
const NO_SECRETS_ALOUD: &str = "That one is a password or a code. I don't read those aloud.";
const CHANGED: &str = "My list changed while you spoke, so I did nothing. Which number do you mean now?";

#[derive(Default)]
pub(super) struct Recall {
    answered: bool,
    shows: Option<(Instant, Vec<Note>)>,
    offer: Option<Offer>,
    hint: Hint,
    asked_what_is_right: Option<Note>,
    spoke_of: Option<Note>,
    does: Option<Does>,
}

#[derive(Clone)]
enum Does {
    Read,
    Forget,
    Correct(String),
}

enum Wish {
    Open(Vec<Note>),
    Shrug,
    Keep,
    Close,
    Turn(bool),
    Read(Vec<Row>),
    Forget(Vec<Row>),
    Correct { rows: Vec<Row>, said_before: Option<String> },
    Mention(Vec<Row>),
    SayWhatIsRight(Note),
    Tell { topic: Topic, shows: bool },
}

pub struct Shown {
    pub text: String,
    pub is_covered: bool,
}

pub fn shown(note: &Note) -> Shown {
    let text = if holds_a_secret(&note.text) { A_SECRET } else { &note.text };
    Shown { text: text.replace(char::is_control, " "), is_covered: is_about_health(&note.text) }
}

pub fn newest_first(notes: &[Note]) -> Vec<Note> {
    notes.iter().rev().cloned().collect()
}

pub fn in_a_line(note: &Note, today: Date) -> String {
    let from = from_whom(note, today);
    let from = if from.is_empty() { from } else { format!(" ({from})") };
    format!("{}{from}", shown(note).text)
}

pub fn listed(notes: &[Note], today: Date) -> String {
    if notes.is_empty() {
        return "He has no notes yet.".into();
    }
    let wide = notes.len().to_string().len();
    let line = |(at, note): (usize, &Note)| format!("{:>wide$}  {}", at + 1, in_a_line(note, today));
    notes.iter().enumerate().map(line).collect::<Vec<_>>().join("\n")
}

fn count(how_many: usize) -> String {
    if how_many == 1 { "one note".into() } else { format!("{how_many} notes") }
}

fn brief(text: &str) -> String {
    if text.chars().count() <= LONGEST_ALOUD {
        return text.into();
    }
    let kept: String = text.chars().take(LONGEST_ALOUD).collect();
    format!("{}…", kept.rsplit_once(' ').map_or(kept.as_str(), |(whole, _)| whole))
}

impl Brain {
    pub fn use_list(&mut self, list: Arc<NoteList>) {
        self.list = list;
    }

    fn may_tell_notes(&self) -> bool {
        !self.with_stranger && !self.bots.owners.is_with_a_stranger()
    }

    fn asks_to_show(&self) -> Option<&Vec<Note>> {
        self.recall.shows.as_ref().filter(|(since, _)| since.elapsed() <= A_QUESTION_LASTS).map(|(_, notes)| notes)
    }

    fn wish(&self, said: &str) -> Option<Wish> {
        let now = Instant::now();
        let (is_open, has_numbers) = (self.list.is_open(), self.list.has_numbers(now));
        if let Some(notes) = self.asks_to_show() {
            if is_yes(said) || consents(said) == Some(true) || matching::asks_to_show_it(said) {
                return Some(Wish::Open(notes.clone()));
            }
            if matching::only_says_no(said) {
                return Some(Wish::Shrug);
            }
        }
        if self.list.is_asking() && consents(said) == Some(false) && matching::only_says_no(said) {
            return Some(Wish::Keep);
        }
        if matching::closes(said) && (is_open || has_a_word(said, &["list", "notes"])) {
            return Some(Wish::Close);
        }
        if let Some(older) = matching::turns(said).filter(|_| is_open) {
            return Some(Wish::Turn(older));
        }
        let has_one = self.list.picked().or(self.recall.spoke_of.clone()).is_some();
        if let Some(rows) = matching::reads(said).filter(|rows| has_numbers && (has_one || *rows != [Row::ThatOne])) {
            return Some(Wish::Read(rows));
        }
        if let Some(rows) = matching::only_a_row(said).filter(|_| has_numbers)
            && let Some(does) = &self.recall.does
        {
            return Some(match does {
                Does::Read => Wish::Read(rows),
                Does::Forget => Wish::Forget(rows),
                Does::Correct(before) => Wish::Correct { rows, said_before: Some(before.clone()) },
            });
        }
        if has_numbers && asks_to_forget(said) {
            let rows = forgets(said).filter(|rows| *rows != [Row::ThatOne] || has_one);
            if rows.is_some() && !(self.list.is_asking() && rows.as_deref() == Some(&[Row::ThatOne])) {
                return rows.map(Wish::Forget);
            }
        }
        if let Some(rows) = corrects(said).filter(|_| has_numbers && !matching::only_says_no(said))
            && (!rows.is_empty() || is_open || self.recall.answered || self.recall.spoke_of.is_some())
        {
            return Some(Wish::Correct { rows, said_before: None });
        }
        let people = self.memory.notes().iter().filter_map(|note| note.who.as_deref());
        let Some((topic, shows)) = topic_of(said, &people.collect::<Vec<_>>()) else {
            return self.says_what_is_right(said).or_else(|| {
                let rows = matching::mentions(said).filter(|_| has_numbers && !asks_to_remember(said));
                rows.map(Wish::Mention)
            });
        };
        Some(Wish::Tell { topic, shows })
    }

    fn says_what_is_right(&self, said: &str) -> Option<Wish> {
        let asked = self.recall.asked_what_is_right.clone();
        asked
            .filter(|_| !is_question(said) && !asks_to_forget(said) && !matching::only_says_no(said))
            .map(Wish::SayWhatIsRight)
    }

    pub(super) fn is_about_the_list(&self, said: &str) -> bool {
        self.wish(said).is_some()
    }

    pub(super) fn recalls(&mut self, said: &str) -> Option<Reply> {
        let wish = self.wish(said);
        let spoke_of = std::mem::take(&mut self.recall).spoke_of;
        if !self.may_tell_notes() {
            self.list.wipe();
            let asks = matches!(wish, Some(Wish::Tell { .. } | Wish::Open(_) | Wish::Read(_)));
            return asks.then(|| self.keeps_notes_to_himself());
        }
        let wish = wish?;
        let now = Instant::now();
        let mut reply = Reply { mood: Mood::Playful, ..Reply::default() };
        match wish {
            Wish::Open(notes) => {
                self.open_list(notes);
                reply.say(HERE_IT_IS);
            }
            Wish::Shrug => reply.say(AS_YOU_LIKE),
            Wish::Keep => reply.say(KEPT),
            Wish::Close => {
                self.list.close(now);
                reply.say(CLOSED);
            }
            Wish::Turn(older) => {
                let page = self.list.turn(older, now);
                reply.say(&format!("Page {page}."));
            }
            Wish::Read(rows) => {
                self.recall.does = Some(Does::Read);
                match self.row_meant(&rows, spoke_of) {
                    Ok(note) => reply.say(&self.reads_row(note)),
                    Err(problem) => reply.say(problem),
                }
            }
            Wish::Forget(rows) => {
                self.recall.does = Some(Does::Forget);
                match self.row_meant(&rows, spoke_of) {
                    Ok(note) => reply.say(&self.asks_to_forget_row(note)),
                    Err(problem) => reply.say(problem),
                }
            }
            Wish::Correct { rows, said_before } => {
                let said = said_before.unwrap_or_else(|| said.to_owned());
                self.recall.does = Some(Does::Correct(said.clone()));
                match self.row_meant(&rows, spoke_of) {
                    Ok(note) => return self.lets_the_ai_word(note, &said),
                    Err(problem) => reply.say(problem),
                }
            }
            Wish::SayWhatIsRight(note) => {
                (self.recall.does, self.recall.answered) = (Some(Does::Correct(said.to_owned())), true);
                return self.lets_the_ai_word(note, said);
            }
            Wish::Mention(rows) => return self.hints_at(&rows),
            Wish::Tell { topic, .. } if self.has_no_note_on(&topic, said) => {
                self.recall.hint = Hint::NoNoteOnIt(topic.subject());
                return None;
            }
            Wish::Tell { topic, shows } => self.tell_notes(&topic, shows, &mut reply),
        }
        self.recall.answered = true;
        Some(reply)
    }

    fn keeps_notes_to_himself(&self) -> Reply {
        let mut reply = Reply::default();
        if self.with_stranger {
            reply.say(ONLY_FOR_FRIENDS);
            reply.say(if self.dials.watching() { LOOK_AT_ME } else { WATCH_FIRST });
        } else {
            reply.say(NOT_IN_COMPANY);
        }
        reply
    }

    fn open_list(&self, notes: Vec<Note>) {
        self.list.open(self.memory.path(), self.memory.notes(), notes, Instant::now());
    }

    fn lets_the_ai_word(&mut self, note: Note, said: &str) -> Option<Reply> {
        self.offer = None;
        self.recall.spoke_of = Some(note.clone());
        self.recall.hint = Hint::Corrects { said: matching::with_the_row_named(said, &in_its_words(&note)), note };
        self.list.reads_aloud();
        None
    }

    fn hints_at(&mut self, rows: &[Row]) -> Option<Reply> {
        let Numbers::Are(notes) = self.list.numbers(Instant::now()) else { return None };
        let called = |row: &Row| match row {
            Row::Number(number) => Some((format!("number {number}"), notes.get(number.checked_sub(1)?)?.clone())),
            Row::Last => Some(("the last one".into(), notes.last()?.clone())),
            Row::ThatOne => None,
        };
        let notes: Vec<_> = rows.iter().filter_map(called).collect();
        if !notes.is_empty() {
            self.recall.hint = Hint::Mentions(notes);
            self.recall.spoke_of = self.recall.hint.only_note().cloned();
            self.list.reads_aloud();
        }
        None
    }

    fn has_no_note_on(&self, topic: &Topic, said: &str) -> bool {
        let is_theirs = has_a_word(said, &["my", "our", "mine", "ours"]);
        matches!(topic, Topic::About(_)) && !is_theirs && fitting(topic, self.memory.notes(), None).is_empty()
    }

    fn reads_row(&mut self, note: Note) -> String {
        let words = if holds_a_secret(&note.text) { NO_SECRETS_ALOUD.into() } else { format!("{}.", self.told(&note)) };
        self.recall.spoke_of = Some(note);
        self.list.reads_aloud();
        words
    }

    fn row_meant(&self, rows: &[Row], spoke_of: Option<Note>) -> Result<Note, &'static str> {
        let spoke_of = spoke_of.filter(|note| self.memory.notes().contains(note));
        if let Some(picked) = self.list.picked().or(spoke_of).filter(|_| matches!(rows, [] | [Row::ThatOne])) {
            return Ok(picked);
        }
        let notes = match self.list.numbers(Instant::now()) {
            Numbers::Are(notes) => notes,
            Numbers::Changed => return Err(CHANGED),
            Numbers::Unknown => return Err(NOT_THERE),
        };
        let note = match rows {
            [] | [Row::ThatOne] if notes.len() == 1 => notes.first(),
            [] | [Row::ThatOne] => return Err(WHICH),
            [Row::Number(number)] => number.checked_sub(1).and_then(|at| notes.get(at)),
            [Row::Last] => notes.last(),
            _ => return Err(ONE_AT_A_TIME),
        };
        note.cloned().ok_or(NOT_THERE)
    }

    fn asks_to_forget_row(&mut self, note: Note) -> String {
        let what = if is_about_health(&note.text) {
            "the one about health".into()
        } else if holds_a_secret(&note.text) {
            "the one with a password or a code".into()
        } else {
            let whose = note.who.as_ref().filter(|who| self.bots.owners.here().as_ref() != Some(who));
            let whose = whose.map_or("the".into(), |who| format!("{who}'s"));
            format!("{whose} note {}", quoted(&brief(&note.text)))
        };
        self.list.ask_aloud(&note, Instant::now());
        self.recall.offer = Some(Offer::to_forget(&note, self.bots.last_question()));
        format!("Shall I forget {what}?")
    }

    fn told(&self, note: &Note) -> String {
        let here = self.bots.owners.here();
        let from = note.who.as_ref().filter(|who| here.as_ref() != Some(who));
        let from = from.map(|who| format!("{who} told me: ")).unwrap_or_default();
        format!("{from}{}", quoted(&brief(&note.text)))
    }

    fn tell_notes(&mut self, topic: &Topic, shows: bool, reply: &mut Reply) {
        let (now, here) = (Instant::now(), self.bots.owners.here());
        let all = newest_first(self.memory.notes());
        if all.is_empty() {
            return reply.say(NO_NOTES);
        }
        let fits = fitting(topic, &all, here.as_deref());
        let total = count(all.len());
        if fits.is_empty() {
            let asked = if *topic == Topic::Me { "about you" } else { "about that" };
            reply.say(&match all.len() {
                1 => format!("My only note is not {asked}."),
                _ => format!("None of my {total} is {asked}."),
            });
            return self.offer_the_list(all, WANT_ALL, reply);
        }
        if shows && self.list.has_a_screen() {
            self.open_list(fits);
            return reply.say(HERE_IT_IS);
        }
        let asks_for_health = matches!(topic, Topic::Health(_));
        let (health, others): (Vec<_>, Vec<_>) =
            fits.iter().filter(|note| !holds_a_secret(&note.text)).partition(|note| is_about_health(&note.text));
        let most = if matches!(topic, Topic::About(_) | Topic::Health(_)) { 3 } else { 2 };
        let readable =
            if asks_for_health { fits.iter().filter(|note| !holds_a_secret(&note.text)).collect() } else { others };
        let aloud: Vec<Note> = readable.into_iter().take(most).cloned().collect();
        let part = if fits.len() == all.len() { String::new() } else { format!("{} of my {total} ", fits.len()) };
        let (fit, is) = if fits.len() == 1 { ("fits", "is") } else { ("fit", "are") };
        reply.say(&match topic {
            _ if part.is_empty() && all.len() > MANY => format!("I have {total}, and I won't recite them all."),
            _ if part.is_empty() => format!("I have {total}."),
            Topic::Me => format!("{part}{is} about you."),
            _ => format!("{part}{fit}."),
        });
        for (at, note) in aloud.iter().enumerate() {
            let lead = match at {
                _ if fits.len() == 1 => "It says: ",
                0 => "The newest: ",
                1 => "Before that: ",
                _ => "And: ",
            };
            reply.say(&format!("{lead}{}.", self.told(note)));
        }
        if !asks_for_health && !health.is_empty() {
            let some = if health.len() == 1 { "One is".into() } else { format!("{} are", health.len()) };
            reply.say(&format!("{some} about health. I say that aloud only if you ask for it."));
        }
        let more = fits.len() > aloud.len();
        let is_open = self.list.is_open();
        if is_open {
            self.open_list(fits.clone());
        }
        self.list.tell(aloud, now);
        if !is_open && (more || self.list.has_a_screen()) {
            self.offer_the_list(fits, WANT_THE_LIST, reply);
        }
    }

    fn offer_the_list(&mut self, notes: Vec<Note>, question: &str, reply: &mut Reply) {
        if self.list.has_a_screen() {
            self.recall.shows = Some((Instant::now(), notes));
            reply.say(question);
        } else {
            reply.say(IN_A_TERMINAL);
        }
    }

    pub(super) fn asks_about_the_list(&self) -> bool {
        self.asks_to_show().is_some()
    }

    pub(super) fn with_the_note_meant(&self, said: &str) -> String {
        self.recall.hint.with(said)
    }

    pub(super) fn corrects_a_note(&self) -> bool {
        self.recall.hint.corrects().is_some()
    }

    pub(super) fn is_the_corrected_note(&self, fact: &str) -> bool {
        self.recall.hint.corrects().is_some_and(|note| is_same(&note.text, fact))
    }

    pub(super) fn is_on_a_note(&self) -> bool {
        self.recall.hint.is_on_a_note()
    }

    pub(super) fn aim_at_the_corrected_note(&self, reply: &mut Reply) {
        let Some(note) = self.recall.hint.only_note() else { return };
        if !reply.facts.is_empty() && (self.corrects_a_note() || !reply.drops.is_empty()) {
            reply.drops = vec![note.text.clone()];
        } else if self.corrects_a_note() {
            reply.drops.clear();
        }
    }

    pub(super) fn keep_whose_note_it_was(&mut self, reply: &mut Reply) {
        let Some(note) = self.recall.hint.only_note() else { return };
        if self.recall.hint.corrects().is_some() {
            reply.told_by.clone_from(&note.who);
        }
        if let Some(offer) = &mut self.offer {
            offer.belongs_to(note);
        }
    }

    pub(super) fn end_the_recall(&mut self, reply: &Reply) {
        if let Some(offer) = self.recall.offer.take() {
            self.offer = Some(offer);
        }
        if self.offer.is_none() {
            self.list.stop_asking();
            if !self.recall.answered && reply.facts.is_empty() {
                self.recall.asked_what_is_right = self.recall.hint.corrects().cloned();
            }
        }
        let is_about_it = self.recall.answered || self.is_on_a_note() || self.offer.is_some();
        let goes_on = is_about_it || !reply.drops.is_empty() || !reply.facts.is_empty();
        if !goes_on {
            self.list.close(Instant::now());
        }
        self.recall.hint = Hint::Nothing;
    }
}

#[cfg(test)]
mod number_tests;
#[cfg(test)]
mod tests;
