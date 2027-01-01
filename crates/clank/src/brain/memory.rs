use crate::store;
use anyhow::Result;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

const MOST_TURNS: usize = 40;
pub const MOST_FACTS: usize = 300;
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
struct Origin {
    who: Option<String>,
    day: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub text: String,
    pub who: Option<String>,
    pub day: Option<String>,
}

impl Note {
    fn is_replaced_by(&self, fact: &str, who: Option<&str>) -> bool {
        is_same(&self.text, fact) && self.who.as_deref() == who
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct File {
    facts: Vec<String>,
    origins: Vec<Origin>,
    turns: Vec<Turn>,
    used: Vec<String>,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "File", into = "File")]
pub struct Saved {
    facts: Vec<Note>,
    turns: Vec<Turn>,
    used: Vec<String>,
}

impl From<File> for Saved {
    fn from(File { facts, mut origins, turns, used }: File) -> Self {
        if origins.len() != facts.len() {
            origins = vec![Origin::default(); facts.len()];
        }
        let notes = facts.into_iter().zip(origins).map(|(text, Origin { who, day })| Note { text, who, day });
        Self { facts: notes.collect(), turns, used }
    }
}

impl From<Saved> for File {
    fn from(Saved { facts, turns, used }: Saved) -> Self {
        let notes = facts.into_iter().map(|Note { text, who, day }| (text, Origin { who, day }));
        let (facts, origins) = notes.unzip();
        Self { facts, origins, turns, used }
    }
}

impl Saved {
    fn meant(&self, text: &str, who: Option<&str>) -> Option<usize> {
        let whose = |note: &Note| (note.who.as_deref() != who, note.who.is_some());
        let alike = self.facts.iter().enumerate().filter(|(_, note)| note.text == text);
        alike.min_by_key(|(_, note)| whose(note)).map(|(at, _)| at)
    }

    fn drop_notes(&mut self, dropped: &[String], who: Option<&str>) {
        for text in dropped {
            if let Some(at) = self.meant(text, who) {
                self.facts.remove(at);
            }
        }
        self.drop_talk_about(dropped);
    }

    fn drop_note(&mut self, note: &Note) -> bool {
        let Some(at) = self.facts.iter().position(|known| known == note) else { return false };
        self.facts.remove(at);
        self.drop_talk_about(std::slice::from_ref(&note.text));
        true
    }

    fn drop_talk_about(&mut self, dropped: &[String]) {
        let quotes_one = |pair: &&[Turn]| dropped.iter().any(|note| is_quoted_in(note, pair));
        self.turns = self.turns.chunks(2).filter(|pair| !quotes_one(pair)).flatten().cloned().collect();
    }

    fn note_use(&mut self, talk: &str) {
        let notes: Vec<_> = self.facts.iter().map(|note| telling_words(&note.text)).collect();
        let telling = words_that_set_apart(&notes);
        let mut used: BTreeSet<_> = speaking_of(&telling_words(talk), &notes, &telling).collect();
        while let Some(at) = used.pop_first() {
            used.extend(speaking_of(&notes[at], &notes, &telling).filter(|later| *later > at));
            self.is_used(self.facts[at].text.clone());
        }
    }

    fn is_used(&mut self, note: String) {
        self.used.retain(|known| *known != note);
        self.used.push(note);
    }
}

pub struct Memory {
    path: PathBuf,
    saved: Saved,
    forgotten_elsewhere: Vec<Note>,
}

impl Memory {
    pub fn open(path: PathBuf) -> Result<Self> {
        Ok(Self { saved: store::load(&path)?, path, forgotten_elsewhere: Vec::new() })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn notes_in(path: &Path) -> Option<Vec<Note>> {
        let bytes = std::fs::read(path).ok()?;
        serde_json::from_slice::<Saved>(&bytes).ok().map(|saved| saved.facts)
    }

    pub fn refresh(&mut self) -> Result<bool> {
        let before = self.saved.clone();
        store::refresh(&self.path, &mut self.saved)?;
        let notes = before.facts.into_iter();
        let gone: Vec<_> = notes.filter(|note| !self.saved.facts.contains(note)).collect();
        let changed = !gone.is_empty();
        self.forgotten_elsewhere.extend(gone);
        Ok(changed)
    }

    pub fn forget(&mut self, note: &Note) -> Result<bool> {
        self.update(|saved| saved.drop_note(note))
    }

    fn update<R>(&mut self, change: impl FnOnce(&mut Saved) -> R) -> Result<R> {
        let Self { path, saved, forgotten_elsewhere } = self;
        let before = saved.facts.clone();
        store::update(path, saved, |saved| {
            let notes = before.into_iter();
            forgotten_elsewhere.extend(notes.filter(|note| !saved.facts.contains(note)));
            change(saved)
        })
    }

    pub fn notes(&self) -> &[Note] {
        &self.saved.facts
    }

    pub fn facts(&self) -> Vec<String> {
        let mut texts: Vec<String> = Vec::new();
        for note in self.notes() {
            if !texts.contains(&note.text) {
                texts.push(note.text.clone());
            }
        }
        texts
    }

    pub fn has_just_noted(&self, fact: &str, who: Option<&str>) -> bool {
        let newest = self.notes().iter().rev().find(|note| note.who.as_deref() == who);
        newest.is_some_and(|note| is_same(&note.text, fact))
    }

    pub fn owner_of(&self, text: &str, who: Option<&str>) -> Option<&str> {
        self.notes()[self.saved.meant(text, who)?].who.as_deref()
    }

    pub fn has_room_for(&self, facts: &[String], who: Option<&str>, gone: &[String]) -> bool {
        self.in_the_way_of(facts, who, gone, |_| false).is_empty()
    }

    pub fn in_the_way_of(
        &self,
        facts: &[String],
        who: Option<&str>,
        gone: &[String],
        goes_last: fn(&str) -> bool,
    ) -> Vec<String> {
        let takes_a_place = |fact: &&String| !self.notes().iter().any(|note| note.is_replaced_by(fact, who));
        let kept = self.notes().len().saturating_sub(gone.len());
        let over = (kept + facts.iter().filter(takes_a_place).count()).saturating_sub(MOST_FACTS);
        let mut idle = self.facts();
        idle.retain(|text| !gone.contains(text) && !facts.iter().any(|fact| is_same(fact, text)));
        idle.sort_by_key(|text| (goes_last(text), self.saved.used.iter().position(|used| used == text)));
        idle.truncate(over);
        idle
    }

    pub fn turns(&self) -> &[Turn] {
        &self.saved.turns
    }

    pub fn remember_this_moment(&mut self) -> Saved {
        self.forgotten_elsewhere.clear();
        self.saved.clone()
    }

    pub fn go_back(&mut self, mut before: Saved) -> Result<()> {
        if self.saved == before {
            return Ok(());
        }
        self.update(|_| ())?;
        for note in std::mem::take(&mut self.forgotten_elsewhere) {
            before.drop_note(&note);
        }
        self.update(|saved| *saved = before)
    }

    pub fn keep(
        &mut self,
        turns: impl IntoIterator<Item = Turn>,
        facts: impl IntoIterator<Item = String>,
    ) -> Result<()> {
        self.keep_and_drop(turns, facts, &[], None)
    }

    pub fn keep_and_drop(
        &mut self,
        turns: impl IntoIterator<Item = Turn>,
        facts: impl IntoIterator<Item = String>,
        dropped: &[String],
        who: Option<&str>,
    ) -> Result<()> {
        let day = jiff::ZonedDateTime::now().date().to_string();
        self.update(|saved| {
            let turns: Vec<_> = turns.into_iter().collect();
            let talk: Vec<_> = turns.iter().map(|turn| crate::speech::plain(&turn.content)).collect();
            saved.turns.extend(turns);
            saved.drop_notes(dropped, who);
            saved.note_use(&talk.join(" "));
            for fact in facts {
                saved.facts.retain(|note| !note.is_replaced_by(&fact, who));
                saved.is_used(fact.clone());
                saved.facts.push(Note { text: fact, who: who.map(str::to_owned), day: Some(day.clone()) });
            }
            trim(&mut saved.turns, MOST_TURNS);
            let Saved { facts, used, .. } = saved;
            used.retain(|text| facts.iter().any(|note| note.text == *text));
        })
    }
}

pub type Words = HashSet<String>;

pub fn telling_words(text: &str) -> Words {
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

fn words_that_set_apart(notes: &[Words]) -> HashSet<&String> {
    let mut counts = HashMap::new();
    for word in notes.iter().flatten() {
        *counts.entry(word).or_insert(0) += 1;
    }
    counts.into_iter().filter(|(_, count)| *count <= MOST_ALIKE).map(|(word, _)| word).collect()
}

fn speaking_of<'a>(
    said: &'a Words,
    notes: &'a [Words],
    telling: &'a HashSet<&String>,
) -> impl Iterator<Item = usize> + 'a {
    (0..notes.len()).filter(move |at| notes[*at].intersection(said).any(|word| telling.contains(word)))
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

pub(super) fn unquoted(note: &str) -> &str {
    let is_a_day = |end: &str| end.rsplit([' ', '(']).next().is_some_and(|day| day.parse::<Date>().is_ok());
    let is_an_origin = |end: &str| end.strip_prefix(" (").and_then(|end| end.strip_suffix(')')).is_some_and(is_a_day);
    let inside = note.strip_prefix('"').and_then(|note| note.rsplit_once('"'));
    let whole = inside.filter(|(text, end)| !text.contains('"') && (end.is_empty() || is_an_origin(end)));
    whole.map_or(note, |(text, _)| text)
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

    #[test]
    fn taking_back_a_talk_never_brings_back_a_note_that_was_forgotten_elsewhere() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("memory.json");
        let mut memory = Memory::open(path.clone()).unwrap();
        memory.keep(talk(&[("I like tea", "[happy] Tea it is.")]), ["likes tea".into(), "likes jam".into()]).unwrap();
        for refreshed in [true, false] {
            memory.keep([], ["has a cat".into()]).unwrap();
            let before = memory.remember_this_moment();
            let mut by_hand = Memory::open(path.clone()).unwrap();
            assert!(by_hand.forget(&by_hand.notes()[0].clone()).unwrap());
            if refreshed {
                assert!(memory.refresh().unwrap() && !memory.refresh().unwrap());
            }
            memory.keep(talk(&[("and rum", "[happy] Rum it is.")]), ["likes rum".into()]).unwrap();
            memory.go_back(before).unwrap();
            assert!(memory.turns().is_empty(), "the talk that quotes it is back");
            let left = Memory::open(path.clone()).unwrap().facts();
            assert_eq!(left, if refreshed { vec!["likes jam", "has a cat"] } else { vec!["has a cat"] });
        }
    }

    #[derive(Deserialize)]
    struct AsBefore {
        facts: Vec<String>,
    }

    #[test]
    fn an_older_clank_can_read_every_note_a_newer_one_wrote() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("memory.json");
        let mut memory = Memory::open(path.clone()).unwrap();
        memory.keep([], ["likes tea".to_owned()]).unwrap();
        memory.keep_and_drop([], ["has a kite".to_owned()], &[], Some("Sam")).unwrap();
        let written = std::fs::read(&path).unwrap();
        let before = serde_json::from_slice::<AsBefore>(&written).map(|read| read.facts);
        assert_eq!(before.map_err(|problem| problem.to_string()), Ok(vec!["likes tea".into(), "has a kite".into()]));
        assert!(Memory::open(path).unwrap().notes() == memory.notes());
        assert_eq!(memory.notes()[1].who.as_deref(), Some("Sam"));
    }

    #[test]
    fn notes_that_do_not_fit_their_names_get_none() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("memory.json");
        let changed = r#"{"facts": ["likes tea", "has a kite"], "origins": [{"who": "Sam", "day": "2026-12-31"}]}"#;
        std::fs::write(&path, changed).unwrap();
        let memory = Memory::open(path).unwrap();
        assert!(memory.notes().len() == 2 && memory.notes().iter().all(|note| note.who.is_none()));
    }
}
