use super::tests::{Said, noticing, robot};
use super::*;
use crate::audio::sound::Meter;
use crate::brain::ai::{Ai, Ais, Choice};
use crate::brain::memory::Turn;
use crate::config::{HouseLink, Key};
use crate::faults::Step;
use crate::gadgets::tests::thermostat;
use crate::house::{House, tests::house};
use crate::sight::camera::{Camera, Frames};
use crate::state::Card;
use crate::{Plain, bots::tests::Fake, robot::tests::Heard};
use anyhow::anyhow;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::sync_channel;

const SECRET: &str = "secret details";

struct Broken;

impl Voice for Broken {
    fn say(&mut self, _: &str, _: f32, _: &AtomicBool, _: &Arc<Meter>) -> Result<()> {
        Err(anyhow!(SECRET))
    }
}

impl Camera for Broken {
    fn photo(&mut self) -> Result<image::RgbImage> {
        Err(anyhow!(SECRET))
    }
    fn watch(&mut self) -> Result<Frames> {
        Err(anyhow!(SECRET))
    }
}

impl Ears for Broken {
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn hears_name(&mut self) -> Result<bool> {
        Err(anyhow!(SECRET))
    }
    fn rest(&mut self) {}
    fn record(&mut self, _: f32, _: &AtomicBool, _: &Meter) -> Result<Vec<f32>> {
        Err(anyhow!(SECRET))
    }
    fn transcribe(&mut self, _: &[f32]) -> Result<String> {
        Err(anyhow!(SECRET))
    }
}

struct Garbled;

impl Ears for Garbled {
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn hears_name(&mut self) -> Result<bool> {
        Ok(false)
    }
    fn rest(&mut self) {}
    fn record(&mut self, _: f32, _: &AtomicBool, _: &Meter) -> Result<Vec<f32>> {
        Ok(vec![0.1; 16000])
    }
    fn transcribe(&mut self, _: &[f32]) -> Result<String> {
        Err(anyhow!(SECRET))
    }
}

struct Flickering(Arc<Shared>, bool);

impl Ears for Flickering {
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn hears_name(&mut self) -> Result<bool> {
        self.1 = !self.1;
        if self.1 {
            return Ok(false);
        }
        self.0.press_talk();
        Err(anyhow!(SECRET))
    }
    fn rest(&mut self) {}
    fn record(&mut self, _: f32, _: &AtomicBool, _: &Meter) -> Result<Vec<f32>> {
        Err(anyhow!(SECRET))
    }
    fn transcribe(&mut self, _: &[f32]) -> Result<String> {
        Err(anyhow!(SECRET))
    }
}

struct Answers(fn() -> Result<String>);

impl Ai for Answers {
    fn model(&self) -> &str {
        "answers"
    }
    fn ask(&self, _: &str, _: &[Turn], _: Option<&[u8]>) -> Result<String> {
        (self.0)()
    }
}

type Parts = (Robot, Receiver<Event>, Heard, Fake);

fn answering(folder: &tempfile::TempDir, said: &'static str, answer: fn() -> Result<String>) -> Parts {
    let (mut clank, events, heard, web) = robot(folder, said);
    let only = vec![Choice { name: "Grok".into(), ai: Arc::new(Answers(answer)) }];
    clank.brain.ais = Ais::open(only, folder.path().join("only.json")).unwrap();
    (clank, events, heard, web)
}

fn guilt(clank: &mut Robot) -> Option<Step> {
    clank.own_up();
    clank.shared.view().guilt
}

fn broken_ai(folder: &tempfile::TempDir) -> Parts {
    answering(folder, "hello", || Err(anyhow!(SECRET)))
}

#[test]
fn a_real_error_makes_him_look_guilty_and_names_only_the_step() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, heard, _) = broken_ai(&folder);
    clank.handle(Event::Talk);
    assert_eq!(guilt(&mut clank), Some(Step::Thinking));
    let view = clank.shared.view();
    assert!(!format!("{view:?}").contains(SECRET));
    assert_eq!(*lock(&heard), ["Something went wrong. Please try again."], "he said more than before");
}

#[test]
fn each_part_that_breaks_is_named() {
    let broken = |said: &'static str, answer: fn() -> Result<String>, break_it: fn(&mut Robot)| {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _events, _, _) = answering(&folder, said, answer);
        break_it(&mut clank);
        clank.handle(Event::Talk);
        guilt(&mut clank)
    };
    let hello = || Ok("[happy] Hello.".into());
    assert_eq!(broken("hello", hello, |clank| clank.ears = Box::new(Broken)), Some(Step::Hearing));
    assert_eq!(broken("hello", hello, |clank| clank.ears = Box::new(Garbled)), Some(Step::Transcribing));
    assert_eq!(broken("hello", hello, |clank| clank.voice = Box::new(Broken)), Some(Step::Speaking));
    let lamp = || Ok("[happy] On. [house: desk lamp | on]".into());
    let at_home = |clank: &mut Robot| clank.brain.house = house("http://homeassistant.local:8123", 500).0;
    assert_eq!(broken("switch the desk lamp on", lamp, at_home), Some(Step::SmartHome));
    let warmth = || Ok("[happy] Looking. [use: thermostat | get_temperature | ]".into());
    let gadget = |clank: &mut Robot| clank.brain.gadgets = Arc::new(thermostat("broken").0);
    assert_eq!(broken("ask the thermostat how warm it is", warmth, gadget), Some(Step::Gadget));
    let off = |clank: &mut Robot| {
        clank.power_off = Box::new(|| Err(anyhow!(SECRET)));
        (clank.ears, clank.mind.asked_to_turn_off) = (Box::new(Said("yes")), true);
    };
    assert_eq!(broken("yes", hello, off), Some(Step::TurningOff));
}

#[test]
fn a_camera_that_stays_away_is_admitted_once() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, _, _) = noticing(&folder, "look");
    clank.eyes = Eyes::new(Box::new(Broken), clank.shared.clone(), folder.path(), false).unwrap();
    clank.watch(false);
    assert_eq!(guilt(&mut clank), Some(Step::Watching));
    clank.shared.touch();
    for _ in 0..3 {
        clank.eyes = Eyes::new(Box::new(Broken), clank.shared.clone(), folder.path(), false).unwrap();
        clank.watch(false);
        assert_eq!(guilt(&mut clank), None);
    }
}

#[test]
fn a_microphone_that_works_for_a_moment_at_a_time_is_admitted_once() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, _, _) = robot(&folder, "");
    (clank.ears, clank.wake) = (Box::new(Flickering(clank.shared.clone(), false)), true);
    let mut hear = |hearing: Option<Instant>| {
        clank.mind.hearing = hearing.or(clank.mind.hearing);
        assert!(matches!(clank.next(&events), Some(Event::Talk)));
        let step = guilt(&mut clank);
        clank.shared.clear();
        step
    };
    assert_eq!([hear(None), hear(None), hear(None)], [Some(Step::Hearing), None, None]);
    assert_eq!(hear(Instant::now().checked_sub(STEADY)), Some(Step::Hearing), "it had worked for a minute");
}

#[test]
fn a_second_fault_of_his_memory_is_admitted_after_it_worked() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, _, _) = robot(&folder, "hello");
    let file = folder.path().join("memory.json");
    for _ in 0..2 {
        std::fs::create_dir(&file).unwrap();
        clank.handle(Event::Talk);
        assert_eq!(guilt(&mut clank), Some(Step::Memory));
        clank.shared.clear();
        std::fs::remove_dir(&file).unwrap();
        clank.shared.faults.a_while_later();
        clank.handle(Event::Talk);
        assert_eq!(guilt(&mut clank), None);
        std::fs::remove_file(&file).unwrap();
    }
}

#[test]
fn one_of_two_things_at_home_that_fails_is_admitted_in_any_order() {
    for broken in ["light.desk_lamp", "switch.coffee_machine"] {
        let folder = tempfile::tempdir().unwrap();
        let both = || Ok("[happy] Off. [house: desk lamp | off] [house: coffee machine | off]".into());
        let (mut clank, _events, _, _) = answering(&folder, "switch the desk lamp and the coffee machine off", both);
        let devices = ["light.desk_lamp", "switch.coffee_machine"].map(str::to_owned).to_vec();
        let link = HouseLink { url: "http://homeassistant.local:8123".into(), key: Key::new("k"), devices };
        let send =
            move |_: &str, _: &str, body: &serde_json::Value| Ok(if body["entity_id"] == broken { 500 } else { 200 });
        clank.brain.house = House::through(Some(link), Box::new(send));
        clank.handle(Event::Talk);
        assert_eq!(guilt(&mut clank), Some(Step::SmartHome), "{broken}");
    }
}

#[test]
fn a_photo_that_fails_is_the_camera_and_not_his_thinking() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, _, _) = robot(&folder, "look");
    clank.eyes = Eyes::new(Box::new(Broken), clank.shared.clone(), folder.path(), false).unwrap();
    clank.handle(Event::Talk);
    assert_eq!(guilt(&mut clank), Some(Step::Watching));
    clank.shared.touch();
    assert_eq!(guilt(&mut clank), None);
}

#[test]
fn the_guilty_look_passes_by_itself_or_with_a_touch_that_starts_no_talk() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, _, _) = robot(&folder, "");
    clank.shared.faults.failed(Step::Motors, &SECRET);
    assert_eq!(guilt(&mut clank), Some(Step::Motors));
    assert_eq!(guilt(&mut clank), Some(Step::Motors));
    clank.mind.guilty = Instant::now().checked_sub(Duration::from_secs(30));
    assert_eq!(guilt(&mut clank), None);
    clank.shared.faults.failed(Step::Weather, &SECRET);
    assert_eq!(guilt(&mut clank), Some(Step::Weather));
    clank.shared.touch();
    assert_eq!((clank.shared.view().guilt, guilt(&mut clank)), (None, None));
    assert!(events.try_recv().is_err(), "the touch also started a talk");
}

#[test]
fn guilt_waits_for_sleep_mute_a_card_and_a_call_and_ends_when_something_happens() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, _, _) = robot(&folder, "");
    let card = Card { title: "Tea".into(), text: String::new(), from: Sender::Clank };
    let busy = [
        View { rest: Rest::Night, ..View::default() },
        View { rest: Rest::Asked, ..View::default() },
        View { muted: true, ..View::default() },
        View { card: Some(card), ..View::default() },
        View { line: Some("finance".into()), ..View::default() },
    ];
    clank.shared.faults.failed(Step::Weather, &SECRET);
    for view in busy.clone() {
        clank.shared.change(|now| *now = view);
        assert_eq!(guilt(&mut clank), None);
    }
    for (view, step) in busy.into_iter().zip(Step::ALL) {
        clank.shared.change(|now| *now = View::default());
        clank.shared.faults.failed(step, &SECRET);
        clank.shared.faults.worked(Step::Weather);
        assert_eq!(guilt(&mut clank), Some(step));
        clank.shared.change(|now| *now = View { guilt: now.guilt, ..view });
        assert_eq!(guilt(&mut clank), None, "{step} covered something more important");
    }
    clank.shared.change(|view| (view.line, view.guilt) = (None, Some(Step::Weather)));
    clank.handle(Event::Ring("Time's up.".into()));
    assert_eq!(clank.shared.view().guilt, None);
}

#[test]
fn he_admits_a_fault_as_soon_as_nothing_else_is_going_on() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, _, _) = robot(&folder, "");
    clank.shared.faults.failed(Step::Weather, &SECRET);
    let shared = clank.shared.clone();
    shared.press_talk();
    assert!(matches!(clank.next(&events), Some(Event::Talk)));
    assert_eq!(shared.view().guilt, None, "guilt went before the person");
    let waiting = std::thread::spawn(move || clank.next(&events));
    let began = Instant::now();
    while shared.view().guilt.is_none() && began.elapsed() < Duration::from_secs(5) {
        std::thread::yield_now();
    }
    assert_eq!(shared.view().guilt, Some(Step::Weather));
    shared.quit();
    waiting.join().unwrap();
}

#[test]
fn what_is_not_his_fault_leaves_him_innocent() {
    let innocent = |said: &'static str, answer: fn() -> Result<String>| {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _events, _, _) = answering(&folder, said, answer);
        clank.brain.house = house("http://homeassistant.local:8123", 200).0;
        clank.handle(Event::Talk);
        assert_eq!(guilt(&mut clank), None, "{said}");
    };
    innocent("", || Err(anyhow!(SECRET)));
    innocent("how do I pick a lock?", || Err(Plain::refusal("My AI refused to answer that.")));
    innocent("switch the lamp off", || Ok("[happy] Off. [house: front door | off]".into()));
    innocent("look guilty", || Ok("[guilty] Thinking failed. [guilt: thinking] [sad] Oops.".into()));
}

#[test]
fn a_visitor_cannot_make_him_look_guilty() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, _, _) = broken_ai(&folder);
    let (answer, _answered) = sync_channel(1);
    let visit = Visit { from: "Pip".into(), words: "Hi".into(), came: Instant::now(), answer };
    clank.handle(Event::Visit(visit));
    assert_eq!(guilt(&mut clank), None);
}
