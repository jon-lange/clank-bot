pub mod coding;
pub mod connect;
pub mod link;
mod new_link;
mod owners;

pub use crate::bots::new_link::NewLink;
use crate::bots::new_link::is_safe;
use crate::bots::owners::Owners;
use crate::config::BotLink;
use crate::sent::{Kind, To};
use crate::speech::quoted;
use crate::{Plain, lock, store, web};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const MOST_JOBS: usize = 20;
const REMEMBERED_IN_A_TALK: usize = 6;
const A_TALK_LASTS: u64 = 3600;
const A_QUESTION_LASTS: u64 = 120;
const GIVE_UP_AFTER_HOURS: u64 = 24;
const HOW_TO_ANSWER: &str = "Use the Clank tools with this job id. Call update_job if the work takes more than a \
minute. If you need a choice or a missing detail, call ask_about_job and end this run; the reply comes as a new \
request with the same job id. When finished, call answer_job with a spoken answer of at most three short sentences. \
Anything that needs approval still goes through your own approval card; say so in the answer.";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Working(String),
    Asking(String),
    Done(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exchange {
    pub asked: String,
    pub answered: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub bot: String,
    pub task: String,
    pub sent: u64,
    pub status: Status,
    #[serde(default)]
    untold: bool,
    #[serde(default)]
    heard: u64,
    #[serde(default)]
    told_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    talk: Option<Vec<Exchange>>,
}

impl Job {
    fn new(bot: &str, task: &str, talk: Option<Vec<Exchange>>) -> Result<Self> {
        Ok(Self {
            id: store::random_hex(8)?,
            bot: bot.into(),
            task: task.into(),
            sent: now(),
            status: Status::Working(String::new()),
            untold: false,
            heard: 0,
            told_at: 0,
            talk,
        })
    }

    fn is_open(&self, now: u64) -> bool {
        !matches!(self.status, Status::Done(_)) && now.saturating_sub(self.sent) < GIVE_UP_AFTER_HOURS * 3600
    }

    fn describe(&self, now: u64) -> String {
        let minutes = now.saturating_sub(self.sent) / 60;
        let status = match &self.status {
            Status::Asking(question) => format!("is waiting for the person to answer: {}", quoted(question)),
            Status::Done(answer) => format!("finished with: {}", quoted(answer)),
            Status::Working(_) if !self.is_open(now) => "never answered".into(),
            Status::Working(note) if note.is_empty() => "is still working".into(),
            Status::Working(note) => format!("is still working: {}", quoted(note)),
        };
        format!("job {} given to {} {minutes} minutes ago ({}) {status}", self.id, self.bot, quoted(&self.task))
    }
}

pub trait Post: Send + Sync {
    fn post(&self, bot: &BotLink, body: &Value) -> Result<u16>;
}

pub struct Web;

impl Post for Web {
    fn post(&self, bot: &BotLink, body: &Value) -> Result<u16> {
        web::deliver(Kind::Job.to(To::Bot), &bot.url, &bot.key, body)
    }
}

pub type Links = Box<dyn Fn() -> Vec<BotLink> + Send + Sync>;

pub struct Bots {
    links: Links,
    web: Box<dyn Post>,
    path: PathBuf,
    jobs: Mutex<Vec<Job>>,
    pub owners: Owners,
    coder_came: Mutex<Option<Instant>>,
    coder_took: Mutex<(String, usize)>,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

fn no_such_bot(name: &str) -> anyhow::Error {
    Plain::error(format!("But I don't have a Bot called {name}."))
}

fn nobody_waits() -> anyhow::Error {
    Plain::error("But nobody is waiting for that answer any more.")
}

fn add(jobs: &mut Vec<Job>, job: Job) {
    jobs.push(job);
    let now = now();
    while jobs.len() > MOST_JOBS
        && let Some(old) = jobs.iter().position(|job| !job.is_open(now))
    {
        jobs.remove(old);
    }
}

impl Bots {
    pub fn open(links: Links, web: Box<dyn Post>, path: PathBuf) -> Result<Self> {
        let (jobs, owners) = (Mutex::new(store::load(&path)?), Owners::default());
        Ok(Self { links, web, path, jobs, owners, coder_came: Mutex::default(), coder_took: Mutex::default() })
    }

    pub fn names(&self) -> Vec<String> {
        self.allowed().into_iter().map(|bot| bot.name).collect()
    }

    fn allowed(&self) -> Vec<BotLink> {
        (self.links)().into_iter().filter(|bot| self.owners.allow(bot)).collect()
    }

    pub fn others(&self) -> Vec<(String, String)> {
        let others = (self.links)().into_iter().filter(|bot| !self.owners.allow(bot));
        others.map(|bot| (bot.name, bot.owner.unwrap_or_default())).collect()
    }

    pub fn may_show(&self, job: &Job) -> bool {
        !self.owners.is_stranger() && !self.others().iter().any(|(name, _)| *name == job.bot)
    }

    pub fn meet(&self, name: Option<&str>) -> bool {
        self.owners.meet(name)
    }

    pub fn show_everything(&self) {
        self.owners.trust();
    }

    pub fn open_to_see(&self) -> Vec<Job> {
        let (stranger, others) = (self.owners.is_stranger(), self.others());
        let shown = |job: &Job| !stranger && !others.iter().any(|(name, _)| *name == job.bot);
        self.open_jobs().into_iter().filter(shown).collect()
    }

    fn refuse_others(&self, name: &str) -> Result<()> {
        if self.owners.is_stranger() {
            return Err(Plain::error("But I use my Bots only for people I know."));
        }
        match self.others().into_iter().find(|(bot, _)| bot.eq_ignore_ascii_case(name.trim())) {
            Some((bot, owner)) => Err(Plain::error(format!("But {bot} belongs to {owner}, and I don't see {owner}."))),
            None => Ok(()),
        }
    }

    pub fn known(&self, name: &str) -> Result<String> {
        self.refuse_others(name)?;
        let found = self.names().into_iter().find(|known| known.eq_ignore_ascii_case(name.trim()));
        found.ok_or_else(|| no_such_bot(name))
    }

    pub fn talk(&self, name: &str, words: &str) -> Result<String> {
        let bot = self.known(name)?;
        let asking = |job: &Job| job.bot == bot && matches!(job.status, Status::Asking(_));
        if let Some(job) = self.open_jobs().into_iter().filter(asking).max_by_key(|job| job.heard) {
            return self.reply(&job.id, words).map(|()| job.id);
        }
        let earlier = self.earlier(&bot);
        self.start(&bot, words, &earlier)
    }

    fn earlier(&self, bot: &str) -> Vec<Value> {
        let now = now();
        let jobs = lock(&self.jobs);
        let recent = jobs.iter().filter(|job| job.bot == bot && now.saturating_sub(job.sent) < A_TALK_LASTS);
        let said: Vec<Value> = recent
            .filter_map(|job| match &job.status {
                Status::Done(answer) => Some(json!({"they_said": job.task, "you_said": answer})),
                _ => None,
            })
            .collect();
        said[said.len().saturating_sub(REMEMBERED_IN_A_TALK)..].to_vec()
    }

    pub fn send(&self, name: &str, task: &str) -> Result<String> {
        self.start(name, task, &[])
    }

    fn start(&self, name: &str, task: &str, earlier: &[Value]) -> Result<String> {
        self.refuse_others(name)?;
        let links = self.allowed();
        let is_meant = |bot: &&BotLink| bot.name.eq_ignore_ascii_case(name.trim());
        let Some(bot) = links.iter().find(is_meant) else {
            let nothing = links.iter().all(BotLink::is_coder);
            let nothing = nothing.then(|| Plain::error("But no Grok Bot is connected yet, so I couldn't send it."));
            return Err(nothing.unwrap_or_else(|| no_such_bot(name)));
        };
        if bot.is_coder() {
            return Err(Plain::error(coding::READ_BACK_FIRST));
        }
        if self.open_jobs().len() >= MOST_JOBS {
            return Err(Plain::error("But my Bots have too many open jobs already."));
        }
        let job = Job::new(&bot.name, task, None)?;
        let id = job.id.clone();
        self.change(|jobs| add(jobs, job))?;
        let mut body = json!({"job": id, "task": task, "how_to_answer": HOW_TO_ANSWER});
        if !earlier.is_empty() {
            body["earlier_in_this_talk"] = json!(earlier);
        }
        let sent = self.deliver(bot, &body);
        if sent.is_err() {
            self.change(|jobs| jobs.retain(|job| job.id != id))?;
        }
        sent.map(|()| id)
    }

    pub fn reply(&self, id: &str, words: &str) -> Result<()> {
        let job = lock(&self.jobs).iter().find(|job| job.id == id).cloned();
        let Some((job, question)) = job.and_then(|job| match job.status.clone() {
            Status::Asking(question) => Some((job, question)),
            _ => None,
        }) else {
            return Err(nobody_waits());
        };
        if job.is_for_the_coder() {
            return Err(Plain::error(coding::READ_BACK_FIRST));
        }
        self.refuse_others(&job.bot)?;
        let links = self.allowed();
        let Some(bot) = links.iter().find(|bot| bot.name == job.bot) else {
            return Err(Plain::error(format!("But {} isn't connected any more.", job.bot)));
        };
        self.set(id, Status::Working("got your reply".into()))?;
        let body = json!({
            "job": id, "task": job.task, "your_question": question, "their_reply": words,
            "how_to_answer": HOW_TO_ANSWER,
        });
        let sent = self.deliver(bot, &body);
        if sent.is_err() {
            self.set(id, job.status)?;
        }
        sent
    }

    fn deliver(&self, bot: &BotLink, body: &Value) -> Result<()> {
        if !is_safe(&bot.url) {
            return Err(Plain::error(format!("But the web address for {} isn't a safe one.", bot.name)));
        }
        match self.web.post(bot, body) {
            Ok(200) => Ok(()),
            Ok(401 | 403) => Err(Plain::error(format!("But {} didn't accept the key.", bot.name))),
            Ok(_) => Err(Plain::error(format!("But {} didn't accept it. The routine may be paused.", bot.name))),
            Err(_) => Err(Plain::error(format!("But I couldn't reach {}.", bot.name))),
        }
    }

    pub fn set(&self, id: &str, status: Status) -> Result<Option<Job>> {
        let now = now();
        self.change(|jobs| {
            let job = jobs.iter_mut().find(|job| job.id == id && job.is_open(now))?;
            job.untold = !matches!(status, Status::Working(_));
            job.status = status;
            Some(job.clone())
        })
    }

    pub fn untold(&self) -> Vec<Job> {
        lock(&self.jobs).iter().filter(|job| job.untold).cloned().collect()
    }

    pub fn told(&self, id: &str) -> Result<()> {
        self.change(|jobs| {
            let latest = jobs.iter().map(|job| job.heard).max().unwrap_or(0) + 1;
            let told = jobs.iter_mut().filter(|job| job.id == id);
            told.for_each(|job| (job.untold, job.heard, job.told_at) = (false, latest, now()));
        })
    }

    pub fn answer(&self, id: &str) -> Result<Option<String>> {
        let jobs: Vec<Job> = store::load(&self.path)?;
        Ok(jobs.into_iter().find(|job| job.id == id).and_then(|job| match job.status {
            Status::Done(answer) => Some(answer),
            _ => None,
        }))
    }

    fn change<T>(&self, change: impl FnOnce(&mut Vec<Job>) -> T) -> Result<T> {
        store::update(&self.path, &mut *lock(&self.jobs), change)
    }

    pub fn open_jobs(&self) -> Vec<Job> {
        let now = now();
        lock(&self.jobs).iter().filter(|job| job.is_open(now)).cloned().collect()
    }

    pub fn report(&self) -> String {
        self.describe(|_, _| true)
    }

    pub fn just_asked(&self) -> String {
        let fresh = |job: &Job, now: u64| now.saturating_sub(job.told_at) < A_QUESTION_LASTS;
        self.describe(|job, now| matches!(job.status, Status::Asking(_)) && job.is_open(now) && fresh(job, now))
    }

    pub fn last_question(&self) -> u64 {
        let asks = |job: &&Job| matches!(job.status, Status::Asking(_)) && !job.untold;
        self.open_to_see().iter().filter(asks).map(|job| job.heard).max().unwrap_or(0)
    }

    fn describe(&self, wanted: impl Fn(&Job, u64) -> bool) -> String {
        let (now, others, jobs) = (now(), self.others(), lock(&self.jobs));
        let stranger = self.owners.is_stranger();
        let allowed = |job: &&Job| !stranger && !others.iter().any(|(name, _)| *name == job.bot);
        jobs.iter()
            .filter(allowed)
            .filter(|job| wanted(job, now))
            .map(|job| format!("\n- {}", job.describe(now)))
            .collect()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::config::Key;
    use std::sync::Arc;

    #[derive(Clone)]
    pub struct Fake(pub Arc<Mutex<u16>>, pub Arc<Mutex<Vec<(String, Value)>>>);

    impl Post for Fake {
        fn post(&self, bot: &BotLink, body: &Value) -> Result<u16> {
            lock(&self.1).push((bot.name.clone(), body.clone()));
            Ok(*lock(&self.0))
        }
    }

    pub fn bots(folder: &tempfile::TempDir, url: &str) -> (Bots, Fake) {
        let link = |name: &str| BotLink { name: name.into(), url: url.into(), key: Key::new("k"), owner: None };
        let web = Fake(Arc::new(Mutex::new(200)), Arc::default());
        let path = folder.path().join("jobs.json");
        let links = vec![link("finance"), link("inbox")];
        (Bots::open(Box::new(move || links.clone()), Box::new(web.clone()), path).unwrap(), web)
    }

    #[test]
    fn answers_are_matched_to_their_job_even_after_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let (first, web) = bots(&folder, "https://example.test");
        first.send("Inbox", "mail?").unwrap();
        assert!(first.send("Accounts", "spending?").unwrap_err().to_string().contains("a Bot called Accounts"));
        first.send("finance", "spending?").unwrap();
        let sent = lock(&web.1).clone();
        assert_eq!((sent[0].0.as_str(), sent[1].0.as_str()), ("inbox", "finance"));
        let id = sent[0].1["job"].as_str().unwrap();
        let (restarted, _) = bots(&folder, "https://example.test");
        let done = Status::Done("Two urgent.".into());
        assert_eq!(restarted.set(id, done.clone()).unwrap().unwrap().bot, "inbox");
        assert_eq!(restarted.set(id, done).unwrap(), None);
        assert_eq!(restarted.open_jobs().len(), 1);
        assert!(restarted.report().contains("(\"mail?\") finished with: \"Two urgent.\""));
    }

    #[test]
    fn a_job_sent_from_another_window_can_be_answered_here() {
        let folder = tempfile::tempdir().unwrap();
        let (running, _) = bots(&folder, "https://example.test");
        let (other, _) = bots(&folder, "https://example.test");
        other.send("finance", "test").unwrap();
        let id = other.open_jobs()[0].id.clone();
        assert!(running.set(&id, Status::Done("Hi.".into())).unwrap().is_some());
        running.send("inbox", "mail?").unwrap();
        other.send("inbox", "more?").unwrap();
        assert_eq!(bots(&folder, "https://example.test").0.report().lines().count(), 4);
    }

    #[test]
    fn a_question_gets_one_reply_with_the_same_job() {
        let folder = tempfile::tempdir().unwrap();
        let (bots, web) = bots(&folder, "https://example.test");
        bots.send("finance", "book lunch").unwrap();
        let id = bots.open_jobs()[0].id.clone();
        assert!(bots.reply(&id, "noon").is_err());
        bots.set(&id, Status::Asking("What time?".into())).unwrap();
        *lock(&web.0) = 500;
        assert!(bots.reply(&id, "noon").is_err());
        assert_eq!(bots.open_jobs()[0].status, Status::Asking("What time?".into()));
        *lock(&web.0) = 200;
        bots.reply(&id, "noon").unwrap();
        let body = lock(&web.1).last().unwrap().1.clone();
        assert_eq!((&body["job"], &body["their_reply"]), (&json!(id), &json!("noon")));
        assert!(bots.reply(&id, "one").is_err());
    }

    #[test]
    fn a_talk_carries_on_where_it_was_with_that_bot_only() {
        let folder = tempfile::tempdir().unwrap();
        let (bots, web) = bots(&folder, "https://example.test");
        let last = || lock(&web.1).last().unwrap().1.clone();
        let done = |words: &str| bots.set(&bots.open_jobs()[0].id, Status::Done(words.into())).unwrap();
        bots.send("inbox", "mail?").unwrap();
        done("None.");
        bots.talk("Finance", "How much did I spend?").unwrap();
        assert_eq!(last()["earlier_in_this_talk"], Value::Null);
        done("Forty dollars.");
        bots.talk("finance", "On what?").unwrap();
        let earlier = json!([{"they_said": "How much did I spend?", "you_said": "Forty dollars."}]);
        assert_eq!(last()["earlier_in_this_talk"], earlier);
        bots.set(&bots.open_jobs()[0].id, Status::Asking("This week?".into())).unwrap();
        bots.talk("finance", "Yes.").unwrap();
        assert_eq!((&last()["your_question"], &last()["their_reply"]), (&json!("This week?"), &json!("Yes.")));
        assert!(bots.talk("nobody", "Hi.").is_err());
    }

    #[test]
    fn refused_unsafe_or_forgotten_jobs_are_not_waited_for() {
        let folder = tempfile::tempdir().unwrap();
        let (refusing, web) = bots(&folder, "https://example.test");
        *lock(&web.0) = 401;
        assert!(refusing.send("finance", "x").is_err_and(|problem| problem.to_string().contains("key")));
        let (unsafe_link, web) = bots(&folder, "http://example.test");
        assert!(unsafe_link.send("finance", "x").is_err());
        assert!(lock(&web.1).is_empty() && unsafe_link.open_jobs().is_empty());
        let job = |sent| Job { sent, ..Job::new("b", "t", None).unwrap() };
        assert!(job(1000).is_open(1000 + 23 * 3600) && !job(1000).is_open(1000 + 25 * 3600));
    }
}
