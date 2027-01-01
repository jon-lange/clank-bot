use crate::Plain;
use crate::config::Key;
use crate::faults::Step;
use crate::sent::{self, Kind, Parcel, To};
use anyhow::Result;
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::sync::LazyLock;
use std::time::Duration;
use ureq::Agent;
use ureq::http::Response;

const LONGEST_ANSWER: Duration = Duration::from_secs(60);
const FIRST_SIGN_OF_LIFE: Duration = Duration::from_secs(20);
const A_KNOCK: Duration = Duration::from_secs(5);
const KEPT_OPEN: Duration = Duration::from_secs(90);

static AGENT: LazyLock<Agent> = LazyLock::new(|| {
    let settings = Agent::config_builder().http_status_as_error(false).max_idle_age(KEPT_OPEN);
    settings.timeout_global(Some(LONGEST_ANSWER)).timeout_recv_response(Some(FIRST_SIGN_OF_LIFE)).build().into()
});

pub type Answer = Response<ureq::Body>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Line {
    Kept,
    Fresh,
}

pub fn keeps_a_key_safe(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else { return url.starts_with("https://") };
    let place = rest.split('/').next().unwrap_or_default();
    if place.contains('@') {
        return false;
    }
    let host = place.split(':').next().unwrap_or_default();
    let numbers = host.parse::<std::net::Ipv4Addr>();
    host == "localhost" || host.ends_with(".local") || numbers.is_ok_and(|ip| ip.is_private() || ip.is_loopback())
}

pub fn post(parcel: Parcel, url: &str, headers: &[(&str, &str)], body: &Value) -> Result<Answer> {
    send(Line::Kept, FIRST_SIGN_OF_LIFE, parcel, url, headers, body)
}

fn send(
    line: Line,
    patience: Duration,
    parcel: Parcel,
    url: &str,
    headers: &[(&str, &str)],
    body: &Value,
) -> Result<Answer> {
    let oldest = if line == Line::Fresh { Duration::ZERO } else { KEPT_OPEN };
    let request = headers.iter().fold(AGENT.post(url), |request, (name, value)| request.header(*name, *value));
    let request = request.config().timeout_recv_response(Some(patience)).max_idle_age(oldest).build();
    sent::note(parcel, url);
    Ok(request.send_json(body)?)
}

pub fn deliver(parcel: Parcel, url: &str, key: &Key, body: &Value) -> Result<u16> {
    let request = ureq::post(url).config().timeout_global(Some(FIRST_SIGN_OF_LIFE));
    let request = request.http_status_as_error(false).max_redirects(0).build();
    sent::note(parcel, url);
    Ok(request.header("Authorization", key.bearer()).send_json(body)?.status().as_u16())
}

pub fn knock(url: &str) -> bool {
    let request = ureq::post(url).config().timeout_global(Some(A_KNOCK));
    sent::note(Kind::Hello.to(To::OwnAddress), url);
    request.http_status_as_error(false).build().send_empty().is_ok_and(|answer| answer.status() == 401)
}

pub fn get_ready(to: To, site: &'static str) {
    sent::note(Kind::Hello.to(to), site);
    std::thread::spawn(move || AGENT.get(site).call().and_then(|mut answer| answer.body_mut().read_to_vec()));
}

pub fn read(parcel: Parcel, url: &str, asked: &[(&str, String)]) -> Result<Value> {
    let request = asked.iter().fold(AGENT.get(url), |request, (name, value)| request.query(*name, value));
    sent::note(parcel, url);
    let mut answer = request.call()?;
    anyhow::ensure!(answer.status().is_success(), "{url} answered with status {}", answer.status());
    Ok(answer.body_mut().read_json()?)
}

pub fn ask(line: Line, parcel: Parcel, url: &str, headers: &[(&str, &str)], body: &Value) -> Result<Answer> {
    let answer = send(line, LONGEST_ANSWER, parcel, url, headers, body).map_err(|problem| {
        eprintln!("{}: {problem}", Step::Thinking);
        Plain::error("I can't reach my AI. Is the internet working?")
    })?;
    match answer.status().as_u16() {
        200 => Ok(answer),
        401 => Err(Plain::error("My AI key was not accepted.")),
        403 => Err(Plain::refusal("My AI refused to answer that.")),
        429 => Err(Plain::error("My AI account is out of credit or too busy.")),
        other => anyhow::bail!("the AI answered with status {other}"),
    }
}

pub fn events(answer: Answer) -> impl Iterator<Item = Result<Value>> {
    let lines = BufReader::new(answer.into_body().into_reader()).lines();
    lines.filter_map(|line| match line {
        Ok(line) => {
            let data = line.strip_prefix("data:")?.trim();
            (data != "[DONE]").then(|| Ok(serde_json::from_str(data)?))
        }
        Err(problem) => Some(Err(problem.into())),
    })
}

#[cfg(test)]
pub mod tests;
