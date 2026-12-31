use super::{A_QUESTION_LASTS, Bots, Exchange, Job, Status, add, no_such_bot, nobody_waits, now};
use crate::config::{BotLink, CODER};
use crate::sent::{self, Kind, Reach, To};
use crate::{Plain, lock};
use anyhow::Result;
use serde::Serialize;
use std::time::{Duration, Instant};

pub const READ_BACK_FIRST: &str = "Just tell me, and I'll read it back first.";
pub const BUSY: &str = "The coder still has a job. Ask me again when it's done, or say: stop the coder.";
pub const ON_THIS_COMPUTER: &str = "clank-on-this-computer";
const AWAY_AFTER: Duration = Duration::from_secs(30);

#[derive(Serialize)]
pub struct CoderJob {
    id: String,
    task: String,
    talk: Vec<Exchange>,
}

impl Job {
    pub(super) fn is_for_the_coder(&self) -> bool {
        self.talk.is_some()
    }
}

impl Bots {
    pub fn has_a_coder(&self) -> bool {
        (self.links)().iter().any(BotLink::is_coder)
    }

    pub fn coder_may_work(&self) -> Result<()> {
        self.refuse_others(CODER)?;
        if self.allowed().iter().any(BotLink::is_coder) { Ok(()) } else { Err(no_such_bot(CODER)) }
    }

    pub fn is_for_the_coder(&self, id: &str) -> bool {
        lock(&self.jobs).iter().any(|job| job.id == id && job.is_for_the_coder())
    }

    pub fn coder_is_busy(&self) -> bool {
        self.open_jobs().iter().any(Job::is_for_the_coder)
    }

    pub fn coder_is_away(&self) -> bool {
        lock(&self.coder_came).is_none_or(|came| came.elapsed() > AWAY_AFTER)
    }

    pub fn coder_comes(&self, reach: Reach) -> Option<CoderJob> {
        *lock(&self.coder_came) = Some(Instant::now());
        let job = self.open_jobs().into_iter().find(Job::is_for_the_coder)?;
        let talk = job.talk.unwrap_or_default();
        let taken = (job.id.clone(), talk.len());
        if std::mem::replace(&mut *lock(&self.coder_took), taken.clone()) != taken {
            sent::begins(Kind::Request.to(To::Computer), reach);
        }
        Some(CoderJob { id: job.id, task: job.task, talk })
    }

    pub fn coders_question(&self) -> Option<Job> {
        self.open_jobs().into_iter().find(|job| job.is_for_the_coder() && matches!(job.status, Status::Asking(_)))
    }

    pub fn coder_asks(&self, id: &str) -> bool {
        self.coders_question().is_some_and(|job| job.id == id)
    }

    pub fn coder_just_asked(&self) -> Option<String> {
        let question = self.coders_question()?;
        (now().saturating_sub(question.told_at) < A_QUESTION_LASTS).then_some(question.id)
    }

    pub fn has_heard(&self, id: &str, news: &Status) -> bool {
        lock(&self.jobs).iter().any(|job| job.id == id && job.status == *news)
    }

    pub fn give_the_coder(&self, task: &str) -> Result<()> {
        self.coder_may_work()?;
        let job = Job::new(CODER, task, Some(Vec::new()))?;
        let is_free = self.change(|jobs| {
            let now = now();
            let is_free = !jobs.iter().any(|job| job.is_for_the_coder() && job.is_open(now));
            if is_free {
                add(jobs, job);
            }
            is_free
        })?;
        if is_free { Ok(()) } else { Err(Plain::error(BUSY)) }
    }

    pub fn tell_the_coder(&self, id: &str, words: &str) -> Result<()> {
        self.coder_may_work()?;
        let told = self.change(|jobs| {
            let now = now();
            let job = jobs.iter_mut().find(|job| job.id == id && job.is_open(now))?;
            let (Status::Asking(asked), Some(talk)) = (&job.status, &mut job.talk) else { return None };
            talk.push(Exchange { asked: asked.clone(), answered: words.into() });
            (job.status, job.untold) = (Status::Working(String::new()), false);
            Some(())
        })?;
        told.ok_or_else(nobody_waits)
    }

    pub fn stop_the_coder(&self) -> Result<bool> {
        self.coder_may_work()?;
        self.change(|jobs| {
            let now = now();
            let open = jobs.iter_mut().find(|job| job.is_for_the_coder() && job.is_open(now));
            let stopped = open.map(|job| {
                (job.status, job.untold) = (Status::Done("the person stopped it".into()), false);
            });
            stopped.is_some()
        })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::bots::tests::Fake;
    use crate::config::Key;
    use std::sync::{Arc, Mutex};

    pub fn with_a_coder(folder: &tempfile::TempDir) -> (Bots, Fake) {
        let finance = BotLink { name: "finance".into(), url: "https://x".into(), key: Key::new("k"), owner: None };
        let links = vec![finance, BotLink::coder("Sam")];
        let web = Fake(Arc::new(Mutex::new(200)), Arc::default());
        let path = folder.path().join("jobs.json");
        let bots = Bots::open(Box::new(move || links.clone()), Box::new(web.clone()), path).unwrap();
        bots.owners.guard(true);
        bots.meet(Some("Sam"));
        (bots, web)
    }

    pub fn asks(bots: &Bots, question: &str, minutes_ago: u64) -> String {
        let id = bots.coder_comes(Reach::Here).unwrap().id;
        bots.set(&id, Status::Asking(question.into())).unwrap();
        bots.told(&id).unwrap();
        let asked = now() - minutes_ago * 60;
        bots.change(|jobs| jobs.iter_mut().for_each(|job| job.told_at = asked)).unwrap();
        id
    }

    pub fn job(bots: &Bots) -> Option<String> {
        bots.coder_comes(Reach::Here).map(|job| job.task)
    }

    pub fn talk(bots: &Bots) -> Vec<(String, String)> {
        let talk = bots.coder_comes(Reach::Here).map(|job| job.talk).unwrap_or_default();
        talk.into_iter().map(|one| (one.asked, one.answered)).collect()
    }

    #[test]
    fn no_other_way_of_sending_reaches_the_coder() {
        let folder = tempfile::tempdir().unwrap();
        let (bots, web) = with_a_coder(&folder);
        let refused = |done: Result<()>| assert_eq!(done.unwrap_err().to_string(), READ_BACK_FIRST);
        refused(bots.send("Coder", "x").map(drop));
        refused(bots.talk("coder", "x").map(drop));
        assert_eq!(job(&bots), None);
        bots.give_the_coder("x").unwrap();
        let id = asks(&bots, "Which?", 0);
        refused(bots.reply(&id, "that"));
        refused(bots.talk("coder", "that").map(drop));
        assert!(talk(&bots).is_empty() && lock(&web.1).is_empty());
    }

    #[test]
    fn a_job_and_its_answers_survive_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let (bots, _) = with_a_coder(&folder);
        assert!(bots.coder_is_away());
        bots.give_the_coder("Add a dark mode").unwrap();
        let id = asks(&bots, "A button?", 0);
        bots.tell_the_coder(&id, "yes, in the header").unwrap();
        assert!(bots.tell_the_coder(&id, "again").is_err() && !bots.coder_is_away());
        let (bots, _) = with_a_coder(&folder);
        assert_eq!(job(&bots).as_deref(), Some("Add a dark mode"));
        assert_eq!(talk(&bots), [("A button?".to_owned(), "yes, in the header".to_owned())]);
    }
}
