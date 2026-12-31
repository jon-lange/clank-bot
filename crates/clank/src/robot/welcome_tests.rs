use super::tests::{Heard, robot};
use super::*;
use crate::audio::sound::Meter;
use crate::brain::memory::MOST_FACTS;
use crate::sight::people::Met;
use crate::sight::watch::{Sight, Witness};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

struct Script(VecDeque<&'static str>);

impl Ears for Script {
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn hears_name(&mut self) -> Result<bool> {
        Ok(false)
    }
    fn rest(&mut self) {}
    fn record(&mut self, _: f32, _: &AtomicBool, _: &Meter) -> Result<Vec<f32>> {
        Ok(if self.0.is_empty() { Vec::new() } else { vec![0.1; 16000] })
    }
    fn transcribe(&mut self, _: &[f32]) -> Result<String> {
        Ok(self.0.pop_front().unwrap_or_default().into())
    }
}

struct Posing {
    heard: Heard,
    senses: Arc<crate::robot::senses::Senses>,
    met: Mutex<VecDeque<Met>>,
}

impl Voice for Posing {
    fn say(&mut self, spoken: &str, _: f32, _: &AtomicBool, _: &Arc<Meter>) -> Result<()> {
        lock(&self.heard).push(spoken.into());
        if spoken.starts_with("Look at me")
            && let Some(met) = lock(&self.met).pop_front()
        {
            self.senses.saw(Sight::Met(met));
        }
        Ok(())
    }
}

pub(super) fn says(clank: &mut Robot, words: &[&'static str]) {
    clank.ears = Box::new(Script(words.iter().copied().collect()));
}

#[test]
fn he_gets_to_know_a_new_person_without_any_ai() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, heard, _) = robot(&folder, "");
    clank.brain.weather = Arc::new(
        crate::weather::Weather::open(folder.path().join("w.json"), Box::new(crate::weather::tests::pretend)).unwrap(),
    );
    clank.brain.ais = crate::brain::ai::Ais::open(Vec::new(), folder.path().join("none.json")).unwrap();
    assert!(clank.is_new());
    clank.mind.welcome = Welcome::Due;
    says(
        &mut clank,
        &["Hi, my name is Shawn.", "No, it's Sean.", "Yes, that's right.", "I'm in Portland, Oregon.", "Seventy five."],
    );
    clank.handle(Event::Talk);
    let said = lock(&heard).clone();
    assert!(said[0].contains("what's your name?") && said[1].starts_with("Shawn.") && said[2].starts_with("Sean."));
    assert!(
        said.iter().any(|words| words == "Excellent choice.") && said.last().unwrap().contains("Hey") || !clank.wake
    );
    clank.handle(Event::Morning(None));
    assert_eq!(lock(&heard).len(), said.len(), "he greeted someone he had just met");
    assert_eq!(clank.brain.memory.facts(), ["is called Sean"]);
    assert_eq!(clank.brain.memory.notes()[0].who.as_deref(), Some("Sean"));
    assert!(!clank.brain.weather.sentence().is_empty(), "{said:?}");
    assert!(clank.brain.dials.report().contains("75"), "{}", clank.brain.dials.report());
    assert!(clank.mind.welcome == Welcome::Done && !clank.is_new());
}

#[test]
fn silence_ends_the_welcome_and_every_question_can_be_skipped() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, heard, _) = robot(&folder, "");
    clank.mind.welcome = Welcome::Due;
    says(&mut clank, &[]);
    clank.handle(Event::Welcome);
    assert_eq!(lock(&heard).len(), 2);
    assert!(lock(&heard)[1].contains("show me around") && clank.mind.welcome == Welcome::Waiting && clank.is_new());
    clank.shared.change(|view| view.company = Company::Here);
    assert!(!clank.may_welcome(), "he starts again on his own");
    says(&mut clank, &["Skip.", "Skip it.", "Skip that one."]);
    clank.handle(Event::Talk);
    assert_eq!(clank.mind.welcome, Welcome::Done);
    assert!(clank.brain.memory.facts().is_empty() && !clank.is_new());
}

#[test]
fn he_offers_to_change_the_name_of_a_face_he_knows() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, heard, _) = robot(&folder, "");
    let senses = clank.eyes.senses.clone();
    let knows = |name: &str| {
        senses.meet(name).unwrap();
        let moments = (0..6).map(|second| Instant::now() + Duration::from_secs(second));
        moments.for_each(|now| drop(lock(&senses.people).study(Some(vec![1.0]), now).unwrap()));
    };
    knows("their name");
    let met = [Met::Already("their name".into()), Met::Friend("Sam".into())];
    let voice = Posing { heard: heard.clone(), senses: senses.clone(), met: Mutex::new(met.into()) };
    clank.voice = Box::new(voice);
    says(&mut clank, &["Yes, please."]);
    assert!(clank.study("Sam").unwrap());
    assert!(lock(&senses.people).names().is_empty(), "the old name stayed");
    assert_eq!(lock(&heard).last().unwrap(), "Got it. I know you now, Sam.");
    assert!(events.try_iter().all(|event| !matches!(event, Event::Noticed { .. })), "he said it twice");
}

#[test]
fn a_guest_who_gives_a_known_name_hears_whose_it_is() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, heard, _) = robot(&folder, "");
    let senses = clank.eyes.senses.clone();
    let taken = "I already know a Sam. Sam can say: forget Sam.";
    senses.saw(Sight::Met(Met::Taken("Sam".into())));
    assert!(matches!(events.try_recv(), Ok(Event::Noticed { words, .. }) if words == taken));
    let met = Mutex::new([Met::Taken("Sam".into())].into());
    clank.voice = Box::new(Posing { heard: heard.clone(), senses, met });
    assert!(clank.study("Sam").unwrap());
    assert_eq!(lock(&heard).last().unwrap(), taken);
}

#[test]
fn someone_he_knows_can_ask_for_the_tour_and_a_stranger_cannot() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, heard, _) = robot(&folder, "");
    clank.shared.bots.owners.guard(true);
    clank.notice = true;
    says(&mut clank, &["Show me around, please."]);
    clank.handle(Event::Talk);
    assert!(!lock(&heard).iter().any(|words| words.contains("your name")));
    clank.shared.meet(Some("Sam"));
    says(&mut clank, &["Show me around, please."]);
    clank.handle(Event::Talk);
    assert!(lock(&heard).iter().any(|words| words.contains("your name")));
}

#[test]
fn numbers_towns_and_answers_are_understood_as_people_say_them() {
    use crate::brain::topics::{agrees, number_in, skips, town_in};
    for (said, number) in [
        ("75.", Some(75)),
        ("Seventy-five percent", Some(75)),
        ("Zero", Some(0)),
        ("A hundred!", Some(100)),
        ("One hundred", Some(100)),
        ("Very", None),
        ("Fifty", Some(50)),
        ("900", None),
    ] {
        assert_eq!(number_in(said), number, "{said}");
    }
    assert_eq!((town_in("I live in Oslo, Norway."), town_in("Lisbon")), ("Oslo, Norway".into(), "Lisbon".into()));
    assert!(agrees("Yes, that's right.") && agrees("That's right.") && !agrees("That's not right.") && !agrees("Why?"));
    assert!(skips("Skip.") && skips("No, thanks.") && !skips("No, it's Sean."));
}

#[test]
fn a_name_he_could_not_keep_is_a_fault_of_his_memory() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, _, _) = robot(&folder, "");
    std::fs::create_dir(folder.path().join("memory.json")).unwrap();
    says(&mut clank, &["Sam.", "Yes."]);
    clank.mind.welcome = Welcome::Due;
    clank.handle(Event::Welcome);
    assert_eq!(clank.shared.faults.next(), Some(crate::faults::Step::Memory));
}

#[test]
fn a_full_memory_takes_no_name_on_top() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, ..) = robot(&folder, "");
    clank.brain.memory.keep([], (0..MOST_FACTS).map(|number| format!("Trivia number {number}"))).unwrap();
    clank.mind.welcome = Welcome::Due;
    says(&mut clank, &["Sean.", "Yes."]);
    clank.handle(Event::Talk);
    assert_eq!(clank.brain.memory.notes().len(), MOST_FACTS);
}
