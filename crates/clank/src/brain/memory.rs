use crate::store;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

const MOST_TURNS: usize = 40;
const MOST_FACTS: usize = 100;
const MOST_ALIKE: usize = 10;
const SAYS_LITTLE: [&str; 127] = [
    "a", "an", "the", "and", "or", "but", "nor", "so", "as", "if", "than", "then", "this", "that", "these", "those",
    "there", "here", "it", "its", "i", "im", "me", "my", "mine", "you", "your", "yours", "he", "him", "his", "she",
    "her", "hers", "we", "us", "our", "they", "them", "their", "is", "isn", "are", "aren", "was", "wasn", "were", "be",
    "been", "am", "do", "don", "does", "doesn", "did", "didn", "has", "have", "had", "can", "could", "will", "would",
    "shall", "should", "may", "might", "must", "not", "no", "yes", "to", "of", "in", "on", "at", "by", "for", "from",
    "with", "without", "about", "into", "out", "up", "down", "off", "over", "after", "before", "just", "very",
    "really", "too", "also", "only", "what", "who", "whom", "whose", "when", "where", "why", "how", "which", "s", "t",
    "m", "d", "ll", "re", "ve", "please", "remember", "forget", "said", "say", "hey", "clank", "ok", "okay", "now",
    "delete", "erase", "remove", "note", "notes",
];
const STUCK: usize = 3;
pub const IN_A_SKILL: &str = " [skill: ";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub role: Role,
    pub content: String,
}

impl Turn {
    pub fn new(role: Role, content: impl Into<String>) -> Self {
        Self { role, content: content.into() }
    }

    pub fn is_in_a_skill(&self) -> bool {
        self.content.contains(IN_A_SKILL)
    }
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    facts: Vec<String>,
    turns: Vec<Turn>,
    used: Vec<String>,
}

impl Saved {
    fn drop_notes(&mut self, dropped: &[String]) {
        self.facts.retain(|fact| !dropped.contains(fact));
        self.used.retain(|note| !dropped.contains(note));
        let quotes_one = |pair: &&[Turn]| dropped.iter().any(|note| is_quoted_in(note, pair));
        self.turns = self.turns.chunks(2).filter(|pair| !quotes_one(pair)).flatten().cloned().collect();
    }

    fn note_use(&mut self, talk: &str) {
        let notes: Vec<_> = self.facts.iter().map(|note| telling_words(note)).collect();
        let mut used: BTreeSet<_> = speaking_of(&telling_words(talk), &notes).collect();
        while let Some(at) = used.pop_first() {
            used.extend(speaking_of(&notes[at], &notes).filter(|later| *later > at));
            self.is_used(self.facts[at].clone());
        }
    }

    fn is_used(&mut self, note: String) {
        self.used.retain(|known| *known != note);
        self.used.push(note);
    }

    fn make_room(&mut self) {
        while self.facts.len() > MOST_FACTS {
            let last_use = |at: &usize| self.used.iter().position(|note| *note == self.facts[*at]);
            let Some(idle) = (0..self.facts.len()).min_by_key(last_use) else { return };
            self.facts.remove(idle);
        }
        let facts = &self.facts;
        self.used.retain(|note| facts.contains(note));
    }
}

pub struct Memory {
    path: PathBuf,
    saved: Saved,
}

impl Memory {
    pub fn open(path: PathBuf) -> Result<Self> {
        Ok(Self { saved: store::load(&path)?, path })
    }

    pub fn facts(&self) -> &[String] {
        &self.saved.facts
    }

    pub fn turns(&self) -> &[Turn] {
        &self.saved.turns
    }

    pub fn saved(&self) -> &Saved {
        &self.saved
    }

    pub fn go_back(&mut self, before: Saved) -> Result<()> {
        if self.saved == before {
            return Ok(());
        }
        store::update(&self.path, &mut self.saved, |saved| *saved = before)
    }

    pub fn keep(
        &mut self,
        turns: impl IntoIterator<Item = Turn>,
        facts: impl IntoIterator<Item = String>,
    ) -> Result<()> {
        self.keep_and_drop(turns, facts, &[])
    }

    pub fn keep_and_drop(
        &mut self,
        turns: impl IntoIterator<Item = Turn>,
        facts: impl IntoIterator<Item = String>,
        dropped: &[String],
    ) -> Result<()> {
        store::update(&self.path, &mut self.saved, |saved| {
            let turns: Vec<_> = turns.into_iter().collect();
            let talk: Vec<_> = turns.iter().map(|turn| crate::speech::plain(&turn.content)).collect();
            saved.turns.extend(turns);
            saved.drop_notes(dropped);
            saved.note_use(&talk.join(" "));
            for fact in facts {
                saved.facts.retain(|known| !is_same(known, &fact));
                saved.facts.push(fact.clone());
                saved.is_used(fact);
            }
            trim(&mut saved.turns, MOST_TURNS);
            saved.make_room();
        })
    }
}

type Words = HashSet<String>;

fn telling_words(text: &str) -> Words {
    let text = text.to_lowercase();
    let words = text.split(|letter: char| !letter.is_alphanumeric());
    let words = words.filter(|word| !word.is_empty() && !SAYS_LITTLE.contains(word));
    words.map(|word| word.strip_suffix('s').unwrap_or(word).to_owned()).collect()
}

fn is_quoted_in(note: &str, pair: &[Turn]) -> bool {
    let talk = pair.iter().map(|turn| turn.content.as_str()).collect::<Vec<_>>().join(" ");
    let words = telling_words(note);
    let shared = words.intersection(&telling_words(&talk)).count();
    shared > 0 && shared >= words.len().min(2) || talk.to_lowercase().contains(&note.to_lowercase())
}

fn speaking_of<'a>(said: &'a Words, notes: &'a [Words]) -> impl Iterator<Item = usize> + 'a {
    let sets_apart = |word: &String| notes.iter().filter(|note| note.contains(word)).count() <= MOST_ALIKE;
    (0..notes.len()).filter(move |at| notes[*at].intersection(said).any(sets_apart))
}

fn only<T>(mut items: impl Iterator<Item = T>) -> Option<T> {
    items.next().filter(|_| items.next().is_none())
}

pub fn named_in<'a>(request: &str, notes: &'a [String]) -> Option<&'a String> {
    let asked = telling_words(request);
    let fits = only(notes.iter().filter(|note| asked.is_subset(&telling_words(note))));
    fits.filter(|note| !asked.is_empty() && asked.len() >= telling_words(note).len().min(2))
}

pub fn touched_by<'a>(request: &str, notes: &'a [String]) -> Option<&'a String> {
    let mut asked = telling_words(request);
    asked.remove("like");
    only(notes.iter().filter(|note| !asked.is_disjoint(&telling_words(note))))
}

pub fn worded_like<'a>(wanted: &str, notes: &'a [String]) -> Option<&'a String> {
    let wanted = telling_words(wanted);
    let fits = |note: &Words| !note.is_empty() && (wanted.is_subset(note) || note.is_subset(&wanted));
    only(notes.iter().filter(|note| !wanted.is_empty() && fits(&telling_words(note))))
}

pub fn is_same(one: &str, other: &str) -> bool {
    let plain = |fact: &str| fact.trim().trim_end_matches('.').to_lowercase();
    plain(one) == plain(other)
}

pub fn without_refrains(turns: Vec<Turn>) -> Vec<Turn> {
    let line = |turn: &Turn| crate::speech::plain(&turn.content);
    let lines: Vec<_> = turns.chunks(2).map(|pair| pair.last().map(line).unwrap_or_default()).collect();
    let fresh = |at: usize| {
        let same = |part: &[String]| part.iter().filter(|line| **line == lines[at]).count();
        lines[at].is_empty() || (same(&lines) < STUCK && same(&lines[at + 1..]) == 0)
    };
    turns.chunks(2).enumerate().filter(|(at, _)| fresh(*at)).flat_map(|(_, pair)| pair.to_vec()).collect()
}

pub fn trim<T>(items: &mut Vec<T>, most: usize) {
    items.drain(..items.len().saturating_sub(most));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_recent_turns_are_kept() {
        let folder = tempfile::tempdir().unwrap();
        let mut memory = Memory::open(folder.path().join("memory.json")).unwrap();
        memory.keep((0..90).map(|n| Turn::new(Role::User, n.to_string())), []).unwrap();
        assert_eq!((memory.turns().len(), memory.turns()[39].content.as_str()), (40, "89"));
    }

    fn talk(pairs: &[(&str, &str)]) -> Vec<Turn> {
        let turns =
            pairs.iter().flat_map(|(said, told)| [Turn::new(Role::User, *said), Turn::new(Role::Assistant, *told)]);
        turns.collect()
    }

    #[test]
    fn a_line_he_keeps_repeating_is_not_shown_to_him_again() {
        let stuck = "[neutral] The cylinder is still loitering.";
        let loud = "[surprised] The cylinder is still loitering.";
        let turns = talk(&[("hi", "[happy] Hello."), ("oh", stuck), ("the", loud), ("weather?", stuck)]);
        assert_eq!(without_refrains(turns), talk(&[("hi", "[happy] Hello.")]));
        let twice =
            talk(&[("capital of Peru?", "[neutral] Lima."), ("tea?", "[bored] No."), ("again?", "[smug] Lima.")]);
        assert_eq!(without_refrains(twice.clone()), twice[2..]);
    }
}
