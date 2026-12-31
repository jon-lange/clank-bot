use super::tests::{Heard, noticing};
use super::welcome_tests::says;
use super::*;
use crate::audio::sound::Meter;
use crate::brain::ai::{Ai, Ais, Choice};
use crate::brain::memory::Turn;
use crate::house::{House, tests::house};
use crate::mcp::Line;
use crate::sight::camera::{Camera, Frames};
use crate::sight::hands::Gesture;
use crate::sight::watch::{Sight, Witness};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::mpsc::sync_channel;

type Hush = fn(&Robot) -> Box<dyn Fn() + Send + Sync>;

fn palm(clank: &Robot) -> Box<dyn Fn() + Send + Sync> {
    let senses = clank.eyes.senses.clone();
    Box::new(move || senses.saw(Sight::Gesture(Gesture::Stop)))
}

fn button(clank: &Robot) -> Box<dyn Fn() + Send + Sync> {
    let shared = clank.shared.clone();
    Box::new(move || shared.press_talk())
}

fn touch(clank: &Robot) -> Box<dyn Fn() + Send + Sync> {
    let shared = clank.shared.clone();
    Box::new(move || {
        shared.touch();
    })
}

fn nothing(_: &Robot) -> Box<dyn Fn() + Send + Sync> {
    Box::new(|| {})
}

struct Thinker {
    answers: Vec<&'static str>,
    asked: Arc<AtomicUsize>,
    hush: Box<dyn Fn() + Send + Sync>,
    at: usize,
    first: &'static str,
}

impl Ai for Thinker {
    fn model(&self) -> &str {
        "thinker"
    }
    fn ask(&self, _: &str, _: &[Turn], _: Option<&[u8]>) -> Result<String> {
        let asked = self.asked.fetch_add(1, Ordering::Relaxed);
        if asked == self.at {
            (self.hush)();
        }
        Ok(self.answers.get(asked).copied().unwrap_or("[happy] Hello.").into())
    }
    fn ask_aloud(
        &self,
        system: &str,
        turns: &[Turn],
        photo: Option<&[u8]>,
        hear: &mut dyn FnMut(&str),
    ) -> Result<String> {
        if !self.first.is_empty() {
            hear(self.first);
        }
        self.ask(system, turns, photo)
    }
}

struct Room {
    clank: Robot,
    events: Receiver<Event>,
    heard: Heard,
    switched: crate::house::tests::Sent,
    asked: Arc<AtomicUsize>,
    folder: tempfile::TempDir,
}

fn room(said: &'static str) -> Room {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, heard, _) = noticing(&folder, said);
    let (house, switched) = house("http://homeassistant.local:8123", 200);
    clank.brain.house = house;
    Room { clank, events, heard, switched, asked: Arc::default(), folder }
}

impl Room {
    fn thinks(&mut self, answers: &[&'static str], hush: Hush, at: usize, first: &'static str) {
        self.asked.store(0, Ordering::Relaxed);
        let hush = hush(&self.clank);
        let ai = Thinker { answers: answers.to_vec(), asked: self.asked.clone(), hush, at, first };
        self.uses(Arc::new(ai));
    }

    fn uses(&mut self, ai: Arc<dyn Ai>) {
        let all = vec![Choice { name: "Grok".into(), ai }];
        self.clank.brain.ais = Ais::open(all, self.folder.path().join("thinker.json")).unwrap();
    }

    fn left_behind(&self) -> Vec<String> {
        let (view, brain) = (self.clank.shared.view(), &self.clank.brain);
        let mut left = lock(&self.heard).clone();
        left.extend(lock(&self.switched).iter().map(|one| format!("{one:?}")));
        left.extend(brain.memory.turns().iter().map(|turn| turn.content.clone()));
        left.extend(brain.memory.facts().iter().cloned());
        left.extend(self.clank.shared.bots.open_jobs().into_iter().map(|job| job.task));
        left.extend([view.caption.clone(), brain.timers.report(&ZonedDateTime::now())]);
        left.extend(self.clank.eyes.senses.report(false).split_once("watching for").map(|(_, what)| what.to_owned()));
        left.extend(view.line.clone());
        let states = [
            (view.phase != Phase::Idle, "busy"),
            (view.mood != Mood::Neutral, "a mood"),
            (view.photo.is_some(), "a photo"),
            (view.card.is_some(), "a card"),
            (view.rest != Rest::Awake, "asleep"),
            (!view.watching, "not watching"),
            (self.clank.mind.asked_to_turn_off, "about to turn off"),
            (brain.dials.report().contains("humor 60"), "a dial"),
            (self.clank.shared.faults.next().is_some(), "guilt"),
        ];
        left.extend(states.iter().filter(|(is, _)| *is).map(|(_, what)| (*what).to_owned()));
        left.retain(|one| !one.is_empty());
        left
    }
}

const ORDERS: [(&str, &str); 11] = [
    ("where is Lima?", "[smug] In Peru."),
    ("set a timer for 10 minutes", "[happy] Tea. [timer: 10m | tea]"),
    ("set your humor to 60", "[happy] Fine. [set: humor | 60]"),
    ("switch the desk lamp on", "[happy] On. [house: desk lamp | on]"),
    ("tell inbox to check my mail", "[happy] Sure. [bot: inbox | check mail]"),
    ("remember that I like tea", "[happy] Noted. [remember: likes tea]"),
    ("tell me when someone arrives", "[happy] Sure. [when: arrives | Hello.]"),
    ("stop watching me", "[sad] Fine. [watch: off]"),
    ("put me through to inbox", "[happy] Here you go. [call: inbox]"),
    ("good night", "[sleepy] Good night. [sleep]"),
    ("turn yourself off", "[sad] If I must. [off]"),
];

#[test]
fn a_palm_the_button_or_a_touch_while_he_thinks_leaves_nothing_of_that_turn() {
    for (said, answer) in ORDERS {
        for hush in [palm as Hush, button, touch] {
            let mut room = room(said);
            room.clank.chat = true;
            room.thinks(&[answer; 3], hush, 0, "");
            room.clank.handle(Event::Talk);
            assert_eq!(room.left_behind(), [""; 0], "{said}");
            assert_eq!(room.asked.load(Ordering::Relaxed), 1, "{said}");
            assert!(room.events.try_iter().next().is_none(), "{said}");
        }
        let mut room = room(said);
        room.thinks(&[answer; 3], nothing, 0, "");
        room.clank.handle(Event::Talk);
        assert!(room.left_behind().len() > 3, "{said} did nothing without a palm either");
    }
}

struct Stuck(Box<dyn Fn() + Send + Sync>, Mutex<Receiver<()>>);

impl Ai for Stuck {
    fn model(&self) -> &str {
        "stuck"
    }
    fn ask(&self, _: &str, _: &[Turn], _: Option<&[u8]>) -> Result<String> {
        (self.0)();
        lock(&self.1).recv()?;
        Ok("[smug] Much too late.".into())
    }
}

#[test]
fn he_does_not_wait_for_an_answer_nobody_wants_and_takes_the_next_question() {
    let mut room = room("where is Lima?");
    let (late, never) = std::sync::mpsc::channel();
    room.uses(Arc::new(Stuck(palm(&room.clank), Mutex::new(never))));
    room.clank.handle(Event::Talk);
    assert_eq!(room.left_behind(), [""; 0]);
    room.thinks(&["[smug] In Peru."], nothing, 0, "");
    late.send(()).unwrap();
    room.clank.handle(Event::Talk);
    assert_eq!(*lock(&room.heard), ["In Peru."]);
    assert_eq!(room.clank.brain.memory.turns().len(), 2);
}

#[test]
fn a_palm_after_the_first_sentence_drops_what_was_still_to_come() {
    let mut room = room("set a timer for 10 minutes");
    room.thinks(&["[happy] Tea it is. Again. [timer: 10m | tea]"], palm, 0, "[happy] Tea it is. ");
    room.clank.handle(Event::Talk);
    let left = room.left_behind();
    assert!(left.is_empty() || left == ["Tea it is."], "{left:?}");
}

#[test]
fn a_question_he_never_asked_aloud_cannot_be_answered_with_yes() {
    let mut room = room("my dentist is on Friday");
    room.thinks(&["[happy] Ouch. [bot: inbox | cancel the dentist]"], nothing, 0, "");
    room.clank.brain.answer("my dentist is on Friday", || anyhow::bail!("no photo")).unwrap();
    assert!(room.clank.brain.needs_a_spoken_yes());
    room.clank.brain.take_back();
    assert!(!room.clank.brain.needs_a_spoken_yes() && room.clank.brain.memory.turns().is_empty());
}

struct Pip;

impl Line for Pip {
    fn offers(&self) -> Result<Vec<rmcp::model::Tool>> {
        Ok(Vec::new())
    }
    fn call(&self, _: &str, _: serde_json::Map<String, serde_json::Value>) -> Result<String> {
        Ok("Hot indeed.".into())
    }
}

struct Shutter(Box<dyn Fn() + Send + Sync>);

impl Camera for Shutter {
    fn photo(&mut self) -> Result<image::RgbImage> {
        (self.0)();
        Ok(image::RgbImage::new(8, 6))
    }
    fn watch(&mut self) -> Result<Frames> {
        Ok(Box::new(std::iter::repeat_with(|| image::RgbImage::new(64, 48))))
    }
}

#[test]
fn a_photo_is_not_shown_or_sent_once_he_was_hushed() {
    for (at_the_camera, asked) in [(true, 0), (false, 1)] {
        let mut room = room("look at this");
        let hush: Hush = if at_the_camera { nothing } else { palm };
        room.thinks(&["[surprised] A mug."], hush, 0, "");
        let shutter = if at_the_camera { button(&room.clank) } else { Box::new(|| {}) };
        room.clank.eyes =
            Eyes::new(Box::new(Shutter(shutter)), room.clank.shared.clone(), room.folder.path(), false).unwrap();
        room.clank.watch(false);
        room.clank.handle(Event::Talk);
        assert_eq!(room.left_behind(), [""; 0], "{at_the_camera}");
        assert_eq!(room.asked.load(Ordering::Relaxed), asked);
    }
}

#[test]
fn he_watches_while_he_thinks_about_a_photo_so_that_he_can_see_a_palm() {
    let mut room = room("look at this");
    let seen = Arc::new(AtomicBool::new(false));
    struct Looks(Arc<Shared>, Arc<AtomicBool>);
    impl Ai for Looks {
        fn model(&self) -> &str {
            "looks"
        }
        fn ask(&self, _: &str, _: &[Turn], photo: Option<&[u8]>) -> Result<String> {
            if photo.is_some() {
                self.1.store(self.0.view().watching, Ordering::Relaxed);
            }
            Ok(if photo.is_some() { "A mug." } else { "[look]" }.into())
        }
    }
    room.uses(Arc::new(Looks(room.clank.shared.clone(), seen.clone())));
    room.clank.handle(Event::Talk);
    assert!(seen.load(Ordering::Relaxed));
}

#[test]
fn a_palm_between_two_lamps_spares_the_second_and_the_talk_is_not_kept() {
    let mut room = room("switch the desk lamp and the coffee machine on");
    let answer = "[happy] Both. [house: desk lamp | on] [house: coffee machine | on] [set: humor | 60]";
    room.thinks(&[answer], nothing, 0, "");
    let (hush, sent) = (palm(&room.clank), room.switched.clone());
    let devices = ["light.desk_lamp", "switch.coffee_machine"].map(str::to_owned).to_vec();
    let link = crate::config::HouseLink {
        url: "http://homeassistant.local:8123".into(),
        key: crate::config::Key::new("k"),
        devices,
    };
    let send = move |url: &str, _: &str, body: &serde_json::Value| {
        lock(&sent).push((url.to_owned(), body.clone()));
        hush();
        Ok(200)
    };
    room.clank.brain.house = House::through(Some(link), Box::new(send));
    room.clank.handle(Event::Talk);
    assert_eq!(lock(&room.switched).len(), 1);
    lock(&room.switched).clear();
    assert_eq!(room.left_behind(), [""; 0]);
}

struct Deaf {
    said: &'static str,
    hush: Box<dyn Fn() + Send + Sync>,
    when: &'static str,
}

impl Ears for Deaf {
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn hears_name(&mut self) -> Result<bool> {
        Ok(false)
    }
    fn rest(&mut self) {}
    fn record(&mut self, _: f32, _: &AtomicBool, meter: &Meter) -> Result<Vec<f32>> {
        if self.when == "listening" {
            (self.hush)();
        }
        meter.heard_all();
        if self.when == "just after" {
            (self.hush)();
        }
        Ok(vec![0.1; 16000])
    }
    fn transcribe(&mut self, _: &[f32]) -> Result<String> {
        if self.when == "transcribing" {
            (self.hush)();
        }
        Ok(self.said.into())
    }
}

#[test]
fn a_palm_ends_his_listening_and_one_right_after_it_ends_the_turn() {
    for (when, answers) in [("listening", 1), ("just after", 0), ("transcribing", 0)] {
        for line in [None, Some("inbox"), Some("Grok")] {
            let mut room = room("");
            room.thinks(&["[smug] In Peru."], nothing, 0, "");
            room.clank.ears = Box::new(Deaf { said: "where is Lima?", hush: palm(&room.clank), when });
            room.clank.shared.change(|view| view.line = line.map(Into::into));
            room.clank.handle(Event::Talk);
            let jobs = room.clank.shared.bots.open_jobs().len();
            assert_eq!(room.asked.load(Ordering::Relaxed) + jobs, answers, "{when} {line:?}");
            room.clank.shared.change(|view| view.line = None);
            assert_eq!(room.left_behind().is_empty(), answers == 0, "{when} {line:?}");
        }
    }
}

#[test]
fn a_talk_with_another_ai_forgets_what_was_dropped() {
    let mut room = room("private thoughts");
    room.clank.shared.change(|view| view.line = Some("Grok".into()));
    room.thinks(&["Too late."], palm, 0, "");
    room.clank.handle(Event::Talk);
    room.clank.shared.change(|view| view.line = None);
    assert_eq!(room.left_behind(), [""; 0]);
}

#[test]
fn a_palm_ends_a_visit_and_a_chat_with_a_friend() {
    let mut room = room("chat with Pip about coffee");
    room.thinks(&["[happy] Hm."], palm, 0, "");
    let (answer, answered) = sync_channel(1);
    let visit = Visit { from: "Pip".into(), words: "Hi".into(), came: Instant::now(), answer };
    room.clank.handle(Event::Visit(visit));
    assert_eq!(room.left_behind(), [""; 0]);
    assert!(answered.recv().is_err(), "Pip got an answer");
    room.clank.brain.friends = crate::friends::Friends::new(vec![("Pip".into(), Arc::new(Pip) as Arc<dyn Line>)]);
    room.thinks(&["[happy] Calling. [friend: Pip | coffee]", "[smug] Hot water."], palm, 1, "");
    room.clank.handle(Event::Talk);
    assert_eq!(*lock(&room.heard), ["Calling."]);
    assert_eq!(room.clank.shared.view().caption, "");
    assert_eq!(room.clank.brain.memory.turns().len(), 2);
}

#[test]
fn a_palm_while_he_thinks_ends_the_tour_without_a_word() {
    let mut room = room("");
    room.clank.ears = Box::new(Deaf { said: "I'm Sam.", hush: palm(&room.clank), when: "transcribing" });
    room.clank.mind.welcome = Welcome::Due;
    room.clank.handle(Event::Welcome);
    assert_eq!(lock(&room.heard).len(), 1);
    lock(&room.heard).clear();
    assert_eq!(room.left_behind(), [""; 0]);
}

#[test]
fn a_palm_while_he_looks_up_the_town_ends_the_tour_before_the_next_question() {
    let mut room = room("");
    let (hush, path) = (palm(&room.clank), room.folder.path().join("town.json"));
    let fetch = move |_: &str, _: &[(&str, String)]| {
        hush();
        anyhow::bail!("no internet")
    };
    room.clank.brain.weather = Arc::new(crate::weather::Weather::open(path, Box::new(fetch)).unwrap());
    says(&mut room.clank, &["Skip.", "Lisbon.", "Sixty."]);
    room.clank.mind.welcome = Welcome::Due;
    room.clank.handle(Event::Welcome);
    let heard = std::mem::take(&mut *lock(&room.heard));
    assert!(heard.len() == 2 && heard[1].starts_with("Which town"), "{heard:?}");
    assert_eq!(room.clank.mind.welcome, Welcome::Waiting);
    assert_eq!(room.left_behind(), [""; 0]);
}

#[test]
fn a_dropped_question_does_not_hide_a_later_problem() {
    let mut room = room("where is Lima?");
    room.thinks(&["[smug] In Peru."], palm, 0, "");
    room.clank.handle(Event::Talk);
    room.clank.power_off = Box::new(|| anyhow::bail!("refused"));
    room.clank.shared.press_turn_off();
    room.clank.obeys_the_panel();
    assert_eq!(lock(&room.heard).last().unwrap(), "Something went wrong. Please try again.");
}

#[test]
fn while_he_speaks_a_palm_only_makes_him_quiet() {
    let folder = tempfile::tempdir().unwrap();
    let (clank, events, ..) = noticing(&folder, "");
    clank.shared.settle(|view| (view.phase, view.caption) = (Phase::Speaking, "In Peru.".into())).unwrap();
    palm(&clank)();
    assert!(clank.shared.stop.load(Ordering::Relaxed));
    assert_eq!((clank.shared.phase(), clank.shared.view().caption.as_str()), (Phase::Speaking, "In Peru."));
    assert!(events.try_recv().is_err());
}

struct Down;

impl Ai for Down {
    fn model(&self) -> &str {
        "down"
    }
    fn ask(&self, _: &str, _: &[Turn], _: Option<&[u8]>) -> Result<String> {
        Err(crate::Plain::error("My AI account is out of credit or too busy."))
    }
}

#[test]
fn a_palm_while_the_backup_ai_thinks_leaves_him_without_guilt() {
    let mut room = room("where is Lima?");
    let (_late, never) = std::sync::mpsc::channel();
    let backup = Stuck(palm(&room.clank), Mutex::new(never));
    let first = Choice { name: "Grok".into(), ai: Arc::new(Down) };
    let all = vec![first, Choice { name: "ChatGPT".into(), ai: Arc::new(backup) }];
    room.clank.brain.ais = Ais::open(all, room.folder.path().join("two.json")).unwrap();
    room.clank.handle(Event::Talk);
    room.clank.own_up();
    assert_eq!(room.clank.shared.view().guilt, None);
    assert_eq!(room.left_behind(), [""; 0]);
}
