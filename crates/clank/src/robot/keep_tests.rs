use super::tests::robot;
use super::welcome_tests::says;
use super::*;
use crate::brain::ai::{Ai, Ais, Choice};
use crate::brain::memory::Turn;
use std::sync::Mutex;

struct Offering(Arc<Mutex<usize>>);

impl Ai for Offering {
    fn model(&self) -> &str {
        "offering"
    }
    fn ask(&self, _: &str, turns: &[Turn], _: Option<&[u8]>) -> Result<String> {
        *lock(&self.0) += 1;
        let said = turns.last().map_or("", |turn| turn.content.as_str());
        let offers = said.contains("I'm a vegan");
        Ok(if offers { "[happy] Salad, then. [maybe: is a vegan]" } else { "[neutral] Fine." }.into())
    }
}

fn hears(folder: &tempfile::TempDir, lines: &[&'static str]) -> (Robot, Arc<Mutex<usize>>) {
    let (mut clank, ..) = robot(folder, "");
    let asked = Arc::default();
    let ais = vec![Choice { name: "Grok".into(), ai: Arc::new(Offering(Arc::clone(&asked))) }];
    clank.brain.ais = Ais::open(ais, folder.path().join("offering.json")).unwrap();
    clank.chat = true;
    says(&mut clank, lines);
    (clank, asked)
}

#[test]
fn a_spoken_yes_right_after_the_offer_is_heard() {
    let mut lost = Vec::new();
    for yes in ["Yes.", "Okay.", "OK.", "Yes, thank you.", "Mm-hmm."] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = hears(&folder, &["I'm a vegan", yes]);
        clank.handle(Event::Talk);
        if clank.brain.memory.facts().len() != 1 {
            lost.push(yes);
        }
    }
    assert!(lost.is_empty(), "nothing was stored after {lost:#?}");
}

#[test]
fn a_no_that_ends_the_talk_ends_the_offer_too() {
    let mut kept = Vec::new();
    for no in ["No thanks.", "Never mind."] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = hears(&folder, &["I'm a vegan", no, "Yes."]);
        clank.handle(Event::Talk);
        clank.handle(Event::Talk);
        if !clank.brain.memory.facts().is_empty() {
            kept.push(no);
        }
    }
    assert!(kept.is_empty(), "he offered, heard a no, and a later yes stored it: {kept:#?}");
}

#[test]
fn a_scrap_of_sound_without_an_offer_is_still_ignored() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, asked) = hears(&folder, &["Hello there", "Okay."]);
    clank.handle(Event::Talk);
    assert_eq!((*lock(&asked), clank.brain.memory.turns().len()), (1, 2));
}

struct Leaving;

impl Ai for Leaving {
    fn model(&self) -> &str {
        "leaving"
    }
    fn ask(&self, _: &str, turns: &[Turn], _: Option<&[u8]>) -> Result<String> {
        let said = turns.last().map_or("", |turn| turn.content.as_str());
        Ok(if said.contains("vegan") { "[happy] Bye. [maybe: is a vegan] [off]" } else { "[neutral] Fine." }.into())
    }
}

#[test]
fn an_answer_to_turning_off_is_no_yes_to_a_note() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, ..) = robot(&folder, "");
    let ais = vec![Choice { name: "Grok".into(), ai: Arc::new(Leaving) }];
    clank.brain.ais = Ais::open(ais, folder.path().join("leaving.json")).unwrap();
    clank.chat = true;
    says(&mut clank, &["Turn yourself off, I'm a vegan and I go out", "Okay."]);
    clank.handle(Event::Talk);
    let turns = clank.brain.memory.turns();
    assert!(turns.iter().any(|turn| turn.content == "Okay."), "he did not hear the answer");
    assert!(clank.brain.memory.facts().is_empty(), "{:?}", clank.brain.memory.facts());
}

#[test]
fn a_yes_to_something_he_said_since_is_no_yes_to_the_note() {
    let mut kept = Vec::new();
    for (since, event) in [
        ("a timer", Event::Ring("Time for pasta.".into())),
        ("a notice", Event::Noticed { words: "Your print is done.".into(), urgent: true }),
        ("a greeting", Event::Back(None)),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = hears(&folder, &["I'm a vegan", "Okay."]);
        clank.chat = false;
        clank.handle(Event::Talk);
        clank.handle(event);
        clank.handle(Event::Talk);
        if !clank.brain.memory.facts().is_empty() {
            kept.push(since);
        }
    }
    assert!(kept.is_empty(), "an okay to {kept:?} stored the note");
}

#[test]
fn poking_his_face_does_not_lose_an_offer_that_waits_for_a_yes() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _) = hears(&folder, &["I'm a vegan"]);
    clank.chat = false;
    clank.handle(Event::Talk);
    clank.note_what_he_asks();
    clank.shared.clear();
    (0..9).for_each(|_| clank.shared.tap());
    assert_eq!((clank.shared.view().poked, clank.brain.awaits_an_answer()), (None, true));
}
