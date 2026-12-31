#![deny(clippy::print_stdout, clippy::print_stderr)]

pub mod agent;
pub mod harness;
pub mod robot;
#[cfg(test)]
mod tests;
pub mod work;

use crate::bots::Status;
use crate::coder::agent::{Agent, Why};
use crate::coder::harness::{Ending, Harness, Room, show};
use crate::coder::robot::{Job, MOST_QUESTIONS, Robot};
use crate::coder::work::{Project, Worktree};
use crate::config::Config;
use crate::sent::{self, Kind, Reach, To};
use crate::{Plain, store};
use anyhow::{Context, Result};
use jiff::ZonedDateTime;
use serde::{Deserialize, Serialize};
use std::fs::{DirBuilder, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

const ASK_EVERY: Duration = Duration::from_secs(3);
const LONGEST_WORK: Duration = Duration::from_secs(45 * 60);
const MOST_A_DAY: usize = 10;
const MOST_REMEMBERED: usize = 200;
const TITLE: usize = 60;
const CLOSED: &str = "It was interrupted, because the helper on your computer was closed.";

#[derive(Clone, Default, Serialize, Deserialize)]
struct State {
    taken: Vec<String>,
    day: String,
    today: usize,
    work: Option<Work>,
}

impl State {
    fn save(&self, data: &Path) -> Result<()> {
        store::write_private(&data.join("coder.json"), &serde_json::to_vec_pretty(self)?)
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Work {
    id: String,
    task: String,
    worktree: Option<Worktree>,
    heard: usize,
    questions: usize,
    spent: Duration,
    running: bool,
    agent: Option<Agent>,
    news: Option<Status>,
}

pub struct Helper {
    robot: Robot,
    project: Project,
    harness: Harness,
    jobs: PathBuf,
    home: PathBuf,
    data: PathBuf,
    state: State,
    quit: Receiver<()>,
    leaving: bool,
    is_away: Option<bool>,
    longest: Duration,
    _only_one: File,
}

fn scratch(id: &str) -> Result<PathBuf> {
    let folder = std::fs::canonicalize("/tmp")?.join(format!("clank-{}", id.get(..4).unwrap_or(id)));
    if folder.symlink_metadata().is_ok() {
        std::fs::remove_dir_all(&folder)?;
    }
    DirBuilder::new().mode(0o700).create(&folder)?;
    Ok(folder)
}

impl Helper {
    pub fn open(config: &Config, jobs: &Path, quit: Receiver<()>) -> Result<Self> {
        let missing = || Plain::error("Write CLANK_CODER_FOLDER in .env first. docs/coding-agent.md shows how.");
        let place = config.coder.as_ref().ok_or_else(missing)?;
        let (harness, project) = (Harness::read(&place.with)?, Project::open(&place.folder)?);
        let data = config.data("");
        std::fs::create_dir_all(&data)?;
        std::fs::create_dir_all(jobs)?;
        let only_one = File::create(jobs.join(".only-one"))?;
        only_one.try_lock().map_err(|_| Plain::error("clank coder is already running."))?;
        let robot = match &place.robot {
            Some(robot) => Robot::over_ssh(robot)?,
            None => Robot::here(config.port),
        };
        let mut helper = Self {
            robot,
            project,
            harness,
            jobs: jobs.into(),
            home: config.home.canonicalize()?,
            state: store::load(&data.join("coder.json"))?,
            data,
            quit,
            leaving: false,
            is_away: None,
            longest: LONGEST_WORK,
            _only_one: only_one,
        };
        helper.pick_up()?;
        Ok(helper)
    }

    fn pick_up(&mut self) -> Result<()> {
        let Some(mut work) = self.state.work.take_if(|work| work.running) else { return Ok(()) };
        if let Some(agent) = work.agent.take() {
            agent.end_leftover();
        }
        if let Some(worktree) = &work.worktree {
            agent::end_strays(&worktree.folder);
        }
        self.finish(&mut work, "It was interrupted, because your computer or the helper stopped.", false);
        self.keep(Some(work))
    }

    fn keep(&mut self, work: Option<Work>) -> Result<()> {
        self.state.work = work;
        self.state.save(&self.data)
    }

    pub fn run(&mut self) -> Result<()> {
        while !self.leaving {
            self.turn()?;
            self.leaving |= self.quit.recv_timeout(ASK_EVERY) != Err(RecvTimeoutError::Timeout);
        }
        Ok(())
    }

    fn turn(&mut self) -> Result<()> {
        let job = self.robot.open_job();
        self.tell_the_window(job.as_ref().err());
        let Ok(job) = job else { return Ok(()) };
        match (job, self.state.work.clone()) {
            (None, None) => Ok(()),
            (Some(job), Some(work)) if job.id == work.id => self.go_on(&job, work),
            (_, Some(mut work)) => {
                if work.news.is_none() || work.worktree.is_some() {
                    self.finish(&mut work, "It was stopped.", false);
                }
                self.keep(None)
            }
            (Some(job), None) => self.start(&job),
        }
    }

    fn tell_the_window(&mut self, problem: Option<&anyhow::Error>) {
        if self.is_away.replace(problem.is_some()) != Some(problem.is_some()) {
            match problem {
                Some(problem) => show(&format!("Clank isn't answering ({problem:#}). I'll keep trying.")),
                None => show("Clank is there. Waiting for a job."),
            }
        }
    }

    fn start(&mut self, job: &Job) -> Result<()> {
        let mut work = Work {
            id: job.id.clone(),
            task: job.task.clone(),
            worktree: None,
            heard: job.talk.len(),
            questions: 0,
            spent: Duration::ZERO,
            running: false,
            agent: None,
            news: None,
        };
        let today = ZonedDateTime::now().date().to_string();
        if self.state.day != today {
            (self.state.day, self.state.today) = (today, 0);
        }
        let refusal = if self.state.taken.contains(&job.id) {
            Some("I had this job before, so I didn't start it again.")
        } else if self.state.today >= MOST_A_DAY {
            Some("That was ten jobs today. Ask me again tomorrow.")
        } else {
            None
        };
        if let Some(refusal) = refusal {
            work.news = Some(Status::Done(refusal.into()));
            self.log(&work, None, "refused");
            return self.keep_and_tell(work);
        }
        show(&format!("New job: {}", harness::sayable(&job.task)));
        self.state.today += 1;
        self.state.taken.push(job.id.clone());
        let old = self.state.taken.len().saturating_sub(MOST_REMEMBERED);
        self.state.taken.drain(..old);
        work.running = true;
        self.keep(Some(work.clone()))?;
        let made = self.project.plan(&self.jobs, &job.id, &job.task).and_then(|worktree| {
            work.worktree = Some(worktree.clone());
            self.keep(Some(work.clone()))?;
            self.project.make(&worktree)
        });
        if let Err(problem) = made {
            show(&format!("No fresh copy: {problem:#}"));
            (work.worktree, work.running) = (None, false);
            work.news = Some(Status::Done("I couldn't make a fresh copy of the project, so nothing was done.".into()));
            self.log(&work, None, "no copy");
            return self.keep_and_tell(work);
        }
        self.work_on(job, work)
    }

    fn go_on(&mut self, job: &Job, mut work: Work) -> Result<()> {
        let is_answered = job.talk.len() > work.heard;
        if matches!(work.news, Some(Status::Done(_))) || work.news.is_some() && !is_answered {
            return self.keep_and_tell(work);
        }
        if is_answered {
            show("An answer came. Carrying on.");
            (work.news, work.running, work.heard) = (None, true, job.talk.len());
            self.keep(Some(work.clone()))?;
            return self.work_on(job, work);
        }
        Ok(())
    }

    fn work_on(&mut self, job: &Job, mut work: Work) -> Result<()> {
        let done = self.run_the_agent(job, &mut work);
        (work.running, work.agent) = (false, None);
        let ending = match done {
            Ok(run) => {
                work.spent += run.took;
                let ending = match run.why {
                    Why::Finished => harness::ending(run.code, &run.last_line),
                    Why::TooLong => Ending::Failed("It took too long, so I stopped it.".into()),
                    Why::Stopped if self.leaving => Ending::Failed(CLOSED.into()),
                    Why::Stopped => Ending::Failed("It was stopped.".into()),
                };
                self.log(&work, run.code, &format!("{:?}", run.why).to_lowercase());
                ending
            }
            Err(problem) => {
                show(&format!("The coding agent: {problem:#}"));
                self.log(&work, None, "did not start");
                Ending::Failed("I couldn't start the coding agent.".into())
            }
        };
        match ending {
            Ending::Question(question) if work.questions < MOST_QUESTIONS => {
                work.questions += 1;
                work.news = Some(Status::Asking(question));
            }
            Ending::Question(question) => {
                self.finish(&mut work, &format!("It asked three times and still wants to know: {question}"), false);
            }
            Ending::Done(words) => self.finish(&mut work, &words, true),
            Ending::Failed(words) => self.finish(&mut work, &words, false),
        }
        self.keep_and_tell(work)
    }

    fn run_the_agent(&mut self, job: &Job, work: &mut Work) -> Result<agent::Run> {
        let worktree = work.worktree.clone().context("no fresh copy")?;
        let scratch = scratch(&work.id)?;
        let closed = [self.project.folder.clone(), self.home.clone()];
        let room = Room { worktree: &worktree, common: &self.project.common, scratch: &scratch, closed: &closed };
        let longest = self.longest.saturating_sub(work.spent);
        let command = self.harness.command(&harness::words(&job.task, &job.talk), &room)?;
        let (state, data) = (&mut self.state, &self.data);
        let started = |agent| {
            work.agent = Some(agent);
            state.work = Some(work.clone());
            if let Err(problem) = state.save(data) {
                show(&format!("Could not save which program is running: {problem:#}"));
            }
        };
        let mut asked = Instant::now();
        let (quit, leaving, robot) = (&self.quit, &mut self.leaving, &mut self.robot);
        let is_stopped = || {
            *leaving |= quit.try_recv() != Err(TryRecvError::Empty);
            if *leaving || asked.elapsed() < ASK_EVERY {
                return *leaving;
            }
            asked = Instant::now();
            robot.open_job().is_ok_and(|open| open.is_none_or(|open| open.id != job.id))
        };
        sent::begins(Kind::Project.to(To::CodingAgent), Reach::Internet);
        let run = agent::run(command, longest, started, is_stopped);
        if let Err(problem) = std::fs::remove_dir_all(&scratch) {
            show(&format!("{} is still there: {problem}", scratch.display()));
        }
        run
    }

    fn finish(&mut self, work: &mut Work, words: &str, is_done: bool) {
        let Some(worktree) = work.worktree.take() else {
            work.news = Some(Status::Done(words.into()));
            return;
        };
        let state = if is_done { "The coding agent says it is done" } else { "Not finished" };
        let task = harness::sayable(&work.task);
        let title: String = task.chars().take(TITLE).collect();
        let message = format!("Clank: {title}\n\nThe task: {task}\n\n{state}. {words}");
        let saved = self.project.save(&worktree, &message);
        let (where_it_is, outcome) = match &saved {
            Ok(true) if is_done => ("It's on a new Clank branch. Nothing is merged.", "saved"),
            Ok(true) => ("What it had is on a new Clank branch. Nothing is merged.", "saved"),
            Ok(false) => ("Nothing was changed.", "no changes"),
            Err(_) => ("I couldn't save its work, so that is still in the folder clank-jobs.", "not saved"),
        };
        match saved.and_then(|is_kept| Ok((is_kept, self.project.clear(&worktree, is_kept)?))) {
            Ok((true, ())) => show(&format!("{words}\nLook at it with: git diff HEAD...{}", worktree.branch)),
            Ok((false, ())) => show(&format!("{words}\nNothing was changed.")),
            Err(problem) => show(&format!("{} is still there: {problem:#}", worktree.folder.display())),
        }
        self.log(work, None, outcome);
        work.news = Some(Status::Done(format!("{words} {where_it_is}")));
    }

    fn keep_and_tell(&mut self, mut work: Work) -> Result<()> {
        self.keep(Some(work.clone()))?;
        let Some(news) = work.news.take() else { return Ok(()) };
        if let Err(problem) = self.robot.tell(&work.id, &news) {
            show(&format!("Clank didn't get the news yet ({problem:#}). I'll tell him later."));
            return Ok(());
        }
        self.keep(matches!(news, Status::Asking(_)).then_some(work))
    }

    fn log(&self, work: &Work, code: Option<i32>, outcome: &str) {
        let (now, seconds) = (ZonedDateTime::now().strftime("%F %T").to_string(), work.spent.as_secs());
        let code = code.map_or_else(|| "-".into(), |code| code.to_string());
        let mut file = OpenOptions::new();
        let file = file.append(true).create(true).mode(0o600).open(self.data.join("coder.log"));
        let line = format!("{now} job {} {seconds}s exit {code} {outcome}\n", work.id);
        if let Err(problem) = file.and_then(|mut file| file.write_all(line.as_bytes())) {
            show(&format!("Could not write data/coder.log: {problem}"));
        }
    }
}

pub fn start(config: &Config) -> Result<()> {
    let (sender, quit) = std::sync::mpsc::channel();
    let signals = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build()?;
    signals.spawn(async move {
        use tokio::signal::unix::{SignalKind, signal};
        let kinds = [SignalKind::interrupt(), SignalKind::terminate(), SignalKind::hangup()];
        let [Ok(mut stop), Ok(mut end), Ok(mut closed)] = kinds.map(signal) else { return };
        loop {
            tokio::select! { _ = stop.recv() => {}, _ = end.recv() => {}, _ = closed.recv() => {} }
            if sender.send(()).is_err() {
                return;
            }
        }
    });
    let jobs = std::env::home_dir().context("no home folder")?.join("clank-jobs");
    let mut helper = Helper::open(config, &jobs, quit)?;
    helper.harness.check()?;
    show(&format!(
        "Project: {}. Each job starts from its last commit, so changes you haven't committed are not included.\n\
Press Control-C to stop.",
        helper.project.folder.display()
    ));
    helper.run()
}
