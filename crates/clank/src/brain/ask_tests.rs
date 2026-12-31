use super::keep_tests::kept;
use super::tests::{brain, no_photo};
use super::*;
use crate::audio::name::without_name;

fn told(said: &str, raw: &'static str) -> (Brain, String, tempfile::TempDir) {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _) = brain(&folder, &[raw]);
    let told = clank.answer(said, no_photo).unwrap().text;
    (clank, told, folder)
}

#[test]
fn he_never_promises_what_he_then_asks_about() {
    let mut wrong = Vec::new();
    for (raw, rest) in [
        ("[happy] A fine choice. I will remember that you like coffee. [maybe: likes coffee]", "A fine choice. "),
        ("[happy] I'll remember that. Black, I hope. [maybe: likes coffee]", "Black, I hope. "),
        ("[happy] Noted. [maybe: likes coffee]", ""),
        ("[happy] Coffee it is, and I won't forget it. Bold. [maybe: likes coffee]", "Bold. "),
        ("[happy] A fine choice. I will remember that you like coffee. [remember: likes coffee]", "A fine choice. "),
        ("[happy] Consider it remembered. Bold. [maybe: likes coffee]", "Bold. "),
        ("[happy] Bold. I shall not forget it. [maybe: likes coffee]", "Bold. "),
    ] {
        let (mut clank, told, _folder) = told("I like coffee.", raw);
        if told != format!("{rest}Want me to remember that you like coffee?") {
            wrong.push(told);
        }
        assert!(kept(&clank).is_empty(), "stored without a yes: {raw}");
        assert_eq!(clank.answer("Yes...", no_photo).unwrap().text, "Got it.");
        assert_eq!(kept(&clank), ["likes coffee"]);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_promise_about_another_fact_that_he_did_keep_stays() {
    let raw = "[happy] I'll remember the bins. I'll remember that you like coffee. [remember: the bins go out on Monday] \
[maybe: likes coffee]";
    let (clank, told, _folder) = told("Remember the bins go out on Monday. I like coffee, by the way.", raw);
    assert_eq!(told, "I'll remember the bins. Want me to remember that you like coffee?");
    assert_eq!(kept(&clank), ["the bins go out on Monday"]);
}

#[test]
fn a_whisper_that_loses_its_promise_still_ends() {
    let raw = "[happy] Bold. <whisper>I'll remember that. Our secret.</whisper> [maybe: likes coffee]";
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _) = brain(&folder, &[raw]);
    let spoken = clank.answer("I like coffee", no_photo).unwrap().spoken;
    assert_eq!(spoken, "Bold. <whisper> Our secret.</whisper> Want me to remember that you like coffee?");
}

#[test]
fn a_short_note_about_the_speaker_is_asked_in_plain_words_and_every_other_note_word_for_word() {
    let mut wrong = Vec::new();
    for (note, asked) in [
        ("likes coffee", "that you like coffee"),
        ("Likes coffee.", "that you like coffee"),
        ("I like coffee.", "that you like coffee"),
        ("has a cat", "that you have a cat"),
        ("I'm a teacher", "that you are a teacher"),
        ("is a teacher", "that you are a teacher"),
        ("lives in Denver", "that you live in Denver"),
        ("works at a bakery", "that you work at a bakery"),
        ("Kim likes coffee", "this: \"Kim likes coffee\""),
        ("likes Kim", "this: \"likes Kim\""),
        ("loves his wife", "this: \"loves his wife\""),
        ("has a sick mother", "this: \"has a sick mother\""),
        ("is a vegan", "this: \"is a vegan\""),
        ("has diabetes", "this: \"has diabetes\""),
        ("doesn't like coffee", "this: \"doesn't like coffee\""),
        ("likes coffee but not tea", "this: \"likes coffee but not tea\""),
        ("likes coffee, hates tea", "this: \"likes coffee, hates tea\""),
        ("likes coffee and works at a bakery", "this: \"likes coffee and works at a bakery\""),
        ("likes coffee with milk in the morning", "this: \"likes coffee with milk in the morning\""),
        ("likes my coffee", "this: \"likes my coffee\""),
        ("likes", "this: \"likes\""),
        ("wife likes coffee", "this: \"wife likes coffee\""),
    ] {
        let raw: &'static str = Box::leak(format!("[happy] Oh. [maybe: {note}]").into_boxed_str());
        let said = format!("By the way: {note}");
        let (_, told, _folder) = told(&said, raw);
        if !told.contains(&format!("Want me to remember {asked}")) {
            wrong.push((note, told));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn an_order_as_his_ears_really_write_it_is_kept_at_once_without_a_question() {
    let mut wrong = Vec::new();
    for heard in [
        "Hey Clank, remember that I like coffee.",
        "Hey Clank. Remember that I like coffee.",
        "Hey Clank! Remember that I like coffee.",
        "Hey Clanks. Remember that I like coffee.",
        "Remember that I like coffee.",
        "Hey Clank, remember I like coffee.",
        "Remember I like coffee.",
        "Remember, I like coffee.",
    ] {
        for raw in [
            "[happy] A fine choice. [maybe: likes coffee]",
            "[happy] A fine choice. I will remember that you like coffee. [remember: likes coffee]",
            "[happy] A fine choice. I will remember that you like coffee.",
            "[happy] A fine choice.",
            "[happy] A fine choice. Want me to remember that you like coffee?",
        ] {
            let (clank, told, _folder) = told(without_name(heard, "Clank"), raw);
            if told.contains('?') || kept(&clank).len() != 1 || !told.contains("emember") {
                wrong.push((heard, raw, told, kept(&clank)));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
