use super::{Brain, Reply, has_a_word};
use crate::brain::beside::is_about_health;
use crate::brain::harm::holds_a_secret;
use crate::brain::list::{NoteList, Numbers, from_whom};
use crate::brain::memory::{Note, is_same};
use crate::brain::offers::Offer;
use crate::speech::quoted;
use crate::state::Mood;
use hints::{Hint, in_its_words};
use jiff::civil::Date;
use matching::{Topic, fitting, is_all_in};
use rows::{Row, mentions, only_a_row, says_only_that_it_is_wrong, with_the_row_named};
use std::sync::Arc;
use std::time::{Duration, Instant};
use wishes::Wish;

mod hints;
mod matching;
mod rows;
mod wishes;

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

    pub fn drop_questions(&mut self) {
        self.drop_offer();
        (self.recall.shows, self.recall.asked_what_is_right) = (None, None);
    }

    fn may_tell_notes(&self) -> bool {
        !self.with_stranger && !self.bots.owners.is_with_a_stranger()
    }

    fn asks_to_show(&self) -> Option<&Vec<Note>> {
        self.recall.shows.as_ref().filter(|(since, _)| since.elapsed() <= A_QUESTION_LASTS).map(|(_, notes)| notes)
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
                    Ok(note) => reply.say(&self.reads_row(&note)),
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
            Wish::Mention => return self.hints_at(said),
            Wish::Tell { topic, shows } => {
                self.recall.hint = self.what_the_ai_should_know(&topic, shows, said);
                if self.recall.hint.is_about_a_subject() {
                    return None;
                }
                self.tell_notes(&topic, shows, &mut reply);
            }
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
        self.speaks_of(&note);
        self.recall.hint = Hint::Corrects { said: with_the_row_named(said, &in_its_words(&note)), note };
        None
    }

    fn speaks_of(&mut self, note: &Note) {
        self.recall.spoke_of = Some(note.clone());
        self.list.leave_another_than(note);
        self.list.reads_aloud();
    }

    fn hints_at(&mut self, said: &str) -> Option<Reply> {
        let Numbers::Are(notes) = self.list.numbers(Instant::now()) else { return None };
        if let Some([row]) = mentions(said).as_deref()
            && let Some(note) = row.of(&notes)
        {
            self.speaks_of(note);
        }
        self.list.reads_aloud();
        self.recall.hint = Hint::Sees(notes);
        None
    }

    fn what_the_ai_should_know(&self, topic: &Topic, shows: bool, said: &str) -> Hint {
        let Topic::About(subject) = topic else { return Hint::Nothing };
        let close = fitting(topic, self.memory.notes(), None);
        let is_theirs = has_a_word(said, &["my", "our", "mine", "ours"]);
        let fits = close.iter().any(|note| is_all_in(subject, note));
        if fits || if close.is_empty() { is_theirs } else { shows } {
            return Hint::Nothing;
        }
        let may_be_told = |note: &Note| !is_about_health(&note.text) && !holds_a_secret(&note.text);
        Hint::About { subject: subject.clone(), close: close.into_iter().filter(may_be_told).collect() }
    }

    fn reads_row(&mut self, note: &Note) -> String {
        self.speaks_of(note);
        if holds_a_secret(&note.text) { NO_SECRETS_ALOUD.into() } else { format!("{}.", self.told(note)) }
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
            [row] => row.of(&notes),
            _ => return Err(ONE_AT_A_TIME),
        };
        note.cloned().ok_or(NOT_THERE)
    }

    fn asks_to_forget_row(&mut self, note: Note) -> String {
        let is_hidden = is_about_health(&note.text) || holds_a_secret(&note.text);
        let what = if is_hidden {
            self.shows_what_he_does_not_say(&note)
        } else {
            let whose = note.who.as_ref().filter(|who| self.bots.owners.here().as_ref() != Some(who));
            let whose = whose.map_or("the".into(), |who| format!("{who}'s"));
            format!("{whose} note {}", quoted(&brief(&note.text)))
        };
        self.list.ask_aloud(&note, Instant::now());
        self.recall.offer = Some(Offer::to_forget(&note, self.bots.last_question()));
        format!("Shall I forget {what}?")
    }

    fn shows_what_he_does_not_say(&self, note: &Note) -> String {
        let notes = self.list.rows(Instant::now()).unwrap_or_default();
        let number = notes.iter().position(|row| row == note).map(|at| format!("number {}, ", at + 1));
        if !self.list.is_open() && self.list.has_a_screen() {
            self.open_list(notes);
        }
        let about = if is_about_health(&note.text) { "about health" } else { "with a password or a code" };
        format!("{}the one {about}", number.unwrap_or_default())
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

    pub(super) fn corrects_nothing(&self, said: &str, fact: &str) -> bool {
        says_only_that_it_is_wrong(said) || self.memory.notes().iter().any(|note| is_same(&note.text, fact))
    }

    pub(super) fn is_on_a_note(&self) -> bool {
        self.recall.hint.is_on_a_note()
    }

    pub(super) fn only_names_a_row(said: &str) -> bool {
        rows::forgets(said).is_some()
    }

    pub(super) fn names_the_row_of(&self, said: &str, offer: &Offer) -> Option<bool> {
        let named = only_a_row(said)?;
        let notes = self.list.rows(Instant::now()).unwrap_or_default();
        Some(named.iter().filter_map(|row| row.of(&notes)).any(|note| offer.is_about(note)))
    }

    pub(super) fn aim_at_the_corrected_note(&self, reply: &mut Reply) {
        let Some(note) = self.recall.hint.corrects() else { return };
        reply.drops.clear();
        if !reply.facts.is_empty() {
            reply.drops.push(note.text.clone());
        }
    }

    pub(super) fn whose_note_it_is(&self, drops: &[String], here: Option<String>) -> Option<String> {
        let note = self.recall.hint.corrects().or(self.recall.spoke_of.as_ref());
        note.filter(|note| drops.contains(&note.text)).map_or(here, |note| note.who.clone())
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
mod aim_tests;
#[cfg(test)]
mod number_tests;
#[cfg(test)]
mod tests;
