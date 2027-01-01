use crate::Plain;
use crate::brain::memory::Turn;
use crate::errand::Errand;
use crate::faults::Step;
use anyhow::Result;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

const PATIENCE_WITH_YOUR_OWN: Duration = Duration::from_secs(60);
const STALLED: &str = "My AI takes too long to answer. Ask me again.";

pub trait Ai: Send + Sync {
    fn model(&self) -> &str;
    fn ask(&self, system: &str, turns: &[Turn], photo: Option<&[u8]>) -> Result<String>;

    fn ask_aloud(&self, system: &str, turns: &[Turn], photo: Option<&[u8]>, _: &mut dyn FnMut(&str)) -> Result<String> {
        self.ask(system, turns, photo)
    }

    fn ask_afresh(
        &self,
        system: &str,
        turns: &[Turn],
        photo: Option<&[u8]>,
        hear: &mut dyn FnMut(&str),
    ) -> Result<String> {
        self.ask_aloud(system, turns, photo, hear)
    }

    fn patience(&self, _with_photo: bool) -> Duration {
        PATIENCE_WITH_YOUR_OWN
    }

    fn get_ready(&self) {}

    fn takes_one_at_a_time(&self) -> bool {
        false
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Try {
    First,
    Second,
}

enum News {
    SoFar(String),
    Whole(Result<String>),
}

struct Question {
    ai: Arc<dyn Ai>,
    system: String,
    turns: Vec<Turn>,
    photo: Option<Vec<u8>>,
    tell: Sender<(Try, News)>,
}

impl Question {
    fn goes_out(self: Arc<Self>, which: Try) {
        std::thread::spawn(move || {
            let mut hear = |so_far: &str| {
                let _ = self.tell.send((which, News::SoFar(so_far.into())));
            };
            let photo = self.photo.as_deref();
            let whole = match which {
                Try::First => self.ai.ask_aloud(&self.system, &self.turns, photo, &mut hear),
                Try::Second => self.ai.ask_afresh(&self.system, &self.turns, photo, &mut hear),
            };
            let _ = self.tell.send((which, News::Whole(whole)));
        });
    }
}

pub struct Asked {
    news: Receiver<(Try, News)>,
    once_more: Option<Arc<Question>>,
    patience: Duration,
    began: Instant,
}

impl Asked {
    pub fn start(ai: Arc<dyn Ai>, system: String, turns: Vec<Turn>, photo: Option<Vec<u8>>) -> Self {
        let (tell, news) = channel();
        let (patience, began) = (ai.patience(photo.is_some()), Instant::now());
        let may_ask_twice = !ai.takes_one_at_a_time();
        let question = Arc::new(Question { ai, system, turns, photo, tell });
        let once_more = may_ask_twice.then(|| question.clone());
        question.goes_out(Try::First);
        Self { news, once_more, patience, began }
    }

    #[cfg(test)]
    pub(super) fn that_never_answers() -> Self {
        Self { news: channel().1, once_more: None, patience: PATIENCE_WITH_YOUR_OWN, began: Instant::now() }
    }

    pub fn whole(&self) -> Option<Result<String>> {
        self.news.try_iter().find_map(|(_, news)| match news {
            News::SoFar(_) => None,
            News::Whole(whole) => Some(whole),
        })
    }

    pub fn finish(mut self, errand: &Errand, hear: &mut dyn FnMut(&str)) -> Result<String> {
        let soon = self.patience / 3;
        let (mut heard, mut speaks, mut spare, mut still_asked) = (self.began, None, None, 1);
        let mut wait = if self.once_more.is_some() { soon } else { self.patience };
        loop {
            match errand.glance(&self.news)? {
                None if heard.elapsed() < wait => {}
                None if spare.is_some() => return spare.ok_or_else(|| Plain::error(STALLED)),
                None => {
                    let question = self.once_more.take().ok_or_else(|| Plain::error(STALLED))?;
                    let (model, silent) = (question.ai.model(), heard.elapsed().as_secs());
                    eprintln!("{}: {model} sent no words for {silent} s, so it is asked once more.", Step::Thinking);
                    question.goes_out(Try::Second);
                    (heard, wait, still_asked, speaks) = (Instant::now(), self.patience - soon, 2, None);
                }
                Some((which, News::SoFar(so_far))) => {
                    if *speaks.get_or_insert(which) == which {
                        let may_change = self.once_more.is_some() || spare.is_some();
                        (heard, wait) = (Instant::now(), if may_change { soon } else { self.patience });
                        hear(&so_far);
                    }
                }
                Some((which, News::Whole(Ok(whole)))) if speaks.is_none_or(|one| one == which) => return Ok(whole),
                Some((_, News::Whole(Ok(whole)))) => (spare, wait) = (Some(whole), soon),
                Some((which, News::Whole(Err(problem)))) => {
                    still_asked -= 1;
                    speaks.take_if(|one| *one == which);
                    if still_asked == 0 || spare.is_some() {
                        return spare.ok_or(problem);
                    }
                }
            }
        }
    }
}
