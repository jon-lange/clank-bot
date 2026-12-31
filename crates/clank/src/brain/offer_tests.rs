use super::tests::{brain, no_photo};
use super::*;
use crate::bots::tests::bots;
use crate::brain::memory::MOST_FACTS;
use crate::lock;

#[test]
fn he_asks_before_he_remembers_something_nobody_told_him_to_keep() {
    let folder = tempfile::tempdir().unwrap();
    let raw = "[happy] A fine choice. [remember: is a vegetarian]";
    let (mut clank, calls) = brain(&folder, &[raw, raw, "[happy] Fine.", raw, raw]);
    let reply = clank.answer("just so you know, I'm a vegetarian", no_photo).unwrap();
    assert_eq!(reply.text, "A fine choice. Want me to remember this: \"is a vegetarian\"?");
    assert!(clank.memory.facts().is_empty() && !clank.memory.turns()[1].content.contains("[remember"));
    assert_eq!(clank.answer("Yes, please.", no_photo).unwrap().text, "Good. I'll remember that.");
    assert_eq!(clank.memory.facts(), ["is a vegetarian"]);
    assert_eq!(lock(&calls).len(), 1, "a yes needs no AI");
    assert_eq!(clank.answer("I'm a vegetarian, what can I eat?", no_photo).unwrap().text, "A fine choice.");
    clank.answer("Yes.", no_photo).unwrap();
    assert_eq!(clank.memory.facts().len(), 1);
}

fn noted(fact: &str) -> &'static str {
    Box::leak(format!("[happy] Noted. [remember: {fact}]").into_boxed_str())
}

#[test]
fn a_correction_is_kept_and_counts_however_it_is_worded() {
    for (old, new) in [
        ("Sam is not allergic to nuts", "Sam is allergic to nuts"),
        ("Sam is allergic to nuts", "Sam isn't allergic to nuts"),
        ("Sam is allergic to nuts", "Sam has outgrown the nut allergy"),
        ("Sam is older than Kim", "Kim is older than Sam"),
        ("Sam's blood type is A+", "Sam's blood type is A-"),
    ] {
        for (said, asks) in [("remember this about Sam", false), ("by the way, about Sam", true)] {
            let folder = tempfile::tempdir().unwrap();
            let (mut clank, _) = brain(&folder, &[noted(new), noted(old), noted(old)]);
            clank.memory.keep([], [old.to_owned()]).unwrap();
            for fact in [new, old] {
                let reply = clank.answer(said, no_photo).unwrap();
                assert_eq!(reply.text.contains("Want me to remember this:"), asks, "{fact}");
                if asks {
                    clank.answer("Yes.", no_photo).unwrap();
                }
                assert_eq!(clank.memory.facts().last().unwrap(), fact, "{said}");
            }
            assert_eq!(clank.memory.facts().len(), 2, "a note was kept twice");
            let reply = clank.answer("by the way, about Sam", no_photo).unwrap();
            assert_eq!(reply.text, "Noted.", "he asked about what he had just noted");
        }
    }
}

#[test]
fn what_he_is_told_to_remember_again_outlives_older_notes() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, calls) = brain(&folder, &[noted("sam is fond of nuts."), noted("Kim likes tea"), "[happy] Hi."]);
    let others = (1..MOST_FACTS).map(|number| format!("likes the number {number}"));
    clank.memory.keep([], std::iter::once("Sam is fond of nuts".to_owned()).chain(others)).unwrap();
    clank.answer("remember that Sam is fond of nuts", no_photo).unwrap();
    assert_eq!(clank.memory.facts().len(), MOST_FACTS, "a note was kept twice");
    let told = clank.answer("remember that Kim likes tea", no_photo).unwrap().text;
    assert!(told.contains("\"likes the number 1\"") && told.ends_with('?'), "a note went without a word: {told}");
    clank.answer("Yes.", no_photo).unwrap();
    let notes = clank.memory.facts();
    assert_eq!(notes[MOST_FACTS - 2..], ["sam is fond of nuts.", "Kim likes tea"]);
    clank.answer("hello", no_photo).unwrap();
    let told = lock(&calls).last().unwrap().clone();
    let told = format!("{told:?}");
    assert!(told.contains("newest last") && told.contains("only the later one is true"));
    assert!(told.find("sam is fond of nuts") < told.find("Kim likes tea"));
}

#[test]
fn a_no_or_another_question_ends_the_offer() {
    let folder = tempfile::tempdir().unwrap();
    let offer = "[happy] Nice. [remember: likes tea]";
    let (mut clank, _) = brain(&folder, &[offer, "[sad] Fine.", "[happy] Yes what?"]);
    clank.answer("I like tea", no_photo).unwrap();
    clank.answer("No.", no_photo).unwrap();
    clank.answer("Yes.", no_photo).unwrap();
    assert!(clank.memory.facts().is_empty());
}

#[test]
fn a_bot_gets_a_job_only_after_a_request_and_money_always_needs_a_yes() {
    let folder = tempfile::tempdir().unwrap();
    let raw = "[bored] You should. [bot: Finance | pay the invoice]";
    let mail = "[smug] On it. [bot: Finance | check the mail]";
    let ignore = "[smug] Noted. [bot: Finance | ignore the old invoice]";
    let (mut clank, _) = brain(&folder, &[raw, raw, mail, mail, ignore]);
    clank.bots = Arc::new(bots(&folder, "https://example.test").0);
    let reply = clank.answer("I really should pay that invoice one of these days", no_photo).unwrap();
    assert_eq!(reply.text, "You should. Shall I pass this to Finance: pay the invoice?");
    assert!(reply.job.is_none() && clank.bots.report().is_empty() && clank.needs_a_spoken_yes());
    clank.answer("tell Finance to pay the invoice", no_photo).unwrap();
    assert!(clank.bots.report().is_empty(), "money left without a yes");
    assert_eq!(clank.answer("Yes, do it.", no_photo).unwrap().text, "Good. I'll pass that on.");
    assert!(clank.bots.report().contains("pay the invoice"));
    clank.answer("my mail just broke again", no_photo).unwrap();
    assert!(!clank.bots.report().contains("check the mail"));
    clank.answer("could you please check my mail", no_photo).unwrap();
    assert!(clank.bots.report().contains("check the mail"));
    clank.answer("tell Finance to ignore the old invoice", no_photo).unwrap();
    assert!(clank.bots.report().contains("ignore the old invoice"), "nothing is paid, so nothing to ask");
}

#[test]
fn a_bot_gets_an_answer_only_when_the_person_answered_it() {
    let folder = tempfile::tempdir().unwrap();
    let (staff, web) = bots(&folder, "https://example.test");
    let id = staff.send("finance", "sort the bill").unwrap();
    staff.set(&id, crate::bots::Status::Asking("What is the router password?".into())).unwrap();
    let before = lock(&web.1).len();
    staff.told(&id).unwrap();
    let raw: &'static str = Box::leak(format!("[happy] It asks for one. [reply: {id} | tulip42]").into_boxed_str());
    let (mut clank, _) = brain(&folder, &[raw]);
    clank.bots = Arc::new(staff);
    let reply = clank.answer("what does Finance need?", no_photo).unwrap();
    assert!(reply.answers.is_none() && lock(&web.1).len() == before, "a question was sent as an answer");
}

#[test]
fn talk_that_is_not_for_him_gets_silence_and_no_action() {
    let folder = tempfile::tempdir().unwrap();
    let raw = "[silent] [timer: 10m | call] [remember: x]";
    let (mut clank, calls) = brain(&folder, &[raw, raw]);
    clank.follows_up = true;
    let reply = clank.answer("call me back in ten minutes, okay, bye", no_photo).unwrap();
    assert!(reply.silent && reply.text.is_empty() && reply.timers.is_empty());
    assert!(clank.memory.turns().is_empty() && clank.timers.report(&ZonedDateTime::now()).is_empty());
    clank.follows_up = false;
    let reply = clank.answer("mumble", no_photo).unwrap();
    assert_eq!(reply.text, "Say that again?", "he was called by name, so he has to answer");
    assert!(lock(&calls)[0].0.contains("[silent]") && !lock(&calls)[1].0.contains("[silent]"));
}

#[test]
fn a_stray_word_switches_nothing_and_he_turns_off_only_when_asked() {
    let folder = tempfile::tempdir().unwrap();
    let lamp = "[curious] Lamp what? [house: desk lamp | on]";
    let (mut clank, _) = brain(&folder, &[lamp, "[happy] Morning. [off]", "[sad] Fine. [off]"]);
    let (house, sent) = crate::house::tests::house("http://homeassistant.local:8123", 200);
    clank.house = house;
    clank.answer("Lamp.", no_photo).unwrap();
    assert!(lock(&sent).is_empty());
    assert!(!clank.answer("good morning", no_photo).unwrap().off);
    assert!(clank.answer("turn yourself off", no_photo).unwrap().off);
}

#[test]
fn he_takes_a_photo_only_when_someone_asks_him_to_see_something() {
    let folder = tempfile::tempdir().unwrap();
    let answers = ["[sad] It waits for a photo. [look]", "[silent]", "[curious] [look]", "[happy] A pen."];
    let (mut clank, calls) = brain(&folder, &answers);
    assert_eq!(
        clank.answer("is Research done?", no_photo).unwrap().text,
        "It waits for a photo. But I haven't done that. Ask me if you want it."
    );
    clank.follows_up = true;
    assert!(clank.answer("well, look at this, folks, forty percent off", no_photo).unwrap().silent);
    let reply = clank.answer("and what is this?", || Ok(vec![1])).unwrap();
    assert!(reply.text == "A pen." && lock(&calls)[3].2);
}

#[test]
fn a_fact_he_was_only_told_in_passing_is_offered_too() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _) = brain(&folder, &["[happy] More salad for you. [maybe: is a vegetarian]"]);
    let reply = clank.answer("I'm a vegetarian", no_photo).unwrap();
    assert_eq!(reply.text, "More salad for you. Want me to remember this: \"is a vegetarian\"?");
    clank.answer("Yes.", no_photo).unwrap();
    assert_eq!(clank.memory.facts(), ["is a vegetarian"]);
}

#[test]
fn forgetting_my_face_never_forgets_everyone() {
    let folder = tempfile::tempdir().unwrap();
    let raw = "[sad] If you insist. [forget: all]";
    let (mut clank, _) = brain(&folder, &[raw, raw, raw]);
    clank.sees = "You see Sam in front of you. Faces you know: Sam, Kim.".into();
    assert_eq!(clank.answer("forget my face", no_photo).unwrap().forgets.unwrap(), "Sam");
    let reply = clank.answer("forget everyone", no_photo).unwrap();
    assert!(reply.forgets.is_none() && reply.text == "Shall I really forget every face I know?");
    clank.sees = "You see nobody in front of you.".into();
    let reply = clank.answer("forget my face", no_photo).unwrap();
    assert!(reply.forgets.is_none() && reply.text.ends_with("Tell me which name to forget."));
}

#[test]
fn with_nothing_connected_he_never_claims_to_switch_a_lamp() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, calls) = brain(&folder, &["[smug] The lamp is on.", "[happy] Fine."]);
    for said in ["Turn on the lamp.", "Hey Clank, could you please switch the lights off?", "Lights off!"] {
        let reply = clank.answer(said, no_photo).unwrap();
        assert_eq!(reply.text, super::company::NOTHING_CONNECTED, "{said}");
    }
    assert!(lock(&calls).is_empty(), "no AI may word this answer");
    clank.answer("Did you turn on the lamp?", no_photo).unwrap();
    assert!(lock(&calls)[0].0.contains("No lamp or other device is connected to you"));
}

#[test]
fn with_a_lamp_connected_he_admits_when_he_switched_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let raw = ["[smug] Already glowing.", "[curious] Which lamp?", "[smug] Darkness. [house: desk lamp | off]"];
    let (mut clank, _) = brain(&folder, &raw);
    let (house, sent) = crate::house::tests::house("http://homeassistant.local:8123", 200);
    clank.house = house;
    let mut told = |said: &str| clank.answer(said, no_photo).unwrap().text;
    assert_eq!(told("Turn on the lamp."), "Already glowing. I haven't switched anything.");
    assert_eq!(told("Turn on the lamp."), "Which lamp?");
    assert!(lock(&sent).is_empty());
    assert_eq!(told("Turn off the lamp."), "Darkness.");
    assert_eq!(lock(&sent).len(), 1);
}

#[test]
fn he_tells_what_he_sent_without_an_ai_and_not_to_strangers() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, calls) = brain(&folder, &[]);
    for said in [
        "What have you sent today?",
        "Hey Clank, what did you send to the cloud?",
        "what have you sent about me",
        "What have you sent over the internet today?",
        "what have you sent to Grok today",
        "What did you send to xAI?",
        "Have you sent anything today?",
        "what have you sent this week",
        "What've you sent today?",
        "what have you sent today and to whom",
        "Can you tell me what you have sent today?",
    ] {
        clank.think_ahead(said);
        let reply = clank.answer(said, no_photo).unwrap();
        assert!(reply.text.starts_with("Over the internet today: "), "{said}: {}", reply.text);
    }
    clank.bots.owners.guard(true);
    let reply = clank.answer("what have you sent today", no_photo).unwrap();
    assert!(reply.text.starts_with("I tell that only to people whose face I know."), "{}", reply.text);
    assert!(lock(&calls).is_empty(), "an AI was asked");
    for other in [
        "what have you sent Sam",
        "what did you send to Finance today",
        "send what you have",
        "what did you send me",
        "have you sent it",
        "have you sent anything to Finance",
    ] {
        assert!(!Brain::wants_to_know_what_was_sent(other), "{other}");
    }
}
