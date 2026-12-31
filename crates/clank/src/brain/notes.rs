use super::{Brain, Reply};
use crate::brain::company::without;
use crate::brain::memory::{is_same, speaking_of};
use crate::brain::promises::NOTHING_FORGOTTEN;
use crate::brain::topics::{asks_to_forget, has_a_word};
use crate::speech::quoted;

const MOST_AT_ONCE: usize = 3;
const TOO_MANY: &str = "That is a lot to forget at once, so I kept it all. Tell me one thing at a time.";
const NO_SUCH_NOTE: &str = "I found no note like that, so I deleted nothing.";
const NOT_ALL_FOUND: &str = "I didn't find a note for all of it.";
pub(super) const IT_IS_GONE: &str = "It's gone.";
pub(super) const ASKED_TO_FORGET: &str = "(They asked you to forget a note. You no longer know what it said.)";

pub(super) fn words(text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    text.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty()).map(Into::into).collect()
}

fn claims_it_is_gone(told: &str) -> bool {
    let claims = [
        "gone",
        "forgot",
        "forgotten",
        "forgetting",
        "deleted",
        "deleting",
        "erased",
        "erasing",
        "removed",
        "removing",
        "cleared",
        "wiped",
    ];
    has_a_word(told, &claims)
}

impl Reply {
    fn does_nothing_else(&self) -> bool {
        !self.acted() && self.job.is_none() && self.answers.is_none() && self.facts.is_empty()
    }

    fn admit(&mut self, words: &str) {
        if self.does_nothing_else() { self.say_instead(words) } else { self.say(words) }
    }
}

impl Brain {
    fn note_like(&self, wanted: &str) -> Option<String> {
        let notes = self.memory.facts();
        let mut alike = notes.iter().filter(|note| words(note) == words(wanted));
        let only_one = alike.next().filter(|_| alike.next().is_none());
        notes.iter().find(|note| is_same(note, wanted)).or(only_one).cloned()
    }

    pub(super) fn forget_only_notes_he_has(&self, said: &str, saw_a_photo: bool, reply: &mut Reply) {
        let asked = asks_to_forget(said) && !saw_a_photo;
        if saw_a_photo || !asked && reply.facts.is_empty() {
            return reply.drops.clear();
        }
        if self.with_stranger {
            return;
        }
        let is_a_note = |name: &String| words(name).len() > 1 && self.note_like(name).is_some();
        if let Some(note) = reply.forgets.take_if(|name| is_a_note(name)) {
            reply.endings = without(&reply.endings, &["forget"]);
            reply.drops.push(note);
        }
        let wanted = std::mem::take(&mut reply.drops);
        if wanted.is_empty() {
            if asked && reply.does_nothing_else() && claims_it_is_gone(&reply.text) {
                reply.say(NOTHING_FORGOTTEN);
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
        let asked = asks_to_forget(said);
        let wanted = std::mem::take(&mut reply.drops);
        if !asked && reply.facts.is_empty() {
            return Vec::new();
        }
        let told = if asked { said.to_owned() } else { format!("{said} {}", reply.facts.join(" ")) };
        let notes = self.memory.facts();
        let named = speaking_of(&told, notes);
        let is_named = |note: &String| named.iter().any(|at| notes[*at] == *note);
        let (named, unsure) = wanted.into_iter().partition(is_named);
        reply.drops = named;
        if asked { unsure } else { Vec::new() }
    }

    pub(super) fn read_back(unsure: &[String], reply: &mut Reply) {
        let notes: Vec<_> = unsure.iter().map(|note| quoted(note)).collect();
        reply.admit(&format!("Shall I forget this: {}?", notes.join(" and ")));
    }
}
