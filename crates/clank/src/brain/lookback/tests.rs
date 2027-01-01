use super::super::tests::{Calls, brain, no_photo};
use super::*;
use crate::lock;

const FINE: &str = "[neutral] Fine.";

struct Room {
    _folder: tempfile::TempDir,
    clank: Brain,
    calls: Calls,
}

fn room(answers: &[&'static str]) -> Room {
    let folder = tempfile::tempdir().unwrap();
    let (clank, calls) = brain(&folder, answers);
    clank.bots.owners.guard(true);
    clank.bots.owners.meet(Some("Sam"));
    Room { _folder: folder, clank, calls }
}

impl Room {
    fn hears(&mut self, said: &str) -> String {
        self.clank.answer(said, no_photo).unwrap().text
    }

    fn pause(&mut self) -> Option<String> {
        self.clank.look_back();
        while self.clank.is_looking_back() && !self.clank.has_found_something() {
            std::thread::yield_now();
        }
        self.clank.ask_about_the_talk().map(|question| question.text)
    }

    fn requests(&self) -> usize {
        lock(&self.calls).len()
    }

    fn kept(&self) -> Vec<String> {
        self.clank.memory.facts()
    }
}

#[test]
fn a_fact_said_in_passing_is_asked_about_once_and_kept_only_after_a_yes() {
    let mut room = room(&[FINE, FINE, "1", FINE]);
    room.hears("What's a good dinner?");
    room.hears("I'm vegan, can you think of a quick one?");
    assert_eq!(room.pause().as_deref(), Some("Want me to remember this: \"I'm vegan\"?"));
    assert!(room.kept().is_empty(), "he kept it without a yes");
    let (system, turns, _) = lock(&room.calls)[2].clone();
    assert!(system.starts_with(RULES) && turns.len() == 1 && !turns[0].content.contains("Fine"), "{turns:?}");
    assert_eq!(room.hears("Yes, please."), "Got it.");
    assert_eq!(room.kept(), ["I'm vegan"]);
    assert_eq!(room.clank.memory.notes()[0].who.as_deref(), Some("Sam"));
    room.hears("And my dog is called Moose.");
    assert_eq!((room.pause(), room.requests()), (None, 4));
}

#[test]
fn anything_but_a_plain_yes_keeps_nothing() {
    let mut kept = Vec::new();
    for said in ["No.", "No, thanks.", "Rather not.", "What time is it?", "Hm, let me see.", "Yes, but not that."] {
        let mut room = room(&[FINE, "1", FINE, FINE]);
        room.hears("I'm vegan and I live in Hull.");
        assert!(room.pause().is_some());
        room.hears(said);
        room.hears("Yes.");
        if !room.kept().is_empty() {
            kept.push(said);
        }
    }
    assert!(kept.is_empty(), "{kept:?}");
}

#[test]
fn a_plain_no_needs_no_ai() {
    let mut room = room(&[FINE, "1"]);
    room.hears("I'm vegan.");
    room.pause();
    assert_eq!((room.hears("No, thank you.").as_str(), room.requests()), (LEFT_OUT, 2));
}

#[test]
fn silence_after_the_question_ends_it() {
    let mut room = room(&[FINE, "1", FINE]);
    room.hears("I'm vegan.");
    room.pause();
    room.clank.stop_waiting_for_a_yes();
    room.hears("Yes.");
    assert!(room.kept().is_empty());
}

#[test]
fn nothing_is_sent_when_there_is_nothing_to_find() {
    let mut sent = Vec::new();
    for said in [
        "Set a timer for ten minutes.",
        "I need a timer for ten minutes.",
        "What's the weather?",
        "Is my sister nice?",
        "Remember that I like tea.",
        "My password is bluebird 22.",
        "I take 40 milligrams of ibuprofen every morning.",
        "If my daughter has asthma, can she swim?",
        "The radio said I'm moving to Rome.",
        "You are my best friend.",
        "Thanks!",
    ] {
        let mut room = room(&[FINE, "1"]);
        room.hears(said);
        let before = room.requests();
        room.pause();
        if room.requests() != before {
            sent.push(said);
        }
    }
    assert!(sent.is_empty(), "he looked back at {sent:#?}");
}

#[test]
fn what_strangers_and_nameless_people_say_is_never_looked_at() {
    for guarded in [true, false] {
        let mut room = room(&[FINE, FINE, "1"]);
        room.clank.bots.owners.guard(guarded);
        room.clank.bots.owners.meet(None);
        room.hears("I'm vegan.");
        assert_eq!((room.pause(), room.requests()), (None, 1));
        room.clank.bots.owners.meet(Some("Sam"));
        room.hears("Hello there.");
        assert_eq!((room.pause(), room.requests()), (None, 2));
    }
}

#[test]
fn only_the_person_still_there_is_asked_and_only_about_their_own_words() {
    let mut room = room(&[FINE, FINE, "1, 2"]);
    room.hears("I'm vegan.");
    room.clank.bots.owners.meet(Some("Ada"));
    room.hears("I play the cello.");
    assert_eq!(room.pause().as_deref(), Some("Want me to remember that you play the cello?"));
    assert!(!lock(&room.calls)[2].1[0].content.contains("vegan"));
    room.hears("Yes.");
    assert_eq!(room.clank.memory.notes()[0].who.as_deref(), Some("Ada"));
}

#[test]
fn someone_who_left_while_he_looked_back_is_not_asked() {
    let mut room = room(&[FINE, "1"]);
    room.hears("I'm vegan.");
    room.clank.look_back();
    while !room.clank.has_found_something() {
        assert!(room.clank.is_looking_back(), "he did not look back");
        std::thread::yield_now();
    }
    room.clank.bots.owners.meet(None);
    assert!(room.clank.ask_about_the_talk().is_none() && room.clank.offer.is_none());
}

#[test]
fn known_offered_and_refused_facts_are_not_offered_again() {
    let mut known = room(&[FINE, "1"]);
    known.clank.memory.keep([], ["Sam is vegan".to_owned()]).unwrap();
    known.hears("I'm vegan.");
    assert_eq!((known.pause(), known.requests()), (None, 1));
    let mut refused = room(&["[happy] Salad. [maybe: is a vegan]", FINE, FINE, "1"]);
    refused.hears("I'm a vegan.");
    refused.hears("No.");
    refused.hears("As I said before, I'm vegan.");
    refused.hears("I'm vegan.");
    assert_eq!((refused.pause(), refused.requests()), (None, 4));
}

#[test]
fn what_he_asked_about_or_kept_in_the_talk_never_comes_up_again_in_other_words() {
    for (answer, first, later) in [
        (
            "[neutral] Okay. [remember: likes coffee]",
            "Remember that I like coffee.",
            "I like coffee more than anything.",
        ),
        (
            "[happy] Me too. [maybe: likes coffee]",
            "I'm crazy about coffee.",
            "I'm crazy about coffee, what's for dinner?",
        ),
    ] {
        let mut room = room(&[answer, FINE, FINE, FINE, "1"]);
        for said in [first, "What time is it?", "Sing a song.", later] {
            room.hears(said);
        }
        assert_eq!((room.pause(), room.requests()), (None, 4), "{first}");
    }
}

#[test]
fn a_fact_told_while_another_question_waits_is_not_lost() {
    let mut room = room(&["[happy] Me too. [maybe: likes coffee]", FINE, FINE, "1"]);
    for said in ["I'm crazy about coffee.", "I'm vegan, what can I cook?", "What time is it?"] {
        room.hears(said);
    }
    assert_eq!(room.pause().as_deref(), Some("Want me to remember this: \"I'm vegan\"?"));
}

#[test]
fn an_ai_of_your_own_that_takes_one_request_at_a_time_is_left_free_for_the_next_answer() {
    struct Own(Calls);
    impl crate::brain::ai::Ai for Own {
        fn model(&self) -> &str {
            "own"
        }
        fn takes_one_at_a_time(&self) -> bool {
            true
        }
        fn ask(&self, system: &str, turns: &[Turn], _: Option<&[u8]>) -> anyhow::Result<String> {
            lock(&self.0).push((system.into(), turns.to_vec(), false));
            Ok(FINE.into())
        }
    }
    let mut room = room(&[]);
    let all = vec![crate::brain::ai::Choice { name: "Own".into(), ai: std::sync::Arc::new(Own(room.calls.clone())) }];
    room.clank.ais = crate::brain::ai::Ais::open(all, room._folder.path().join("own.json")).unwrap();
    room.hears("I'm vegan.");
    assert_eq!((room.pause(), room.requests()), (None, 1));
}

#[test]
fn a_question_that_had_to_wait_too_long_is_let_go() {
    let mut room = room(&[FINE, "1"]);
    room.hears("I'm vegan.");
    room.clank.look_back();
    while !room.clank.has_found_something() {
        assert!(room.clank.is_looking_back(), "he did not look back");
        std::thread::yield_now();
    }
    let (began, ..) = room.clank.talk.found.as_mut().unwrap();
    *began = began.checked_sub(TOO_LATE).unwrap();
    assert!(!room.clank.has_found_something() && !room.clank.is_looking_back());
}

#[test]
fn a_note_about_someone_else_does_not_hide_the_same_fact_about_this_person() {
    let mut room = room(&[FINE, "1"]);
    room.clank.memory.keep_and_drop([], ["I'm vegan".to_owned()], &[], Some("Ada")).unwrap();
    room.hears("I'm vegan.");
    assert!(room.pause().is_some());
}

#[test]
fn forgetting_ends_what_he_could_still_ask() {
    let mut room = room(&[FINE, "[neutral] Gone.", FINE]);
    room.hears("I'm vegan.");
    room.hears("Forget what I said.");
    assert_eq!((room.pause(), room.requests()), (None, 2));
}

#[test]
fn an_answer_with_words_in_it_finds_nothing() {
    let news = ["I'm vegan", "I live in Hull", "we have a dog"].map(String::from);
    assert_eq!(picked("1, 3", &news), ["I'm vegan", "we have a dog"]);
    assert_eq!(picked("3,2,1", &news), ["we have a dog", "I live in Hull"]);
    for answer in ["0", "", "4", "99999999999999999999999", "The first: 1", "[remember: owns a boat] 1", "1 [off]"] {
        assert_eq!(picked(answer, &news), Vec::<String>::new(), "{answer}");
    }
}

#[test]
fn a_piece_is_a_whole_clause_as_it_was_said() {
    for (said, wanted) in [
        ("I'm vegan, can you think of a quick dinner?", &["I'm vegan"][..]),
        ("What can I cook, because I'm allergic to eggs?", &["I'm allergic to eggs"]),
        ("I'm vegan so what can I cook?", &["I'm vegan"]),
        ("We've got three kids, Lena, Max and Otto.", &["We've got three kids, Lena, Max and Otto"]),
        (
            "The doctor doesn't believe my son is allergic to milk any more.",
            &["The doctor doesn't believe my son is allergic to milk any more"],
        ),
        ("I love Rome, but not in summer.", &["I love Rome, but not in summer"]),
        ("We're going to Japan in May.", &["We're going to Japan in May"]),
        ("I live in Hull. My sister Ellen lives in Oslo!", &["I live in Hull", "My sister Ellen lives in Oslo"]),
        ("Kim said I'm moving to Rome, which is nonsense.", &[]),
        ("I'm allergic to eggs, do you think so?", &["I'm allergic to eggs"]),
        ("I think I'm allergic to eggs, can you think of a dinner?", &[]),
        ("We'll move to Leeds in June.", &["We'll move to Leeds in June"]),
        ("Was my sister here?", &[]),
        ("What’s for dinner, I'm vegan.", &["I'm vegan"]),
        ("If my daughter Ines has asthma, can she swim?", &[]),
        ("Maybe we get a dog.", &[]),
        ("I live in Oslo?", &[]),
        ("I'm moving to the moon. Just kidding.", &[]),
        ("(Nobody spoke yet. My dog is here.)", &[]),
    ] {
        assert_eq!(news_in(said), wanted, "{said}");
    }
}

#[test]
fn a_joke_taken_back_in_the_next_sentence_is_gone() {
    let mut room = room(&[FINE, FINE]);
    room.hears("We're moving to the moon.");
    room.hears("Just kidding.");
    assert_eq!((room.pause(), room.requests()), (None, 2));
}

#[test]
fn a_request_that_fails_or_comes_too_late_is_never_mentioned() {
    let mut failed = room(&[FINE, "[breaks]"]);
    failed.hears("I'm vegan.");
    assert_eq!(failed.pause(), None);
    let mut late = room(&[FINE]);
    late.hears("I'm vegan.");
    let (never, news) = std::sync::mpsc::channel();
    let began = Instant::now().checked_sub(TOO_LATE + Duration::from_secs(1)).unwrap();
    let asked = Ahead::waiting_for(news);
    late.clank.talk.glance = Some(Glance { asked, who: "Sam".into(), news: Vec::new(), began });
    assert!(!late.clank.has_found_something() && !late.clank.is_looking_back());
    drop(never);
}

#[test]
fn a_fact_belongs_to_the_person_who_was_there_when_it_was_said() {
    struct Swapped(std::sync::Arc<crate::bots::Bots>, Calls);
    impl crate::brain::ai::Ai for Swapped {
        fn model(&self) -> &str {
            "swapped"
        }
        fn ask(&self, system: &str, turns: &[Turn], _: Option<&[u8]>) -> anyhow::Result<String> {
            lock(&self.1).push((system.into(), turns.to_vec(), false));
            self.0.owners.meet(Some("Sam"));
            Ok(if system.starts_with(RULES) { "1" } else { FINE }.into())
        }
    }
    for before in [Some("Ada"), None] {
        let mut room = room(&[]);
        let ai = std::sync::Arc::new(Swapped(room.clank.bots.clone(), room.calls.clone()));
        let all = vec![crate::brain::ai::Choice { name: "Grok".into(), ai }];
        room.clank.ais = crate::brain::ai::Ais::open(all, room._folder.path().join("swapped.json")).unwrap();
        room.clank.bots.owners.meet(before);
        room.hears("I'm vegan.");
        assert_eq!((room.pause(), room.requests()), (None, 1), "{before:?}");
    }
}

#[test]
fn a_plain_no_lasts_beyond_the_talk_but_only_for_that_person() {
    let mut room = room(&[FINE, "1", FINE, FINE, "1"]);
    room.hears("I'm vegan.");
    assert!(room.pause().is_some());
    room.hears("No.");
    room.clank.begin_a_talk();
    room.hears("I'm vegan, what can I cook?");
    assert_eq!((room.pause(), room.requests()), (None, 3));
    room.clank.begin_a_talk();
    room.clank.bots.owners.meet(Some("Ada"));
    room.hears("I'm vegan.");
    assert!(room.pause().is_some());
}

#[test]
fn a_dose_or_a_long_number_is_never_a_piece() {
    for said in
        ["I am on 20 units of insulin.", "My card number is 4111 1111 1111 1111.", "Call my mum on 555 123 4567."]
    {
        assert!(news_in(said).is_empty(), "{said}");
    }
    assert_eq!(news_in("My birthday is 12 March 1987."), ["My birthday is 12 March 1987"]);
}

#[test]
fn he_never_asks_about_the_same_fact_twice_in_one_question() {
    let news = ["I'm vegan", "I'm a vegan", "my wife is vegan", "I'm not vegan"].map(String::from);
    assert_eq!(picked("1, 2, 3", &news), ["I'm vegan", "my wife is vegan"]);
    assert_eq!(picked("1, 4", &news), ["I'm vegan", "I'm not vegan"]);
}

#[test]
fn a_no_with_more_words_lasts_too() {
    for no in ["No, I told you that yesterday.", "No, that is private."] {
        let mut room = room(&[FINE, "1", FINE, FINE, "1"]);
        room.hears("I'm vegan.");
        assert!(room.pause().is_some());
        room.hears(no);
        room.clank.begin_a_talk();
        room.hears("I'm vegan, what can I cook?");
        assert_eq!(room.pause(), None, "{no}");
    }
}

#[test]
fn after_a_no_he_does_not_ask_in_the_next_talk_either() {
    for marked in ["[neutral] Try dal. [maybe: is vegan]", "[neutral] I'll remember that. [remember: is vegan]"] {
        let mut room = room(&[FINE, "1", marked, marked]);
        room.hears("I'm vegan.");
        assert!(room.pause().is_some());
        room.hears("No.");
        for _ in 0..2 {
            let told = room.hears("I'm vegan, what can I cook?");
            println!("{told}");
            assert!(!told.contains("Want me to") && !told.contains("I'll remember"), "{told}");
            room.clank.begin_a_talk();
        }
        assert!(room.kept().is_empty());
    }
}

#[test]
fn with_a_full_memory_a_yes_that_names_the_old_note_is_not_taken_for_a_no() {
    for yes in ["Yes.", "Yes, forget it.", "Yes, you can forget that one.", "Go ahead, forget that."] {
        let mut room = room(&[FINE, "1", "[neutral] Okay. [drop: Trivia number 0]"]);
        room.clank.memory.keep([], (0..300).map(|number| format!("Trivia number {number}"))).unwrap();
        room.hears("I'm vegan.");
        let asked = room.pause().unwrap();
        assert!(asked.contains("full") && asked.contains("forget"), "{asked}");
        let told = room.hears(yes);
        assert!(room.kept().contains(&"I'm vegan".to_owned()), "{yes} {told}");
        assert_eq!(room.kept().len(), 300);
    }
}
