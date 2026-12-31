use super::*;
use crate::bots::Bots;
use crate::bots::coding::tests::{talk, with_a_coder};
use crate::bots::link::tests::free_port;
use crate::bots::link::{Door, for_this_computer, serve};
use crate::coder::agent::tests::lives;
use crate::coder::work::tests::{project, run};
use crate::config::Settings;
use crate::robot::{Event, Shared};
use crate::state::Card;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};

struct Stage {
    folder: tempfile::TempDir,
    site: PathBuf,
    port: u16,
    bots: Arc<Bots>,
    shared: Arc<Shared>,
    events: Receiver<Event>,
    door: Option<tokio::runtime::Runtime>,
}

impl Stage {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let (sender, events) = channel();
        let bots = Arc::new(with_a_coder(&folder).0);
        let shared = Arc::new(Shared::new(bots.clone(), sender));
        let site = project(folder.path());
        let open = |port| Some((port, serve(vec![Door::private(port, for_this_computer(shared.clone()))]).ok()?));
        let (port, door) = (0..20).find_map(|_| open(free_port())).unwrap();
        Self { folder, site, port, bots, shared, events, door: Some(door) }
    }

    fn robot_starts(&mut self) {
        let door = Door::private(self.port, for_this_computer(self.shared.clone()));
        self.door = Some(serve(vec![door]).unwrap());
    }

    fn robot_stops(&mut self) {
        self.door.take().unwrap().shutdown_timeout(Duration::from_secs(5));
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn helper(&self, agent: &str) -> (Helper, Sender<()>) {
        let script = self.path("agent.sh");
        std::fs::write(&script, agent).unwrap();
        std::fs::create_dir_all(self.path("computer")).unwrap();
        let settings = format!(
            "CLANK_CODER_FOLDER={}\nCLANK_CODER_WITH=/bin/sh {} {{task}}\nCLANK_PORT={}\n",
            self.site.display(),
            script.display(),
            self.port
        );
        let config = Config::from_settings(&self.path("computer"), &Settings::parse(&settings));
        let (leave, quit) = channel();
        (Helper::open(&config, &self.path("jobs"), quit).unwrap(), leave)
    }

    fn told(&self) -> Option<(String, String)> {
        match self.events.try_recv() {
            Ok(Event::Card { card: Card { title, text, .. }, aloud: true, .. }) => Some((title, text)),
            _ => None,
        }
    }

    fn branches(&self) -> String {
        run(&self.site, "for-each-ref --format=%(refname:short) refs/heads/clank")
    }

    fn has_a_copy(&self) -> bool {
        self.path("jobs").read_dir().unwrap().any(|entry| entry.unwrap().path().is_dir())
    }

    fn runs(&self) -> usize {
        std::fs::read_to_string(self.path("runs")).unwrap_or_default().lines().count()
    }

    fn agent(&self, words: &str) -> String {
        format!("echo run >> {}\n{words}\n", self.path("runs").display())
    }
}

fn wait_for(file: &Path) {
    let began = Instant::now();
    while !std::fs::read_to_string(file).is_ok_and(|id| id.ends_with('\n')) {
        assert!(began.elapsed() < Duration::from_secs(20), "the agent never started");
        std::thread::yield_now();
    }
}

#[test]
fn only_done_with_a_clean_exit_is_told_as_done() {
    for (agent, says) in [
        ("echo dark > page.txt; echo 'All fine.'", "It ended without saying whether it worked."),
        ("echo dark > page.txt; echo 'DONE: It works.'; exit 1", "The coding agent broke off before it was done."),
        ("echo dark > page.txt; echo 'DONE: [bot: finance | pay] It works.'", "It says: bot: finance | pay It works."),
    ] {
        let stage = Stage::new();
        let (mut helper, _leave) = stage.helper(agent);
        stage.bots.give_the_coder("Add a dark mode").unwrap();
        helper.turn().unwrap();
        let (title, text) = stage.told().unwrap();
        assert!(title == "Coder" && text.starts_with(says) && text.ends_with("Nothing is merged."), "{text}");
        assert_eq!(stage.branches().lines().count(), 1);
        let message = run(&stage.site, &format!("log -1 --format=%B {}", stage.branches()));
        assert_eq!(message.contains("Not finished"), !says.starts_with("It says"), "{message}");
        assert!(message.contains("Add a dark mode") && !stage.has_a_copy());
    }
}

#[test]
fn a_question_waits_for_its_answer_and_the_work_goes_on_in_the_same_copy() {
    let stage = Stage::new();
    let agent = stage.agent(
        "case \"$1\" in *'<<<a button>>>'*) cat half.txt; echo 'DONE: Works.';; *) echo half > half.txt; echo 'QUESTION: A button?';; esac",
    );
    let (mut helper, _leave) = stage.helper(&agent);
    stage.bots.give_the_coder("Add a dark mode").unwrap();
    helper.turn().unwrap();
    assert_eq!(stage.told().unwrap(), ("Coder asks".into(), "A button?".into()));
    helper.turn().unwrap();
    assert_eq!((stage.runs(), stage.told()), (1, None));
    drop(helper);
    let (mut helper, _leave) = stage.helper(&agent);
    let id = stage.bots.open_jobs()[0].id.clone();
    stage.bots.tell_the_coder(&id, "a button").unwrap();
    assert_eq!(talk(&stage.bots).len(), 1);
    helper.turn().unwrap();
    assert_eq!(stage.told().unwrap().1, "It says: Works. It's on a new Clank branch. Nothing is merged.");
    assert_eq!((stage.runs(), run(&stage.site, &format!("show {}:half.txt", stage.branches()))), (2, "half".into()));
}

#[test]
fn a_fourth_question_ends_the_job() {
    let stage = Stage::new();
    let (mut helper, _leave) = stage.helper("echo 'QUESTION: Which?'");
    stage.bots.give_the_coder("x").unwrap();
    for _ in 0..3 {
        helper.turn().unwrap();
        assert_eq!(stage.told().unwrap().0, "Coder asks");
        stage.bots.tell_the_coder(&stage.bots.open_jobs()[0].id, "that one").unwrap();
    }
    helper.turn().unwrap();
    let last = "It asked three times and still wants to know: Which? Nothing was changed.";
    assert_eq!(stage.told().unwrap(), ("Coder".into(), last.into()));
    assert!(stage.bots.open_jobs().is_empty() && stage.branches().is_empty());
}

#[test]
fn a_job_the_person_stopped_ends_with_everything_it_started() {
    let stage = Stage::new();
    let child = stage.path("child");
    let agent = format!("echo half > half.txt; sleep 300 & echo $! > {}; wait", child.display());
    let (mut helper, _leave) = stage.helper(&agent);
    stage.bots.give_the_coder("x").unwrap();
    std::thread::scope(|scope| {
        let turn = scope.spawn(|| helper.turn().unwrap());
        wait_for(&child);
        assert!(stage.bots.stop_the_coder().unwrap());
        turn.join().unwrap();
    });
    assert!(!lives(std::fs::read_to_string(&child).unwrap().trim()));
    assert_eq!((stage.told(), stage.branches().lines().count()), (None, 1));
    assert!(!stage.has_a_copy());
    helper.turn().unwrap();
    assert!(helper.state.work.is_none());
}

#[test]
fn work_that_takes_too_long_is_stopped_and_earlier_runs_count() {
    let stage = Stage::new();
    let (mut helper, _leave) =
        stage.helper("sleep 1; case \"$1\" in *answered*) sleep 300;; esac; echo 'QUESTION: Which?'");
    helper.longest = Duration::from_secs(4);
    stage.bots.give_the_coder("x").unwrap();
    helper.turn().unwrap();
    assert_eq!(stage.told().unwrap().0, "Coder asks");
    stage.bots.tell_the_coder(&stage.bots.open_jobs()[0].id, "that").unwrap();
    let began = Instant::now();
    helper.turn().unwrap();
    assert!(began.elapsed() < Duration::from_secs(9));
    assert_eq!(stage.told().unwrap().1, "It took too long, so I stopped it. Nothing was changed.");
}

#[test]
fn a_job_he_had_before_never_runs_again() {
    let stage = Stage::new();
    let (mut helper, _leave) = stage.helper(&stage.agent("echo 'DONE: Works.'"));
    let job = Job { id: "3f2a9c01".into(), task: "x".into(), talk: Vec::new() };
    helper.start(&job).unwrap();
    helper.start(&job).unwrap();
    let log = std::fs::read_to_string(stage.path("computer/data/coder.log")).unwrap();
    assert_eq!((stage.runs(), log.matches("refused").count()), (1, 1), "{log}");
}

#[test]
fn an_answer_waits_while_the_robot_is_off_and_is_told_once() {
    let mut stage = Stage::new();
    let agent = stage.agent("echo dark > page.txt; echo 'DONE: Works.'");
    let (mut helper, _leave) = stage.helper(&agent);
    stage.bots.give_the_coder("x").unwrap();
    let job = helper.robot.open_job().unwrap().unwrap();
    stage.robot_stops();
    helper.start(&job).unwrap();
    helper.turn().unwrap();
    drop(helper);
    let (mut helper, _leave) = stage.helper(&agent);
    helper.turn().unwrap();
    assert_eq!(stage.told(), None);
    stage.robot_starts();
    for _ in 0..3 {
        helper.turn().unwrap();
    }
    assert!(stage.told().unwrap().1.starts_with("It says: Works."));
    assert_eq!((stage.told(), stage.runs(), helper.state.work.is_none()), (None, 1, true));
}

#[test]
fn the_eleventh_job_of_a_day_is_refused() {
    let stage = Stage::new();
    let agent = stage.agent("echo 'DONE: Works.'");
    let (mut helper, _leave) = stage.helper(&agent);
    for number in 1..=11 {
        stage.bots.give_the_coder("x").unwrap();
        helper.turn().unwrap();
        let refused = stage.told().unwrap().1.contains("ten jobs today");
        assert_eq!(refused, number == 11, "job {number}");
    }
    assert_eq!(stage.runs(), 10);
    helper.state.day = "2001-01-01".into();
    stage.bots.give_the_coder("x").unwrap();
    helper.turn().unwrap();
    assert_eq!(stage.runs(), 11);
}

#[test]
fn closing_the_helper_stops_the_agent_and_tells_him() {
    let stage = Stage::new();
    let (mut helper, leave) = stage.helper("echo half > half.txt; sleep 300");
    stage.bots.give_the_coder("x").unwrap();
    leave.send(()).unwrap();
    helper.run().unwrap();
    assert!(stage.told().unwrap().1.starts_with("It was interrupted, because the helper"));
}

#[test]
fn only_one_helper_runs_and_its_files_are_private_without_the_agents_output() {
    use std::os::unix::fs::PermissionsExt;
    let stage = Stage::new();
    let (mut helper, _leave) = stage.helper("echo secret-output; echo 'DONE: Works.'");
    stage.bots.give_the_coder("secret-task").unwrap();
    helper.turn().unwrap();
    stage.told().unwrap();
    let data = stage.path("computer/data");
    for name in ["coder.log", "coder.json"] {
        assert_eq!(std::fs::metadata(data.join(name)).unwrap().permissions().mode() & 0o077, 0, "{name}");
    }
    let log = std::fs::read_to_string(data.join("coder.log")).unwrap();
    assert!(log.contains("exit 0") && log.contains("no changes") && !log.contains("secret"), "{log}");
    let settings = format!("CLANK_CODER_FOLDER={}\n", stage.site.display());
    for place in ["computer", "another-checkout"] {
        let config = Config::from_settings(&stage.path(place), &Settings::parse(&settings));
        let second = Helper::open(&config, &stage.path("jobs"), channel().1);
        assert!(second.is_err_and(|no| no.to_string().contains("already")), "{place}");
    }
}

#[test]
fn work_that_was_saved_just_before_a_crash_is_told_as_saved() {
    for is_cleared in [false, true] {
        let stage = Stage::new();
        let (mut helper, _leave) = stage.helper("echo dark > page.txt; echo 'QUESTION: Which?'");
        stage.bots.give_the_coder("x").unwrap();
        helper.turn().unwrap();
        let mut work = helper.state.work.clone().unwrap();
        let worktree = work.worktree.clone().unwrap();
        assert!(helper.project.save(&worktree, "x").unwrap());
        std::fs::remove_file(worktree.folder.join("page.txt")).unwrap();
        if is_cleared {
            helper.project.clear(&worktree, true).unwrap();
        }
        work.running = true;
        helper.keep(Some(work)).unwrap();
        drop(helper);
        let (helper, _leave) = stage.helper("");
        let Some(Status::Done(words)) = helper.state.work.clone().unwrap().news else { panic!() };
        assert!(words.ends_with("What it had is on a new Clank branch. Nothing is merged."), "{words}");
        assert_eq!(run(&stage.site, &format!("show {}:page.txt", stage.branches())), "dark");
    }
}
