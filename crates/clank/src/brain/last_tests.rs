use super::keep_tests::kept;
use super::tests::{brain, no_photo};
use super::*;
use crate::bots::tests::bots;
use crate::brain::memory::MOST_FACTS;
use crate::lock;

const MAYBE: &str = "[happy] Salad. [maybe: is a vegan]";
const HM: &str = "[neutral] Hm.";

#[test]
fn a_story_or_a_refusal_with_remember_in_it_is_no_order() {
    let mut stored = Vec::new();
    for said in [
        "I get to the steak house and then remember that I'm a vegan.",
        "I sit down, order a steak, then remember that I'm a vegan.",
        "I'm a vegan and never forget it.",
        "I'm a vegan and note everything I eat.",
        "There's no need for you to remember that I'm a vegan.",
        "It would be silly for you to remember that I'm a vegan.",
        "Under no circumstances are you to remember that I'm a vegan.",
        "Nobody asked you to remember that I'm a vegan.",
        "It is wrong of you to remember that I'm a vegan.",
        "Some day I'll want you to remember that I'm a vegan.",
        "I'm a vegan but you don't have to sit there and remember that.",
        "Remember nothing about me being a vegan.",
        "Remember the year I was a vegan.",
        "The sign reads: remember, you are a vegan.",
        "My wife goes, remember you are a vegan.",
        "On Mondays I shop and remember that I'm a vegan.",
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, &[MAYBE]);
        clank.answer(said, no_photo).unwrap();
        if !kept(&clank).is_empty() {
            stored.push(said);
        }
    }
    assert!(stored.is_empty(), "stored without a yes: {stored:#?}");
}

#[test]
fn an_order_after_a_remark_is_still_an_order() {
    let mut lost = Vec::new();
    for said in [
        "I'm a vegan and please remember that.",
        "I'm a vegan, so remember that.",
        "I'm a vegan and remember that.",
        "I'm a vegan and I want you to remember that.",
        "Turn it down and remember that I'm a vegan.",
        "I really need you to remember that I'm a vegan.",
        "It's important for you to remember that I'm a vegan.",
        "I'm telling you to remember that I'm a vegan.",
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, &[MAYBE]);
        clank.answer(said, no_photo).unwrap();
        if kept(&clank).is_empty() {
            lost.push(said);
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn a_full_memory_stays_full_when_a_job_is_asked_about_too() {
    let folder = tempfile::tempdir().unwrap();
    let raw = "[happy] Salad. [maybe: is a vegan] [bot: finance | order the usual lunch]";
    let (mut clank, _) = brain(&folder, &[raw, HM]);
    let (staff, web) = bots(&folder, "https://example.test");
    clank.bots = Arc::new(staff);
    clank.memory.keep([], (0..MOST_FACTS).map(|number| format!("Trivia number {number}"))).unwrap();
    let before = kept(&clank);
    let told = clank.answer("I'm a vegan", no_photo).unwrap().text;
    assert!(told.contains("My memory is full.") && !told.contains("Want me to"), "{told}");
    clank.answer("Yes.", no_photo).unwrap();
    assert_eq!((clank.memory.notes().len(), lock(&web.1).len()), (MOST_FACTS, 1));
    assert_eq!(kept(&clank), before);
}

#[test]
fn every_way_he_says_he_will_remember_has_an_offer_behind_it() {
    let mut empty = Vec::new();
    for raw in [
        "[smug] Duly noted.",
        "[happy] I'll never forget that.",
        "[happy] I shall remember that.",
        "[happy] I'll make a mental note.",
        "[happy] Committed to memory.",
        "[happy] I will certainly remember that.",
        "[happy] I'm going to remember that.",
        "[happy] I've saved that.",
        "[happy] I've written that down.",
        "[happy] I'll store that.",
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, &[raw]);
        clank.answer("I'm a vegan", no_photo).unwrap();
        clank.answer("Yes.", no_photo).ok();
        if kept(&clank) != ["I'm a vegan"] {
            empty.push(raw);
        }
    }
    assert!(empty.is_empty(), "he promised and kept nothing: {empty:#?}");
}
