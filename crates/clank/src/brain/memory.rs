use crate::store;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const MOST_TURNS: usize = 40;
const MOST_FACTS: usize = 100;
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
        store::update(&self.path, &mut self.saved, |saved| {
            saved.turns.extend(turns);
            for fact in facts {
                saved.facts.retain(|known| !is_same(known, &fact));
                saved.facts.push(fact);
            }
            trim(&mut saved.turns, MOST_TURNS);
            trim(&mut saved.facts, MOST_FACTS);
        })
    }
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
