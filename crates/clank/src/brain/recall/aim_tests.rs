use super::tests::{Desk, TOLD};
use super::*;
use crate::brain::keeping::SAME_AS_BEFORE;

const ROME: &str = "The trip to Rome is in May";
const KEY: &str = "The spare key is at number 12";
const JUNE: &str = "[smug] Fine. [remember: The trip to Rome is in June]";
const GONE: &str = "Good. It's gone from my notes.";

impl Desk {
    fn still_has(&self, note: &str) -> bool {
        self.notes().iter().any(|kept| kept == note)
    }
}

#[test]
fn yes_and_another_number_is_no_yes_to_the_note_he_read() {
    for said in ["Yes, 3.", "Yes, number three.", "Okay, 3.", "Yes, but I meant the third one.", "Sure, the 3rd."] {
        let mut desk = Desk::opened(&[]);
        desk.says("Forget number one.");
        assert!(desk.says(said).contains(ROME), "{said}");
        assert_eq!(desk.notes().len(), 5, "{said}");
    }
    for said in ["Yes, 1.", "Yes, number one."] {
        let mut desk = Desk::opened(&[]);
        desk.says("Forget number one.");
        assert_eq!(desk.says(said), GONE, "{said}");
        assert!(!desk.still_has("Sam likes tea"), "{said}");
    }
}

#[test]
fn another_number_after_a_note_the_ai_chose_is_no_yes_either() {
    let mut desk = Desk::opened(&["[smug] Fine. [drop: Sam likes tea] [remember: Sam likes coffee]", "[happy] Hm."]);
    assert!(desk.says("About number one, I drink coffee these days.").contains("forget \"Sam likes tea\"?"));
    desk.says("Yes, 3.");
    assert!(desk.still_has("Sam likes tea") && desk.still_has(ROME));
}

#[test]
fn not_this_number_but_that_one_means_that_one() {
    for said in ["Not number one, number three.", "No, number three, not number one.", "No, not the first one, 3."] {
        let mut desk = Desk::opened(&[]);
        desk.says("Forget number one.");
        assert!(desk.says(said).contains(ROME), "{said}");
    }
    assert!(Desk::opened(&[]).says("Forget number three, not number one.").contains(ROME));
    assert_eq!(Desk::opened(&[]).says("Forget number one, I mean number three."), ONE_AT_A_TIME);
}

#[test]
fn a_bare_number_or_a_row_is_a_number_on_the_list() {
    for said in [
        "3 is wrong, it's in June.",
        "Three is wrong, it's June.",
        "Row three needs to be June.",
        "No. 3 is wrong, it's June.",
    ] {
        let mut desk = Desk::opened(&[JUNE]);
        assert!(desk.says(said).contains("forget Alex's \"The trip to Rome is in May\"?"), "{said}");
    }
}

#[test]
fn a_wrong_note_he_is_told_to_forget_is_simply_forgotten() {
    for said in ["Number three is wrong, forget it.", "Forget number three, it's wrong.", "Delete 3, that's not right."]
    {
        let mut desk = Desk::opened(&[]);
        assert!(desk.says(said).starts_with("Shall I forget Alex's note \"The trip to Rome"), "{said}");
    }
}

#[test]
fn two_corrections_at_once_change_nothing() {
    for said in [
        "Number one is wrong, it's coffee, and number three is in June.",
        "Number one is coffee now and number three is June now.",
        "Number one is wrong. Number three should be June.",
    ] {
        let mut desk = Desk::opened(&[]);
        assert_eq!(desk.says(said), ONE_AT_A_TIME, "{said}");
        desk.says("Close the list.");
        assert_eq!(desk.notes().len(), 5);
    }
    let mut desk = Desk::opened(&[JUNE]);
    assert!(desk.says("Number three is wrong, it's with bus number two.").contains(ROME));
}

#[test]
fn that_one_is_the_note_he_read_last_and_not_one_touched_before() {
    let mut desk = Desk::opened(&[]);
    desk.clank.list.pick(&newest_first(desk.clank.memory.notes())[0], Instant::now());
    desk.says("Read number three.");
    assert!(desk.says("Forget that one.").contains(ROME));
}

#[test]
fn the_ai_hears_what_every_number_in_front_of_them_is() {
    for said in ["Is the other one, 3, still right?", "Put number one where number three is."] {
        let mut desk = Desk::opened(&["[happy] Hm."]);
        desk.says(said);
        let sent = desk.last_sent();
        assert!(sent.contains("number 1 is \"Sam likes tea\"") && sent.contains("number 3 is \"The trip"), "{sent}");
        assert!(!sent.contains("jam4tea"), "{sent}");
    }
}

#[test]
fn news_about_another_note_never_takes_the_note_he_only_mentioned() {
    let mut desk = Desk::opened(&["[happy] Noted. [remember: Sam lives in Denver] [drop: Sam lives in Portland]"]);
    let told = desk.says("I like number three best. By the way, I live in Denver now.");
    assert!(told.contains("forget \"Sam lives in Portland\"?") && !told.contains("Rome"), "{told}");
}

#[test]
fn a_number_without_a_list_never_deletes_a_note_with_that_number_in_it() {
    let told = [(KEY, Some("Sam")), ("Sam likes tea", Some("Sam"))];
    let mut desk = Desk::with(&told, &["[smug] Gone. [drop: The spare key is at number 12]"], true);
    let told = desk.says("Forget number 12.");
    assert!(desk.still_has(KEY) && told.contains(KEY), "{told}");
}

#[test]
fn a_note_kept_by_touch_stays_even_if_the_ai_hears_a_yes() {
    let mut desk = Desk::opened(&["[smug] Gone. [drop: The trip to Rome is in May]"]);
    desk.says("Forget number three.");
    desk.clank.list.keep_it(Instant::now());
    desk.says("Yes, go ahead and lose the trip.");
    assert!(desk.still_has(ROME));
}

#[test]
fn a_yes_with_another_wish_in_it_deletes_nothing() {
    for said in ["Okay, but lose the tea.", "Right, I meant the tea.", "Sure, another one."] {
        let mut desk = Desk::opened(&["[smug] Gone. [drop: The trip to Rome is in May] [drop: Sam likes tea]"]);
        desk.says("Forget number three.");
        desk.says(said);
        assert_eq!(desk.notes().len(), 5, "{said}");
    }
}

#[test]
fn never_mind_ends_a_correction() {
    for said in ["Never mind.", "Oh, never mind.", "Leave it.", "No, leave it as it is.", "Nothing."] {
        let mut desk = Desk::opened(&["[curious] What is right, then?"]);
        desk.says("Number three is wrong.");
        assert_eq!(desk.says(said), KEPT, "{said}");
        assert!(desk.clank.offer.is_none() && desk.clank.list.is_open(), "{said}");
    }
}

#[test]
fn another_order_is_not_what_is_right() {
    for said in ["Set a timer for ten minutes.", "Tell me a joke.", "Play the next song, please."] {
        let mut desk = Desk::opened(&["[curious] What is right, then?", "[happy] Hm."]);
        desk.says("Number three is wrong.");
        desk.says(said);
        assert!(!desk.last_sent().contains("correct this note"), "{said}");
    }
    let mut desk = Desk::opened(&["[curious] What is right, then?", JUNE]);
    desk.says("Number three is wrong.");
    assert!(desk.says("Say June.").contains("forget Alex's"));
}

#[test]
fn a_number_said_haltingly_is_still_that_number() {
    for said in
        ["Um, forget number, uh, three.", "Erase note three.", "Delete the 3rd, please.", "Remove the bottom one."]
    {
        assert!(Desk::opened(&[]).says(said).contains(ROME), "{said}");
    }
}

#[test]
fn a_correction_without_news_or_with_another_note_in_it_takes_nothing_away() {
    for (said, answer) in [
        ("Number three is wrong.", "[sad] Oh. [remember: The trip to Rome is in]"),
        ("Number three isn't right.", "[sad] Oh. [remember: The trip to Rome is off]"),
        ("Number three is wrong, it's the other thing.", "[sad] Oh. [remember: Sam likes tea]"),
    ] {
        let mut desk = Desk::opened(&[answer]);
        assert_eq!(desk.says(said), format!("Oh. {SAME_AS_BEFORE}"), "{said}");
        assert!(desk.clank.offer.is_none(), "{said}");
    }
}

#[test]
fn he_says_whose_note_goes_when_two_people_said_the_same() {
    let told = [("likes tea", Some("Alex")), ("likes tea", Some("Sam"))];
    let mut desk = Desk::with(&told, &["[smug] Fine. [remember: likes coffee]"], true);
    desk.says("Show me your notes.");
    let told = desk.says("Number two is wrong, it's coffee.");
    assert!(told.contains("and forget Alex's \"likes tea\"?"), "{told}");
    desk.says("Yes.");
    let left: Vec<_> = desk.clank.memory.notes().iter().map(|note| (note.text.as_str(), note.who.as_deref())).collect();
    assert_eq!(left, [("likes tea", Some("Sam")), ("likes coffee", Some("Alex"))]);
}

#[test]
fn a_note_he_does_not_read_aloud_is_named_by_its_number_and_shown() {
    let told = [("Sam has asthma", Some("Sam")), ("Alex is allergic to peanuts", Some("Alex"))];
    let mut desk = Desk::with(&told, &[], true);
    desk.says("Show me your notes.");
    desk.says("Close the list.");
    assert_eq!(desk.says("Forget number two."), "Shall I forget number 2, the one about health?");
    assert!(desk.clank.list.is_open(), "nobody can see which one he means");
    assert_eq!(desk.clank.list.picked().unwrap().text, "Sam has asthma");
}

#[test]
fn a_shared_word_alone_does_not_make_a_note_fit() {
    let lessons = [("Sam takes French lessons", Some("Sam")), TOLD[1], TOLD[2]];
    for (said, answer) in [
        ("What do you remember about the French Revolution?", "[smug] Heads rolled."),
        ("What do you remember about Alex's wedding?", "[smug] Not a thing."),
    ] {
        let mut desk = Desk::with(&lessons, &[answer], true);
        assert!(answer.ends_with(&desk.says(said)), "{said}");
        assert!(!desk.last_sent().contains("peanuts"), "{}", desk.last_sent());
    }
    let mut desk = Desk::with(&lessons, &["[smug] In May."], true);
    desk.says("What do you remember about the flight to Rome?");
    assert!(desk.last_sent().contains("\"The trip to Rome is in May\""), "{}", desk.last_sent());
    let mut desk = Desk::with(&lessons, &[], true);
    assert!(
        desk.says("What do you remember about my French lessons?").contains("It says: \"Sam takes French lessons\".")
    );
}
