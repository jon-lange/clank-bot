use super::keep_tests::kept;
use super::tests::{Calls, brain, no_photo};
use super::*;
use crate::brain::memory::MOST_FACTS;
use crate::lock;

const HM: &str = "[neutral] Hm.";
const PEANUTS: &str = "[happy] Noted. [remember: loves peanuts]";
const ALLERGIC: &str = "[happy] Noted. [remember: is allergic to peanuts]";
const GIN: &str = "[happy] Noted. [remember: the gin is upstairs]";
const KEEP_GIN: &str = "Remember that the gin is upstairs";

fn sees(clank: &mut Brain, name: Option<&str>) {
    clank.bots.owners.guard(true);
    clank.bots.owners.meet(name);
    clank.sees = format!("You see {} in front of you.", name.unwrap_or("nobody"));
}

fn tells(clank: &mut Brain, name: &str, said: &str) -> String {
    sees(clank, Some(name));
    clank.answer(said, no_photo).unwrap().text
}

fn notes_sent(calls: &Calls, about: &str) -> Vec<String> {
    let system = lock(calls).last().unwrap().0.clone();
    system.lines().filter(|line| line.starts_with("- ") && line.contains(about)).map(str::to_owned).collect()
}

fn has_the_day(line: &str, day: &ZonedDateTime) -> bool {
    let year = day.year().to_string();
    line.contains(&year) && line.replace(&year, "").contains(&day.day().to_string())
}

fn a_talk_with_two() -> (tempfile::TempDir, Brain, Calls) {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, calls) = brain(&folder, &[PEANUTS, ALLERGIC, HM]);
    tells(&mut clank, "Kim", "Remember that I love peanuts");
    tells(&mut clank, "Sam", "Remember that I'm allergic to peanuts");
    tells(&mut clank, "Kim", "What snack do you suggest?");
    (folder, clank, calls)
}

#[test]
fn a_note_is_told_with_the_name_of_who_said_it() {
    let (_folder, _clank, calls) = a_talk_with_two();
    let (kim, sam) = (notes_sent(&calls, "loves peanuts"), notes_sent(&calls, "allergic to peanuts"));
    assert_eq!((kim.len(), sam.len()), (1, 1));
    assert!(kim[0].contains("Kim") && !kim[0].contains("Sam"), "whose note is this? {}", kim[0]);
    assert!(sam[0].contains("Sam") && !sam[0].contains("Kim"), "whose note is this? {}", sam[0]);
}

#[test]
fn notes_of_several_people_are_not_called_notes_about_this_person() {
    let (_folder, _clank, calls) = a_talk_with_two();
    let system = lock(&calls).last().unwrap().0.clone();
    assert!(!system.contains("about this person"), "Kim is told Sam's allergy as her own");
    assert!(system.contains("same person"), "one person's note cancels another's");
}

#[test]
fn a_note_is_told_with_its_day_and_both_survive_a_restart() {
    let day = ZonedDateTime::now();
    let (folder, clank, calls) = a_talk_with_two();
    let before = notes_sent(&calls, "peanuts");
    drop(clank);
    let (mut clank, calls) = brain(&folder, &[HM]);
    tells(&mut clank, "Kim", "What snack do you suggest?");
    let after = notes_sent(&calls, "peanuts");
    assert_eq!((before.len(), &before), (2, &after));
    assert!(after.iter().all(|line| has_the_day(line, &day)), "from which day are these? {after:#?}");
}

#[test]
fn two_people_can_say_the_same_about_themselves() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, calls) = brain(&folder, &[PEANUTS, PEANUTS, HM]);
    tells(&mut clank, "Kim", "Remember that I love peanuts");
    tells(&mut clank, "Sam", "Remember that I love peanuts");
    tells(&mut clank, "Sam", "Hello");
    assert_eq!(notes_sent(&calls, "loves peanuts").len(), 2, "one person's note took the place of another's");
}

#[test]
fn a_fact_he_knows_about_one_person_is_still_offered_to_another() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _) = brain(&folder, &[PEANUTS, "[happy] You too. [maybe: loves peanuts]"]);
    tells(&mut clank, "Kim", "Remember that I love peanuts");
    let told = tells(&mut clank, "Sam", "I love peanuts");
    assert!(told.ends_with('?'), "he took Sam's fact for one he had: {told}");
}

#[test]
fn a_fact_one_person_repeats_is_one_note() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, calls) = brain(&folder, &[PEANUTS, PEANUTS, HM]);
    for said in ["Remember that I love peanuts", "Remember that I love peanuts", "Hello"] {
        tells(&mut clank, "Kim", said);
    }
    assert_eq!(notes_sent(&calls, "loves peanuts").len(), 1);
}

#[test]
fn a_note_never_gets_the_name_of_who_only_said_yes_or_of_nobody() {
    let folder = tempfile::tempdir().unwrap();
    let offer = "[happy] Crunchy. [maybe: loves peanuts]";
    let (mut clank, calls) = brain(&folder, &[GIN, offer, HM, HM]);
    clank.answer(KEEP_GIN, no_photo).unwrap();
    tells(&mut clank, "Kim", "I love peanuts");
    tells(&mut clank, "Sam", "Yes.");
    tells(&mut clank, "Sam", "Hello");
    let gin = notes_sent(&calls, "gin");
    assert!(gin.len() == 1 && !gin[0].contains("Kim") && !gin[0].contains("Sam"), "{gin:?}");
    assert!(notes_sent(&calls, "peanuts").iter().all(|line| !line.contains("Sam")), "Kim said it, not Sam");
}

#[test]
fn an_old_file_opens_and_takes_new_notes() {
    let folder = tempfile::tempdir().unwrap();
    let old = r#"{"facts": ["likes tea", "has a kite"], "turns": [], "used": ["has a kite", "likes tea"]}"#;
    std::fs::write(folder.path().join("memory.json"), old).unwrap();
    let (mut clank, _) = brain(&folder, &[PEANUTS]);
    tells(&mut clank, "Kim", "Remember that I love peanuts");
    drop(clank);
    let (mut clank, calls) = brain(&folder, &[HM]);
    tells(&mut clank, "Kim", "Hello");
    assert_eq!(kept(&clank), ["likes tea", "has a kite", "loves peanuts"]);
    let old = [notes_sent(&calls, "likes tea"), notes_sent(&calls, "has a kite")].concat();
    assert!(old.len() == 2 && old.iter().all(|line| !line.contains("Kim")), "nobody knows who said this: {old:?}");
}

fn full(answers: &[&'static str]) -> (tempfile::TempDir, Brain) {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _) = brain(&folder, answers);
    let trivia = (1..MOST_FACTS).map(|number| format!("Trivia number {number}"));
    clank.memory.keep([], std::iter::once("has a kite".to_owned()).chain(trivia)).unwrap();
    (folder, clank)
}

#[test]
fn with_a_full_memory_he_asks_which_note_may_go() {
    for (answer, takes_it) in [("Yes.", true), ("No.", false)] {
        let (_folder, mut clank) = full(&[GIN, HM]);
        let before = kept(&clank);
        let told = clank.answer(KEEP_GIN, no_photo).unwrap().text;
        assert!(kept(&clank) == before, "a note went without a word; he said: {told}");
        assert!(told.contains("full") && told.contains("\"has a kite\"") && told.ends_with('?'), "{told}");
        assert!(clank.needs_a_spoken_yes(), "a nod could delete a note");
        clank.answer(answer, no_photo).unwrap();
        let after = kept(&clank);
        assert_eq!(after.len(), MOST_FACTS);
        assert_eq!(after.contains(&"the gin is upstairs".into()), takes_it, "{answer}");
        assert_eq!(after.contains(&"has a kite".into()), !takes_it, "{answer}");
    }
}

#[test]
fn no_note_ever_goes_without_being_named() {
    let mut silent = Vec::new();
    for (said, raw) in [
        ("The gin is upstairs", "[happy] Good. [maybe: the gin is upstairs]"),
        (KEEP_GIN, GIN),
        ("Remember I like cider", "[happy] Good. [remember: likes cider] [drop: Trivia number 7]"),
    ] {
        let (_folder, mut clank) = full(&[raw, HM, HM]);
        let before = kept(&clank);
        let mut told = clank.answer(said, no_photo).unwrap().text;
        for _ in 0..2 {
            told += &clank.answer("Yes.", no_photo).unwrap().text;
        }
        let after = kept(&clank);
        let lost = before.into_iter().filter(|note| !after.contains(note) && !told.contains(&format!("\"{note}\"")));
        silent.extend(lost.map(|note| (said, note)));
    }
    assert!(silent.is_empty(), "these went without a word: {silent:#?}");
}

#[test]
fn he_asks_for_no_room_when_he_needs_none() {
    let (_folder, mut clank) = full(&["[happy] Noted. [remember: has a kite]"]);
    assert_eq!(clank.answer("Remember that I have a kite", no_photo).unwrap().text, "Noted.");
    assert_eq!(kept(&clank).len(), MOST_FACTS);
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _) = brain(&folder, &[GIN]);
    clank.memory.keep([], (1..MOST_FACTS).map(|number| format!("Trivia number {number}"))).unwrap();
    assert_eq!(clank.answer(KEEP_GIN, no_photo).unwrap().text, "Noted.");
    assert_eq!(kept(&clank).len(), MOST_FACTS);
}

#[test]
fn a_stranger_hears_no_note_when_his_memory_is_full() {
    let (_folder, mut clank) = full(&[GIN, HM]);
    let before = kept(&clank);
    sees(&mut clank, None);
    let told = clank.answer(KEEP_GIN, no_photo).unwrap().text;
    clank.answer("Yes.", no_photo).unwrap();
    assert!(!told.contains("kite") && kept(&clank) == before, "{told}");
}

#[test]
fn he_says_whose_note_would_go() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _) = brain(&folder, &[PEANUTS, GIN]);
    tells(&mut clank, "Sam", "Remember that I love peanuts");
    clank.memory.keep([], (1..MOST_FACTS).map(|number| format!("Trivia number {number}"))).unwrap();
    let told = tells(&mut clank, "Kim", KEEP_GIN);
    assert!(told.ends_with("and forget Sam's \"loves peanuts\"?"), "{told}");
}

#[test]
fn a_person_forgets_only_their_own_note() {
    let folder = tempfile::tempdir().unwrap();
    let gone = "[neutral] Gone. [drop: loves peanuts]";
    let (mut clank, calls) = brain(&folder, &[PEANUTS, PEANUTS, gone, HM]);
    tells(&mut clank, "Kim", "Remember that I love peanuts");
    tells(&mut clank, "Sam", "Remember that I love peanuts");
    tells(&mut clank, "Kim", "Forget that I love peanuts");
    tells(&mut clank, "Kim", "Hello");
    let left = notes_sent(&calls, "loves peanuts");
    assert!(left.len() == 1 && left[0].contains("Sam"), "{left:?}");
}

#[test]
fn one_yes_takes_only_the_note_he_named() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, calls) = brain(&folder, &[PEANUTS, PEANUTS, GIN, HM]);
    tells(&mut clank, "Sam", "Remember that I love peanuts");
    tells(&mut clank, "Alex", "Remember that I love peanuts");
    clank.memory.keep([], (1..MOST_FACTS - 1).map(|number| format!("Trivia number {number}"))).unwrap();
    let told = tells(&mut clank, "Kim", KEEP_GIN);
    assert!(told.ends_with("and forget Sam's \"loves peanuts\"?"), "{told}");
    tells(&mut clank, "Kim", "Yes.");
    tells(&mut clank, "Kim", "Hello");
    let left = notes_sent(&calls, "loves peanuts");
    assert!(left.len() == 1 && left[0].contains("Alex"), "{left:?}");
    assert_eq!((clank.memory.notes().len(), notes_sent(&calls, "gin").len()), (MOST_FACTS, 1));
}

#[test]
fn someone_elses_note_goes_only_after_its_owner_is_named() {
    let folder = tempfile::tempdir().unwrap();
    let gone = "[neutral] Gone. [drop: loves peanuts]";
    let (mut clank, calls) = brain(&folder, &[PEANUTS, PEANUTS, gone, HM]);
    tells(&mut clank, "Sam", "Remember that I love peanuts");
    tells(&mut clank, "Alex", "Remember that I love peanuts");
    let told = tells(&mut clank, "Kim", "Forget that I love peanuts");
    assert_eq!(told, "Shall I forget this: Sam's \"loves peanuts\"?");
    assert_eq!(clank.memory.notes().len(), 2, "a note went before the yes");
    tells(&mut clank, "Kim", "Yes.");
    tells(&mut clank, "Kim", "Hello");
    let left = notes_sent(&calls, "loves peanuts");
    assert!(left.len() == 1 && left[0].contains("Alex"), "{left:?}");
}

#[test]
fn a_new_offer_to_someone_else_ends_the_first_and_never_mixes_the_names() {
    let folder = tempfile::tempdir().unwrap();
    let answers = ["[happy] Salad. [maybe: is a vegan]", "[happy] Oh. [maybe: has a dog]", HM];
    let (mut clank, calls) = brain(&folder, &answers);
    tells(&mut clank, "Kim", "I'm a vegan");
    let told = tells(&mut clank, "Sam", "I have a dog");
    assert_eq!(told, "Oh. Want me to remember that you have a dog?");
    tells(&mut clank, "Sam", "Yes.");
    tells(&mut clank, "Sam", "Hello");
    assert_eq!(kept(&clank), ["has a dog"]);
    assert!(notes_sent(&calls, "has a dog")[0].contains("Sam"));
}

fn asked_for_room(notes: impl Iterator<Item = String>) -> String {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _) = brain(&folder, &[GIN]);
    clank.memory.keep([], notes).unwrap();
    clank.answer(KEEP_GIN, no_photo).unwrap().text
}

#[test]
fn what_someone_cannot_have_goes_after_every_other_note() {
    let mut offered = Vec::new();
    for note in [
        "is allergic to peanuts",
        "Bea can’t eat gluten",
        "Milk makes Oona ill",
        "is pregnant",
        "Bea has diabetes",
        "Rafe takes blood thinners",
        "takes two pills every morning",
        "Oona's inhaler is in the blue bag",
        "Bea has a heart condition",
        "Opa nimmt Medikamente",
        "Oma no puede comer nueces",
    ] {
        let trivia = (1..MOST_FACTS).map(|number| format!("Trivia number {number}"));
        let told = asked_for_room(std::iter::once(note.to_owned()).chain(trivia));
        if !told.ends_with("and forget \"Trivia number 1\"?") {
            offered.push((note, told));
        }
    }
    assert!(offered.is_empty(), "he offers to forget these first: {offered:#?}");
}

#[test]
fn a_memory_full_of_allergies_still_leads_to_a_question() {
    let told = asked_for_room((0..MOST_FACTS).map(|number| format!("Guest {number} is allergic to nuts")));
    assert!(told.contains("full") && told.ends_with("and forget \"Guest 0 is allergic to nuts\"?"), "{told}");
}

#[test]
fn an_allergy_goes_when_its_owner_says_so() {
    for (said, told) in [
        ("Forget that I'm allergic to peanuts", "It's gone from my notes."),
        ("Forget my allergy", "Shall I forget this: \"is allergic to peanuts\"?"),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, &[ALLERGIC, "[neutral] Gone. [drop: is allergic to peanuts]"]);
        tells(&mut clank, "Sam", "Remember that I'm allergic to peanuts");
        assert_eq!(tells(&mut clank, "Sam", said), told);
        if told.ends_with('?') {
            tells(&mut clank, "Sam", "Yes.");
        }
        assert!(kept(&clank).is_empty(), "{said}");
    }
}

#[test]
fn he_keeps_three_hundred_notes_and_asks_before_the_next() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _) = brain(&folder, &[GIN, "[happy] Noted. [remember: the rum is downstairs]"]);
    clank.memory.keep([], (1..300).map(|number| format!("Trivia number {number}"))).unwrap();
    assert_eq!(clank.answer(KEEP_GIN, no_photo).unwrap().text, "Noted.");
    assert_eq!(kept(&clank).len(), 300);
    let told = clank.answer("Remember that the rum is downstairs", no_photo).unwrap().text;
    assert!(told.contains("full") && told.ends_with("and forget \"Trivia number 1\"?"), "{told}");
}
