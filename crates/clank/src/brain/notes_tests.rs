use super::tests::{Calls, brain, no_photo};
use super::*;
use crate::lock;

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
        assert_eq!(offered.text, "Fancy. Want me to remember that, and forget \"Sam lives in Chicago\"?");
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
    assert_eq!(clank.answer("Hey Clank, delete the note that I like tea", no_photo).unwrap().text, "Gone.");
    assert_eq!(clank.memory.facts(), ["Sam is allergic to tea", "Sam has a dog"]);
}

#[test]
fn a_note_he_words_differently_is_still_found() {
    for ending in ["likes tea", "tea", "Sam like tea", "note: Sam likes tea", "Sam likes tea a lot"] {
        let raw: &'static str = Box::leak(format!("[neutral] Gone. [drop: {ending}]").into_boxed_str());
        let (_folder, mut clank, _) = with_notes(&[raw], &["Sam likes tea", "Sam has a dog"]);
        assert_eq!(clank.answer("Forget that I like tea", no_photo).unwrap().text, "Gone.", "{ending}");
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
fn he_never_lets_a_promise_to_forget_stand_when_no_note_went() {
    for told in ["Done.", "Okay, I'll forget that.", "Consider it out of my head.", "As you wish."] {
        let raw: &'static str = Box::leak(format!("[neutral] {told}").into_boxed_str());
        let (_folder, mut clank, _) = with_notes(&[raw], &["Sam likes tea"]);
        let reply = clank.answer("Forget that I like tea", no_photo).unwrap();
        assert_eq!(reply.text, format!("{told} I deleted no note."));
    }
    let raw = "[neutral] Use cold water, and the stain is gone.";
    let (_folder, mut clank, _) = with_notes(&[raw], &["Sam likes tea"]);
    let reply = clank.answer("How can you remove a wine stain?", no_photo).unwrap();
    assert_eq!(reply.text, "Use cold water, and the stain is gone.");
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
        assert!(reply.text == "The tea is gone." && reply.forgets.is_none(), "{}", reply.text);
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
        ("[neutral] Gone. [drop: Sam likes gin]", "I found no note like that, so I deleted nothing."),
        ("[neutral] Gone. [drop: Sam has blood type A]", "I found no note like that, so I deleted nothing."),
        ("[neutral] Gone.", "Gone. I deleted no note."),
        ("[curious] Which note?", "Which note?"),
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
        assert_eq!((clank.memory.facts().len(), reply.text == "Good. It's gone."), (left, left == 0));
        let written = std::fs::read_to_string(folder.path().join("memory.json")).unwrap();
        assert_eq!(written.contains("Main Street"), left == 1);
    }
}

#[test]
fn one_yes_covers_only_what_he_read_back() {
    let raw = "[neutral] Gone. [drop: likes tea] [drop: lives at 12 Main Street] [maybe: has a new job]";
    let (_folder, mut clank, _) = with_notes(&[raw], &["likes tea", "lives at 12 Main Street"]);
    let reply = clank.answer("Forget tea and my address, I have a new job", no_photo).unwrap();
    let asked = "Want me to remember that, and forget \"likes tea\" and \"lives at 12 Main Street\"?";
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
    assert_eq!((reply.forgets.as_deref(), reply.text.as_str()), (Some("Sam"), "As you wish."));
    assert_eq!(clank.memory.facts(), ["Sam likes tea", "Sam"]);
}

#[test]
fn a_note_in_use_stays_and_an_unused_one_goes_first() {
    let (_folder, mut clank, _) = with_notes(&["[neutral] Nuts."], &["Sam is allergic to peanuts", "has a kite"]);
    clank.memory.keep([], trivia(0..98)).unwrap();
    clank.answer("which snack am I allergic to?", no_photo).unwrap();
    assert_eq!(clank.memory.facts()[..2], ["Sam is allergic to peanuts", "has a kite"], "use changed the order");
    clank.memory.keep([], ["Sam likes tea".to_owned()]).unwrap();
    let facts = clank.memory.facts();
    assert_eq!(
        (facts.len(), facts[0].as_str(), facts[1].as_str()),
        (100, "Sam is allergic to peanuts", "Trivia number 0")
    );
}

#[test]
fn an_old_note_that_is_mentioned_never_outlives_its_correction() {
    let (old, new) = ("Sam is allergic to nuts", "Sam has outgrown the nut allergy");
    let (_folder, mut clank, _) = with_notes(&["[neutral] No longer."], &[old, new]);
    clank.memory.keep([], trivia(0..98)).unwrap();
    clank.answer("am I allergic to something?", no_photo).unwrap();
    assert_eq!(clank.memory.facts()[..2], [old, new]);
    clank.memory.keep([], trivia(100..199)).unwrap();
    assert_eq!((clank.memory.facts().len(), clank.memory.facts()[0].as_str()), (100, new));
}

#[test]
fn the_last_of_several_corrections_stays_the_longest() {
    let notes = ["Sam lives in Chicago", "Sam lives in Denver", "has moved from Denver to Boston"];
    let (_folder, mut clank, _) = with_notes(&["[neutral] Windy."], &notes);
    clank.memory.keep([], trivia(0..97)).unwrap();
    clank.answer("How is Chicago?", no_photo).unwrap();
    clank.memory.keep([], trivia(100..198)).unwrap();
    assert_eq!(clank.memory.facts()[..2], notes[1..]);
}

#[test]
fn a_name_that_is_in_most_notes_says_nothing_about_use() {
    let (_folder, mut clank, _) = with_notes(&["[happy] Hello Sam, how are you?"], &[]);
    clank.memory.keep([], (0..50).map(|number| format!("Sam owns book {number}"))).unwrap();
    clank.memory.keep([], trivia(50..100)).unwrap();
    clank.answer("Hi, it's Sam", no_photo).unwrap();
    clank.memory.keep([], ["likes tea".to_owned()]).unwrap();
    assert_eq!(clank.memory.facts()[0], "Sam owns book 1");
}

#[test]
fn an_older_memory_file_still_opens() {
    let folder = tempfile::tempdir().unwrap();
    let old = r#"{"facts": ["likes tea", "has a kite"], "turns": [{"role": "user", "content": "hi"}]}"#;
    std::fs::write(folder.path().join("memory.json"), old).unwrap();
    let (mut clank, _) = brain(&folder, &["[happy] Tea."]);
    assert_eq!((clank.memory.facts().len(), clank.memory.turns().len()), (2, 1));
    clank.answer("tea?", no_photo).unwrap();
    clank.memory.keep([], trivia(0..99)).unwrap();
    assert_eq!(clank.memory.facts()[0], "likes tea");
}
