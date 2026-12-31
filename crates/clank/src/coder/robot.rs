use crate::Plain;
use crate::bots::coding::ON_THIS_COMPUTER;
use crate::bots::{Exchange, Status};
use crate::sent::{self, Kind, Reach, To};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const HIS_PORT: u16 = 8765;
const PATIENCE: Duration = Duration::from_secs(5);
const TRY_AGAIN: Duration = Duration::from_secs(10);
const MOST_BYTES: u64 = 64 * 1024;
const LONGEST: usize = 300;
const LONGEST_QUESTION: usize = 600;
pub const MOST_QUESTIONS: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Job {
    pub id: String,
    pub task: String,
    pub talk: Vec<Exchange>,
}

#[derive(Serialize)]
struct News<'a> {
    id: &'a str,
    #[serde(flatten)]
    status: &'a Status,
}

impl Job {
    fn is_sound(&self) -> bool {
        let short = |words: &str, most: usize| words.chars().count() <= most;
        let is_id = (8..=32).contains(&self.id.len())
            && self.id.bytes().all(|letter| letter.is_ascii_digit() || (b'a'..=b'f').contains(&letter));
        let fits = |one: &Exchange| short(&one.asked, LONGEST_QUESTION) && short(&one.answered, LONGEST);
        is_id && short(&self.task, LONGEST) && self.talk.len() <= MOST_QUESTIONS && self.talk.iter().all(fits)
    }
}

struct Ssh {
    robot: String,
    port: u16,
    running: Option<Child>,
    tried: Option<Instant>,
    complained: bool,
}

fn ssh(robot: &str, port: u16, quiet: bool) -> Command {
    let mut ssh = Command::new("ssh");
    ssh.args([
        "-N",
        "-a",
        "-x",
        "-o",
        "ControlPath=none",
        "-o",
        "BatchMode=yes",
        "-o",
        "ExitOnForwardFailure=yes",
        "-o",
        "ServerAliveInterval=15",
    ]);
    ssh.args(["-o", "ConnectTimeout=10", "-L", &format!("127.0.0.1:{port}:127.0.0.1:{HIS_PORT}"), robot]);
    ssh.stdin(Stdio::null()).stdout(Stdio::null()).process_group(0);
    if quiet {
        ssh.stderr(Stdio::null());
    }
    ssh
}

impl Ssh {
    fn keep_open(&mut self) -> Result<()> {
        if let Some(running) = &mut self.running {
            if running.try_wait()?.is_none() {
                return Ok(());
            }
            (self.running, self.complained) = (None, true);
        }
        if self.tried.is_none_or(|tried| tried.elapsed() >= TRY_AGAIN) {
            self.tried = Some(Instant::now());
            self.running = Some(ssh(&self.robot, self.port, self.complained).spawn()?);
            return Ok(());
        }
        Err(Plain::error("the connection to the robot is closed"))
    }
}

impl Drop for Ssh {
    fn drop(&mut self) {
        if let Some(running) = &mut self.running {
            let _ = running.kill();
            let _ = running.wait();
        }
    }
}

pub struct Robot {
    web: ureq::Agent,
    port: u16,
    ssh: Option<Ssh>,
}

impl Robot {
    pub fn here(port: u16) -> Self {
        let web = ureq::Agent::config_builder()
            .timeout_global(Some(PATIENCE))
            .http_status_as_error(false)
            .max_redirects(0)
            .proxy(None);
        Self { web: web.build().into(), port, ssh: None }
    }

    pub fn over_ssh(robot: &str) -> Result<Self> {
        if robot.starts_with('-') || robot.contains(char::is_whitespace) {
            return Err(Plain::error("CLANK_CODER_ROBOT is the robot's name for ssh, such as clank-coder"));
        }
        let port = std::net::TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port();
        let ssh = Ssh { robot: robot.into(), port, running: None, tried: None, complained: false };
        Ok(Self { ssh: Some(ssh), ..Self::here(port) })
    }

    fn address(&mut self) -> Result<String> {
        if let Some(ssh) = &mut self.ssh {
            ssh.keep_open()?;
        }
        Ok(format!("http://127.0.0.1:{}/coder", self.port))
    }

    pub fn open_job(&mut self) -> Result<Option<Job>> {
        let address = self.address()?;
        let mut request = self.web.get(address);
        if self.ssh.is_none() {
            request = request.header(ON_THIS_COMPUTER, "yes");
        }
        let mut answer = request.call()?;
        ensure!(answer.status() == 200, "Clank answered {}. Update him first", answer.status());
        let job: Option<Job> = answer.body_mut().with_config().limit(MOST_BYTES).read_json()?;
        ensure!(job.as_ref().is_none_or(Job::is_sound), "Clank sent a job that is longer or stranger than he may");
        Ok(job)
    }

    pub fn tell(&mut self, id: &str, status: &Status) -> Result<bool> {
        let address = self.address()?;
        let reach = if self.ssh.is_some() { Reach::Home } else { Reach::Here };
        sent::begins(Kind::News.to(To::Clank), reach);
        let answer = self.web.post(address).send_json(News { id, status })?;
        ensure!(matches!(answer.status().as_u16(), 204 | 404), "Clank answered {}", answer.status());
        Ok(answer.status() == 204)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_short_job_with_a_plain_id_is_taken() {
        let job = |id: &str, letters: usize, talk: usize| {
            let one = Exchange { asked: "a".into(), answered: "b".into() };
            Job { id: id.into(), task: "é".repeat(letters), talk: vec![one; talk] }.is_sound()
        };
        assert!(job("3f2a9c013f2a9c01", 300, 3));
        for (id, letters, talk) in
            [("../../etc/x", 1, 0), ("3F2A9C01", 1, 0), ("3f", 1, 0), ("3f2a9c01", 301, 0), ("3f2a9c01", 1, 4)]
        {
            assert!(!job(id, letters, talk), "{id} {letters} {talk}");
        }
    }

    #[test]
    fn ssh_gets_a_fixed_way_in_and_no_options_from_the_settings() {
        let command = ssh("clank-coder", 5000, false);
        let given: Vec<_> = command.get_args().map(|part| part.to_str().unwrap()).collect();
        assert!(given.contains(&"BatchMode=yes") && given.contains(&"127.0.0.1:5000:127.0.0.1:8765"));
        assert!(given.contains(&"-a") && given.contains(&"-x") && given.contains(&"ControlPath=none"), "{given:?}");
        assert_eq!(given.last(), Some(&"clank-coder"));
        assert!(!given.iter().any(|part| part.contains("StrictHostKeyChecking")));
        for wrong in ["-oProxyCommand=x", "a b"] {
            assert!(Robot::over_ssh(wrong).is_err());
        }
    }
}
