use crate::audio::sound::Meter;
use crate::bots::{Bots, Job, Status, now};
use crate::brain::list::NoteList;
use crate::dials::Clock;
use crate::errand::Errand;
use crate::faults::Faults;
use crate::lock;
use crate::robot::pokes::Pokes;
use crate::sent;
use crate::state::{Card, Mood, Phase, Poke, Rest, Sender, View};
use crate::weather::Weather;
use anyhow::Result;
use jiff::ZonedDateTime;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const MOST_WAITING: usize = 20;
const JUST_GIVEN: u64 = 60;

pub struct Visit {
    pub from: String,
    pub words: String,
    pub came: Instant,
    pub answer: mpsc::SyncSender<String>,
}

pub enum Event {
    Talk,
    Poked,
    Complain(Poke),
    Called,
    Back(Option<String>),
    Morning(Option<String>),
    Noticed { words: String, urgent: bool },
    Ring(String),
    Visit(Visit),
    Card { card: Card, aloud: bool, job: Option<String> },
    Welcome,
    LookBack,
    Quit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Off {
    #[default]
    No,
    Asked(Instant),
    Going(Instant),
}

pub struct Shared {
    pub bots: Arc<Bots>,
    pub meter: Arc<Meter>,
    pub weather: OnceLock<Arc<Weather>>,
    pub clock: OnceLock<Clock>,
    pub faults: Faults,
    pub notes: Arc<NoteList>,
    pub own_pi: OnceLock<bool>,
    off: Mutex<Off>,
    events: mpsc::Sender<Event>,
    pub(super) view: Mutex<View>,
    pub(super) stop: AtomicBool,
    pub(super) called: AtomicBool,
    pub(super) let_go: AtomicBool,
    errand: Mutex<Errand>,
    leaving: AtomicBool,
    waiting: AtomicUsize,
    person: Mutex<Option<(f32, f32)>>,
    facing: Mutex<f32>,
    nod: AtomicBool,
    pub(super) pokes: Mutex<Pokes>,
    pub(super) asks_something: AtomicBool,
    announced: Mutex<Vec<Job>>,
}

pub(super) fn title(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

fn short(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

impl Shared {
    pub fn new(bots: Arc<Bots>, events: mpsc::Sender<Event>) -> Self {
        let shared = Self {
            bots,
            meter: Arc::default(),
            weather: OnceLock::new(),
            clock: OnceLock::new(),
            faults: Faults::default(),
            notes: Arc::default(),
            own_pi: OnceLock::new(),
            off: Mutex::default(),
            events,
            view: Mutex::default(),
            stop: AtomicBool::new(false),
            called: AtomicBool::new(false),
            let_go: AtomicBool::new(false),
            errand: Mutex::default(),
            leaving: AtomicBool::new(false),
            waiting: AtomicUsize::new(0),
            person: Mutex::default(),
            facing: Mutex::default(),
            nod: AtomicBool::new(false),
            pokes: Mutex::default(),
            asks_something: AtomicBool::new(true),
            announced: Mutex::default(),
        };
        shared.announce_untold();
        shared
    }

    fn announce_untold(&self) {
        self.bots.untold().iter().for_each(|job| self.announce(job));
    }

    #[cfg(test)]
    pub fn expects_nothing(&self) {
        self.asks_something.store(false, Ordering::Relaxed);
    }

    pub(super) fn meet(&self, name: Option<&str>) {
        let trusted = !self.bots.owners.is_stranger();
        if self.bots.meet(name) {
            self.announce_untold();
        }
        if trusted && self.bots.owners.is_stranger() {
            self.put_notes_away();
            self.change(|view| {
                view.line = None;
                if view.phase == Phase::Idle {
                    view.caption.clear();
                }
            });
        }
    }

    pub(super) fn may_tell(&self, id: &str) -> bool {
        let others: Vec<_> = self.bots.untold().into_iter().filter(|job| !self.bots.may_show(job)).collect();
        lock(&self.announced).retain(|job| !others.iter().any(|other| other.id == job.id));
        !others.iter().any(|job| job.id == id)
    }

    pub fn change(&self, change: impl FnOnce(&mut View)) {
        change(&mut lock(&self.view));
    }

    pub fn view(&self) -> View {
        let mut view = lock(&self.view).clone();
        if self.bots.owners.is_stranger() && view.phase == Phase::Idle {
            view.card.take_if(|card| card.from != Sender::Clank);
            view.photo = None;
        }
        view.poked = lock(&self.pokes).shown(Instant::now()).filter(|_| shows_a_poke(&view));
        view.still |= self.notes.is_open();
        view.loudness = self.meter.get();
        view.sending = sent::sign();
        view.clock = ZonedDateTime::now().strftime(self.clock.get_or_init(Clock::default).style()).to_string();
        view.weather = self.weather.get().map(|weather| weather.label()).unwrap_or_default();
        let staff = self.bots.open_to_see();
        let job = staff.iter().find(|job| matches!(job.status, Status::Asking(_))).or(staff.first());
        view.busy = job.is_some_and(was_just_given);
        view.staff = match (job, &view.line) {
            (Some(job), _) => staff_line(job),
            (None, Some(bot)) => format!("You're talking to {}", title(bot)),
            _ => String::new(),
        };
        if self.goes_off() {
            self.show_only_the_goodbye(&mut view);
        }
        view
    }

    pub fn person(&self) -> Option<(f32, f32)> {
        lock(&self.person).take()
    }

    pub fn phase(&self) -> Phase {
        lock(&self.view).phase
    }

    pub(super) fn set_person(&self, place: Option<(f32, f32)>) {
        if place.is_some() {
            *lock(&self.person) = place;
        }
    }

    pub fn face_toward(&self, pan: f32) {
        *lock(&self.facing) = pan;
    }

    pub(super) fn facing(&self) -> f32 {
        *lock(&self.facing)
    }

    pub(super) fn waved(&self) {
        if self.phase() == Phase::Idle && !lock(&self.pokes).is_poked(Instant::now()) {
            self.press_talk();
        }
    }

    pub(super) fn begin(&self, phase: Phase) -> Errand {
        self.notes.stop_telling();
        let mut view = lock(&self.view);
        view.phase = phase;
        self.meter.listen();
        let errand = Errand::open();
        lock(&self.errand).clone_from(&errand);
        errand
    }

    pub(super) fn begin_thinking(&self) -> Result<()> {
        self.present(|view| {
            view.phase = Phase::Thinking;
            self.stop.store(self.leaving(), Ordering::Relaxed);
        })
    }

    pub(super) fn present(&self, change: impl FnOnce(&mut View)) -> Result<()> {
        let mut view = lock(&self.view);
        lock(&self.errand).check()?;
        change(&mut view);
        Ok(())
    }

    pub(super) fn settle(&self, change: impl FnOnce(&mut View)) -> Result<()> {
        let mut view = lock(&self.view);
        lock(&self.errand).settle()?;
        change(&mut view);
        Ok(())
    }

    pub(super) fn rest(&self) {
        self.notes.stop_telling();
        let mut view = lock(&self.view);
        view.phase = Phase::Idle;
        *lock(&self.errand) = Errand::default();
    }

    fn hush(&self, view: &mut View) {
        let still_listens = view.phase == Phase::Listening && !self.meter.has_heard_all();
        if still_listens {
            self.stop.store(true, Ordering::Relaxed);
        } else {
            self.give_up(view);
        }
    }

    fn give_up(&self, view: &mut View) {
        self.stop.store(true, Ordering::Relaxed);
        if lock(&self.errand).give_up() {
            (view.phase, view.mood, view.photo) = (Phase::Idle, Mood::Neutral, None);
            view.caption.clear();
        }
    }

    pub(super) fn hushed(&self) {
        let mut view = lock(&self.view);
        self.let_go.store(true, Ordering::Relaxed);
        if view.phase != Phase::Idle {
            self.hush(&mut view);
        }
    }

    pub fn stop_talk(&self) {
        let mut view = lock(&self.view);
        if view.phase != Phase::Idle {
            self.give_up(&mut view);
        }
    }

    pub(super) fn nodded(&self) {
        match self.phase() {
            Phase::Listening => {
                self.nod.store(true, Ordering::Relaxed);
                self.stop.store(true, Ordering::Relaxed);
            }
            Phase::Idle => self.clear(),
            _ => {}
        }
    }

    pub(super) fn take_nod(&self) -> bool {
        self.nod.swap(false, Ordering::Relaxed)
    }

    pub fn clear(&self) {
        self.change(|view| {
            (view.card, view.photo, view.guilt) = (None, None, None);
            view.caption.clear();
        });
    }

    pub fn touch(&self) -> bool {
        if self.goes_off() {
            return false;
        }
        let (covered, free) = {
            let view = lock(&self.view);
            let free = view.phase == Phase::Idle;
            let covered = free
                && view.rest == Rest::Awake
                && (view.card.is_some() || view.photo.is_some() || view.guilt.is_some());
            (covered, free && !view.muted)
        };
        self.let_go.store(true, Ordering::Relaxed);
        if covered {
            self.clear()
        } else {
            self.talk_or_hush()
        }
        free && !covered
    }

    pub fn press_talk(&self) {
        lock(&self.pokes).forget();
        self.talk_or_hush();
    }

    fn talk_or_hush(&self) {
        let mut view = lock(&self.view);
        match view.phase {
            Phase::Idle if view.muted => {}
            Phase::Idle => self.tell(Event::Talk),
            _ => self.hush(&mut view),
        }
    }

    pub fn toggle_mute(&self) {
        let mut view = lock(&self.view);
        view.muted = !view.muted;
        self.let_go.store(true, Ordering::Relaxed);
        if view.muted && view.phase == Phase::Listening {
            self.stop.store(true, Ordering::Relaxed);
        }
    }

    pub fn quit(&self) {
        self.leaving.store(true, Ordering::Relaxed);
        self.stop.store(true, Ordering::Relaxed);
        self.tell(Event::Quit);
    }

    pub fn on_own_pi(&self) -> bool {
        self.own_pi.get().copied().unwrap_or_default()
    }

    pub fn press_turn_off(&self) {
        {
            let mut off = lock(&self.off);
            if *off != Off::No {
                return;
            }
            *off = Off::Asked(Instant::now());
        }
        self.quit();
    }

    pub fn goes_off(&self) -> bool {
        *lock(&self.off) != Off::No
    }

    pub(super) fn asks_off(&self) -> bool {
        matches!(*lock(&self.off), Off::Asked(_))
    }

    pub(super) fn begin_off(&self) -> bool {
        let before = {
            let mut off = lock(&self.off);
            match *off {
                Off::Going(_) => *off,
                _ => std::mem::replace(&mut *off, Off::Going(Instant::now())),
            }
        };
        if matches!(before, Off::Asked(_)) {
            self.leaving.store(false, Ordering::Relaxed);
            self.stop.store(false, Ordering::Relaxed);
        }
        !matches!(before, Off::Going(_))
    }

    pub fn off_is_overdue(&self, patience: Duration) -> bool {
        let mut off = lock(&self.off);
        let overdue = matches!(*off, Off::Asked(since) if since.elapsed() >= patience);
        if overdue {
            *off = Off::Going(Instant::now());
        }
        overdue
    }

    pub(super) fn off_since(&self) -> Duration {
        match *lock(&self.off) {
            Off::Going(since) => since.elapsed(),
            _ => Duration::ZERO,
        }
    }

    pub fn stay_on(&self) {
        *lock(&self.off) = Off::No;
        self.leaving.store(false, Ordering::Relaxed);
        self.change(|view| view.rest = Rest::Awake);
        self.clear();
    }

    pub(super) fn leaving(&self) -> bool {
        self.leaving.load(Ordering::Relaxed)
    }

    pub(super) fn tell(&self, event: Event) {
        if matches!(event, Event::Card { .. }) {
            self.waiting.fetch_add(1, Ordering::Relaxed);
        }
        if self.events.send(event).is_err() {
            eprintln!("Clank has stopped listening to events.");
        }
    }

    pub fn card(&self, from: Sender, title: &str, text: &str, aloud: bool) -> bool {
        let room = self.waiting.load(Ordering::Relaxed) < MOST_WAITING;
        if room {
            self.show(from, title, text, aloud, None);
        }
        room
    }

    pub fn is_free(&self) -> bool {
        let view = lock(&self.view);
        view.phase == Phase::Idle && view.rest == Rest::Awake && !view.muted
    }

    pub fn visit(&self, visit: Visit) {
        self.tell(Event::Visit(visit));
    }

    pub(super) fn card_taken(&self) {
        let fewer = |waiting: usize| waiting.checked_sub(1);
        let _ = self.waiting.try_update(Ordering::Relaxed, Ordering::Relaxed, fewer);
    }

    fn show(&self, from: Sender, title: &str, text: &str, aloud: bool, job: Option<String>) {
        self.tell(Event::Card { card: Card { title: short(title, 60), text: short(text, 600), from }, aloud, job });
    }

    fn announce(&self, job: &Job) {
        {
            let mut announced = lock(&self.announced);
            if !self.bots.may_show(job) || announced.contains(job) {
                return;
            }
            announced.retain(|other| other.id != job.id);
            announced.push(job.clone());
        }
        let (name, id) = (title(&job.bot), Some(job.id.clone()));
        match &job.status {
            Status::Working(_) => {}
            Status::Asking(question) => self.show(Sender::Bot, &format!("{name} asks"), question, true, id),
            Status::Done(answer) => self.show(Sender::Bot, &name, answer, true, id),
        }
    }

    pub fn job_changed(&self, id: &str, status: Status) -> Result<bool> {
        let Some(job) = self.bots.set(id, status)? else { return Ok(false) };
        self.announce(&job);
        Ok(true)
    }
}

pub(super) fn minds_a_poke(view: &View) -> bool {
    let covered = view.card.is_some() || view.photo.is_some() || view.guilt.is_some() || view.line.is_some();
    view.rest == Rest::Awake && !view.muted && !covered
}

fn shows_a_poke(view: &View) -> bool {
    minds_a_poke(view) && matches!(view.phase, Phase::Idle | Phase::Speaking)
}

fn was_just_given(job: &Job) -> bool {
    matches!(job.status, Status::Working(_)) && now().saturating_sub(job.sent) < JUST_GIVEN
}

fn staff_line(job: &Job) -> String {
    let name = title(&job.bot);
    match &job.status {
        Status::Asking(_) => format!("{name} needs you"),
        Status::Working(note) if !note.is_empty() => format!("{name}: {}", short(note, 24)),
        _ => format!("{name} is working"),
    }
}
