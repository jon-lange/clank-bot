use super::tests::Desk;
use super::*;
use crate::lock;
use crate::skills::{Skill, Skills};

const ROME: &str = "Alex told me: \"The trip to Rome is in May\".";
const JUNE: &str = "[smug] Fine. [remember: The trip to Rome is in June] [drop: Sam likes tea]";
const FORGET_ROME: &str = "Shall I forget Alex's note \"The trip to Rome is in May\"?";
const WHAT_IS_RIGHT: &str = "[curious] What is right, then?";

impl Desk {
    pub(super) fn last_sent(&self) -> String {
        lock(&self.calls).last().unwrap().1.last().unwrap().content.clone()
    }

    fn corrects_rome(&mut self, said: &str) {
        let told = self.says(said);
        assert!(told.contains("is in June\", and forget Alex's \"The trip to Rome is in May\"?"), "{said} {told}");
        assert_eq!(self.notes().len(), 5, "{said}");
    }
}

#[test]
fn he_reads_the_note_with_that_number_himself() {
    for said in [
        "Read number three.",
        "Read me the third one, please.",
        "What does number three say?",
        "What's number three?",
        "Can you read out the last one?",
    ] {
        let mut desk = Desk::opened(&[]);
        assert_eq!(desk.says(said), ROME, "{said}");
        assert!(desk.asked() == 0 && desk.clank.list.is_open(), "{said}");
    }
    let mut desk = Desk::opened(&[]);
    assert!(!desk.says("Read number two.").contains("jam4tea"));
    assert_eq!(desk.says("Read number nine."), NOT_THERE);
    assert!(desk.clank.needs_no_ai("Read number two."));
}

#[test]
fn that_one_is_the_note_he_just_read() {
    let mut desk = Desk::opened(&[JUNE]);
    desk.says("Read number three.");
    desk.corrects_rome("That's wrong, it's in June.");
    let mut desk = Desk::opened(&[]);
    desk.says("Read number three.");
    assert_eq!(desk.says("Forget that one."), FORGET_ROME);
}

#[test]
fn a_number_and_what_it_is_now_is_a_correction() {
    for said in [
        "Number three: it's in June now.",
        "Number three, it's in June now.",
        "Number three is in June now.",
        "Okay, the third one is June now.",
    ] {
        Desk::opened(&[JUNE]).corrects_rome(said);
    }
}

#[test]
fn another_number_moves_the_correction_to_that_note() {
    for (first, answers) in [
        ("Number one is wrong, it's in June.", vec![WHAT_IS_RIGHT, JUNE]),
        ("Number nine is wrong, it's in June.", vec![JUNE]),
        ("That's wrong, it's in June.", vec![JUNE]),
    ] {
        for second in ["No, number three.", "Number three.", "Sorry, I meant the third one."] {
            let mut desk = Desk::opened(&answers);
            desk.says(first);
            desk.corrects_rome(second);
            let sent = desk.last_sent();
            assert!(
                sent.contains("yours: \"The trip to Rome is in May\"") && sent.ends_with("wrong, it's in June."),
                "{sent}"
            );
            assert!(!sent.contains("umber"), "{sent}");
        }
    }
}

#[test]
fn another_number_moves_the_question_whether_to_forget() {
    for first in ["Forget number one.", "Forget number nine."] {
        let mut desk = Desk::opened(&[]);
        desk.says(first);
        assert_eq!(desk.says("No, I meant number three."), FORGET_ROME, "{first}");
        assert_eq!(desk.says("Yes."), "Good. It's gone from my notes.");
        assert!(desk.notes().len() == 4 && !desk.notes().iter().any(|note| note.contains("Rome")));
    }
}

#[test]
fn no_and_something_else_corrects_the_same_note_again() {
    let july = "[smug] Fine. [remember: The trip to Rome is in July] [drop: The trip to Rome is in May]";
    let mut desk = Desk::opened(&[JUNE, july]);
    desk.corrects_rome("Number three is wrong, it's in June.");
    let told = desk.says("No, July.");
    assert!(told.contains("is in July\", and forget Alex's \"The trip to Rome is in May\"?"), "{told}");
    desk.says("Yes.");
    assert!(desk.notes().len() == 5 && desk.notes().contains(&"The trip to Rome is in July".to_owned()));
}

#[test]
fn a_number_in_other_talk_tells_the_ai_which_note_it_is_and_changes_nothing() {
    let mut desk = Desk::opened(&["[happy] Rome is nice. [maybe: Sam loves Rome]"]);
    let told = desk.says("I like number three best.");
    assert!(!told.contains("forget") && desk.notes().len() == 5, "{told}");
    assert!(desk.last_sent().contains("\"The trip to Rome is in May\""));
    let mut desk = Desk::opened(&["[happy] It is.", "[happy] Sunny."]);
    desk.says("Is number three right?");
    assert!(desk.last_sent().contains("\"The trip to Rome is in May\""));
    desk.says("How is the weather?");
    assert!(!desk.last_sent().contains("Rome"));
    let mut desk = Desk::opened(&["[happy] Hm."]);
    desk.says("Is number two right?");
    assert!(!desk.last_sent().contains("jam4tea"));
}

#[test]
fn a_correction_asks_the_ai_only_once() {
    let mut desk = Desk::opened(&[JUNE]);
    desk.clank.skills = Skills::new(vec![Skill::new("duck", "Use when they are stuck.", "Ask one question.")]);
    desk.corrects_rome("Number three is wrong, it's in June.");
    assert_eq!(desk.asked(), 1);
}

#[test]
fn a_subject_without_a_note_is_an_ordinary_question() {
    let mut desk = Desk::new(&["[smug] Heads rolled in 1793."]);
    assert_eq!(desk.says("What do you remember about the French Revolution?"), "Heads rolled in 1793.");
    assert!(desk.last_sent().contains("you have no note about this"), "{}", desk.last_sent());
    let mut desk = Desk::with(&[], &["[smug] Heads rolled in 1793."], true);
    assert_eq!(desk.says("What do you remember about the French Revolution?"), "Heads rolled in 1793.");
    let mut desk = Desk::new(&["[happy] Hm."]);
    desk.clank.bots.meet(None);
    assert!(desk.says("What do you remember about the French Revolution?").starts_with(ONLY_FOR_FRIENDS));
}

#[test]
fn a_note_is_kept_without_the_name_and_day_he_sees_behind_it() {
    let mut desk = Desk::opened(&["[smug] Fine. [remember: \"The trip to Rome is in June\" (Alex, 2026-12-31)]"]);
    desk.corrects_rome("Number three is wrong, it's in June.");
    desk.says("Yes.");
    assert!(desk.notes().contains(&"The trip to Rome is in June".to_owned()));
    assert_eq!(crate::brain::parse("[remember: \"Hamlet\" (the play)]").facts, ["\"Hamlet\" (the play)"]);
}

#[test]
fn a_date_written_another_way_is_still_the_corrected_note() {
    let mut desk = Desk::opened(&["[smug] Fine. [remember: The trip to Rome is on May 16th]"]);
    let told = desk.says("Number three is wrong, it's the sixteenth.");
    assert!(told.contains("\"The trip to Rome is on May 16th\", and forget Alex's"), "{told}");
}

#[test]
fn a_promise_without_a_new_note_is_no_correction() {
    let mut desk = Desk::opened(&["[smug] Got it, I'll remember that."]);
    let told = desk.says("Number three is wrong, it's in June.");
    assert!(told.ends_with("But I haven't noted anything. Say \"remember\" and what I should keep."), "{told}");
    let mut desk = Desk::opened(&["[smug] Want me to remember \"The trip to Rome is in June\"?"]);
    desk.corrects_rome("Number three is wrong, the trip to Rome is in June.");
}

#[test]
fn the_ai_gets_the_note_in_place_of_a_number_it_would_count_its_own_way() {
    let rome = "your note \"The trip to Rome is in May\"";
    for (said, told) in [
        ("Number three is wrong, it's from gate 3.", "{} is wrong, it's from gate 3."),
        ("Um, the third one should say June.", "Um, {} should say June."),
        ("Change number three to number 3 Mill Street.", "Change {} to number 3 Mill Street."),
        ("One thing is wrong: number three.", "One thing is wrong: {}."),
        ("The last one isn't right, it's June.", "{} isn't right, it's June."),
    ] {
        let mut desk = Desk::opened(&[JUNE]);
        desk.says(said);
        assert!(desk.last_sent().ends_with(&told.replace("{}", rome)), "{}", desk.last_sent());
    }
    let mut desk = Desk::new(&["[smug] Heads rolled."]);
    desk.says("What do you remember about the French Revolution?");
    assert!(desk.last_sent().ends_with("What do you know about french revolution?"));
}

#[test]
fn a_wrong_note_without_a_new_one_can_simply_go() {
    let mut desk = Desk::opened(&["[sad] Oh. Say \"forget it\", and it goes."]);
    desk.says("Number three is wrong, we're not going at all.");
    assert_eq!(desk.says("Forget it."), FORGET_ROME);
}

#[test]
fn the_same_note_again_is_no_correction() {
    let mut desk =
        Desk::opened(&["[relieved] Fine, it's off. [remember: \"The trip to Rome is in May\" (Alex, 2026-12-31)]"]);
    let told = desk.says("Number three is wrong, we're not going at all.");
    assert_eq!(told, "Fine, it's off. Tell me what is right, or say \"forget it\", and the note can go.");
    assert_eq!(desk.says("Forget it."), FORGET_ROME);
}

#[test]
fn beside_a_stranger_he_reads_no_number() {
    let mut desk = Desk::opened(&[]);
    desk.clank.bots.owners.sees_a_stranger(true);
    assert_eq!(desk.says("Read number three."), NOT_IN_COMPANY);
}

#[test]
fn praise_and_other_numbers_change_no_note() {
    for said in
        ["Number three is right.", "Number three, it's still true.", "Remember that bus number three leaves at nine."]
    {
        let mut desk = Desk::opened(&["[happy] Good. [remember: Bus number three leaves at nine]"]);
        assert!(!desk.says(said).contains("forget"), "{said}");
        assert!(desk.notes().contains(&"The trip to Rome is in May".to_owned()), "{said}");
    }
}
