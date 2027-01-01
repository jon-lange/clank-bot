use super::super::tests::{Heard, noticing};
use super::super::{Event, Receiver, Robot, Shared};
use crate::audio::ears::Ears;
use crate::audio::sound::Meter;
use crate::brain::ai::{Ai, Ais, Choice};
use crate::brain::memory::Turn;
use crate::lock;
use crate::sight::watch::{Sight, Witness};
use crate::state::{Phase, Rest};
use anyhow::Result;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const TOUCH_ONLY: usize = usize::MAX;

type Act = fn(&Shared);
type Asked = Arc<Mutex<Vec<bool>>>;

const VEGAN: &str = "I'm vegan.";
const QUESTION: &str = "Want me to remember this: \"I'm vegan\"?";

struct Listener {
    lines: VecDeque<&'static str>,
    shared: Arc<Shared>,
    in_the_silence: Act,
    voices: usize,
    may_listen: bool,
}

impl Ears for Listener {
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn hears_name(&mut self) -> Result<bool> {
        Ok(false)
    }
    fn rest(&mut self) {}
    fn talk_ends(&mut self) {
        self.may_listen &= self.voices != TOUCH_ONLY;
    }
    fn may_listen(&self) -> bool {
        self.may_listen
    }
    fn room_is_quiet(&mut self) -> bool {
        self.voices = self.voices.saturating_sub(1);
        self.voices == 0
    }
    fn record(&mut self, _: f32, _: &AtomicBool, _: &Meter) -> Result<Vec<f32>> {
        if self.lines.is_empty() {
            (self.in_the_silence)(&self.shared);
            return Ok(Vec::new());
        }
        Ok(vec![0.1; 16000])
    }
    fn transcribe(&mut self, _: &[f32]) -> Result<String> {
        Ok(self.lines.pop_front().unwrap_or_default().into())
    }
}

struct Looking(Asked);

impl Ai for Looking {
    fn model(&self) -> &str {
        "looking"
    }
    fn ask(&self, system: &str, turns: &[Turn], _: Option<&[u8]>) -> Result<String> {
        let looks_back = system.starts_with("You keep a short list of notes");
        lock(&self.0).push(looks_back);
        let said = turns.last().map_or("", |turn| turn.content.as_str());
        Ok(match said {
            _ if looks_back => "1",
            "Good night." => "[sleepy] Good night. [sleep]",
            _ => "[neutral] Fine.",
        }
        .into())
    }
}

struct Room {
    clank: Robot,
    events: Receiver<Event>,
    heard: Heard,
    asked: Asked,
    _folder: tempfile::TempDir,
}

fn room(lines: &[&'static str], in_the_silence: Act) -> Room {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, heard, _) = noticing(&folder, "");
    let asked = Asked::default();
    let ais = vec![Choice { name: "Grok".into(), ai: Arc::new(Looking(asked.clone())) }];
    clank.brain.ais = Ais::open(ais, folder.path().join("looking.json")).unwrap();
    clank.chat = true;
    clank.shared.bots.owners.guard(true);
    clank.shared.meet(Some("Sam"));
    let mut room = Room { clank, events, heard, asked, _folder: folder };
    room.hears(lines, in_the_silence);
    room
}

impl Room {
    fn hears(&mut self, lines: &[&'static str], in_the_silence: Act) {
        self.hears_beside(lines, in_the_silence, 0);
    }

    fn hears_beside(&mut self, lines: &[&'static str], in_the_silence: Act, voices: usize) {
        let (lines, shared) = (lines.iter().copied().collect(), self.clank.shared.clone());
        self.clank.ears = Box::new(Listener { lines, shared, in_the_silence, voices, may_listen: true });
    }

    fn shows_a_face(&self) {
        self.clank.eyes.senses.saw(Sight::Face(Some((0.0, 0.0))));
    }

    fn looked_back(&self) -> bool {
        self.clank.brain.is_looking_back() || lock(&self.asked).contains(&true)
    }

    fn next_is_the_question(&mut self) {
        assert!(self.looked_back(), "he did not look back");
        self.shows_a_face();
        let event = self.clank.next(&self.events).unwrap();
        assert!(matches!(event, Event::LookBack));
        self.clank.handle(event);
    }

    fn last_heard(&self) -> String {
        lock(&self.heard).last().cloned().unwrap_or_default()
    }
}

#[test]
fn when_the_talk_has_ended_he_asks_and_listens_once_more() {
    for end in [&[VEGAN][..], &[VEGAN, "Thanks."], &[VEGAN, "That's all."], &[VEGAN, "Okay."]] {
        let mut room = room(end, |_| {});
        room.clank.handle(Event::Talk);
        assert_eq!((room.last_heard().as_str(), room.clank.shared.phase()), ("Fine.", Phase::Idle));
        room.hears(&["Yes."], |_| {});
        room.next_is_the_question();
        assert_eq!(lock(&room.heard)[1..], [QUESTION, "Got it."], "after {end:?}");
        assert_eq!(room.clank.brain.memory.facts(), ["I'm vegan"]);
        assert!(!room.clank.brain.is_looking_back(), "he looked back twice");
    }
}

#[test]
fn silence_after_his_question_keeps_nothing_even_if_a_later_talk_begins_with_yes() {
    let mut room = room(&[VEGAN], |_| {});
    room.clank.handle(Event::Talk);
    room.next_is_the_question();
    assert_eq!(room.last_heard(), QUESTION);
    room.hears(&["Yes."], |_| {});
    room.clank.handle(Event::Talk);
    assert!(room.clank.brain.memory.facts().is_empty());
}

#[test]
fn he_does_not_look_back_when_he_was_stopped_muted_sent_to_sleep_or_left_alone() {
    let ends: [(&str, &[&'static str], Act); 7] = [
        ("a palm or a touch", &[VEGAN], |shared| shared.hushed()),
        ("a button", &[VEGAN], |shared| shared.press_talk()),
        ("stop", &[VEGAN, "Stop."], |_| {}),
        ("never mind", &[VEGAN, "Never mind."], |_| {}),
        ("mute", &[VEGAN], |shared| shared.toggle_mute()),
        ("sleep", &[VEGAN, "Good night."], |_| {}),
        ("leaving", &[VEGAN], |shared| shared.meet(None)),
    ];
    let mut wrong = Vec::new();
    for (end, lines, in_the_silence) in ends {
        let mut room = room(lines, in_the_silence);
        room.clank.handle(Event::Talk);
        if room.looked_back() {
            wrong.push(end);
        }
    }
    assert!(wrong.is_empty(), "he looked back after {wrong:?}");
}

#[test]
fn a_talk_of_commands_sends_nothing_more() {
    let mut room = room(&["What time is it?", "Set a timer for ten minutes."], |_| {});
    room.clank.handle(Event::Talk);
    assert_eq!((room.looked_back(), lock(&room.asked).len()), (false, 2));
}

#[test]
fn the_next_touch_wins_over_his_question() {
    let mut room = room(&[VEGAN], |_| {});
    room.clank.handle(Event::Talk);
    assert!(room.looked_back());
    room.clank.shared.press_talk();
    let event = room.clank.next(&room.events).unwrap();
    assert!(matches!(event, Event::Talk));
    room.hears(&["What time is it?"], |_| {});
    room.clank.handle(event);
    assert!(!room.clank.brain.is_looking_back());
    assert_eq!(*lock(&room.heard), ["Fine.", "Fine."]);
}

#[test]
fn a_touch_while_he_asks_ends_the_question() {
    struct Touched(Heard, Arc<Shared>);
    impl crate::audio::voice::Voice for Touched {
        fn say(&mut self, spoken: &str, _: f32, _: &AtomicBool, _: &Arc<Meter>) -> Result<()> {
            lock(&self.0).push(spoken.into());
            self.1.press_talk();
            Ok(())
        }
    }
    let mut room = room(&[VEGAN], |_| {});
    room.clank.handle(Event::Talk);
    room.clank.voice = Box::new(Touched(room.heard.clone(), room.clank.shared.clone()));
    room.hears(&["Yes."], |_| {});
    room.next_is_the_question();
    assert!(room.clank.shared.stop.load(Ordering::Relaxed));
    assert!(room.clank.brain.memory.facts().is_empty() && !room.clank.brain.agrees_to_the_offer("Yes."));
}

#[test]
fn without_a_talk_that_goes_on_he_never_asks() {
    let mut room = room(&[VEGAN], |_| {});
    room.clank.chat = false;
    room.clank.handle(Event::Talk);
    assert!(!room.looked_back());
}

#[test]
fn a_camera_that_is_on_only_during_talks_stays_on_until_he_has_asked() {
    let mut room = room(&[VEGAN], |_| {});
    (room.clank.notice, room.clank.follow) = (false, true);
    room.clank.handle(Event::Talk);
    room.next_is_the_question();
    assert_eq!((room.last_heard().as_str(), room.clank.shared.view().watching), (QUESTION, false));
}

#[test]
fn muted_or_asleep_while_he_looks_back_he_lets_it_go() {
    for (state, change) in [
        ("a palm", (|shared| shared.hushed()) as Act),
        ("muted", |shared| shared.toggle_mute()),
        ("asleep", |shared| shared.change(|view| view.rest = Rest::Night)),
        ("in a call", |shared| shared.change(|view| view.line = Some("finance".into()))),
    ] {
        let mut room = room(&[VEGAN], |_| {});
        room.clank.handle(Event::Talk);
        while !room.clank.brain.has_found_something() {
            assert!(room.looked_back(), "he did not look back");
        }
        change(&room.clank.shared);
        room.clank.handle(Event::LookBack);
        assert_eq!((room.last_heard().as_str(), room.clank.brain.is_looking_back()), ("Fine.", false), "{state}");
    }
}

#[test]
fn a_palm_a_touch_or_mute_while_he_looks_back_ends_it() {
    let mut wrong = Vec::new();
    for (act, change) in [
        ("a palm", (|shared| shared.hushed()) as Act),
        ("a touch that puts a photo away", |shared| {
            shared.change(|view| view.photo = tiny_skia::Pixmap::new(1, 1).map(Arc::new));
            shared.touch();
        }),
        ("mute, then the microphone on again", |shared| {
            shared.toggle_mute();
            shared.toggle_mute();
        }),
    ] {
        let mut room = room(&[VEGAN], |_| {});
        room.clank.handle(Event::Talk);
        assert!(room.looked_back(), "he did not look back");
        change(&room.clank.shared);
        while !room.clank.has_something_to_ask() && room.clank.brain.is_looking_back() {
            std::thread::yield_now();
        }
        if room.clank.brain.is_looking_back() {
            wrong.push(act);
        }
    }
    assert!(wrong.is_empty(), "he still asked after {wrong:?}");
}

#[test]
fn told_to_leave_someone_alone_he_does_not_ask() {
    let mut wrong = Vec::new();
    for end in [
        "Leave me alone.",
        "Shut up.",
        "Go away.",
        "Be quiet now.",
        "Stop talking.",
        "Stop it.",
        "That's enough.",
        "Enough.",
        "Don't ask me anything.",
        "Not now.",
        "Quiet.",
        "Stop, please.",
        "Okay, stop.",
        "I'm going to bed.",
    ] {
        let mut room = room(&[VEGAN, end], |_| {});
        room.clank.handle(Event::Talk);
        if room.looked_back() {
            wrong.push(end);
        }
    }
    assert!(wrong.is_empty(), "he looked back after {wrong:?}");
}

#[test]
fn while_somebody_speaks_he_holds_his_question_and_asks_once_it_is_quiet() {
    let mut room = room(&[], |_| {});
    room.hears_beside(&[VEGAN], |_| {}, 50);
    room.clank.wake = true;
    room.clank.handle(Event::Talk);
    while !room.clank.brain.has_found_something() {
        assert!(room.looked_back(), "he did not look back");
    }
    room.shows_a_face();
    assert!((0..49).all(|_| !room.clank.has_something_to_ask()), "he spoke over somebody");
    room.next_is_the_question();
    assert_eq!(room.last_heard(), QUESTION);
}

#[test]
fn a_robot_that_listens_only_after_a_touch_does_not_look_back() {
    let mut room = room(&[], |_| {});
    room.hears_beside(&[VEGAN], |_| {}, TOUCH_ONLY);
    room.clank.handle(Event::Talk);
    assert!(!room.looked_back());
}

#[test]
fn angry_from_pokes_he_asks_nothing() {
    let mut room = room(&[VEGAN], |_| {});
    room.clank.handle(Event::Talk);
    assert!(room.looked_back());
    for _ in 0..8 {
        room.clank.shared.finger_rests();
        lock(&room.clank.shared.pokes).tap(Instant::now(), false);
    }
    while !room.clank.has_something_to_ask() && room.clank.brain.is_looking_back() {
        std::thread::yield_now();
    }
    assert!(!room.clank.brain.is_looking_back());
}

#[test]
fn a_palm_in_the_instant_the_talk_ends_ends_the_look_back_too() {
    let mut room = room(&[VEGAN], |_| {});
    room.clank.brain.answer(VEGAN, || anyhow::bail!("no photo")).unwrap();
    room.clank.pause().unwrap();
    room.clank.shared.hushed();
    room.clank.end_the_talk();
    assert!(!room.looked_back());
}

#[test]
fn he_asks_only_while_he_sees_somebody() {
    let mut room = room(&[VEGAN], |_| {});
    room.clank.handle(Event::Talk);
    while !room.clank.brain.has_found_something() {
        assert!(room.looked_back(), "he did not look back");
    }
    assert!(!room.clank.has_something_to_ask(), "he asked an empty chair");
    room.shows_a_face();
    assert!(room.clank.has_something_to_ask());
}
