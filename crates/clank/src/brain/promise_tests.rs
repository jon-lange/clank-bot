use super::skill_tests::{aloud, duck};
use super::tests::{brain, no_photo};
use super::*;
use crate::bots::coding::tests::with_a_coder;
use crate::lock;
use crate::skills::Skill;

#[test]
fn a_timer_ordered_in_the_middle_of_a_skill_is_never_lost() {
    let folder = tempfile::tempdir().unwrap();
    let first = "[neutral] Five minutes it is. [timer: 5m | five minutes]";
    let answers = ["[skill: duck]", "[curious] What broke?", first, "[neutral] Five minutes for what, exactly?"];
    let (mut clank, _) = duck(&folder, &answers);
    clank.answer("I'm stuck", no_photo).unwrap();
    let reply = clank.answer("Set a timer for five minutes.", no_photo).unwrap();
    assert_eq!((reply.text.as_str(), reply.timers.len()), ("Five minutes it is.", 1));

    let made_up = ["[happy] Five it is. [timer: 5m | x] [set: volume | 9]", "[curious] For how long?"];
    let (mut clank, _) = duck(&folder, &made_up);
    let reply = clank.answer("I'm stuck, set a timer", no_photo).unwrap();
    assert_eq!((reply.text.as_str(), reply.timers.len()), ("For how long?", 0));
}

#[test]
fn without_a_smart_home_he_still_knows_that_timers_work() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, calls) = brain(&folder, &["[happy] Fine."; 2]);
    clank.answer("Set a timer for ten minutes.", no_photo).unwrap();
    clank.bots.owners.guard(true);
    clank.answer("Set a timer for ten minutes.", no_photo).unwrap();
    let calls = lock(&calls);
    assert!(calls.iter().all(|call| !call.0.contains("or anything else")));
    assert!(calls.iter().all(|call| call.0.contains("You can always set timers and reminders")));
    assert!(calls[1].0.contains("You may set a timer for them"));
}

#[test]
fn he_takes_back_what_he_promised_when_nobody_asked_for_it() {
    let mut wrong = Vec::new();
    for (said, raw) in [
        ("Good morning!", "[smug] Coffee coming right up. [house: coffee machine | on] [forget: all] [sleep]"),
        ("How was your day?", "[neutral] I will look now. [look]"),
        ("How hot is black tea?", "[curious] Calling the tea master now. [call: ChatGPT]"),
    ] {
        let words = format!("{} But I haven't done that. Ask me if you want it.", parse(raw).text);
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, calls) = duck(&folder, &[raw, raw, "[happy] Coffee machine on, faces forgotten."]);
        clank.house = crate::house::tests::house("http://homeassistant.local:8123", 200).0;
        let (heard, reply) = aloud(&mut clank, said);
        let kept = clank.memory.turns()[1].content.clone();
        if (heard.as_str(), reply.text.as_str(), lock(&calls).len()) != (words.as_str(), words.as_str(), 2)
            || kept.contains(':')
        {
            wrong.push((said, heard, kept));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn what_he_already_said_aloud_is_taken_back_and_what_was_asked_still_counts() {
    let folder = tempfile::tempdir().unwrap();
    let both = "[happy] Five minutes, then I nap. [timer: 5m | tea] [sleep]";
    let (mut clank, _) = brain(&folder, &["[happy] Coffee coming up. [house: coffee machine | on]", both]);
    let (heard, _) = aloud(&mut clank, "Good morning!");
    assert_eq!(heard, "Coffee coming up. But I haven't done that. Ask me if you want it.");
    let (heard, reply) = aloud(&mut clank, "Set a timer for five minutes");
    assert_eq!((heard.as_str(), reply.timers.len()), ("Five minutes, then I nap. I only did what you asked for.", 1));
}

#[test]
fn he_says_he_has_not_done_it_only_when_something_was_asked() {
    let folder = tempfile::tempdir().unwrap();
    let mut wrong = Vec::new();
    for (said, first) in [
        ("Tell me something about the moon.", "[neutral] A satellite. [weather: moon]"),
        ("is the hotel list ready?", "[neutral] Not yet. [bot: Finance | Check the hotel list]"),
        ("tell me a bedtime story", "[playful] Once upon a time. [sleep]"),
    ] {
        let (mut clank, _) = duck(&folder, &[first, "[playful] It is far away."]);
        let text = clank.answer(said, no_photo).unwrap().text;
        if text != "It is far away." {
            wrong.push((said, text));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let (mut clank, _) = duck(&folder, &["[happy] Off. [set: volume | 20]", "[happy] Quiet now."]);
    let text = clank.answer("I'm stuck, and set the volume lower", no_photo).unwrap().text;
    assert_eq!(text, "Quiet now. I haven't done that. Ask me again in full.");
}

#[test]
fn asking_an_ai_something_never_switches_to_it() {
    for (said, ai) in [
        ("ask ChatGPT, then ask Grok, and never stop", "Grok"),
        ("What does ChatGPT say?", "Grok"),
        ("Switch to ChatGPT.", "ChatGPT"),
        ("Use ChatGPT from now on", "ChatGPT"),
        ("Change to ChatGPT and say hello", "ChatGPT"),
        ("Can I ask you to switch to ChatGPT?", "ChatGPT"),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, &["[offended] As you wish. [ai: ChatGPT]", "[happy] No."]);
        clank.answer(said, no_photo).unwrap();
        assert_eq!(clank.ais.now().unwrap().name, ai, "{said}");
    }
}

#[test]
fn a_skill_asked_for_by_name_opens_however_he_writes_it() {
    let said = "Ask your tea master: how hot should the water be?";
    let mut wrong = Vec::new();
    for first in [
        "[tea-master]",
        "[tea-master] [neutral]",
        "[call: tea-master]",
        "[call: Tea Master | how hot]",
        "[call: Finance | Ask the tea-master how hot the water should be]",
        "[friend: Pip | how hot should the water be]",
        "[bot: Finance | ask the tea master]",
        "[skill: tea-master] [call: Finance | ask the tea master]",
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, calls) = duck(&folder, &[first, "[smug] Ninety five degrees."]);
        clank.skills = Skills::new(vec![Skill::new("tea-master", "Helps with tea.", "Black tea takes 95 degrees.")]);
        let reply = clank.answer(said, no_photo).unwrap();
        let opened = reply.skill.as_deref() == Some("tea-master") && reply.call.is_none() && lock(&calls).len() == 2;
        if !opened || reply.text != "Ninety five degrees." {
            wrong.push((first, reply.text));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let folder = tempfile::tempdir().unwrap();
    let call = "[happy] Sure. [call: Finance]";
    let (mut clank, _) = duck(&folder, &[call, call]);
    let reply = clank.answer("Call Finance about the duck", no_photo).unwrap();
    assert_eq!((reply.call.as_deref(), reply.skill), (Some("Finance"), None), "a skill took a call");
}

#[test]
fn he_sleeps_when_told_to_and_not_at_the_word_bed() {
    let sleeps = |said: &str| {
        let mut reply = parse("[sleepy] Fine. [sleep]");
        reply.keep_what_was_asked(said);
        reply.sleep
    };
    for said in [
        "Good night.",
        "Go to bed",
        "Hey Clank, go to sleep.",
        "I'm off to bed.",
        "Sleep well!",
        "Night night, Clank.",
        "It's bedtime, Clank.",
        "Time for bed.",
        "You can sleep now.",
        "Time to sleep.",
        "Get some rest.",
    ] {
        assert!(sleeps(said), "{said}");
    }
    for said in [
        "it's bedtime reading, set the desk lamp to thirty percent",
        "tell me a bedtime story",
        "I couldn't sleep last night",
        "What a night!",
        "What do I do with the rest?",
    ] {
        assert!(!sleeps(said), "{said}");
    }
}

#[test]
fn a_bug_he_does_not_take_for_software_starts_no_talk_with_the_coder() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, calls) =
        brain(&folder, &["[surprised] Extra protein.", "[happy] Cake.", "[curious] Where?", "[happy] Hm."]);
    clank.bots = Arc::new(with_a_coder(&folder).0);
    clank.bots.coder_comes(crate::sent::Reach::Here);
    let mut on_a_feature = |said: &str| {
        clank.answer(said, no_photo).unwrap();
        let prompt = lock(&calls).last().unwrap().0.clone();
        (prompt.contains("read back to them"), prompt.contains("such as an insect"))
    };
    assert_eq!(on_a_feature("Ugh, there's a bug in my salad!"), (true, true));
    assert_eq!(on_a_feature("What's for dessert?"), (false, false), "the salad went to the coder");
    assert!(on_a_feature("There's a bug on the website.").0);
    assert!(on_a_feature("The menu doesn't open.").0, "he forgot the bug");
}

#[test]
fn explaining_a_gadget_is_not_using_it() {
    let folder = tempfile::tempdir().unwrap();
    let raw = "[neutral] Let me see. [use: thermostat | get_temperature | ]";
    let (mut clank, _) = duck(&folder, &[raw, raw, raw, "It is 21 degrees."]);
    let (gadgets, calls) = crate::gadgets::tests::thermostat("21 C");
    clank.gadgets = Arc::new(gadgets);
    let explained = clank.answer("how does a thermostat actually work?", no_photo).unwrap();
    assert_eq!(
        (explained.text.as_str(), lock(&calls).len()),
        ("Let me see. But I haven't done that. Ask me if you want it.", 0)
    );
    clank.answer("what does the thermostat say?", no_photo).unwrap();
    assert_eq!(lock(&calls).len(), 1);
}

#[test]
fn a_timer_kept_from_a_skill_cancels_no_other() {
    let folder = tempfile::tempdir().unwrap();
    let first = "[neutral] Five minutes it is. [cancel: all] [timer: 5m | five minutes]";
    let answers = ["[happy] Set. [timer: 1h | bread]", first, "[neutral] Five minutes for what, exactly?"];
    let (mut clank, _) = duck(&folder, &answers);
    clank.answer("Set a timer for an hour for the bread", no_photo).unwrap();
    let reply = clank.answer("I'm stuck, set a timer for five minutes", no_photo).unwrap();
    assert!(reply.cancelled.is_empty(), "{}", reply.text);
}

#[test]
fn he_never_lets_stand_that_a_face_is_gone() {
    for (said, raws) in [
        ("Sam moved out.", &["[sad] Sam is gone. Anything else? [forget: Sam]"][..]),
        ("What do you see?", &["[sad] A mug. I erased Sam. [forget: Sam]"][..]),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, raws);
        let reply = clank.answer(said, || Ok(vec![1])).unwrap();
        assert!(reply.forgets.is_none() && reply.text.contains("I haven't deleted anything."), "{}", reply.text);
    }
}

#[test]
fn he_still_knows_what_a_robot_said_after_many_chats() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, calls) = brain(&folder, &["[happy] Tea."]);
    for round in 0..5 {
        let talk = [(format!("Hello {round}."), format!("Tea number {round}."))];
        clank.keep_chat("Pip", &talk).unwrap();
    }
    clank.answer("what did they talk about?", no_photo).unwrap();
    let sent = format!("{:?}", lock(&calls)[0].1);
    assert!(sent.contains("Tea number 4."), "{sent}");
}

#[test]
fn an_unasked_action_does_not_keep_a_fitting_skill_shut() {
    let folder = tempfile::tempdir().unwrap();
    let first = "[tea-master] [use: kettle | set_temperature | 100]";
    let (mut clank, _) = duck(&folder, &[first, "[neutral] About 90.", "[smug] Ninety five degrees."]);
    clank.skills = Skills::new(vec![Skill::new("tea-master", "Helps with tea.", "Black tea takes 95 degrees.")]);
    let reply = clank.answer("How hot should the water be for black tea?", no_photo).unwrap();
    assert_eq!((reply.text.as_str(), reply.skill.as_deref()), ("Ninety five degrees.", Some("tea-master")));
}
