use super::*;
use crate::audio::sound::Meter;
use crate::bots::Status;
use crate::bots::tests::{Fake, bots};
use crate::brain::ai::{Ai, Ais, Choice};
use crate::brain::memory::Turn;
use crate::character::Character;
use crate::sight::camera::Camera;
use crate::state::Card;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::channel;

pub(super) struct Said(pub(super) &'static str);

impl Ears for Said {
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
        Ok(self.0.into())
    }
}

pub type Heard = Arc<Mutex<Vec<String>>>;

struct Loud(Heard);

impl Voice for Loud {
    fn say(&mut self, spoken: &str, _: f32, _: &AtomicBool, _: &Arc<Meter>) -> Result<()> {
        lock(&self.0).push(spoken.into());
        Ok(())
    }
}

#[derive(Default)]
struct Mug(Arc<AtomicBool>);

impl Camera for Mug {
    fn photo(&mut self) -> Result<image::RgbImage> {
        assert!(!self.0.load(Ordering::Relaxed), "the camera was already in use");
        Ok(image::RgbImage::new(8, 6))
    }
    fn watch(&mut self) -> Result<crate::sight::camera::Frames> {
        self.0.store(true, Ordering::Relaxed);
        let open = Heavy(self.0.clone());
        Ok(Box::new(std::iter::repeat_with(move || {
            let _still_open = &open;
            image::RgbImage::new(64, 48)
        })))
    }
}

struct Echo;

impl Ai for Echo {
    fn model(&self) -> &str {
        "echo"
    }
    fn ask(&self, _: &str, turns: &[Turn], photo: Option<&[u8]>) -> Result<String> {
        let said = turns
            .last()
            .map_or("", |turn| turn.content.split("\n\n").find(|part| !part.starts_with('(')).unwrap_or(""));
        match (said, photo) {
            ("fail", _) => anyhow::bail!("secret details"),
            ("look", None) => Ok("[look]".into()),
            (_, Some(_)) => Ok("[surprised] A mug.".into()),
            ("humor", _) => Ok("[smug] Fine. [set: humor | 60] [timer: 10m | tea]".into()),
            ("private: put me through to chatgpt", _) => Ok("[happy] Here you go. [call: chat gpt]".into()),
            ("stop watching me", _) => Ok("[sad] Fine. [watch: off]".into()),
            ("tell me a secret" | "you can watch again", _) => Ok("[smug] Sure. [watch: on]".into()),
            ("stop watching for my print", _) => Ok("[sad] Fine. [when: off]".into()),
            ("tell me when my print is done", _) => Ok("[happy] Sure. [when: stops | It's done.]".into()),
            ("off", _) => Ok("[sad] If I must. [off]".into()),
            ("and now the weather with dana", _) => Ok("[silent] [timer: 10m | x]".into()),
            ("night", _) => Ok("[sleepy] Good night. [sleep]".into()),
            ("check my mail", _) => Ok("[smug] My staff will do it. [bot: inbox | check mail]".into()),
            _ => Ok("[smug] [sigh] Indeed.".into()),
        }
    }
}

struct Guest;

impl Ai for Guest {
    fn model(&self) -> &str {
        "guest"
    }
    fn ask(&self, system: &str, turns: &[Turn], _: Option<&[u8]>) -> Result<String> {
        assert!(!system.contains("Clank") && turns.iter().all(|turn| !turn.content.contains("private")));
        Ok(format!("[off] Turn {}.", turns.len()))
    }
}

pub fn robot(folder: &tempfile::TempDir, said: &'static str) -> (Robot, Receiver<Event>, Heard, Fake) {
    let (staff, web) = bots(folder, "https://example.test");
    let (sender, events) = channel();
    let staff = Arc::new(staff);
    let shared = Arc::new(Shared::new(staff.clone(), sender));
    let character = Character::read(
        "name: Clank
voice: x
color: #000000

x",
    )
    .unwrap();
    let ais = [("Grok", Arc::new(Echo) as Arc<dyn Ai>), ("ChatGPT", Arc::new(Guest))];
    let ais = ais.into_iter().map(|(name, ai)| Choice { name: name.into(), ai }).collect();
    let ais = Ais::open(ais, folder.path().join("ai.json")).unwrap();
    let mut brain = Brain::new(ais, staff, character, folder.path()).unwrap();
    brain.faults = shared.faults.clone();
    brain.use_list(shared.notes.clone());
    let heard = Heard::default();
    let voice = Box::new(Loud(heard.clone()));
    (
        Robot {
            brain,
            ears: Box::new(Said(said)),
            voice,
            eyes: Eyes::new(Box::<Mug>::default(), shared.clone(), folder.path(), false).unwrap(),
            shared,
            chimes: false,
            follow: false,
            notice: false,
            wake: false,
            chat: false,
            quiet: None,
            power_off: Box::new(|| Ok(())),
            mind: Mind::default(),
        },
        events,
        heard,
        web,
    )
}

#[test]
fn a_conversation_speaks_the_sounds_and_shows_the_words() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _, heard, _) = robot(&folder, "hello");
    clank.handle(Event::Talk);
    let view = clank.shared.view();
    assert_eq!((view.phase, view.mood, view.caption.as_str()), (Phase::Idle, Mood::Smug, "Indeed."));
    assert_eq!(*lock(&heard), ["[sigh] Indeed."]);
}

#[test]
fn he_says_nothing_to_the_television_and_stops_listening() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _, heard, _) = robot(&folder, "and now the weather with dana");
    clank.brain.follows_up = true;
    assert!(clank.respond("and now the weather with dana").unwrap(), "he kept listening");
    assert!(lock(&heard).is_empty() && clank.shared.view().caption.is_empty());
}

#[test]
fn a_photo_is_shown_while_it_is_described() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _, heard, _) = robot(&folder, "look");
    clank.handle(Event::Talk);
    assert_eq!(clank.shared.view().photo.unwrap().width(), 8);
    assert_eq!(*lock(&heard), ["A mug."]);
}

#[test]
fn a_bot_job_goes_out_and_its_question_and_answer_come_back() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, heard, web) = robot(&folder, "check my mail");
    clank.handle(Event::Talk);
    assert_eq!(lock(&web.1)[0].0, "inbox");
    assert_eq!((clank.shared.view().staff.as_str(), clank.shared.view().busy), ("Inbox is working", true));
    let id = clank.shared.bots.open_jobs()[0].id.clone();
    assert!(clank.shared.job_changed(&id, Status::Asking("Work or home?".into())).unwrap());
    assert_eq!((clank.shared.view().staff.as_str(), clank.shared.view().busy), ("Inbox needs you", false));
    clank.handle(events.try_recv().unwrap());
    assert!(clank.shared.job_changed(&id, Status::Done("Nothing urgent.".into())).unwrap());
    clank.handle(events.try_recv().unwrap());
    assert_eq!(lock(&heard)[1..], ["Inbox asks. Work or home?", "Inbox. Nothing urgent."]);
    assert!(!clank.shared.job_changed(&id, Status::Done("Again.".into())).unwrap());
    assert!(events.try_recv().is_err() && clank.shared.view().staff.is_empty());
}

#[test]
fn a_problem_is_explained_plainly_and_clank_carries_on() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _, _, _) = robot(&folder, "fail");
    let alone = vec![Choice { name: "Grok".into(), ai: Arc::new(Echo) }];
    clank.brain.ais = Ais::open(alone, folder.path().join("alone.json")).unwrap();
    clank.handle(Event::Talk);
    let view = clank.shared.view();
    assert_eq!((view.phase, view.mood), (Phase::Idle, Mood::Sad));
    assert!(view.caption.starts_with("Something went wrong") && !view.caption.contains("secret"));
}

#[test]
fn mute_blocks_talking_and_space_interrupts() {
    let folder = tempfile::tempdir().unwrap();
    let (clank, events, _, _) = robot(&folder, "hello");
    clank.shared.toggle_mute();
    clank.shared.press_talk();
    assert!(events.try_recv().is_err());
    clank.shared.toggle_mute();
    clank.shared.press_talk();
    assert!(matches!(events.try_recv(), Ok(Event::Talk)));
    clank.shared.change(|view| view.phase = Phase::Speaking);
    clank.shared.press_talk();
    assert!(clank.shared.stop.load(Ordering::Relaxed) && events.try_recv().is_err());
}

struct Heavy(Arc<AtomicBool>);

impl Drop for Heavy {
    fn drop(&mut self) {
        self.0.fetch_xor(true, Ordering::Relaxed);
    }
}

impl Ears for Heavy {
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn hears_name(&mut self) -> Result<bool> {
        Ok(false)
    }
    fn rest(&mut self) {}
    fn record(&mut self, _: f32, _: &AtomicBool, _: &Meter) -> Result<Vec<f32>> {
        Ok(Vec::new())
    }
    fn transcribe(&mut self, _: &[f32]) -> Result<String> {
        Ok(String::new())
    }
}

#[test]
fn quitting_skips_waiting_work_and_puts_the_ears_away() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, heard, _) = robot(&folder, "hello");
    let freed = Arc::new(AtomicBool::new(false));
    clank.ears = Box::new(Heavy(freed.clone()));
    let shared = clank.shared.clone();
    shared.card(Sender::Bot, "Finance", "Still waiting.", true);
    shared.quit();
    let (done, finished) = channel();
    std::thread::spawn(move || {
        clank.run(&events);
        done.send(()).unwrap();
    });
    finished.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
    assert!(freed.load(Ordering::Relaxed) && lock(&heard).is_empty());
}

#[test]
fn it_watches_only_during_a_conversation_and_lets_go_of_the_camera_for_a_photo() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _, heard, _) = robot(&folder, "look");
    let in_use = Arc::new(AtomicBool::new(false));
    (clank.eyes, clank.follow) = (eyes(&clank, &folder, &in_use), true);
    clank.handle(Event::Card {
        card: Card { title: "Tea".into(), text: String::new(), from: Sender::Bot },
        aloud: false,
        job: None,
    });
    assert!(!in_use.load(Ordering::Relaxed), "a card switched the camera on");
    clank.handle(Event::Talk);
    assert_eq!(*lock(&heard), ["A mug."]);
    assert!(!in_use.load(Ordering::Relaxed) && !clank.shared.view().watching);
}

#[test]
fn a_touch_puts_a_card_away_before_it_starts_a_talk() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, _, _) = robot(&folder, "hello");
    clank.handle(Event::Card {
        card: Card { title: "Tea".into(), text: "Ready.".into(), from: Sender::Bot },
        aloud: false,
        job: None,
    });
    clank.shared.touch();
    assert!(clank.shared.view().card.is_none() && events.try_recv().is_err());
    clank.shared.touch();
    assert!(matches!(events.try_recv(), Ok(Event::Talk)));
}

struct Scripted {
    lines: Vec<&'static str>,
    called_during: Option<Heard>,
}

impl Ears for Scripted {
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn hears_name(&mut self) -> Result<bool> {
        Ok(self.called_during.take_if(|heard| lock(heard).len() == 1).is_some())
    }
    fn rest(&mut self) {}
    fn record(&mut self, _: f32, _: &AtomicBool, _: &Meter) -> Result<Vec<f32>> {
        Ok(vec![0.1; if self.lines.is_empty() { 0 } else { 16000 }])
    }
    fn transcribe(&mut self, _: &[f32]) -> Result<String> {
        Ok(self.lines.remove(0).into())
    }
}

fn talkative(folder: &tempfile::TempDir, lines: &[&'static str]) -> (Robot, Receiver<Event>, Heard) {
    let (mut clank, events, heard, _) = robot(folder, "");
    clank.ears = Box::new(Scripted { lines: lines.to_vec(), called_during: None });
    clank.chat = true;
    (clank, events, heard)
}

#[test]
fn he_keeps_listening_after_an_answer_until_the_person_is_done() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _, heard) = talkative(&folder, &["Hey Clank, hello", "hello again", "Thank you.", "never heard"]);
    clank.handle(Event::Called);
    assert_eq!(*lock(&heard), ["[sigh] Indeed.", "[sigh] Indeed."]);
    let said: Vec<_> = clank.brain.memory.turns().iter().step_by(2).map(|turn| turn.content.clone()).collect();
    assert_eq!(said, ["hello", "hello again"]);
}

struct Rambling(Heard);

impl Voice for Rambling {
    fn say(&mut self, spoken: &str, _: f32, stop: &AtomicBool, _: &Arc<Meter>) -> Result<()> {
        lock(&self.0).push(spoken.into());
        let began = Instant::now();
        while lock(&self.0).len() == 1 && !stop.load(Ordering::Relaxed) {
            assert!(began.elapsed() < Duration::from_secs(5), "nobody could interrupt him");
            std::thread::yield_now();
        }
        Ok(())
    }
}

#[test]
fn saying_his_name_interrupts_him_and_he_takes_the_new_question() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _, heard) = talkative(&folder, &["hello", "Indeed. Hey Clank, look", "stop"]);
    let lines = vec!["hello", "Indeed. Hey Clank, look", "stop"];
    clank.ears = Box::new(Scripted { lines, called_during: Some(heard.clone()) });
    (clank.voice, clank.wake) = (Box::new(Rambling(heard.clone())), true);
    clank.handle(Event::Talk);
    assert_eq!(*lock(&heard), ["[sigh] Indeed.", "A mug."]);
}

#[test]
fn a_dial_and_a_timer_can_be_set_by_talking_and_the_timer_rings_aloud() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _, heard) = talkative(&folder, &["humor"]);
    clank.handle(Event::Talk);
    assert!(clank.brain.dials.report().contains("humor 60"));
    let later = ZonedDateTime::now().checked_add(jiff::Span::new().minutes(11)).unwrap();
    clank.brain.timers = crate::timers::Timers::open(folder.path().join("timers.json")).unwrap();
    let words = clank.brain.timers.due(&later).unwrap().unwrap();
    clank.handle(Event::Ring(words));
    assert_eq!(lock(&heard)[1..], ["Time's up: tea.", "Time's up: tea.", "Time's up: tea."]);
}

#[test]
fn asleep_he_holds_messages_until_someone_wakes_him() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, heard) = talkative(&folder, &["night", "hello", "thanks"]);
    clank.handle(Event::Talk);
    assert_eq!(clank.shared.view().rest, Rest::Asked);
    clank.handle(Event::Card {
        card: Card { title: "Finance".into(), text: "Paid.".into(), from: Sender::Bot },
        aloud: true,
        job: None,
    });
    clank.handle(Event::Back(None));
    assert_eq!(*lock(&heard), ["Good night."]);
    clank.handle(Event::Called);
    clank.handle(events.try_recv().unwrap());
    assert_eq!(lock(&heard)[1..], ["[sigh] Indeed.", "Finance. Paid."]);
}

#[test]
fn he_turns_off_only_after_a_yes() {
    for (answer, turned_off) in [("Yes.", true), ("No, wait.", false)] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _, _) = talkative(&folder, &["off", answer, "thanks"]);
        let off = Arc::new(AtomicBool::new(false));
        let switch = off.clone();
        clank.power_off = Box::new(move || {
            switch.store(true, Ordering::Relaxed);
            Ok(())
        });
        clank.handle(Event::Talk);
        assert_eq!(off.load(Ordering::Relaxed), turned_off, "{answer}");
    }
}

#[test]
fn night_can_run_past_midnight() {
    let at = |words: &str| words.parse::<Time>().unwrap();
    let night = Some((at("22:30"), at("07:00")));
    assert!(is_night(night, at("23:00")) && is_night(night, at("06:59")));
    assert!(!is_night(night, at("07:00")) && !is_night(night, at("12:00")) && !is_night(None, at("23:00")));
}

#[test]
fn he_puts_you_through_to_another_ai_that_can_only_talk() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, heard, _) = robot(&folder, "private: put me through to chatgpt");
    clank.handle(Event::Talk);
    for said in ["hello", "and again", "goodbye"] {
        clank.ears = Box::new(Said(said));
        clank.handle(Event::Talk);
    }
    assert_eq!(*lock(&heard), ["Here you go.", "Turn 1.", "Turn 3.", "It's me again."]);
    assert!(!clank.mind.asked_to_turn_off && clank.shared.view().line.is_none());
}

fn eyes(clank: &Robot, folder: &tempfile::TempDir, in_use: &Arc<AtomicBool>) -> Eyes {
    Eyes::new(Box::new(Mug(in_use.clone())), clank.shared.clone(), folder.path(), false).unwrap()
}

pub(super) fn noticing(
    folder: &tempfile::TempDir,
    said: &'static str,
) -> (Robot, Receiver<Event>, Heard, Arc<AtomicBool>) {
    let (mut clank, events, heard, _) = robot(folder, said);
    let in_use = Arc::new(AtomicBool::new(false));
    (clank.eyes, clank.notice) = (eyes(&clank, folder, &in_use), true);
    clank.watch(false);
    (clank, events, heard, in_use)
}

#[test]
fn he_watches_between_talks_and_admits_it_until_he_is_muted_or_asleep() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, _, in_use) = noticing(&folder, "night");
    let watching = |clank: &Robot| (in_use.load(Ordering::Relaxed), clank.shared.view().watching);
    assert_eq!(watching(&clank), (true, true));
    clank.shared.toggle_mute();
    clank.watch(false);
    assert_eq!(watching(&clank), (false, false));
    clank.shared.toggle_mute();
    clank.watch(false);
    assert_eq!(watching(&clank), (true, true));
    clank.handle(Event::Talk);
    assert_eq!((clank.shared.view().rest, watching(&clank)), (Rest::Asked, (false, false)));
}

#[test]
fn told_to_stop_watching_he_closes_his_eyes_and_only_the_person_can_open_them() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, _, in_use) = noticing(&folder, "stop watching me");
    clank.handle(Event::Talk);
    assert!(!in_use.load(Ordering::Relaxed) && !clank.brain.dials.watching());
    clank.ears = Box::new(Said("tell me a secret"));
    clank.handle(Event::Talk);
    assert!(!in_use.load(Ordering::Relaxed), "an AI switched the camera on by itself");
    clank.ears = Box::new(Said("you can watch again"));
    clank.handle(Event::Talk);
    assert!(in_use.load(Ordering::Relaxed));
}

#[test]
fn he_promises_to_watch_only_when_he_may_but_always_lets_go() {
    let says = |said: &'static str| {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _events, heard, _) = robot(&folder, said);
        clank.respond(said).unwrap();
        lock(&heard).join(" ")
    };
    assert!(says("tell me when my print is done").contains(answering::CANNOT_WATCH));
    assert!(!says("stop watching for my print").contains(answering::CANNOT_WATCH));
}
