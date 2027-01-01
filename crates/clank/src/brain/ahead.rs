use crate::brain::ai::Ai;
use crate::brain::memory::Turn;
use crate::errand::Errand;
use anyhow::Result;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

pub(super) enum News {
    SoFar(String),
    Whole(Result<String>),
}

pub struct Ahead {
    model: String,
    turns: Vec<Turn>,
    with_skills: bool,
    news: Receiver<News>,
}

impl Ahead {
    pub fn start(ai: Arc<dyn Ai>, system: String, turns: Vec<Turn>, photo: Option<Vec<u8>>, with_skills: bool) -> Self {
        let (tell, news) = channel();
        let (model, asked) = (ai.model().to_owned(), turns.clone());
        std::thread::spawn(move || {
            let whole = ai.ask_aloud(&system, &asked, photo.as_deref(), &mut |so_far| {
                let _ = tell.send(News::SoFar(so_far.into()));
            });
            let _ = tell.send(News::Whole(whole));
        });
        Self { model, turns, with_skills, news }
    }

    #[cfg(test)]
    pub(super) fn waiting_for(news: Receiver<News>) -> Self {
        Self { model: String::new(), turns: Vec::new(), with_skills: false, news }
    }

    pub fn answers(&self, model: &str, turns: &[Turn], with_skills: bool) -> bool {
        self.model == model && self.turns == turns && self.with_skills == with_skills
    }

    pub fn whole(&self) -> Option<Result<String>> {
        self.news.try_iter().find_map(|news| match news {
            News::SoFar(_) => None,
            News::Whole(whole) => Some(whole),
        })
    }

    pub fn finish(self, errand: &Errand, hear: &mut dyn FnMut(&str)) -> Result<String> {
        loop {
            match errand.next(&self.news)? {
                News::SoFar(so_far) => hear(&so_far),
                News::Whole(whole) => return whole,
            }
        }
    }
}
