use super::{Brain, Reply};
use crate::brain::company::without;
use crate::brain::harm::without_secrets;
use crate::brain::memory::{is_same, named_in, only, worded_like};
use crate::brain::topics::asks_to_forget;
use crate::speech::quoted;

const MOST_AT_ONCE: usize = 3;
const TOO_MANY: &str = "That is a lot to forget at once, so I kept it all. Tell me one thing at a time.";
const NO_SUCH_NOTE: &str = "I found no note like that, so I deleted nothing.";
const NO_NOTE_WENT: &str = "I deleted no note.";
const NOT_ALL_FOUND: &str = "I didn't find a note for all of it.";
pub(super) const KEPT_THE_REST: &str = "The other notes I kept.";
pub(super) const IT_IS_GONE: &str = "It's gone.";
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

    fn admit(&mut self, words: &str) {
        if self.does_nothing_else() { self.say_instead(words) } else { self.say(words) }
    }
}

impl Brain {
    fn note_called(&self, wanted: &str) -> Option<&String> {
        let notes = self.memory.facts();
        let same_words = || only(notes.iter().filter(|note| words(note) == words(wanted)));
        notes.iter().find(|note| is_same(note, wanted)).or_else(same_words)
    }

    fn note_like(&self, wanted: &str) -> Option<String> {
        self.note_called(wanted).or_else(|| worded_like(wanted, self.memory.facts())).cloned()
    }

    pub(super) fn forget_only_notes_he_has(&self, said: &str, saw_a_photo: bool, reply: &mut Reply) {
        let asked = asks_to_forget(said) && !saw_a_photo;
        if saw_a_photo || !asked && reply.facts.is_empty() {
            return reply.drops.clear();
        }
        if self.with_stranger {
            return;
        }
        let is_a_note = |name: &String| words(name).len() > 1 && self.note_called(name).is_some();
        if let Some(note) = reply.forgets.take_if(|name| is_a_note(name)) {
            reply.endings = without(&reply.endings, &["forget"]);
            reply.drops.push(note);
        }
        let wanted = std::mem::take(&mut reply.drops);
        if wanted.is_empty() {
            if asked && reply.does_nothing_else() && !reply.text.ends_with('?') {
                reply.say(NO_NOTE_WENT);
            }
            return;
        }
        let mut found = Vec::new();
        for note in wanted.iter().filter_map(|note| self.note_like(note)) {
            if !found.contains(&note) {
                found.push(note);
            }
        }
        let all_found = wanted.iter().all(|note| self.note_like(note).is_some());
        if found.is_empty() || found.len() > MOST_AT_ONCE {
            reply.endings = without(&reply.endings, &["drop"]);
            if asked {
                reply.admit(if found.is_empty() { NO_SUCH_NOTE } else { TOO_MANY });
            }
            return;
        }
        reply.drops = found;
        if asked && !all_found {
            reply.say(NOT_ALL_FOUND);
        }
    }

    pub(super) fn keep_notes_nobody_named(&self, said: &str, reply: &mut Reply) -> Vec<String> {
        let mut wanted = std::mem::take(&mut reply.drops);
        if !asks_to_forget(said) {
            wanted.retain(|note| !reply.facts.is_empty() && !reply.facts.iter().any(|fact| is_same(fact, note)));
            return wanted;
        }
        let named = named_in(said, self.memory.facts());
        let (named, unsure) = wanted.into_iter().partition(|note| Some(note) == named);
        reply.drops = named;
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
