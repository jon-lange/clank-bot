use crate::bots::{Bots, NewLink};
use crate::config::Config;
use crate::{Plain, store, web};
use anyhow::{Context, Result};
use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

const ANSWER_WITHIN: Duration = Duration::from_secs(300);
const REACHABLE_WITHIN: Duration = Duration::from_secs(60);
const ROUTINE: &str = "Make a routine called Clank with a webhook trigger, and turn it on. Clank is my desk robot. \
Each request is something I said to him that is meant for you, with a job id, a task and how_to_answer. Do the task, \
then follow how_to_answer exactly, using the clank connector. Always finish by calling answer_job, with an answer short \
enough to say aloud. Don't show the webhook key in this chat.";
const TEST: &str = "This is a connection test. Do no other work. Answer with one friendly sentence.";

pub struct Address {
    pub url: String,
    tunnel: Option<Child>,
}

impl Address {
    pub fn stay_open(mut self) -> Result<()> {
        match &mut self.tunnel {
            Some(tunnel) => {
                println!("\nKeep this window open: Bots can answer only while it is. Control-C closes it.");
                println!("The address is new each time. Sign in to Tailscale on this computer for one that stays.");
                tunnel.wait()?;
            }
            None => {
                println!("\nThis address stays the same, also after a restart. To close it: tailscale funnel reset")
            }
        }
        Ok(())
    }
}

impl Drop for Address {
    fn drop(&mut self) {
        if let Some(tunnel) = &mut self.tunnel
            && tunnel.kill().and_then(|()| tunnel.wait()).is_err()
        {
            eprintln!("The public address may still be open. Close cloudflared.");
        }
    }
}

fn tailscale_name(status: &[u8]) -> Option<String> {
    let status: Value = serde_json::from_slice(status).ok()?;
    let name = status["Self"]["DNSName"].as_str()?.trim_end_matches('.');
    (status["BackendState"] == "Running" && !name.is_empty()).then(|| format!("https://{name}"))
}

fn is_ready(line: &str) -> bool {
    line.contains("Registered tunnel connection")
}

fn tunnel_address(line: &str) -> Option<String> {
    let safe = |word: &&str| word.starts_with("https://") && word.ends_with(".trycloudflare.com");
    line.split_whitespace().find(safe).map(str::to_owned)
}

pub fn open(port: u16) -> Result<Address> {
    let status = Command::new("tailscale").args(["status", "--json"]).stderr(Stdio::null()).output();
    if let Some(url) = status.ok().and_then(|status| tailscale_name(&status.stdout)) {
        let opened = Command::new("tailscale").args(["funnel", "--bg", &port.to_string()]).status()?;
        anyhow::ensure!(opened.success(), "Tailscale could not open the address");
        return Ok(Address { url, tunnel: None });
    }
    let target = format!("http://127.0.0.1:{port}");
    let mut tunnel = Command::new("cloudflared")
        .args(["tunnel", "--url", &target])
        .stderr(Stdio::piped())
        .spawn()
        .context("sign in to Tailscale, or install cloudflared, to open an address")?;
    let words = tunnel.stderr.take().context("cloudflared says nothing")?;
    let (found, address) = channel();
    std::thread::spawn(move || {
        let mut url = None;
        for line in BufReader::new(words).lines().map_while(Result::ok) {
            url = url.or_else(|| tunnel_address(&line));
            if let Some(url) = url.take_if(|_| is_ready(&line)) {
                let _ = found.send(url);
            }
        }
    });
    let mut opened = Address { url: String::new(), tunnel: Some(tunnel) };
    opened.url = address.recv_timeout(REACHABLE_WITHIN).context("cloudflared did not open an address")?;
    Ok(opened)
}

fn answers_the_door(url: &str) -> bool {
    web::knock(&format!("{url}/mcp"))
}

fn every_second_until(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let (began, (_never, pause)) = (Instant::now(), channel::<()>());
    while !done() {
        if began.elapsed() >= limit {
            return false;
        }
        let _ = pause.recv_timeout(Duration::from_secs(1));
    }
    true
}

pub fn door(config: &Config) -> Result<Address> {
    let here = format!("http://127.0.0.1:{}", config.link_port);
    if !answers_the_door(&here) {
        return Err(Plain::error("Clank isn't running. Start him in another window, then run this again."));
    }
    println!("Opening a public address for Clank...");
    let address = open(config.link_port)?;
    if !every_second_until(REACHABLE_WITHIN, || answers_the_door(&address.url)) {
        println!("This computer can't reach the new address yet. Your Bots may still reach it, so carry on.");
    }
    Ok(address)
}

fn clipboard() -> Command {
    if cfg!(windows) { Command::new("clip") } else { Command::new("pbcopy") }
}

fn copy(words: &str) -> bool {
    let copied = || -> Result<bool> {
        let mut clipboard = clipboard().stdin(Stdio::piped()).spawn()?;
        clipboard.stdin.take().context("no clipboard")?.write_all(words.as_bytes())?;
        Ok(clipboard.wait()?.success())
    };
    cfg!(any(target_os = "macos", windows)) && copied().unwrap_or(false)
}

pub fn explain_connector(config: &Config, address: &Address) -> Result<()> {
    let key = store::secret(&config.data("link-key.txt"))?;
    let value = if copy(&format!("Bearer {key}")) {
        "copied to your clipboard; paste it there"
    } else {
        "the word Bearer, a space, then the key in data/link-key.txt"
    };
    println!("\nOn grok.com or in the desktop app: Connect apps, Add a custom connector, Remote HTTPS.\n");
    println!("  Name          clank\n  Server URL    {}/mcp", address.url);
    println!("  HTTP header   Authorization\n  Its value     {value}\n");
    println!(
        "Anyone with that key can put messages on Clank's screen. Bots can't use his camera, microphone or motors."
    );
    Ok(())
}

#[cfg(windows)]
fn read_hidden() -> Result<String> {
    Ok(rpassword::read_password()?)
}

#[cfg(not(windows))]
fn read_hidden() -> Result<String> {
    let echo = |setting: &str| Command::new("stty").arg(setting).stderr(Stdio::null()).status();
    echo("-echo")?;
    let answer = read_line();
    echo("echo")?;
    println!();
    answer
}

fn read_line() -> Result<String> {
    let mut answer = String::new();
    anyhow::ensure!(std::io::stdin().read_line(&mut answer)? > 0, "stopped before the last step");
    Ok(answer)
}

fn ask(question: &str, hidden: bool) -> Result<String> {
    print!("{question} ");
    std::io::stdout().flush()?;
    let answer = if hidden { read_hidden() } else { read_line() };
    Ok(answer?.trim().into())
}

fn wait_for_the_answer(bots: &Bots, id: &str) -> Result<()> {
    println!("\nSent {TEST:?}\nWaiting for the answer, at most five minutes...");
    let mut answer = None;
    every_second_until(ANSWER_WITHIN, || {
        answer = bots.answer(id).unwrap_or_default();
        answer.is_some()
    });
    match answer {
        Some(words) => println!("\nIt works. The Bot said: {words}"),
        None => println!(
            "\nThe Bot took the job but hasn't answered. In Grok, open its chat: it may be waiting for you to allow the \
clank connector, or the connector may not be turned on for it."
        ),
    }
    Ok(())
}

pub fn try_bot(bots: &Bots, name: &str) -> Result<()> {
    bots.show_everything();
    if !bots.names().iter().any(|known| known.eq_ignore_ascii_case(name)) {
        return Err(Plain::error(format!("There is no Bot called {name}. Run: clank connect {name}")));
    }
    wait_for_the_answer(bots, &bots.send(name, TEST)?)
}

pub fn guide(config: &Config, bots: &Bots, name: &str) -> Result<()> {
    NewLink::check_name(name)?;
    let address = door(config)?;
    println!("\nStep 1 of 3. Let your Bots answer Clank. Skip this if the clank connector has this address already.");
    explain_connector(config, &address)?;
    ask("Press Return when it is added.", false)?;
    let copied = if copy(ROUTINE) { "It is on your clipboard. Paste it to" } else { "Send this to" };
    println!(
        "\nStep 2 of 3. Skip this if the Bot has a routine called Clank already. {copied} your Bot {name}:\n\n  {ROUTINE}\n"
    );
    ask("Press Return when the Bot says it is ready.", false)?;
    println!("\nStep 3 of 3. In Grok, open that routine and find Webhook. Copy its URL, then its key.\n");
    let link = NewLink::read(name, &ask("URL:", false)?, &ask("Key (stays hidden):", true)?)?;
    link.save(&config.home.join(".env"))?;
    println!("Saved. Clank knows {name} now; no restart needed.");
    try_bot(bots, name)?;
    address.stay_open()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lasting_address_needs_tailscale_to_be_signed_in() {
        let status =
            |state: &str| format!(r#"{{"BackendState":"{state}","Self":{{"DNSName":"clank.tail1.ts.net."}}}}"#);
        assert_eq!(tailscale_name(status("Running").as_bytes()).as_deref(), Some("https://clank.tail1.ts.net"));
        assert_eq!(tailscale_name(status("NeedsLogin").as_bytes()), None);
        assert_eq!(tailscale_name(b""), None);
    }

    #[test]
    fn only_the_tunnels_own_address_is_used() {
        let line = "INF |  https://quiet-desk.trycloudflare.com                     |";
        assert_eq!(tunnel_address(line).as_deref(), Some("https://quiet-desk.trycloudflare.com"));
        assert_eq!(tunnel_address("INF read https://developers.cloudflare.com/tunnel"), None);
    }
}
