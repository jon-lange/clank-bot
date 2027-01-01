use crate::brain::ai::{Ai, Asked};
use crate::brain::memory::Turn;
use crate::errand::Errand;
use anyhow::Result;
use std::sync::Arc;

pub struct Ahead {
    model: String,
    turns: Vec<Turn>,
    with_skills: bool,
    asked: Asked,
}

impl Ahead {
    pub fn start(ai: Arc<dyn Ai>, system: String, turns: Vec<Turn>, with_skills: bool) -> Self {
        let (model, sent) = (ai.model().to_owned(), turns.clone());
        Self { model, turns, with_skills, asked: Asked::start(ai, system, sent, None) }
    }

    pub fn answers(&self, model: &str, turns: &[Turn], with_skills: bool) -> bool {
        self.model == model && self.turns == turns && self.with_skills == with_skills
    }

    pub fn finish(self, errand: &Errand, hear: &mut dyn FnMut(&str)) -> Result<String> {
        self.asked.finish(errand, hear)
    }
}
