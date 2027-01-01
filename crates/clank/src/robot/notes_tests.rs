use super::tests::{Heard, robot};
use super::*;
use crate::brain::list::Page;
use crate::sight::watch::{Sight, Witness};
use crate::state::{Card, Trick};
use std::sync::Mutex;

type Cover = Box<dyn Fn(&mut View)>;

struct Desk {
    clank: Robot,
    heard: Heard,
    _folder: tempfile::TempDir,
}

impl Desk {
    fn new(said: &'static str) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _, heard, _) = robot(&folder, said);
        let told = ["likes tea", "has a cat", "is allergic to nuts", "lives in Portland"];
        clank.brain.memory.keep_and_drop([], told.map(str::to_owned), &[], Some("Sam")).unwrap();
        clank.shared.bots.owners.guard(true);
        clank.shared.notes.show_on_his_own_screen();
        clank.shared.meet(Some("Sam"));
        Self { clank, heard, _folder: folder }
    }

    fn opened() -> Self {
        let desk = Self::new("show me your notes");
        desk.open();
        desk
    }

    fn open(&self) {
        let (memory, now) = (&self.clank.brain.memory, Instant::now());
        self.clank.shared.notes.open(memory.path(), memory.notes(), memory.notes().to_vec(), now);
    }

    fn page(&self) -> Option<Page> {
        self.clank.shared.open_notes(Instant::now())
    }

    fn sees(&self, sight: Sight) {
        self.clank.eyes.senses.saw(sight);
    }
}

#[test]
fn a_talk_opens_the_list_and_only_his_own_screen_knows() {
    let mut desk = Desk::new("show me your notes");
    assert!(desk.page().is_none());
    desk.clank.respond("show me your notes").unwrap();
    let page = desk.page().expect("the list did not open");
    assert_eq!((page.rows.len(), page.pages, page.rows[0].text.as_str()), (3, 2, "lives in Portland"));
    let view = format!("{:?}", desk.clank.shared.view());
    assert!(!view.contains("Portland") && !view.contains("likes tea"), "other screens get it too: {view}");
    assert!(desk.clank.shared.view().still, "his head turns while they read");
}

#[test]
fn it_closes_at_once_when_he_no_longer_recognizes_anyone() {
    let desk = Desk::opened();
    assert!(desk.page().is_some());
    desk.clank.shared.meet(None);
    assert!(desk.page().is_none());
    desk.clank.shared.meet(Some("Sam"));
    assert!(desk.page().is_none() && !desk.clank.shared.notes.has_numbers(Instant::now()), "it came back by itself");
}

#[test]
fn it_closes_at_once_when_a_stranger_joins() {
    let desk = Desk::opened();
    desk.sees(Sight::Stranger(false));
    assert!(desk.page().is_some());
    desk.sees(Sight::Stranger(true));
    assert!(desk.page().is_none() && !desk.clank.shared.notes.has_numbers(Instant::now()));
    desk.open();
    assert!(desk.page().is_none(), "it opened with a stranger in view");
}

#[test]
fn sleep_a_card_a_call_and_turning_off_take_the_list_away() {
    let card = Card { title: "Tea".into(), text: String::new(), from: Sender::Clank };
    let covers: [Cover; 5] = [
        Box::new(|view| view.rest = Rest::Asked),
        Box::new(move |view| view.card = Some(card.clone())),
        Box::new(|view| view.line = Some("inbox".into())),
        Box::new(|view| view.trick = Some(Trick::Pong)),
        Box::new(|view| view.photo = tiny_skia::Pixmap::new(1, 1).map(Arc::new)),
    ];
    for (at, cover) in covers.iter().enumerate() {
        let desk = Desk::opened();
        desk.clank.shared.change(|view| cover(view));
        assert!(desk.page().is_none() && !desk.clank.shared.notes.is_open(), "{at}");
    }
    let desk = Desk::opened();
    desk.clank.shared.press_turn_off();
    assert!(desk.page().is_none());
}

#[test]
fn he_keeps_watching_while_the_list_is_open_and_closes_it_when_he_is_muted() {
    for (follow, notice) in [(true, false), (false, true)] {
        let mut desk = Desk::opened();
        (desk.clank.follow, desk.clank.notice) = (follow, notice);
        desk.clank.watch(false);
        assert!(desk.clank.shared.view().watching && desk.page().is_some());
        desk.clank.shared.toggle_mute();
        desk.clank.watch(false);
        assert!(!desk.clank.shared.view().watching && desk.page().is_none());
        desk.clank.shared.toggle_mute();
        desk.clank.watch(false);
        assert_eq!(desk.clank.shared.view().watching, notice, "the camera stayed on for a closed list");
    }
}

struct Joins(Heard, Arc<dyn Fn() + Send + Sync>);

impl Voice for Joins {
    fn say(
        &mut self,
        spoken: &str,
        _: f32,
        stop: &std::sync::atomic::AtomicBool,
        _: &Arc<crate::audio::sound::Meter>,
    ) -> Result<()> {
        (self.1)();
        lock(&self.0).push(format!("{} {spoken}", if stop.load(Ordering::Relaxed) { "cut:" } else { "whole:" }));
        Ok(())
    }
}

#[test]
fn he_stops_telling_his_notes_when_a_stranger_joins_but_not_the_weather() {
    for (said, cut) in [("what do you remember", true), ("hello", false)] {
        let mut desk = Desk::new(said);
        let (senses, heard) = (desk.clank.eyes.senses.clone(), Arc::new(Mutex::default()));
        let joins = Arc::new(move || senses.saw(Sight::Stranger(true)));
        desk.clank.voice = Box::new(Joins(Arc::clone(&heard), joins));
        desk.clank.respond(said).unwrap();
        assert_eq!(lock(&heard)[0].starts_with("cut:"), cut, "{said}");
        assert_eq!(desk.clank.shared.view().caption.is_empty(), cut, "{said}");
    }
}

#[test]
fn a_forgotten_note_stays_forgotten_in_the_next_talk() {
    let mut desk = Desk::opened();
    let (notes, now) = (&desk.clank.shared.notes, Instant::now());
    notes.pick(&desk.clank.brain.memory.notes()[0].clone(), now);
    desk.clank.shared.forget_the_note(now);
    desk.clank.handle(Event::Talk);
    assert!(!desk.clank.brain.memory.facts().contains(&"likes tea".to_owned()));
    assert!(!lock(&desk.heard).is_empty());
}

#[test]
fn stop_puts_the_list_away() {
    let mut desk = Desk::new("never mind");
    desk.open();
    desk.clank.handle(Event::Called);
    assert!(desk.page().is_none());
}

#[test]
fn a_stranger_cuts_short_only_the_words_that_tell_notes() {
    for (phase, asks) in [(Phase::Listening, false), (Phase::Speaking, false), (Phase::Speaking, true)] {
        let mut desk = Desk::new("what do you remember");
        desk.clank.respond("what do you remember").unwrap();
        desk.clank.shared.rest();
        drop(desk.clank.shared.begin(phase));
        if asks {
            desk.clank.shared.notes.ask_aloud(&desk.clank.brain.memory.notes()[0].clone(), Instant::now());
        }
        desk.sees(Sight::Stranger(true));
        assert_eq!(desk.clank.shared.phase() == Phase::Idle, asks, "{phase:?}");
    }
}

#[test]
fn a_trick_ends_the_question_about_the_list() {
    for trick in [Trick::Pong, Trick::Toss] {
        let mut desk = Desk::new("yes");
        desk.clank.respond("What do you remember?").unwrap();
        assert!(desk.clank.brain.awaits_an_answer());
        desk.clank.perform(trick, "play Pong").unwrap();
        assert!(!desk.clank.brain.awaits_an_answer(), "{trick:?}");
        desk.clank.respond("Yes.").unwrap();
        assert!(!desk.clank.shared.notes.is_open(), "{trick:?}");
    }
}
