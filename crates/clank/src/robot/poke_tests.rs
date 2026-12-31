use super::tests::robot;
use super::*;
use crate::audio::sound::Meter;
use crate::bots::Status;
use crate::bots::tests::Fake;
use crate::faults::Step;
use crate::robot::tests::Heard;
use crate::state::{Card, Poke};
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::mpsc::{Sender as Tell, channel};

const SOON: Duration = Duration::from_secs(5);
const FINGER: Duration = Duration::from_millis(120);

fn pause(time: Duration) {
    let (_open, never) = channel::<()>();
    let _ = never.recv_timeout(time);
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let began = Instant::now();
    while !done() {
        assert!(began.elapsed() < SOON, "waited in vain for {what}");
        pause(Duration::from_millis(5));
    }
}

fn wait_for_stop(stop: &AtomicBool) {
    until("a stop", || stop.load(Ordering::Relaxed));
}

struct Open(Arc<AtomicUsize>);

impl Ears for Open {
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn hears_name(&mut self) -> Result<bool> {
        Ok(false)
    }
    fn rest(&mut self) {}
    fn record(&mut self, _: f32, stop: &AtomicBool, _: &Meter) -> Result<Vec<f32>> {
        self.0.fetch_add(1, Ordering::Relaxed);
        wait_for_stop(stop);
        Ok(Vec::new())
    }
    fn transcribe(&mut self, _: &[f32]) -> Result<String> {
        Ok(String::new())
    }
}

struct Rant(Tell<String>);

impl Voice for Rant {
    fn say(&mut self, spoken: &str, _: f32, stop: &AtomicBool, _: &Arc<Meter>) -> Result<()> {
        self.0.send(spoken.into())?;
        wait_for_stop(stop);
        Ok(())
    }
}

type Parts = (Robot, Receiver<Event>, Heard, Fake);

fn awake(folder: &tempfile::TempDir) -> Parts {
    let parts = robot(folder, "");
    parts.0.note_what_he_asks();
    parts
}

fn taps(shared: &Shared, count: usize) {
    shared.finger_taps(count);
}

fn touch(shared: &Shared) {
    shared.touch();
}

fn talks(events: &Receiver<Event>) -> usize {
    events.try_iter().filter(|event| matches!(event, Event::Talk)).count()
}

#[test]
fn quick_taps_never_open_the_microphone_from_the_third_on_and_end_in_a_complaint() {
    for (count, step) in [(5, Poke::Annoyed), (8, Poke::Mad), (50, Poke::Mad)] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, events, heard, _) = awake(&folder);
        let opened = Arc::new(AtomicUsize::new(0));
        (clank.ears, clank.chat) = (Box::new(Open(opened.clone())), true);
        taps(&clank.shared, count);
        assert_eq!(clank.shared.view().poked, Some(step));
        let event = clank.next(&events).unwrap();
        assert!(matches!(event, Event::Complain(poke) if poke == step), "{count} taps");
        clank.handle(event);
        let character = &clank.brain.character;
        let lines = if step == Poke::Mad { &character.mad } else { &character.poked };
        assert_eq!(*lock(&heard), lines[..1]);
        let view = clank.shared.view();
        assert_eq!((view.phase, view.poked, view.mood), (Phase::Idle, Some(step), Mood::Neutral));
        assert_eq!(opened.load(Ordering::Relaxed), 0, "{count} taps opened the microphone");
    }
}

struct Hasty(Arc<Shared>, Open);

impl Ears for Hasty {
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn hears_name(&mut self) -> Result<bool> {
        Ok(false)
    }
    fn rest(&mut self) {}
    fn talk_begins(&mut self) {
        taps(&self.0, 2);
    }
    fn record(&mut self, patience: f32, stop: &AtomicBool, meter: &Meter) -> Result<Vec<f32>> {
        self.1.record(patience, stop, meter)
    }
    fn transcribe(&mut self, _: &[f32]) -> Result<String> {
        Ok(String::new())
    }
}

#[test]
fn a_poke_just_before_the_microphone_opens_keeps_it_closed() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, _, _) = awake(&folder);
    let opened = Arc::new(AtomicUsize::new(0));
    clank.ears = Box::new(Hasty(clank.shared.clone(), Open(opened.clone())));
    clank.shared.tap();
    clank.handle(events.try_recv().unwrap());
    assert_eq!((opened.load(Ordering::Relaxed), clank.shared.view().poked), (0, Some(Poke::Look)));
}

#[test]
fn one_finger_on_a_running_robot_talks_stops_him_and_only_then_annoys_him() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, _, _) = robot(&folder, "");
    let (opened, (tell, told)) = (Arc::new(AtomicUsize::new(0)), channel());
    (clank.ears, clank.voice) = (Box::new(Open(opened.clone())), Box::new(Rant(tell)));
    let shared = clank.shared.clone();
    let running = std::thread::spawn(move || while clank.live(&events) {});
    until("a quiet robot", || !shared.asks_something.load(Ordering::Relaxed));
    shared.tap();
    until("a talk", || opened.load(Ordering::Relaxed) == 1);
    assert_eq!(shared.view().phase, Phase::Listening);
    pause(FINGER);
    shared.tap();
    assert!(shared.stop.load(Ordering::Relaxed), "the second tap no longer ends the talk");
    for _ in 0..3 {
        pause(FINGER);
        shared.tap();
        assert_eq!(shared.view().phase, Phase::Idle);
    }
    let line = told.recv_timeout(SOON).unwrap();
    until("his mouth", || shared.view().phase == Phase::Speaking);
    assert_eq!((shared.view().caption, shared.view().poked), (line, Some(Poke::Annoyed)));
    shared.tap();
    assert!(shared.stop.load(Ordering::Relaxed), "a tap did not stop his complaint at once");
    until("silence", || shared.view().phase == Phase::Idle);
    pause(FINGER);
    taps(&shared, 2);
    told.recv_timeout(SOON).unwrap();
    assert_eq!(shared.view().poked, Some(Poke::Mad));
    assert_eq!(opened.load(Ordering::Relaxed), 1, "his anger opened the microphone");
    shared.quit();
    running.join().unwrap();
}

#[test]
fn the_first_two_taps_do_what_a_touch_does() {
    let card = Card { title: "Tea".into(), text: String::new(), from: Sender::Clank };
    let states = [
        View::default(),
        View { muted: true, ..View::default() },
        View { rest: Rest::Night, ..View::default() },
        View { card: Some(card), ..View::default() },
        View { guilt: Some(Step::Weather), ..View::default() },
        View { phase: Phase::Speaking, ..View::default() },
        View { phase: Phase::Listening, ..View::default() },
        View { phase: Phase::Thinking, ..View::default() },
    ];
    for view in states {
        let after = |press: fn(&Shared)| {
            let folder = tempfile::tempdir().unwrap();
            let (clank, events, _, _) = awake(&folder);
            clank.shared.change(|now| *now = view.clone());
            [(); 2].map(|()| {
                press(&clank.shared);
                let seen = View { clock: String::new(), sending: None, ..clank.shared.view() };
                (talks(&events), clank.shared.stop.load(Ordering::Relaxed), format!("{seen:?}"))
            })
        };
        assert_eq!(after(Shared::tap), after(touch), "{view:?}");
    }
}

#[test]
fn he_takes_no_offence_when_muted_asleep_in_a_call_or_waiting_for_an_answer() {
    let calm = |name: &str, prepare: fn(&mut Robot)| {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _events, _, _) = robot(&folder, "");
        prepare(&mut clank);
        clank.note_what_he_asks();
        taps(&clank.shared, 9);
        pause(Duration::from_millis(550));
        assert_eq!((clank.shared.view().poked, clank.is_fed_up()), (None, None), "{name}");
    };
    calm("muted", |clank| clank.shared.toggle_mute());
    calm("asleep", |clank| clank.shared.change(|view| view.rest = Rest::Night));
    calm("sent to sleep", |clank| clank.shared.change(|view| view.rest = Rest::Asked));
    calm("a call", |clank| clank.shared.change(|view| view.line = Some("finance".into())));
    calm("a question on his screen", |clank| clank.shared.change(|view| view.caption = "Tea or coffee?".into()));
    calm("a turn-off question", |clank| clank.mind.asked_to_turn_off = true);
    calm("the first meeting", |clank| clank.mind.welcome = Welcome::Due);
    calm("a tour", |clank| clank.mind.touring = true);
    calm("the turn-off itself", |clank| clank.shared.press_turn_off());
    calm("a Bot that asks", |clank| {
        let id = clank.shared.bots.send("finance", "spending?").unwrap();
        clank.shared.job_changed(&id, Status::Asking("Which month?".into())).unwrap();
    });
}

#[test]
fn in_quiet_hours_only_his_face_is_angry() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, _, _) = awake(&folder);
    let hours = |count: i64| ZonedDateTime::now().checked_add(jiff::Span::new().hours(count)).unwrap().time();
    clank.quiet = Some((hours(-1), hours(1)));
    taps(&clank.shared, 9);
    pause(Duration::from_millis(550));
    assert_eq!((clank.shared.view().poked, clank.is_fed_up()), (Some(Poke::Mad), None));
    clank.quiet = None;
    assert_eq!(clank.is_fed_up(), Some(Poke::Mad));
}

#[test]
fn his_button_his_name_and_a_timer_end_his_anger_and_a_hand_does_not_count_as_a_wave() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, _, _) = awake(&folder);
    let angry = |clank: &Robot| {
        taps(&clank.shared, 9);
        assert_eq!(clank.shared.view().poked, Some(Poke::Mad));
        talks(&events);
    };
    angry(&clank);
    clank.shared.waved();
    assert_eq!(talks(&events), 0, "the poking hand was a wave");
    clank.shared.press_talk();
    assert_eq!((talks(&events), clank.shared.view().poked), (1, None));
    for event in [Event::Called, Event::Ring("Tea.".into())] {
        angry(&clank);
        clank.handle(event);
        clank.shared.clear();
        assert_eq!(clank.shared.view().poked, None);
    }
}

#[test]
fn he_swallows_his_complaint_when_muted_or_tapped_just_before_it() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, heard, _) = awake(&folder);
    taps(&clank.shared, 5);
    let event = clank.next(&events).unwrap();
    clank.shared.tap();
    clank.handle(event);
    assert!(lock(&heard).is_empty(), "a tap just before his complaint did not stop it");
    taps(&clank.shared, 8);
    clank.shared.toggle_mute();
    pause(Duration::from_millis(550));
    assert_eq!(clank.is_fed_up(), None, "he complains while he is muted");
    clank.shared.toggle_mute();
    assert_eq!(clank.is_fed_up(), Some(Poke::Mad));
}

#[test]
fn he_never_says_goodbye_with_an_angry_face() {
    let folder = tempfile::tempdir().unwrap();
    let (clank, _events, _, _) = awake(&folder);
    taps(&clank.shared, 9);
    clank.shared.press_turn_off();
    assert_eq!(clank.shared.view().poked, None);
}

#[test]
fn he_does_not_repeat_himself() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, heard, _) = awake(&folder);
    for poke in [Poke::Annoyed, Poke::Mad, Poke::Annoyed, Poke::Mad, Poke::Annoyed, Poke::Mad] {
        clank.handle(Event::Complain(poke));
    }
    let mut said = lock(&heard).clone();
    said.sort_unstable();
    said.dedup();
    assert_eq!(said.len(), 6);
}

#[test]
fn a_touch_on_another_body_never_counts_as_a_poke() {
    let folder = tempfile::tempdir().unwrap();
    let (clank, events, _, _) = awake(&folder);
    (0..9).for_each(|_| touch(&clank.shared));
    assert_eq!((talks(&events), clank.shared.view().poked), (9, None));
}
