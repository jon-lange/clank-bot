use super::*;
use crate::brain::memory::Memory;
use crate::robot::Event;
use crate::robot::tests::robot;
use crate::state::{Card, Phase, Rest, Sender};
use std::sync::Arc;
use std::sync::mpsc::Receiver;

const TURN_OFF: Option<(f32, f32)> = Some((360.0, 240.0));
const CANCEL: Option<(f32, f32)> = Some((360.0, 460.0));
const BESIDE: Option<(f32, f32)> = Some((360.0, 60.0));

struct Desk {
    panel: Panel,
    robot: Arc<Shared>,
    events: Receiver<Event>,
    now: Instant,
    _folder: tempfile::TempDir,
}

impl Desk {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let (clank, events, _, _) = robot(&folder, "");
        Self { panel: Panel::default(), robot: clank.shared, events, now: Instant::now(), _folder: folder }
    }

    fn step(&mut self, down: bool, at: Option<(f32, f32)>) -> bool {
        self.panel.step(&self.robot, down, at, self.now)
    }

    fn wait(&mut self, millis: u64, down: bool, at: Option<(f32, f32)>) {
        for _ in 0..millis / 30 {
            self.now += Duration::from_millis(30);
            self.step(down, at);
        }
    }

    fn press(&mut self, millis: u64, at: Option<(f32, f32)>) {
        self.step(true, at);
        self.wait(millis, true, at);
        self.step(false, None);
    }

    fn opened() -> Self {
        let mut desk = Self::new();
        desk.press(2100, TURN_OFF);
        assert!(desk.panel.is_open(), "a long press opened nothing");
        desk
    }

    fn asked(&self) -> Vec<&'static str> {
        let name = |event: Event| match event {
            Event::Talk => "talk",
            Event::Quit => "off",
            _ => "other",
        };
        self.events.try_iter().map(name).collect()
    }
}

#[test]
fn a_short_tap_still_talks_once_and_shows_at_once_that_he_felt_it() {
    for (millis, at) in [(0, TURN_OFF), (120, CANCEL), (900, None)] {
        let mut desk = Desk::new();
        assert!(desk.step(true, at), "his eye does not feel the finger at once");
        desk.wait(millis, true, at);
        desk.step(false, None);
        assert!(!desk.panel.is_open());
        assert_eq!(desk.asked(), ["talk"], "{millis}");
    }
}

#[test]
fn taps_without_end_talk_twice_at_most_and_a_hold_still_opens_the_panel() {
    let mut desk = Desk::new();
    desk.robot.expects_nothing();
    for _ in 0..30 {
        desk.robot.finger_rests();
        desk.press(60, TURN_OFF);
    }
    let asked = desk.asked();
    assert_eq!(asked.iter().filter(|what| **what == "talk").count(), 2, "{asked:?}");
    desk.press(2100, TURN_OFF);
    assert!(desk.panel.is_open(), "an angry Clank can't be turned off");
}

#[test]
fn a_short_tap_still_puts_a_card_away_first() {
    let mut desk = Desk::new();
    let card = Card { title: "Tea".into(), text: "Ready.".into(), from: Sender::Bot };
    desk.robot.change(|view| view.card = Some(card));
    desk.press(120, None);
    assert!(desk.robot.view().card.is_none() && desk.asked().is_empty());
}

#[test]
fn a_long_press_opens_the_panel_before_the_finger_lifts_and_lifting_it_does_nothing() {
    let mut desk = Desk::new();
    desk.step(true, TURN_OFF);
    desk.wait(1800, true, TURN_OFF);
    assert!(!desk.panel.is_open(), "it opened too early");
    desk.wait(300, true, TURN_OFF);
    assert!(desk.panel.is_open(), "it did not open");
    desk.wait(1500, true, TURN_OFF);
    desk.step(false, TURN_OFF);
    desk.wait(300, false, None);
    assert!(desk.panel.is_open() && desk.asked().is_empty() && !desk.robot.goes_off());
}

#[test]
fn wiping_or_stroking_his_screen_is_a_touch_and_never_opens_the_panel() {
    let mut desk = Desk::new();
    desk.step(true, TURN_OFF);
    for stroke in 0..20 {
        desk.wait(150, true, if stroke % 2 == 0 { CANCEL } else { TURN_OFF });
    }
    desk.step(false, None);
    assert!(!desk.panel.is_open(), "a cloth opened it");
    assert_eq!(desk.asked(), ["talk"]);
    desk.step(true, TURN_OFF);
    desk.wait(2100, true, Some((385.0, 262.0)));
    assert!(desk.panel.is_open(), "a finger that rolls a little opened nothing");
}

#[test]
fn it_opens_while_he_sleeps_talks_or_is_muted() {
    let states = [
        View { rest: Rest::Night, ..View::default() },
        View { phase: Phase::Speaking, ..View::default() },
        View { muted: true, ..View::default() },
    ];
    for view in states {
        let mut desk = Desk::new();
        desk.robot.change(|now| *now = view);
        desk.press(2100, None);
        assert!(desk.panel.is_open());
        desk.press(90, TURN_OFF);
        assert!(desk.robot.goes_off());
    }
}

#[test]
fn cancel_closes_the_panel_and_changes_nothing() {
    let mut desk = Desk::opened();
    desk.press(90, CANCEL);
    assert!(!desk.panel.is_open() && desk.asked().is_empty() && !desk.robot.goes_off());
    desk.press(90, None);
    assert_eq!(desk.asked(), ["talk"]);
}

#[test]
fn turn_off_asks_exactly_once_however_often_it_is_pressed() {
    let mut desk = Desk::opened();
    desk.press(90, TURN_OFF);
    assert!(!desk.panel.is_open() && desk.robot.goes_off());
    (0..5).for_each(|_| desk.press(90, TURN_OFF));
    desk.press(2100, TURN_OFF);
    assert!(!desk.panel.is_open(), "the panel covers his goodbye");
    desk.press(90, TURN_OFF);
    assert_eq!(desk.asked(), ["off"]);
}

#[test]
fn a_finger_beside_the_buttons_or_sliding_off_one_presses_nothing() {
    let mut desk = Desk::opened();
    desk.press(90, BESIDE);
    desk.press(90, None);
    desk.step(true, TURN_OFF);
    desk.wait(90, true, CANCEL);
    desk.wait(90, true, TURN_OFF);
    desk.step(false, TURN_OFF);
    assert!(desk.panel.is_open() && desk.asked().is_empty() && !desk.robot.goes_off());
}

#[test]
fn it_goes_away_by_itself_after_ten_seconds() {
    let mut desk = Desk::opened();
    desk.wait(9000, false, None);
    assert!(desk.panel.is_open());
    desk.wait(1200, false, None);
    assert!(!desk.panel.is_open(), "it stayed");
    let mut desk = Desk::opened();
    desk.press(11_000, TURN_OFF);
    assert!(!desk.panel.is_open() && desk.asked().is_empty(), "a finger that rests on the button turned him off");
}

fn drawn(view: &View, own_pi: bool) -> Vec<u32> {
    let mut canvas = Canvas::new(SCREEN, 1.0).unwrap();
    Panel::default().draw(&mut canvas, view, own_pi);
    canvas.pixels().collect()
}

#[test]
fn the_buttons_are_as_large_as_they_look_and_the_camera_sign_stays() {
    let quiet = drawn(&View::default(), true);
    for (choice, color) in [(Choice::TurnOff, 0x00e2_7048), (Choice::Cancel, 0x0034_3539)] {
        let rows: Vec<_> = (0..720).filter(|y| quiet[y * 720 + 100] == color).collect();
        assert!(rows.len() >= 180, "{choice:?} is {} pixels tall", rows.len());
        assert!(rows.iter().all(|y| Choice::at((100.0, *y as f32)) == Some(choice)));
    }
    let watched = drawn(&View { watching: true, ..View::default() }, true);
    assert!(watched.iter().filter(|pixel| **pixel == 0x00e6_463c).count() > 200, "the camera sign is gone");
    assert!(watched[..590 * 720] == quiet[..590 * 720], "the sign covers a button");
    assert!(drawn(&View::default(), false) != quiet, "on a computer it does not say that the computer stays on");
}

const ROW: Option<(f32, f32)> = Some((300.0, 180.0));
const OLDER: Option<(f32, f32)> = Some((600.0, 560.0));
const CLOSE: Option<(f32, f32)> = Some((600.0, 60.0));
const KEEP: Option<(f32, f32)> = Some((200.0, 560.0));
const FORGET: Option<(f32, f32)> = Some((520.0, 560.0));

impl Desk {
    fn with_notes() -> Self {
        let mut desk = Self::new();
        let path = desk._folder.path().join("memory.json");
        let mut memory = Memory::open(path.clone()).unwrap();
        memory.keep([], ["tea", "jam", "rum", "cat"].map(str::to_owned)).unwrap();
        desk.robot.notes.open(&path, memory.notes(), memory.notes().to_vec(), desk.now);
        desk.wait(600, false, None);
        desk
    }

    fn left(&self) -> Vec<String> {
        Memory::open(self._folder.path().join("memory.json")).unwrap().facts()
    }

    fn picked(&self) -> Option<String> {
        self.panel.notes().and_then(|page| page.picked.as_ref()).map(|note| note.text.clone())
    }
}

#[test]
fn a_tap_on_a_note_asks_once_and_then_forgets_it() {
    let mut desk = Desk::with_notes();
    desk.press(90, ROW);
    desk.wait(600, false, None);
    assert_eq!((desk.picked().as_deref(), desk.left().len()), (Some("tea"), 4));
    desk.press(90, KEEP);
    desk.wait(600, false, None);
    assert_eq!((desk.picked(), desk.left().len()), (None, 4));
    desk.press(90, ROW);
    desk.wait(600, false, None);
    desk.press(90, FORGET);
    desk.wait(600, false, None);
    assert_eq!((desk.picked(), desk.left()), (None, vec!["jam".to_owned(), "rum".into(), "cat".into()]));
    assert!(desk.robot.notes.is_open());
}

#[test]
fn touching_the_list_is_not_poking_his_face_and_starts_no_talk() {
    let mut desk = Desk::with_notes();
    desk.robot.expects_nothing();
    for _ in 0..6 {
        assert!(!desk.step(true, BESIDE), "his hidden eye felt it");
        desk.step(false, BESIDE);
        desk.wait(150, false, None);
    }
    desk.press(90, OLDER);
    assert!(desk.asked().is_empty() && desk.robot.view().poked.is_none());
    assert!(desk.robot.notes.is_open());
    desk.press(90, CLOSE);
    desk.wait(60, false, None);
    assert!(desk.panel.notes().is_none() && desk.asked().is_empty());
    desk.press(90, ROW);
    assert_eq!(desk.asked(), ["talk"]);
}

#[test]
fn a_second_tap_in_a_hurry_never_forgets_a_note() {
    let mut desk = Desk::with_notes();
    desk.press(60, ROW);
    desk.wait(90, false, None);
    desk.press(60, FORGET);
    desk.wait(600, false, None);
    assert!(desk.left().len() == 4 && desk.picked().is_some());
}

#[test]
fn pages_turn_as_fast_as_a_finger_taps() {
    let mut desk = Desk::with_notes();
    desk.press(60, OLDER);
    desk.wait(60, false, None);
    desk.press(60, Some((120.0, 560.0)));
    desk.wait(60, false, None);
    assert_eq!(desk.panel.notes().map(|page| page.at), Some(0), "the second tap was ignored");
}

#[test]
fn a_finger_that_slides_off_or_was_down_before_the_list_came_does_nothing() {
    let mut desk = Desk::with_notes();
    desk.step(true, ROW);
    desk.wait(90, true, OLDER);
    desk.step(false, ROW);
    assert!(desk.picked().is_none());
    desk.robot.notes.close(desk.now);
    desk.wait(600, false, None);
    desk.step(true, ROW);
    let path = desk._folder.path().join("memory.json");
    let memory = Memory::open(path.clone()).unwrap();
    desk.robot.notes.open(&path, memory.notes(), memory.notes().to_vec(), desk.now);
    desk.wait(90, true, ROW);
    desk.step(false, ROW);
    desk.wait(60, false, None);
    assert!(desk.picked().is_none() && desk.asked().is_empty());
}

#[test]
fn he_can_be_turned_off_over_an_open_list() {
    let mut desk = Desk::with_notes();
    desk.press(2100, ROW);
    assert!(desk.panel.is_open() && desk.picked().is_none());
}
