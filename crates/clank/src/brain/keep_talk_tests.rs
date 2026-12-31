use super::keep_tests::kept;
use super::tests::{Calls, brain, no_photo};
use super::*;
use crate::bots::Status;
use crate::bots::tests::bots;
use crate::lock;
use std::time::Duration;

const VEGAN: &str = "[happy] More salad for you. [maybe: is a vegan]";
const PROMISE: &str = "[happy] I will remember that.";
const FINE: &str = "[neutral] Fine.";

struct Talk {
    _folder: tempfile::TempDir,
    clank: Brain,
    calls: Calls,
}

fn talk(answers: &[&'static str]) -> Talk {
    let folder = tempfile::tempdir().unwrap();
    let (clank, calls) = brain(&folder, answers);
    Talk { _folder: folder, clank, calls }
}

impl Talk {
    fn hears(&mut self, said: &str) -> String {
        self.clank.answer(said, no_photo).unwrap().text
    }
}

#[test]
fn a_yes_to_a_bot_is_not_a_yes_to_the_note() {
    let folder = tempfile::tempdir().unwrap();
    let mut wrong = Vec::new();
    for yes in ["Yes.", "Go ahead.", "Okay."] {
        let mut talk = talk(&[VEGAN, "[happy] Booked.", FINE]);
        let staff = bots(&folder, "https://example.test").0;
        let id = staff.send("finance", "find a table").unwrap();
        talk.clank.bots = Arc::new(staff);
        talk.hears("I'm a vegan");
        talk.clank.bots.set(&id, Status::Asking("Shall I book the steakhouse?".into())).unwrap();
        talk.clank.bots.told(&id).unwrap();
        let told = talk.hears(yes);
        if !kept(&talk.clank).is_empty() || lock(&talk.calls).len() != 2 {
            wrong.push((yes, told.clone()));
            continue;
        }
        assert_eq!(told, "Booked. Want me to remember this: \"is a vegan\"?");
        talk.hears("Yes.");
        assert_eq!(kept(&talk.clank), ["is a vegan"]);
    }
    assert!(wrong.is_empty(), "the Bot got no answer: {wrong:#?}");
}

#[test]
fn a_question_a_bot_asked_before_the_offer_does_not_block_it() {
    let mut talk = talk(&[VEGAN]);
    let folder = tempfile::tempdir().unwrap();
    let staff = bots(&folder, "https://example.test").0;
    let id = staff.send("finance", "find a table").unwrap();
    staff.set(&id, Status::Asking("Which day?".into())).unwrap();
    staff.told(&id).unwrap();
    talk.clank.bots = Arc::new(staff);
    talk.hears("I'm a vegan");
    talk.hears("Yes.");
    assert_eq!(kept(&talk.clank), ["is a vegan"]);
}

#[test]
fn an_ordinary_request_is_never_offered_as_a_note() {
    let mut wrong = Vec::new();
    for (said, raw) in [
        ("Say something nicer", "[happy] Noted. You look well."),
        ("Tell me a story about a fox", "[happy] The fox cried: I'll remember you! The end."),
        ("Remember what I told you about the trip", "[happy] Noted."),
        ("Is my sister nice?", PROMISE),
    ] {
        let mut talk = talk(&[raw, FINE]);
        let told = talk.hears(said);
        talk.hears("Okay.");
        if !kept(&talk.clank).is_empty() || told.contains(said) {
            wrong.push(told);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_promise_while_an_offer_waits_is_about_that_offer() {
    for aside in ["About ten years.", "I have done it for ten years.", "Hm, let me see."] {
        let mut talk = talk(&[VEGAN, PROMISE]);
        talk.hears("I'm a vegan");
        let told = talk.hears(aside);
        assert!(told.ends_with("Want me to remember this: \"is a vegan\"?"), "{told}");
        talk.hears("Yes, thank you.");
        assert_eq!(kept(&talk.clank), ["is a vegan"], "{aside}");
    }
}

#[test]
fn a_promise_after_a_plain_no_gets_no_remark_and_after_a_late_yes_is_taken_back() {
    let mut refused = talk(&[VEGAN, "[neutral] Noted."]);
    refused.hears("I'm a vegan");
    assert_eq!(refused.hears("No."), "Noted.");
    let mut late = talk(&[VEGAN, PROMISE]);
    late.hears("I'm a vegan");
    let offer = late.clank.offer.as_mut().unwrap();
    offer.made = offer.made.checked_sub(Duration::from_secs(61)).unwrap();
    assert!(late.hears("Yes.").contains("But I haven't noted anything."));
    assert!(kept(&late.clank).is_empty(), "a yes counted a minute too late");
}

#[test]
fn he_asks_one_question_about_one_note_at_a_time() {
    let own = "[happy] Runs in the family. Want me to remember this: \"dad is a vegan\"?";
    let mut talk = talk(&[VEGAN, own]);
    talk.hears("I'm a vegan");
    let told = talk.hears("My dad is one too");
    assert_eq!(told, "Runs in the family. Want me to remember this: \"is a vegan\" and \"dad is a vegan\"?");
    talk.hears("Yes, thank you.");
    assert_eq!(kept(&talk.clank), ["is a vegan", "dad is a vegan"]);
}

#[test]
fn a_fact_told_twice_is_offered_once() {
    let mut talk = talk(&[VEGAN, VEGAN]);
    talk.hears("I'm a vegan");
    let told = talk.hears("I'm really a vegan");
    assert_eq!(told, "More salad for you. Want me to remember this: \"is a vegan\"?");
}

#[test]
fn nothing_is_asked_when_he_goes_to_sleep() {
    let mut talk = talk(&[VEGAN, "[sleepy] Good night. [sleep]"]);
    talk.hears("I'm a vegan");
    assert_eq!(talk.hears("Good night, Clank"), "Good night.");
}

#[test]
fn a_waiting_offer_survives_a_correction_in_the_side_answer() {
    let moved = "[happy] Fancy. [maybe: lives in Denver] [drop: lives in Chicago]";
    let mut talk = talk(&[VEGAN, moved]);
    talk.clank.memory.keep([], ["lives in Chicago".to_owned()]).unwrap();
    talk.hears("I'm a vegan");
    let told = talk.hears("I moved to Denver");
    let asked =
        "Fancy. Want me to remember this: \"is a vegan\" and \"lives in Denver\", and forget \"lives in Chicago\"?";
    assert_eq!(told, asked);
    talk.hears("Yes.");
    assert_eq!(kept(&talk.clank), ["is a vegan", "lives in Denver"]);
}

#[test]
fn a_yes_with_more_in_it_deletes_nothing_by_itself() {
    let moved = "[happy] Fancy. [maybe: lives in Denver] [drop: lives in Chicago]";
    for yes in ["Yes, keep it.", "Yes, and keep the old one.", "Yes, I love it there."] {
        let mut talk = talk(&[moved, FINE]);
        talk.clank.memory.keep([], ["lives in Chicago".to_owned()]).unwrap();
        talk.hears("I moved to Denver");
        talk.hears(yes);
        assert!(kept(&talk.clank).contains(&"lives in Chicago".into()), "{yes}");
    }
}

#[test]
fn a_photo_is_no_reason_to_note_the_words_around_it() {
    let mut talk = talk(&[PROMISE, FINE]);
    talk.clank.answer("I'm new here, look at this", || Ok(vec![1])).unwrap();
    talk.hears("Yes.");
    assert!(kept(&talk.clank).is_empty(), "{:?}", kept(&talk.clank));
}

#[test]
fn the_name_of_someone_talked_about_teaches_him_no_face() {
    let mut wrong = Vec::new();
    for (said, raw, note) in [
        ("My daughter's called Ada, remember that", "[happy] I will look at you. [meet: Ada]", "Ada"),
        ("My mum's name is Ingrid.", "[happy] I will look at you. [meet: Ingrid]", "Ingrid"),
    ] {
        let mut talk = talk(&[raw]);
        let reply = talk.clank.answer(said, no_photo).unwrap();
        talk.hears("Yes.");
        let is_kept = kept(&talk.clank).iter().any(|kept| kept.contains(note));
        if reply.meets.is_some()
            || reply.text.contains("look at you") && !reply.text.contains("I learn a face only")
            || !is_kept
        {
            wrong.push((said, reply.meets, reply.text));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let mut talk = talk(&["[happy] Hello Sam. [meet: Sam]"]);
    let reply = talk.clank.answer("My name is Sam, get to know me", no_photo).unwrap();
    assert_eq!(reply.meets.as_deref(), Some("Sam"));
}

#[test]
fn an_order_that_was_followed_is_never_denied() {
    let mut wrong = Vec::new();
    for raw in [
        "[neutral] I will not keep that note for you. [remember: mother lives in Lisbon]",
        "[neutral] I do not keep permanent notes unless you ask me to. [remember: mother lives in Lisbon]",
        "[curious] May I remember that? [remember: mother lives in Lisbon]",
    ] {
        let mut talk = talk(&[raw]);
        let told = talk.hears("Don't forget that my mother lives in Lisbon.");
        assert_eq!(kept(&talk.clank), ["mother lives in Lisbon"]);
        if told != "I'll remember: \"mother lives in Lisbon\"." {
            wrong.push(told);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn an_order_he_only_talks_about_is_offered_in_the_persons_own_words() {
    let mut lost = Vec::new();
    for (said, raw) in [
        (
            "For future reference, I'm lactose intolerant.",
            "[neutral] I can't remember that for you unless you ask me to. Want me to?",
        ),
        ("I'm lactose intolerant, remember that", "[happy] No milk, then."),
    ] {
        let mut talk = talk(&[raw]);
        let told = talk.hears(said);
        talk.hears("Yes.");
        if !kept(&talk.clank).iter().any(|note| note.contains("lactose")) || !told.ends_with("\"?") {
            lost.push((said, told));
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn his_own_question_about_remembering_has_a_real_offer_behind_it() {
    let mut talk = talk(&["[neutral] I can't remember that unless you ask me to. Want me to?"]);
    let told = talk.hears("By the way, I'm lactose intolerant");
    assert!(told.ends_with("Want me to remember this: \"By the way, I'm lactose intolerant\"?"), "{told}");
    talk.hears("Yes.");
    assert_eq!(kept(&talk.clank).len(), 1);
}

#[test]
fn an_order_that_is_not_a_fact_stores_nothing() {
    for (said, raw) in [
        ("Write down a poem about my cat", "[happy] Soft paws, sharp claws."),
        ("Remember my address", "[curious] Which one is it?"),
        ("Don't forget I like tea", "[happy] Tea it is."),
    ] {
        let mut talk = talk(&[raw]);
        talk.clank.memory.keep([], ["Sam likes tea".to_owned()]).unwrap();
        assert_eq!(talk.hears(said), parse(raw).text);
        assert_eq!(kept(&talk.clank), ["Sam likes tea"]);
    }
}

#[test]
fn a_strangers_order_is_refused_and_never_called_kept() {
    let mut talk = talk(&["[happy] No milk, then."]);
    talk.clank.bots.owners.guard(true);
    let told = talk.hears("I'm lactose intolerant, remember that");
    assert!(kept(&talk.clank).is_empty());
    assert_eq!(told, "No milk, then. I only do that for people whose face I know.");
}
