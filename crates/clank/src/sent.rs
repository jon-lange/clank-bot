use crate::faults::Step;
use crate::{lock, store};
use anyhow::Result;
use axum::http::Uri;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp, ZonedDateTime};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::fmt::{Display, Formatter};
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const DAYS: i64 = 14;
const MINUTE: i64 = 60;
const HOUR: i64 = 3600;
const MOST: usize = 1000;
const GATHER: Duration = Duration::from_secs(5);
const LONG_ENOUGH_TO_READ: Duration = Duration::from_secs(3);
const NEXT_ONE_MAY_COME: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind {
    Words,
    Photo,
    Speech,
    Voice,
    Job,
    Town,
    Order,
    Chat,
    Request,
    Project,
    News,
    Status,
    Card,
    Face,
    Hello,
    Download,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum To {
    Grok,
    OpenAi,
    Claude,
    OwnAi,
    Xai,
    Bot,
    Weather,
    SmartHome,
    Gadget,
    OtherRobot,
    Computer,
    CodingAgent,
    Clank,
    Screen,
    Body,
    OwnAddress,
    HuggingFace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Reach {
    Internet,
    Home,
    Here,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Parcel {
    kind: Kind,
    to: To,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Sending {
    #[serde(flatten)]
    parcel: Parcel,
    reach: Reach,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    when: i64,
    #[serde(flatten)]
    what: Sending,
    count: u64,
}

impl Kind {
    pub const fn to(self, to: To) -> Parcel {
        Parcel { kind: self, to }
    }

    fn is_yours(self) -> bool {
        !matches!(self, Self::Hello | Self::Download)
    }

    fn name(self) -> &'static str {
        match self {
            Self::Words => "Words",
            Self::Photo => "Photo",
            Self::Speech => "Voice text",
            Self::Voice => "Voice",
            Self::Job => "Job",
            Self::Town => "Town",
            Self::Order => "Order",
            Self::Chat => "Chat",
            Self::Request => "Request",
            Self::Project => "Project",
            Self::News => "News",
            Self::Status => "Status",
            Self::Card => "Card",
            Self::Face => "Face",
            Self::Hello => "Hello without words",
            Self::Download => "Download request",
        }
    }
}

impl To {
    fn name(self) -> &'static str {
        match self {
            Self::Grok => "Grok",
            Self::OpenAi => "OpenAI",
            Self::Claude => "Claude",
            Self::OwnAi => "your own AI",
            Self::Xai => "xAI",
            Self::Bot => "a Bot",
            Self::Weather => "weather",
            Self::SmartHome => "Home Assistant",
            Self::Gadget => "a gadget",
            Self::OtherRobot => "another robot",
            Self::Computer => "your computer",
            Self::CodingAgent => "coding agent",
            Self::Clank => "Clank",
            Self::Screen => "a screen",
            Self::Body => "his StackChan",
            Self::OwnAddress => "his own address",
            Self::HuggingFace => "Hugging Face",
        }
    }
}

impl Reach {
    fn of(url: &str) -> Self {
        let address = url.parse::<Uri>().ok();
        let host = address.as_ref().and_then(Uri::host).unwrap_or_default().to_lowercase();
        match host.trim_matches(['[', ']']).parse::<IpAddr>() {
            _ if host == "localhost" => Self::Here,
            Ok(place) if place.is_loopback() => Self::Here,
            Ok(IpAddr::V4(place)) if place.is_private() || place.is_link_local() => Self::Home,
            Ok(IpAddr::V6(place)) if place.is_unique_local() || place.is_unicast_link_local() => Self::Home,
            Err(_) if host.ends_with(".local") => Self::Home,
            _ => Self::Internet,
        }
    }
}

impl Display for Sending {
    fn fmt(&self, out: &mut Formatter) -> std::fmt::Result {
        let place = match self.reach {
            Reach::Internet => "",
            Reach::Home => ", at home",
            Reach::Here => ", on this computer",
        };
        write!(out, "{} to {}{place}", self.parcel.kind.name(), self.parcel.to.name())
    }
}

#[cfg(test)]
impl Sending {
    pub fn all() -> impl Iterator<Item = Self> {
        use {Kind::*, To::*};
        let pairs = [
            (Words, Grok),
            (Words, OwnAi),
            (Photo, OpenAi),
            (Photo, OwnAi),
            (Speech, Xai),
            (Job, Bot),
            (Town, Weather),
            (Order, SmartHome),
            (Request, Gadget),
            (Chat, OtherRobot),
            (Request, Computer),
            (Project, CodingAgent),
            (News, Clank),
            (Status, Bot),
        ];
        let both =
            |(kind, to): (Kind, To)| [Reach::Internet, Reach::Home].map(|reach| Self { parcel: kind.to(to), reach });
        pairs.into_iter().flat_map(both)
    }
}

#[derive(Debug)]
struct Signs {
    waiting: VecDeque<Sending>,
    since: Option<Instant>,
}

impl Signs {
    fn show(&mut self, one: Sending, now: Instant) {
        if self.at(now).is_none() || self.waiting.len() == 1 && self.waiting.contains(&one) {
            self.since = Some(now);
        }
        if !self.waiting.contains(&one) {
            self.waiting.push_back(one);
        }
    }

    fn at(&mut self, now: Instant) -> Option<Sending> {
        while let Some(since) = self.since {
            let stays = if self.waiting.len() > 1 { NEXT_ONE_MAY_COME } else { LONG_ENOUGH_TO_READ };
            if now.saturating_duration_since(since) < stays {
                break;
            }
            self.waiting.pop_front();
            self.since = (!self.waiting.is_empty()).then(|| since + stays);
        }
        self.waiting.front().copied()
    }
}

fn local(when: i64) -> ZonedDateTime {
    Timestamp::from_second(when).unwrap_or_default().to_zoned_datetime(TimeZone::system())
}

fn noon(when: i64) -> i64 {
    let day = local(when);
    day.date()
        .at(12, 0, 0, 0)
        .to_zoned_datetime(day.time_zone().clone())
        .map_or(when, |noon| noon.timestamp().as_second())
}

fn rounded(entries: &[Entry], now: i64, grain: i64) -> Vec<Entry> {
    let today = local(now).date();
    let mut counts = BTreeMap::new();
    for entry in entries {
        let day = local(entry.when).date();
        let when = if day < today { noon(entry.when) } else { entry.when - entry.when.rem_euclid(grain) };
        *counts.entry((when, entry.what)).or_insert(0) += entry.count;
    }
    counts.into_iter().map(|((when, what), count)| Entry { when, what, count }).collect()
}

fn tidy(entries: &mut Vec<Entry>, now: i64) {
    let oldest = local(now).date().saturating_sub(SignedDuration::from_hours(24 * (DAYS - 1)));
    entries.retain(|entry| local(entry.when).date() >= oldest);
    *entries = rounded(entries, now, MINUTE);
    if entries.len() > MOST {
        *entries = rounded(entries, now, HOUR);
        entries.drain(..entries.len().saturating_sub(MOST));
    }
}

struct Ledger {
    path: Mutex<Option<PathBuf>>,
    fresh: Mutex<Vec<Entry>>,
    signs: Mutex<Signs>,
    writer: OnceLock<Sender<()>>,
}

impl Ledger {
    const fn new() -> Self {
        Self {
            path: Mutex::new(None),
            fresh: Mutex::new(Vec::new()),
            signs: Mutex::new(Signs { waiting: VecDeque::new(), since: None }),
            writer: OnceLock::new(),
        }
    }

    fn add(&self, what: Sending, now: i64) {
        {
            let mut fresh = lock(&self.fresh);
            fresh.push(Entry { when: now, what, count: 1 });
            tidy(&mut fresh, now);
        }
        if what.parcel.kind.is_yours() && what.parcel.kind != Kind::Face && what.reach != Reach::Here {
            lock(&self.signs).show(what, Instant::now());
        }
        if let Some(writer) = self.writer.get() {
            let _ = writer.send(());
        }
    }

    fn save(&self, now: i64) -> Result<()> {
        let path = lock(&self.path);
        let Some(path) = path.as_ref() else { return Ok(()) };
        let fresh = std::mem::take(&mut *lock(&self.fresh));
        if fresh.is_empty() {
            return Ok(());
        }
        let saved = store::update(path, &mut Vec::new(), |kept: &mut Vec<Entry>| {
            kept.extend(&fresh);
            tidy(kept, now);
        });
        if saved.is_err() {
            lock(&self.fresh).extend(fresh);
        }
        saved
    }

    fn all(&self, now: i64) -> Result<Vec<Entry>> {
        let path = lock(&self.path);
        let mut entries: Vec<Entry> = path.as_ref().map_or_else(|| Ok(Vec::new()), |path| store::load(path))?;
        entries.extend(lock(&self.fresh).iter());
        tidy(&mut entries, now);
        Ok(entries)
    }
}

static LEDGER: Ledger = Ledger::new();

fn now() -> i64 {
    Timestamp::now().as_second()
}

pub fn note(parcel: Parcel, url: &str) {
    begins(parcel, Reach::of(url));
}

pub fn begins(parcel: Parcel, reach: Reach) {
    LEDGER.add(Sending { parcel, reach }, now());
}

pub fn sign() -> Option<Sending> {
    lock(&LEDGER.signs).at(Instant::now())
}

pub fn finish() {
    if let Err(problem) = LEDGER.save(now()) {
        eprintln!("{}: the list of what was sent: {problem:#}", Step::Memory);
    }
}

pub fn keep_in(path: PathBuf) {
    *lock(&LEDGER.path) = Some(path);
    let (tell, told) = channel();
    if LEDGER.writer.set(tell).is_err() {
        return;
    }
    std::thread::spawn(move || {
        let (_never, pause) = channel::<()>();
        while told.recv().is_ok() {
            let _ = pause.recv_timeout(GATHER);
            told.try_iter().for_each(drop);
            finish();
        }
    });
}

fn times(count: u64) -> String {
    match count {
        1 => "once".into(),
        2 => "twice".into(),
        more => format!("{more} times"),
    }
}

fn listed(entries: &[Entry], now: i64) -> String {
    let today = local(now).date();
    let mut lines =
        vec!["What went out in the last two weeks: the kind, to whom and when. Never what was in it.".to_owned()];
    let mut before = None;
    for entry in entries.iter().rev() {
        let when = local(entry.when);
        if before.replace(when.date()) != Some(when.date()) {
            let day = when.strftime("%A %-d %B");
            lines.push(if when.date() == today { "\nToday".into() } else { format!("\n{day}") });
        }
        let time = if when.date() == today { when.strftime("%H:%M  ").to_string() } else { String::new() };
        lines.push(format!("  {time}{}, {}", entry.what, times(entry.count)));
    }
    if entries.is_empty() {
        lines.push("\nNothing yet.".into());
    }
    lines.join("\n")
}

pub fn list() -> Result<String> {
    let now = now();
    Ok(listed(&LEDGER.all(now)?, now))
}

fn told(entries: &[Entry], now: i64) -> String {
    let today = local(now).date();
    let mut totals = BTreeMap::new();
    for entry in entries.iter().filter(|entry| local(entry.when).date() == today && entry.what.parcel.kind.is_yours()) {
        *totals.entry((entry.what.reach, entry.what.parcel)).or_insert(0) += entry.count;
    }
    let part = |wanted: Reach| {
        let some = totals.iter().filter(|((reach, _), _)| *reach == wanted);
        some.map(|((_, Parcel { kind, to }), count)| {
            format!("{} to {} {}", kind.name().to_lowercase(), to.name(), times(*count))
        })
        .collect::<Vec<_>>()
        .join(", ")
    };
    let (internet, home) = (part(Reach::Internet), part(Reach::Home));
    let internet = if internet.is_empty() { "nothing".into() } else { internet };
    let home = if home.is_empty() { home } else { format!(" Inside your home: {home}.") };
    format!("Over the internet today: {internet}.{home}")
}

pub fn today() -> Result<String> {
    let now = now();
    Ok(told(&LEDGER.all(now)?, now))
}

#[cfg(test)]
pub fn count(parcel: Parcel) -> u64 {
    lock(&LEDGER.fresh).iter().filter(|entry| entry.what.parcel == parcel).map(|entry| entry.count).sum()
}

#[cfg(test)]
mod tests;
