use super::{Brain, Reply, has_a_word};
use crate::brain::beside::is_about_health;
use crate::brain::harm::{holds_a_secret, without_secrets};
use crate::brain::keeping::consents;
use crate::brain::list::{NoteList, Numbers, from_whom};
use crate::brain::memory::{Note, telling_words};
use crate::brain::offers::Offer;
use crate::brain::topics::{asks_to_forget, is_question, is_yes, names};
use crate::speech::quoted;
use crate::state::Mood;
use jiff::civil::Date;
use matching::{Row, Topic, Whose, corrects, forgets, topic_of};
use std::sync::Arc;
use std::time::{Duration, Instant};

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
const ONE_AT_A_TIME: &str = "One at a time, please. I deleted nothing.";
const NOT_THERE: &str = "I have no such number in front of you, so I deleted nothing.";
const A_SECRET: &str = "A password or code. Hidden.";
const CHANGED: &str = "My list changed while you spoke, so I did nothing. Which number do you mean now?";

#[derive(Default)]
pub(super) struct Recall {
    answered: bool,
    shows: Option<(Instant, Vec<Note>)>,
    offer: Option<Offer>,
    corrects: Option<Note>,
    asked_what_is_right: Option<Note>,
}

enum Wish {
    Open(Vec<Note>),
    Shrug,
    Keep,
    Close,
    Turn(bool),
    Forget(Vec<Row>),
    Correct(Vec<Row>),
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

fn fitting(topic: &Topic, notes: &[Note], here: Option<&str>) -> Vec<Note> {
    let of = |person: &str, note: &Note| {
        note.who.as_ref().is_some_and(|who| who.eq_ignore_ascii_case(person)) || names(&note.text, person)
    };
    let kept = |keep: &dyn Fn(&Note) -> bool| notes.iter().filter(|note| keep(note)).cloned().collect();
    match (topic, here) {
        (Topic::All, _) | (Topic::Me, None) => notes.to_vec(),
        (Topic::Me, Some(here)) => kept(&|note| of(here, note)),
        (Topic::Person(name), _) => kept(&|note| of(name, note)),
        (Topic::Health(Whose::Mine), Some(here)) => kept(&|note| is_about_health(&note.text) && of(here, note)),
        (Topic::Health(Whose::Of(name)), _) => kept(&|note| is_about_health(&note.text) && of(name, note)),
        (Topic::Health(_), _) => kept(&|note| is_about_health(&note.text)),
        (Topic::About(words), _) => {
            let asked = telling_words(words);
            let score = |note: &Note| {
                let who = note.who.as_deref().unwrap_or_default();
                telling_words(&format!("{who} {}", note.text)).intersection(&asked).count()
            };
            let best = notes.iter().map(score).max().filter(|best| *best > 0);
            kept(&|note| best == Some(score(note)))
        }
    }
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
        if has_numbers && asks_to_forget(said) {
            let rows = forgets(said).filter(|rows| *rows != [Row::ThatOne] || self.list.picked().is_some());
            if rows.is_some() && !(self.list.is_asking() && rows.as_deref() == Some(&[Row::ThatOne])) {
                return rows.map(Wish::Forget);
            }
        }
        if let Some(rows) = corrects(said).filter(|_| has_numbers && !matching::only_says_no(said))
            && (!rows.is_empty() || is_open || self.recall.answered)
        {
            return Some(Wish::Correct(rows));
        }
        let people = self.memory.notes().iter().filter_map(|note| note.who.as_deref());
        let Some((topic, shows)) = topic_of(said, &people.collect::<Vec<_>>()) else {
            return self.says_what_is_right(said);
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
        self.recall = Recall::default();
        if !self.may_tell_notes() {
            self.list.wipe();
            let asks = matches!(wish, Some(Wish::Tell { .. } | Wish::Open(_)));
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
            Wish::Forget(rows) => reply.say(&self.asks_to_forget_row(&rows)),
            Wish::Correct(rows) => match self.row_meant(&rows) {
                Ok(note) => {
                    self.recall.corrects = Some(note);
                    self.list.reads_aloud();
                    return None;
                }
                Err(problem) => reply.say(problem),
            },
            Wish::SayWhatIsRight(note) => {
                (self.recall.corrects, self.recall.answered) = (Some(note), true);
                self.list.reads_aloud();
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

    fn row_meant(&self, rows: &[Row]) -> Result<Note, &'static str> {
        if let Some(picked) = self.list.picked().filter(|_| matches!(rows, [] | [Row::ThatOne])) {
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

    fn asks_to_forget_row(&mut self, rows: &[Row]) -> String {
        let note = match self.row_meant(rows) {
            Ok(note) => note,
            Err(problem) => return problem.into(),
        };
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

    pub(super) fn note_he_corrects(&self) -> String {
        let Some(note) = &self.recall.corrects else { return String::new() };
        let whose = note.who.as_ref().map(|who| format!(", which {who} told you")).unwrap_or_default();
        format!(
            "(Added by your own memory, not said by the person: their next words correct this note of yours: {}{whose}. If they say what is \
right, end with [remember: the whole note as it should be], in the words of the old one. If they don't, ask what is right and write no \
ending. Talk only about this note.)\n\n",
            quoted(&without_secrets(&note.text))
        )
    }

    pub(super) fn aim_at_the_corrected_note(&self, reply: &mut Reply) {
        if let Some(note) = &self.recall.corrects {
            reply.drops = if reply.facts.is_empty() { Vec::new() } else { vec![note.text.clone()] };
        }
    }

    pub(super) fn keep_whose_note_it_was(&mut self, reply: &mut Reply) {
        let Some(note) = &self.recall.corrects else { return };
        reply.told_by.clone_from(&note.who);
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
                self.recall.asked_what_is_right.clone_from(&self.recall.corrects);
            }
        }
        let is_about_it = self.recall.answered || self.recall.corrects.is_some() || self.offer.is_some();
        let goes_on = is_about_it || !reply.drops.is_empty() || !reply.facts.is_empty();
        if !goes_on {
            self.list.close(Instant::now());
        }
        self.recall.corrects = None;
    }
}

#[cfg(test)]
mod tests;
