use super::{Brain, Reply};
use crate::brain::company::without;
use crate::brain::harm::without_secrets;
use crate::brain::memory::{is_same, named_in, touched_by, worded_like};
use crate::brain::topics::{asks_for_all_notes, asks_to_forget, names, negations, wants_a_note_gone};
use crate::speech::quoted;

const MOST_AT_ONCE: usize = 3;
const TOO_MANY: &str = "That is a lot to forget at once, so I kept it all. Tell me one thing at a time.";
const NOT_SURE_WHICH: &str = "I'm not sure which note you mean, so I deleted nothing.";
const NOT_ALL_FOUND: &str = "I didn't find a note for all of it.";
pub(super) const KEPT_THE_REST: &str = "The other notes I kept.";
pub(super) const IT_IS_GONE: &str = "It's gone from my notes.";
pub(super) const ASKED_TO_FORGET: &str = "(They asked you to forget a note. You no longer know what it said.)";

pub(super) fn words(text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    text.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty()).map(Into::into).collect()
}

impl Reply {
    fn does_nothing_else(&self) -> bool {
        let asks_others = self.job.is_some() || self.answers.is_some() || self.call.is_some() || self.asks.is_some();
        !self.acted() && !asks_others && self.uses.is_empty() && self.friend.is_none() && self.facts.is_empty()
    }

    fn clears_something_else(&self) -> bool {
        let clears = self.forgets.is_some() || !self.cancelled.is_empty() || !self.lookouts.is_empty();
        clears || self.watch.is_some() || self.job.is_some() || !self.uses.is_empty()
    }

    fn admit(&mut self, words: &str) {
        if self.does_nothing_else() { self.say_instead(words) } else { self.say(words) }
    }

    pub(super) fn forget_notes(&mut self, notes: Vec<String>) {
        self.drops.clear();
        if !notes.is_empty() {
            self.admit(IT_IS_GONE);
        }
        self.drops = notes;
    }

    pub(super) fn say_which_face_goes(&mut self) {
        if let Some(name) = self.forgets.take_if(|name| !["all", "desk"].contains(&name.to_lowercase().as_str())) {
            self.admit(&format!("I'll forget {name}'s face."));
            self.forgets = Some(name);
        }
    }
}

impl Brain {
    fn note_called(&self, wanted: &str) -> Option<&String> {
        self.memory.facts().iter().find(|note| is_same(note, wanted))
    }

    fn note_like(&self, wanted: &str) -> Option<String> {
        self.note_called(wanted).or_else(|| worded_like(wanted, self.memory.facts())).cloned()
    }

    pub(super) fn drops_one_of(&self, notes: &[String], reply: &Reply) -> bool {
        reply.drops.iter().filter_map(|note| self.note_like(note)).any(|note| notes.contains(&note))
    }

    pub(super) fn forget_only_notes_he_has(&self, said: &str, agreed: bool, saw_a_photo: bool, reply: &mut Reply) {
        let asked = (asks_to_forget(said) || agreed) && !saw_a_photo;
        if saw_a_photo || !asked && reply.facts.is_empty() {
            return reply.drops.clear();
        }
        if self.with_stranger {
            return;
        }
        let is_a_note = |name: &String| words(name).len() > 1 && self.note_called(name).is_some();
        if let Some(note) = reply.forgets.take_if(|name| is_a_note(name)) {
            reply.drops.push(note);
        }
        let wants_all = asked && asks_for_all_notes(said);
        let not_meant = |name: &String| name.eq_ignore_ascii_case("all") || name != "desk" && !names(said, name);
        reply.forgets.take_if(|name| wants_all && not_meant(name));
        if asked && reply.forgets.is_none() {
            reply.endings = without(&reply.endings, &["forget"]);
        }
        let wanted = std::mem::take(&mut reply.drops);
        let mut found = Vec::new();
        for note in wanted.iter().filter_map(|note| self.note_like(note)) {
            if !found.contains(&note) {
                found.push(note);
            }
        }
        let all_found = wanted.iter().all(|note| self.note_like(note).is_some());
        let is_meant = asked && (!wanted.is_empty() || wants_a_note_gone(said) && !reply.clears_something_else());
        if found.is_empty() && is_meant && !wants_all {
            let facts = self.memory.facts();
            found.extend(named_in(said, facts).or_else(|| touched_by(said, facts)).cloned());
        }
        if !found.is_empty() && found.len() <= MOST_AT_ONCE {
            reply.drops = found;
            if asked && !all_found {
                reply.say(NOT_ALL_FOUND);
            }
            return;
        }
        reply.endings = without(&reply.endings, &["drop"]);
        if is_meant && (wants_all || !found.is_empty()) {
            reply.forgets = None;
            reply.admit(TOO_MANY);
        } else if is_meant {
            reply.admit(NOT_SURE_WHICH);
        }
    }

    pub(super) fn keep_notes_nobody_named(&self, said: &str, reply: &mut Reply) -> Vec<String> {
        let mut wanted = std::mem::take(&mut reply.drops);
        if !asks_to_forget(said) {
            wanted.retain(|note| !reply.facts.is_empty() && !reply.facts.iter().any(|fact| is_same(fact, note)));
            return wanted;
        }
        let named = named_in(said, self.memory.facts()).filter(|note| negations(said) == negations(note));
        let (named, unsure) = wanted.into_iter().partition(|note| Some(note) == named);
        reply.forget_notes(named);
        unsure
    }

    pub(super) fn read_back(said: &str, has_news: bool, unsure: &[String], reply: &mut Reply) {
        let notes: Vec<_> = unsure.iter().map(|note| quoted(&without_secrets(note))).collect();
        let notes = notes.join(" and ");
        let question = match (has_news, unsure.is_empty()) {
            (true, true) => "Want me to remember that?".into(),
            (true, false) => format!("Want me to remember that, and forget {notes}?"),
            (false, _) => format!("Shall I forget this: {notes}?"),
        };
        if asks_to_forget(said) && !unsure.is_empty() { reply.admit(&question) } else { reply.say(&question) }
    }
}
