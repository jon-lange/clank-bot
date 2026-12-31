use super::tests::{Calls, brain, no_photo};
use super::*;
use crate::brain::memory::MOST_FACTS;
use crate::lock;

const GONE: &str = "It's gone from my notes.";
const NOT_SURE: &str = "I'm not sure which note you mean, so I deleted nothing.";

fn with_notes(answers: &[&'static str], notes: &[&str]) -> (tempfile::TempDir, Brain, Calls) {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, calls) = brain(&folder, answers);
    clank.memory.keep([], notes.iter().map(|note| (*note).to_owned())).unwrap();
    (folder, clank, calls)
}

fn trivia(numbers: std::ops::Range<usize>) -> impl Iterator<Item = String> {
    numbers.map(|number| format!("Trivia number {number}"))
}

#[test]
fn a_new_town_takes_the_place_of_the_old_one() {
    let raw = "[neutral] Noted. [remember: Sam lives in Denver] [drop: Sam lives in Chicago]";
    let (_folder, mut clank, calls) =
        with_notes(&[raw, "[neutral] Denver."], &["Sam lives in Chicago", "Sam likes tea"]);
    let reply = clank.answer("Remember I live in Denver now", no_photo).unwrap();
    assert_eq!(reply.text, "Noted. Shall I forget this: \"Sam lives in Chicago\"?");
    assert_eq!(clank.memory.facts(), ["Sam lives in Chicago", "Sam likes tea", "Sam lives in Denver"]);
    clank.answer("yes", no_photo).unwrap();
    assert_eq!(clank.memory.facts(), ["Sam likes tea", "Sam lives in Denver"]);
    clank.answer("where do I live?", no_photo).unwrap();
    let sent = format!("{:?}", lock(&calls)[1]);
    assert!(sent.contains("Sam lives in Denver") && !sent.contains("Chicago"), "{sent}");
}

#[test]
fn an_offered_note_drops_the_old_one_only_after_a_yes() {
    let raw = "[happy] Fancy. [maybe: Sam lives in Denver] [drop: Sam lives in Chicago]";
    for (answer, kept) in [("yes", "Sam lives in Denver"), ("no", "Sam lives in Chicago")] {
        let (_folder, mut clank, _) = with_notes(&[raw, "[neutral] Fine."], &["Sam lives in Chicago"]);
        let offered = clank.answer("I moved to Denver", no_photo).unwrap();
        assert_eq!(
            offered.text,
            "Fancy. Want me to remember this: \"Sam lives in Denver\", and forget \"Sam lives in Chicago\"?"
        );
        assert_eq!(clank.memory.facts(), ["Sam lives in Chicago"]);
        clank.answer(answer, no_photo).unwrap();
        assert_eq!(clank.memory.facts(), [kept]);
    }
}

#[test]
fn a_new_fact_takes_no_note_that_he_did_not_name() {
    let allergy = "Sam is allergic to peanuts";
    for (said, ending) in [
        ("Remember I have a new bike", "[remember: Sam has a new bike]"),
        ("Remember I'm allergic to cats too", "[remember: Sam is allergic to cats]"),
        ("Remember I moved to Denver", "[remember: has moved to Denver]"),
        ("I got a new job", "[maybe: Sam got a new job]"),
    ] {
        let raw: &'static str = Box::leak(format!("[neutral] Noted. {ending} [drop: {allergy}]").into_boxed_str());
        let (_folder, mut clank, _) = with_notes(&[raw, "[neutral] Fine."], &[allergy, "Sam likes tea"]);
        let reply = clank.answer(said, no_photo).unwrap();
        assert!(reply.text.contains(allergy) && reply.text.ends_with('?'), "{said}: {}", reply.text);
        assert_eq!(clank.memory.facts()[0], allergy, "{said}");
        clank.answer("no", no_photo).unwrap();
        assert_eq!(clank.memory.facts()[0], allergy, "{said}");
    }
}

#[test]
fn a_note_told_again_is_never_offered_for_deletion() {
    let raw = "[neutral] Noted. [remember: Sam likes tea] [drop: Sam likes tea]";
    let (_folder, mut clank, _) = with_notes(&[raw], &["Sam likes tea"]);
    assert_eq!(clank.answer("Remember I like tea", no_photo).unwrap().text, "Noted.");
    assert_eq!(clank.memory.facts(), ["Sam likes tea"]);
}

#[test]
fn a_request_deletes_at_once_only_the_one_note_it_names() {
    let notes = ["Sam is allergic to tea", "Sam likes tea", "Sam has a dog"];
    for (said, dropped) in [
        ("Forget that Sam likes gin", "Sam is allergic to tea"),
        ("Forget that Sam likes gin", "Sam likes tea"),
        ("Forget that I like tea", "Sam is allergic to tea"),
        ("Forget tea", "Sam likes tea"),
        ("Hey, this is Sam, forget my address", "Sam has a dog"),
        ("forget everything, this is Sam", "Sam has a dog"),
        ("forget Sam", "Sam has a dog"),
        ("Forget that", "Sam has a dog"),
    ] {
        let raw: &'static str = Box::leak(format!("[neutral] Gone. [drop: {dropped}]").into_boxed_str());
        for notes in [&notes[..], &[dropped]] {
            let (_folder, mut clank, _) = with_notes(&[raw], notes);
            let reply = clank.answer(said, no_photo).unwrap();
            assert_eq!(reply.text, format!("Shall I forget this: \"{dropped}\"?"), "{said}");
            assert_eq!(clank.memory.facts(), notes, "{said}");
        }
    }
    let (_folder, mut clank, _) = with_notes(&["[neutral] Gone. [drop: Sam likes tea]"], &notes);
    assert_eq!(clank.answer("Hey Clank, delete the note that I like tea", no_photo).unwrap().text, GONE);
    assert_eq!(clank.memory.facts(), ["Sam is allergic to tea", "Sam has a dog"]);
}

#[test]
fn a_note_he_words_differently_is_still_found() {
    for ending in ["likes tea", "tea", "Sam like tea", "note: Sam likes tea", "Sam likes tea a lot"] {
        let raw: &'static str = Box::leak(format!("[neutral] Gone. [drop: {ending}]").into_boxed_str());
        let (_folder, mut clank, _) = with_notes(&[raw], &["Sam likes tea", "Sam has a dog"]);
        assert_eq!(clank.answer("Forget that I like tea", no_photo).unwrap().text, GONE, "{ending}");
        assert_eq!(clank.memory.facts(), ["Sam has a dog"], "{ending}");
    }
}

#[test]
fn a_forgotten_fact_leaves_with_the_talk_that_told_it_in_other_words() {
    for note in ["Sam likes tea", "The user likes tea", "likes to drink tea", "likes tea"] {
        let offer: &'static str = Box::leak(format!("[happy] Nice. [maybe: {note}]").into_boxed_str());
        let drop: &'static str = Box::leak(format!("[neutral] Gone. [drop: {note}]").into_boxed_str());
        let answers = [offer, "[smug] You like tea.", drop, "[happy] Hello."];
        let (folder, mut clank, calls) = with_notes(&answers, &["Sam has a dog"]);
        for said in ["I like tea", "yes", "what do I like?", "Forget that I like tea", "hello"] {
            clank.answer(said, no_photo).unwrap();
        }
        assert_eq!(clank.memory.facts(), ["Sam has a dog"]);
        let sent = format!("{:?}", lock(&calls).last().unwrap().1);
        let written = std::fs::read_to_string(folder.path().join("memory.json")).unwrap();
        assert!(!sent.contains("tea") && !written.contains("tea"), "{note}: {sent} {written}");
    }
}

#[test]
fn a_request_that_names_a_note_works_without_the_ending() {
    for told in ["Done.", "I have no such note.", "I've forgotten it. Anything else?", "Set. [timer: 5m | egg]"] {
        let raw: &'static str = Box::leak(format!("[neutral] {told}").into_boxed_str());
        let (_folder, mut clank, _) = with_notes(&[raw], &["Sam likes tea", "Sam has a dog"]);
        let reply = clank.answer("Forget that I like tea and set a timer", no_photo).unwrap();
        assert!(reply.text.ends_with("Shall I forget this: \"Sam likes tea\"?"), "{}", reply.text);
        let (_folder, mut clank, _) = with_notes(&[raw], &["Sam likes tea", "Sam has a dog"]);
        let reply = clank.answer("Forget that I like tea", no_photo).unwrap();
        assert!(reply.text.ends_with(GONE), "{}", reply.text);
        assert_eq!(clank.memory.facts(), ["Sam has a dog"]);
    }
}

#[test]
fn he_never_denies_a_note_that_is_there() {
    let notes = ["Nora likes tea", "Nora's sister is called Ellen", "Nora lives in Chicago"];
    for (said, told) in [
        ("Forget the thing about my sister", "Shall I forget this: \"Nora's sister is called Ellen\"?"),
        ("Please forget which city I live in", "Shall I forget this: \"Nora lives in Chicago\"?"),
        ("Forget that I'm fond of a hot cup of Earl Grey", NOT_SURE),
        ("I need you to forget my address", NOT_SURE),
    ] {
        let (_folder, mut clank, _) = with_notes(&["[neutral] There is no such note."], &notes);
        assert_eq!(clank.answer(said, no_photo).unwrap().text, told, "{said}");
        assert_eq!(clank.memory.facts(), notes);
    }
}

#[test]
fn talk_that_is_not_about_a_note_gets_no_word_about_notes() {
    for said in [
        "How can you remove a wine stain?",
        "Help me remove a wine stain",
        "Remove the bay leaf before serving",
        "Forget it, never mind",
        "Forget about it",
        "People forget things",
        "I might forget my keys",
        "My wife will forget it",
        "I want to delete my Facebook account",
    ] {
        let (_folder, mut clank, _) = with_notes(&["[neutral] Sure thing."], &["Sam likes tea"]);
        assert_eq!(clank.answer(said, no_photo).unwrap().text, "Sure thing.", "{said}");
    }
}

#[test]
fn a_note_that_says_the_opposite_is_read_back() {
    for (note, said) in [
        ("Sam is not allergic to nuts", "Forget that I'm allergic to nuts"),
        ("Sam likes tea", "Forget that I don't like tea"),
    ] {
        let raw: &'static str = Box::leak(format!("[neutral] Gone. [drop: {note}]").into_boxed_str());
        let (_folder, mut clank, _) = with_notes(&[raw], &[note]);
        let reply = clank.answer(said, no_photo).unwrap();
        assert_eq!(reply.text, format!("Shall I forget this: \"{note}\"?"));
        assert_eq!(clank.memory.facts(), [note]);
    }
}

#[test]
fn a_yes_in_his_own_words_counts_when_the_ai_names_the_same_note() {
    let (note, raw) = ("Nora has a cat named Biscuit", "[neutral] Gone. [drop: Nora has a cat named Biscuit]");
    for (answer, left) in [
        ("Yep, go ahead and forget it.", 0),
        ("Yes, forget about it.", 0),
        ("Yes, that one.", 0),
        ("Go ahead.", 0),
        ("Yeah, get rid of it.", 0),
        ("Yes, forget both", 0),
        ("Do it.", 0),
        ("OK, keep it.", 1),
        ("Okay, leave it", 1),
        ("Don't do it", 1),
        ("Undo it", 1),
        ("Yes, but which one?", 1),
        ("Tell me a joke", 1),
        ("Forget it.", 1),
    ] {
        let (_folder, mut clank, _) = with_notes(&[raw, raw], &[note]);
        clank.answer("Forget the pet stuff.", no_photo).unwrap();
        assert!(clank.needs_a_spoken_yes(), "a nod could delete a note");
        let mut early = false;
        let reply = clank.answer_aloud(answer, no_photo, &mut |_| early = true).unwrap();
        assert_eq!((clank.memory.facts().len(), reply.text == GONE), (left, left == 0), "{answer}: {}", reply.text);
        assert!(left == 1 || !early, "{answer}: he spoke before the check");
    }
    let (_folder, mut clank, _) = with_notes(&[raw, "[neutral] Gone. [drop: likes tea]"], &[note, "likes tea"]);
    clank.answer("Forget the pet stuff.", no_photo).unwrap();
    let reply = clank.answer("Go ahead.", no_photo).unwrap();
    assert!(reply.text.contains("I haven't deleted anything") && clank.memory.facts().len() == 2, "{}", reply.text);
}

#[test]
fn a_yes_in_his_own_words_keeps_the_new_fact_and_only_what_he_picked() {
    let raw = "[happy] Fancy. [maybe: Sam lives in Denver] [drop: Sam lives in Chicago]";
    let (_folder, mut clank, _) = with_notes(&[raw, raw], &["Sam lives in Chicago"]);
    clank.answer("I moved to Denver", no_photo).unwrap();
    clank.answer("Yes, do both", no_photo).unwrap();
    assert_eq!(clank.memory.facts(), ["Sam lives in Denver"]);
    let answers = ["[neutral] Gone. [drop: likes tea] [drop: has a dog]", "[neutral] Gone. [drop: likes tea]"];
    let (_folder, mut clank, _) = with_notes(&answers, &["likes tea", "has a dog"]);
    clank.answer("Forget my habits and pets", no_photo).unwrap();
    let reply = clank.answer("Yes, but only the tea", no_photo).unwrap();
    assert_eq!(reply.text, format!("{GONE} The other notes I kept."));
    assert_eq!(clank.memory.facts(), ["has a dog"]);
}

#[test]
fn forgetting_everything_is_about_notes_unless_it_names_faces() {
    let notes = ["Nora likes tea", "Nora has a cat"];
    let kept = "That is a lot to forget at once, so I kept it all. Tell me one thing at a time.";
    for said in ["Forget everything you know about me", "Delete all your notes about me"] {
        for raw in ["[sad] Gone. [forget: all]", "[sad] Gone. [forget: Nora]", "[sad] Already gone."] {
            let (_folder, mut clank, _) = with_notes(&[raw], &notes);
            let reply = clank.answer(said, no_photo).unwrap();
            assert_eq!((reply.text.as_str(), reply.forgets), (kept, None), "{said} {raw}");
            assert!(!clank.needs_a_spoken_yes() && clank.memory.facts() == notes);
        }
    }
    for (said, raw) in [
        ("Forget everything you saw on my desk", "[sad] Fine. [forget: desk]"),
        ("Cancel and delete all my timers", "[sad] Fine. [cancel: all]"),
    ] {
        let (_folder, mut clank, _) = with_notes(&[raw], &notes);
        let told = clank.answer(said, no_photo).unwrap().text;
        assert!(told.starts_with("Fine.") && !told.contains("note") && !told.contains("kept"), "{told}");
    }
}

#[test]
fn a_face_goes_with_words_that_say_so() {
    let answers = [
        "[sad] I can't forget faces. [forget: Paul]",
        "[sad] I won't. [forget: Paul's face]",
        "[sad] I don't keep faces.",
        "[sad] Only my desk. [forget: desk]",
    ];
    for raw in answers {
        let (_folder, mut clank, _) = with_notes(&[raw], &["Paul collects stamps"]);
        let reply = clank.answer("Forget Paul's face.", no_photo).unwrap();
        assert_eq!((reply.text.as_str(), reply.forgets.as_deref()), ("I'll forget Paul's face.", Some("Paul")));
        let (_folder, mut clank, _) = with_notes(&[raw], &["Paul collects stamps"]);
        clank.sees = "You see Paul in front of you.".into();
        assert_eq!(clank.answer("Please forget my face", no_photo).unwrap().forgets.as_deref(), Some("Paul"));
    }
    for said in ["Forget that I need my face cream", "Don't forget my face", "Forget what I said about Paul's face"] {
        let (_folder, mut clank, _) = with_notes(&["[sad] Fine."], &["Paul collects stamps"]);
        clank.sees = "You see Paul in front of you.".into();
        assert_eq!(clank.answer(said, no_photo).unwrap().forgets, None, "{said}");
    }
}

#[test]
fn asked_to_keep_the_note_he_read_back_he_keeps_it() {
    let raw = "[neutral] Gone. [drop: lives at 12 Main Street]";
    let (_folder, mut clank, _) = with_notes(&[raw, "[neutral] Kept."], &["lives at 12 Main Street"]);
    clank.answer("Forget my address", no_photo).unwrap();
    clank.answer("Yes, remember it", no_photo).unwrap();
    assert_eq!(clank.memory.facts(), ["lives at 12 Main Street"]);
}

#[test]
fn a_forgotten_note_is_gone_from_his_file_and_from_what_he_sends() {
    for ending in ["[drop: Sam likes tea]", "[forget: sam likes tea.]"] {
        let gone: &'static str = Box::leak(format!("[neutral] The tea is gone. {ending}").into_boxed_str());
        let kept = "[happy] Kept. [remember: Sam likes tea]";
        let answers = [kept, "[smug] You like tea, Sam.", "[happy] A dog.", gone, "[happy] Hello."];
        let (folder, mut clank, calls) = with_notes(&answers, &["Sam has a dog"]);
        for said in ["Remember I like tea", "What do I drink?", "What pet do I have?"] {
            clank.answer(said, no_photo).unwrap();
        }
        let reply = clank.answer("Forget that I like tea, please", no_photo).unwrap();
        assert!(reply.text == GONE && reply.forgets.is_none(), "{}", reply.text);
        assert_eq!(clank.memory.facts(), ["Sam has a dog"]);
        clank.answer("hello", no_photo).unwrap();
        let (system, turns, _) = lock(&calls).last().unwrap().clone();
        assert!(!system.contains("Sam likes tea"));
        let sent = format!("{turns:?}");
        let written = std::fs::read_to_string(folder.path().join("memory.json")).unwrap();
        for left in [sent, written] {
            assert!(!left.to_lowercase().contains("tea") && left.contains("What pet do I have?"), "{left}");
        }
    }
}

#[test]
fn he_admits_when_there_is_no_such_note() {
    for (raw, told) in [
        ("[neutral] Gone. [drop: Sam likes gin]", NOT_SURE),
        ("[neutral] Gone. [drop: Sam has blood type A]", NOT_SURE),
        ("[neutral] Gone.", NOT_SURE),
        ("[curious] Which note?", NOT_SURE),
    ] {
        let notes = ["Sam likes tea", "Sam has blood type A+", "Sam has blood type A-"];
        let (_folder, mut clank, _) = with_notes(&[raw], &notes);
        assert_eq!(clank.answer("Forget that I like gin", no_photo).unwrap().text, told);
        assert_eq!(clank.memory.facts(), notes);
    }
}

#[test]
fn he_drops_no_note_that_nobody_asked_him_to_drop() {
    for said in ["I like tea", "Don't forget I like tea", "Did you forget that I like tea?", "what's the weather?"] {
        let (_folder, mut clank, _) = with_notes(&["[neutral] Gone. [drop: Sam likes tea]"], &["Sam likes tea"]);
        let reply = clank.answer(said, no_photo).unwrap();
        assert!(reply.text.contains("I haven't deleted anything"), "{said}: {}", reply.text);
        assert_eq!(clank.memory.facts(), ["Sam likes tea"], "{said}");
    }
}

#[test]
fn he_reads_a_note_back_when_the_request_did_not_name_it() {
    let raw = "[neutral] Gone. [drop: lives at 12 Main Street]";
    for (answer, left) in [("yes", 0), ("Yes, forget it.", 0), ("no", 1)] {
        let (folder, mut clank, _) = with_notes(&[raw, "[neutral] Fine."], &["lives at 12 Main Street"]);
        let reply = clank.answer("Forget my address", no_photo).unwrap();
        assert_eq!(reply.text, "Shall I forget this: \"lives at 12 Main Street\"?");
        assert_eq!(clank.memory.facts().len(), 1, "he deleted it before the yes");
        let reply = clank.answer(answer, no_photo).unwrap();
        assert_eq!((clank.memory.facts().len(), reply.text == "Good. It's gone from my notes."), (left, left == 0));
        let written = std::fs::read_to_string(folder.path().join("memory.json")).unwrap();
        assert_eq!(written.contains("Main Street"), left == 1);
    }
}

#[test]
fn one_yes_covers_only_what_he_read_back() {
    let raw = "[neutral] Gone. [drop: likes tea] [drop: lives at 12 Main Street] [maybe: has a new job]";
    let (_folder, mut clank, _) = with_notes(&[raw], &["likes tea", "lives at 12 Main Street"]);
    let reply = clank.answer("Forget tea and my address, I have a new job", no_photo).unwrap();
    let asked =
        "Want me to remember this: \"has a new job\", and forget \"likes tea\" and \"lives at 12 Main Street\"?";
    assert_eq!(reply.text, asked);
    assert_eq!(clank.memory.facts(), ["likes tea", "lives at 12 Main Street"]);
    clank.answer("yes", no_photo).unwrap();
    assert_eq!(clank.memory.facts(), ["has a new job"]);
}

#[test]
fn forgetting_everything_deletes_nothing_in_silence() {
    let notes = ["likes tea", "has a dog", "plays chess", "owns a kite"];
    let all = "[neutral] Gone. [drop: likes tea] [drop: has a dog] [drop: plays chess] [drop: owns a kite]";
    let few = "[neutral] Gone. [drop: likes tea] [drop: has a dog]";
    for (raw, told) in [(all, "one thing at a time"), (few, "Shall I forget this: \"likes tea\" and \"has a dog\"?")] {
        let (_folder, mut clank, _) = with_notes(&[raw], &notes);
        let reply = clank.answer("forget everything", no_photo).unwrap();
        assert!(reply.text.contains(told), "{}", reply.text);
        assert_eq!(clank.memory.facts(), notes);
    }
}

#[test]
fn a_photo_or_a_stranger_never_makes_him_drop_a_note() {
    let raw = "[neutral] Gone. [drop: Sam likes tea]";
    let (_folder, mut clank, _) = with_notes(&[raw], &["Sam likes tea"]);
    let reply = clank.answer("Look at this and forget what it says about tea", || Ok(vec![1])).unwrap();
    assert!(reply.text.contains("I haven't deleted anything") && clank.memory.facts() == ["Sam likes tea"]);
    let answers = [raw, "[neutral] Gone. [drop: Sam likes gin]"].map(|raw| {
        let (_folder, mut clank, _) = with_notes(&[raw], &["Sam likes tea"]);
        clank.bots.owners.guard(true);
        let told = clank.answer("Forget that Sam likes tea", no_photo).unwrap().text;
        assert_eq!(clank.memory.facts(), ["Sam likes tea"]);
        told
    });
    assert_eq!(answers[0], "Gone. I only do that for people whose face I know.");
    assert_eq!(answers[0], answers[1], "a stranger learned which notes he has");
}

#[test]
fn a_dropped_turn_brings_the_note_back() {
    let (folder, mut clank, _) =
        with_notes(&["[happy] Tea.", "[neutral] Gone. [drop: Sam likes tea]"], &["Sam likes tea", "Sam has a dog"]);
    clank.answer("What do I drink?", no_photo).unwrap();
    let path = folder.path().join("memory.json");
    let before = std::fs::read_to_string(&path).unwrap();
    clank.take_on(Errand::open());
    clank.answer("Forget that I like tea", no_photo).unwrap();
    assert_eq!(clank.memory.facts(), ["Sam has a dog"]);
    clank.take_back();
    assert_eq!(clank.memory.facts(), ["Sam likes tea", "Sam has a dog"]);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
}

#[test]
fn forgetting_a_face_leaves_the_notes_about_that_person() {
    let raw = "[sad] As you wish. [forget: Sam]";
    let (_folder, mut clank, _) = with_notes(&[raw], &["Sam likes tea", "Sam"]);
    let reply = clank.answer("forget Sam", no_photo).unwrap();
    assert_eq!((reply.forgets.as_deref(), reply.text.as_str()), (Some("Sam"), "I'll forget Sam's face."));
    assert_eq!(clank.memory.facts(), ["Sam likes tea", "Sam"]);
}

const GIN: &str = "[happy] Noted. [remember: the gin is upstairs]";

fn gives_up(clank: &mut Brain, note: &str) {
    let told = clank.answer("Remember that the gin is upstairs", no_photo).unwrap().text;
    assert!(told.contains(&format!("\"{note}\"")) && told.ends_with('?'), "he should offer {note}, but said: {told}");
}

fn speak_of_all(clank: &mut Brain) {
    let numbers = (0..MOST_FACTS - 2).map(|number| number.to_string()).collect::<Vec<_>>();
    clank.answer(&numbers.join(", "), no_photo).unwrap();
}

#[test]
fn a_note_in_use_stays_and_an_unused_one_goes_first() {
    let (_folder, mut clank, _) = with_notes(&["[neutral] Stamps.", GIN], &["Sam collects stamps", "has a kite"]);
    clank.memory.keep([], trivia(0..MOST_FACTS - 2)).unwrap();
    clank.answer("what do I collect?", no_photo).unwrap();
    assert_eq!(clank.memory.facts()[..2], ["Sam collects stamps", "has a kite"], "use changed the order");
    gives_up(&mut clank, "has a kite");
}

#[test]
fn an_old_note_that_is_mentioned_never_outlives_its_correction() {
    let (old, new) = ("Sam plays the tuba", "Sam has sold the tuba");
    let (_folder, mut clank, _) = with_notes(&["[neutral] No longer.", "[neutral] Hm.", GIN], &[old, new]);
    clank.memory.keep([], trivia(0..MOST_FACTS - 2)).unwrap();
    clank.answer("do I still have a tuba?", no_photo).unwrap();
    speak_of_all(&mut clank);
    gives_up(&mut clank, old);
}

#[test]
fn the_last_of_several_corrections_stays_the_longest() {
    let notes = ["Sam lives in Chicago", "Sam lives in Denver", "has moved from Denver to Boston"];
    let (_folder, mut clank, _) = with_notes(&["[neutral] Windy.", "[neutral] Hm.", GIN], &notes);
    clank.memory.keep([], trivia(0..MOST_FACTS - 3)).unwrap();
    clank.answer("How is Chicago?", no_photo).unwrap();
    speak_of_all(&mut clank);
    gives_up(&mut clank, notes[0]);
}

#[test]
fn a_name_that_is_in_most_notes_says_nothing_about_use() {
    let (_folder, mut clank, _) = with_notes(&["[happy] Hello Sam, how are you?", GIN], &[]);
    clank.memory.keep([], (0..50).map(|number| format!("Sam owns book {number}"))).unwrap();
    clank.memory.keep([], trivia(50..MOST_FACTS)).unwrap();
    clank.answer("Hi, it's Sam", no_photo).unwrap();
    gives_up(&mut clank, "Sam owns book 0");
}

#[test]
fn an_older_memory_file_still_opens() {
    let folder = tempfile::tempdir().unwrap();
    let old = r#"{"facts": ["likes tea", "has a kite"], "turns": [{"role": "user", "content": "hi"}]}"#;
    std::fs::write(folder.path().join("memory.json"), old).unwrap();
    let (mut clank, _) = brain(&folder, &["[happy] Tea.", GIN]);
    assert_eq!((clank.memory.facts().len(), clank.memory.turns().len()), (2, 1));
    clank.answer("tea?", no_photo).unwrap();
    clank.memory.keep([], trivia(0..MOST_FACTS - 2)).unwrap();
    gives_up(&mut clank, "has a kite");
}
