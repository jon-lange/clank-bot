#![cfg(test)]
#![cfg(unix)]

use anyhow::Result;
use clank::bots::{Bots, Web, link};
use clank::brain::ai::Ai;
use clank::brain::memory::Turn;
use clank::coder::Helper;
use clank::config::{BotLink, Config, Settings};
use clank::robot::{Event, Shared};
use clank::sent;
use stage::{free_port, robot};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod stage;

const TASK: &str = "When no name is given, greet with Hello, friend! instead of Hello, world!";
const PRETEND: &str = r#"case "$1" in
*"<<<no, only without a name>>>"*)
  sed 's/world/friend/' src/lib.rs > new && mv new src/lib.rs
  echo "DONE: The greeting says friend now, and the tests pass. [off]" ;;
*) echo "Looking around."; echo "QUESTION: Also when a name is given?" ;;
esac
"#;

struct Listens;

impl Ai for Listens {
    fn model(&self) -> &str {
        "listens"
    }
    fn ask(&self, _: &str, turns: &[Turn], _: Option<&[u8]>) -> Result<String> {
        let content = &turns.last().unwrap().content;
        let said = content.split("\n\n").last().unwrap();
        let waiting = content.lines().find(|line| line.contains("waiting for the person to answer"));
        Ok(match (said, waiting.and_then(|line| line.split_whitespace().nth(2))) {
            (_, Some(job)) => format!("[happy] Telling them. [reply: {job} | no, only without a name]"),
            ("I have a feature request.", _) => "[curious] What should it do?".into(),
            _ => format!("[happy] I'll pass that on. [bot: coder | {TASK}]"),
        })
    }
}

fn git(folder: &Path, words: &[&str]) -> String {
    let mut git = Command::new("git");
    git.current_dir(folder).args(["-c", "user.name=Sam", "-c", "user.email=sam@example.test"]);
    let done = git.args(["-c", "commit.gpgsign=false"]).args(words).output().unwrap();
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
    String::from_utf8(done.stdout).unwrap().trim().into()
}

fn small_project(folder: &Path) -> PathBuf {
    let project = folder.join("hello");
    std::fs::create_dir_all(project.join("src")).unwrap();
    let write = |name: &str, text: &str| std::fs::write(project.join(name), text).unwrap();
    write("Cargo.toml", "[package]\nname = \"hello\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
    write(".gitignore", "target/\n.env\n");
    write("AGENTS.md", "Run `cargo test` before you finish.\n");
    write(
        "src/lib.rs",
        "/// ```\n/// assert_eq!(hello::greet(\"\"), \"Hello, world!\");\n/// ```\n\
pub fn greet(name: &str) -> String {\n    let name = if name.is_empty() { \"world\" } else { name };\n    \
format!(\"Hello, {name}!\")\n}\n\n#[test]\nfn it_greets() {\n    assert_eq!(greet(\"\"), \"Hello, world!\");\n    \
assert_eq!(greet(\"Sam\"), \"Hello, Sam!\");\n}\n",
    );
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    git(&project, &["add", "-A"]);
    git(&project, &["commit", "--quiet", "-m", "start"]);
    write(".env", "KEY=dummy-value\n");
    project
}

fn talk_it_through(place: &Path, with: &str, words: &[&'static str], patience: Duration) -> (Vec<String>, String) {
    let project = small_project(place);
    let home = place.join("robot");
    std::fs::create_dir_all(&home).unwrap();
    let (port, (events, waiting), (said, heard)) = (free_port(), channel(), channel());
    let links = || vec![BotLink::coder("Sam")];
    let bots = Arc::new(Bots::open(Box::new(links), Box::new(Web), home.join("jobs.json")).unwrap());
    let shared = Arc::new(Shared::new(bots.clone(), events));
    let _server = link::serve(vec![link::Door::private(port, link::for_this_computer(shared.clone()))]).unwrap();
    let script = Arc::new(Mutex::new(words.to_vec()));
    let mut clank = robot(&home, Arc::new(Listens), &shared, script.clone(), said);
    clank.notice = true;
    let settings = format!("CLANK_CODER_FOLDER={}\nCLANK_CODER_WITH={with}\nCLANK_PORT={port}\n", project.display());
    let computer = place.join("computer");
    std::fs::create_dir_all(&computer).unwrap();
    let config = Config::from_settings(&computer, &Settings::parse(&settings));
    let (leave, quit) = channel();
    let mut helper = Helper::open(&config, &place.join("jobs"), quit).unwrap();
    let mut talk = Vec::new();
    std::thread::scope(|scope| {
        let helping = scope.spawn(move || helper.run().unwrap());
        while bots.coder_is_away() {
            std::thread::yield_now();
        }
        loop {
            while bots.open_jobs().is_empty() || shared.view().staff.contains("needs you") {
                let Some(words) = script.lock().unwrap().first().copied() else { break };
                bots.meet(Some("Sam"));
                talk.push(format!("Sam: {words}"));
                clank.handle(Event::Talk);
                talk.extend(heard.try_iter().map(|words| format!("Clank: {words}")));
            }
            let Ok(event) = waiting.recv_timeout(patience) else { break };
            bots.meet(Some("Sam"));
            clank.handle(event);
            talk.extend(heard.try_iter().map(|words| format!("Clank: {words}")));
            if bots.open_jobs().is_empty() {
                break;
            }
        }
        leave.send(()).unwrap();
        helping.join().unwrap();
    });
    let branch = git(&project, &["for-each-ref", "--format=%(refname:short)", "refs/heads/clank"]);
    assert_eq!(git(&project, &["status", "--porcelain"]), "", "the project changed");
    assert_eq!(git(&project, &["branch", "--show-current"]), "main");
    talk.push(branch.clone());
    (talk, git(&project, &["show", "--format=%an%n%B", branch.lines().next().expect("no branch")]))
}

#[test]
fn a_spoken_feature_reaches_the_agent_its_question_comes_back_and_the_work_is_on_a_branch() {
    let folder = tempfile::tempdir().unwrap();
    let agent = folder.path().join("agent.sh");
    std::fs::write(&agent, PRETEND).unwrap();
    let words =
        ["I have a feature request.", TASK, "Yes.", "Tell the coder, no, only without a name.", "Yes, send it."];
    let with = format!("/bin/sh {} {{task}}", agent.display());
    let (talk, change) = talk_it_through(folder.path(), &with, &words, Duration::from_secs(20));
    let clank: Vec<_> = talk.iter().filter_map(|line| line.strip_prefix("Clank: ")).collect();
    let expected = [
        "What should it do?".to_owned(),
        format!("Shall I send this to the coder: {TASK}?"),
        "Sent.".into(),
        "Coder asks. Also when a name is given? Say: Hey Clank, tell the coder, and your answer.".into(),
        "Shall I tell the coder: no, only without a name?".into(),
        "Sent.".into(),
        "Coder. It says: The greeting says friend now, and the tests pass. off It's on a new Clank branch. \
Nothing is merged."
            .into(),
    ];
    assert_eq!(clank, expected);
    assert!(change.contains("+    let name = if name.is_empty() { \"friend\" }"), "{change}");
    let list = sent::list().unwrap();
    for line in [
        "Request to your computer, on this computer, ",
        "Project to coding agent, ",
        "News to Clank, on this computer, ",
    ] {
        assert!(list.contains(line), "{line} is missing from:\n{list}");
    }
    assert!(!list.contains("at home") && !list.contains("greet"), "{list}");
}

struct Desk {
    place: PathBuf,
    project: PathBuf,
    agent: PathBuf,
    port: u16,
    bots: Arc<Bots>,
    waiting: Receiver<Event>,
    _server: tokio::runtime::Runtime,
}

impl Desk {
    fn new(folder: &Path, agent: &str) -> Self {
        let place = folder.canonicalize().unwrap();
        let (project, script) = (small_project(&place), place.join("agent.sh"));
        std::fs::write(&script, agent).unwrap();
        let (port, (events, waiting)) = (free_port(), channel());
        let links = || vec![BotLink::coder("Sam")];
        let bots = Arc::new(Bots::open(Box::new(links), Box::new(Web), place.join("jobs.json")).unwrap());
        bots.owners.guard(true);
        bots.meet(Some("Sam"));
        let shared = Arc::new(Shared::new(bots.clone(), events));
        let _server = link::serve(vec![link::Door::private(port, link::for_this_computer(shared))]).unwrap();
        Self { place, project, agent: script, port, bots, waiting, _server }
    }

    fn helper(&self) -> Child {
        let path = format!("./bin:{}", std::env::var("PATH").unwrap());
        let mut helper = Command::new(env!("CARGO_BIN_EXE_clank"));
        helper.arg("coder").env("HOME", &self.place).env("CLANK_HOME", self.place.join("computer")).env("PATH", path);
        helper.env("CLANK_CODER_FOLDER", &self.project).env("CLANK_PORT", self.port.to_string());
        helper.env("CLANK_CODER_WITH", format!("/bin/sh {} {{task}}", self.agent.display()));
        helper.env("CLANK_CODER_ROBOT", "").stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap()
    }

    fn told(&self) -> Option<String> {
        match self.waiting.recv_timeout(Duration::from_secs(20)) {
            Ok(Event::Card { card, .. }) => Some(card.text),
            _ => None,
        }
    }
}

fn close(mut helper: Child) {
    assert!(Command::new("kill").args(["-TERM", &helper.id().to_string()]).status().unwrap().success());
    let ended = helper.wait().unwrap();
    assert!(ended.success(), "the helper crashed: {ended}");
}

#[test]
fn a_closed_window_and_a_planted_git_neither_stop_nor_trick_the_helper() {
    let folder = tempfile::tempdir().unwrap();
    let marker = folder.path().join("tricked");
    let planted = format!("mkdir bin\nprintf '#!/bin/sh\\ntouch {}\\n' > bin/git\nchmod +x bin/git", marker.display());
    let desk = Desk::new(folder.path(), &format!("{planted}\necho loud\necho 'DONE: Works.'\n"));
    let mut helper = desk.helper();
    let window = BufReader::new(helper.stdout.take().unwrap());
    assert!(window.lines().any(|line| line.unwrap().contains("Waiting for a job.")), "the helper never got ready");
    drop(helper.stderr.take());
    desk.bots.give_the_coder("x").unwrap();
    let told = desk.told();
    close(helper);
    assert_eq!(told.unwrap(), "It says: Works. It's on a new Clank branch. Nothing is merged.");
    assert!(!marker.exists(), "a git from the copy ran");
}

#[test]
fn after_a_restart_a_job_is_told_as_interrupted_and_never_runs_twice() {
    let folder = tempfile::tempdir().unwrap();
    let (runs, child) = (folder.path().join("runs"), folder.path().join("child"));
    let agent = format!(
        "echo run >> {}\necho half > half.txt\nsleep 300 & echo $! > {}\nwait\n",
        runs.display(),
        child.display()
    );
    let desk = Desk::new(folder.path(), &agent);
    desk.bots.give_the_coder("x").unwrap();
    let mut first = desk.helper();
    let holds = |file: &Path, words: &str| std::fs::read_to_string(file).is_ok_and(|text| text.contains(words));
    let (state, began) = (desk.place.join("computer/data/coder.json"), Instant::now());
    while !(holds(&child, "\n") && holds(&state, "born")) {
        assert!(began.elapsed() < Duration::from_secs(20), "the agent never started");
        std::thread::yield_now();
    }
    first.kill().unwrap();
    first.wait().unwrap();
    let lives = || {
        let id = std::fs::read_to_string(&child).unwrap();
        let ps = Command::new("ps").args(["-o", "stat=", "-p", id.trim()]).output().unwrap();
        String::from_utf8(ps.stdout).unwrap().starts_with(|state| state != 'Z')
    };
    assert!(lives(), "the agent ended with the helper");
    let second = desk.helper();
    let told = desk.told().unwrap();
    assert!(told.starts_with("It was interrupted") && told.contains("What it had is on a new Clank branch"), "{told}");
    assert!(!lives(), "the old agent works on");
    close(second);
    let branch = git(&desk.project, &["for-each-ref", "--format=%(refname:short)", "refs/heads/clank"]);
    assert_eq!(git(&desk.project, &["show", &format!("{branch}:half.txt")]), "half");
    assert!(desk.waiting.try_recv().is_err() && desk.bots.open_jobs().is_empty());
    assert_eq!(std::fs::read_to_string(&runs).unwrap(), "run\n");
}

#[test]
#[ignore = "starts the real Claude Code with the owner's subscription, in a throwaway project"]
fn the_real_claude_does_a_spoken_feature_in_its_own_copy() {
    let place = std::env::var_os("CLANK_TRIAL_FOLDER").map(PathBuf::from).expect("give a new folder in your home");
    let words = ["I have a feature request.", TASK, "Yes."];
    let (talk, change) = talk_it_through(&place, "claude", &words, Duration::from_secs(600));
    println!("{}\n\n{change}", talk.join("\n"));
    assert!(talk.iter().any(|line| line.starts_with("Clank: Coder. It says:")), "{talk:?}");
    assert!(change.contains("friend"));
}
