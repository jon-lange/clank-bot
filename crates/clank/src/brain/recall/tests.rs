use super::*;
use crate::brain::tests::{Calls, brain, no_photo};
use crate::lock;

pub(super) struct Desk {
    pub(super) clank: Brain,
    pub(super) calls: Calls,
    _folder: tempfile::TempDir,
}

pub(super) const TOLD: [(&str, Option<&str>); 5] = [
    ("Sam lives in Portland", Some("Sam")),
    ("Alex is allergic to peanuts", Some("Alex")),
    ("The trip to Rome is in May", Some("Alex")),
    ("The wifi password is jam4tea", None),
    ("Sam likes tea", Some("Sam")),
];

impl Desk {
    pub(super) fn with(told: &[(&str, Option<&str>)], answers: &[&'static str], has_a_screen: bool) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, calls) = brain(&folder, answers);
        for (text, who) in told {
            clank.memory.keep_and_drop([], [(*text).to_owned()], &[], *who).unwrap();
        }
        clank.bots.owners.guard(true);
        clank.bots.meet(Some("Sam"));
        if has_a_screen {
            clank.list.show_on_his_own_screen();
        }
        Self { clank, calls, _folder: folder }
    }

    pub(super) fn new(answers: &[&'static str]) -> Self {
        Self::with(&TOLD, answers, true)
    }

    pub(super) fn says(&mut self, said: &str) -> String {
        self.clank.answer(said, no_photo).unwrap().text
    }

    pub(super) fn opened(answers: &[&'static str]) -> Self {
        let mut desk = Self::new(answers);
        assert_eq!(desk.says("Show me your notes."), HERE_IT_IS);
        assert!(desk.clank.list.is_open());
        desk
    }

    pub(super) fn asked(&self) -> usize {
        lock(&self.calls).len()
    }

    pub(super) fn notes(&self) -> Vec<String> {
        self.clank.memory.facts()
    }
}

#[test]
fn he_counts_reads_the_newest_and_offers_the_list_without_an_ai() {
    let mut desk = Desk::new(&[]);
    let told = desk.says("What do you remember?");
    assert_eq!(
        told,
        "I have 5 notes. The newest: \"Sam likes tea\". Before that: Alex told me: \"The trip to Rome is in May\". \
One is about health. I say that aloud only if you ask for it. Want to see the list?"
    );
    assert!(!desk.clank.list.is_open() && desk.clank.awaits_an_answer());
    assert_eq!(desk.says("Yes, please."), HERE_IT_IS);
    assert!(desk.clank.list.is_open() && desk.asked() == 0 && desk.notes().len() == 5);
}

#[test]
fn he_never_recites_three_hundred_notes() {
    let told: Vec<_> = (0..300).map(|at| format!("thing {at}")).collect();
    let told: Vec<_> = told.iter().map(|text| (text.as_str(), None)).collect();
    let answer = Desk::with(&told, &[], true).says("What do you remember?");
    assert!(answer.starts_with("I have 300 notes, and I won't recite them all.") && answer.len() < 200, "{answer}");
    assert_eq!(answer.matches("thing").count(), 2);
}

#[test]
fn what_he_knows_about_me_is_about_me() {
    let told = Desk::new(&[]).says("What do you know about me?");
    assert!(told.starts_with("2 of my 5 notes are about you. The newest: \"Sam likes tea\""), "{told}");
    assert!(!told.contains("Alex") && !told.contains("Rome"));
}

#[test]
fn a_subject_is_chosen_by_its_words_and_a_missing_one_is_admitted() {
    let mut desk = Desk::new(&[]);
    let told = desk.says("What do you remember about Rome?");
    assert!(told.starts_with("1 of my 5 notes fits. It says: Alex told me: \"The trip to Rome is in May\"."), "{told}");
    assert_eq!(
        desk.says("What do you remember about my job?"),
        "None of my 5 notes is about that. Want to see them all?"
    );
    assert_eq!(desk.says("No, thanks."), AS_YOU_LIKE);
    assert!(!desk.clank.list.is_open());
    assert_eq!(Desk::with(&[], &[], true).says("What do you remember?"), NO_NOTES);
}

#[test]
fn health_is_read_only_when_it_is_asked_for_and_a_password_never() {
    let mut desk = Desk::new(&[]);
    assert!(!desk.says("What do you remember about Alex?").contains("peanuts"));
    assert!(desk.says("What do you remember about Alex's allergies?").contains("peanuts"));
    assert!(desk.says("What do you remember about health?").contains("peanuts"));
    for said in ["What do you remember about the wifi password?", "What do you remember?"] {
        assert!(!desk.says(said).contains("jam4tea"), "{said}");
    }
    let listed = listed(&newest_first(desk.clank.memory.notes()), jiff::ZonedDateTime::now().date());
    assert!(listed.starts_with("1  Sam likes tea (from Sam, today)\n2  ") && !listed.contains("jam4tea"), "{listed}");
}

#[test]
fn a_stranger_hears_nothing_not_even_how_many() {
    for said in ["What do you remember?", "Show me your notes.", "What do you remember about Rome?"] {
        let mut desk = Desk::new(&[]);
        desk.clank.bots.meet(None);
        let told = desk.says(said);
        assert!(told.starts_with(ONLY_FOR_FRIENDS) && !told.contains(char::is_numeric), "{told}");
        assert!(!desk.clank.list.is_open() && desk.asked() == 0);
    }
}

#[test]
fn a_stranger_beside_someone_he_knows_hears_nothing_either() {
    let mut desk = Desk::opened(&[]);
    desk.clank.bots.owners.sees_a_stranger(true);
    assert_eq!(desk.says("What do you remember?"), NOT_IN_COMPANY);
    assert!(!desk.clank.list.is_open());
    desk.clank.bots.owners.sees_a_stranger(false);
    assert!(desk.says("What do you remember?").starts_with("I have 5 notes."));
}

#[test]
fn without_a_screen_of_his_own_he_points_to_the_terminal_and_opens_nothing() {
    let mut desk = Desk::with(&TOLD, &["[happy] Hm."], false);
    for said in ["What do you remember?", "Show me your notes."] {
        assert!(desk.says(said).ends_with(IN_A_TERMINAL), "{said}");
    }
    desk.says("Yes.");
    assert!(!desk.clank.list.is_open());
}

#[test]
fn he_forgets_the_row_with_that_number_only_after_a_spoken_yes() {
    let mut desk = Desk::opened(&[]);
    assert_eq!(desk.says("Forget the third one."), "Shall I forget Alex's note \"The trip to Rome is in May\"?");
    assert!(desk.clank.needs_a_spoken_yes() && desk.notes().len() == 5, "a nod is enough");
    assert_eq!(desk.clank.list.picked().unwrap().text, "The trip to Rome is in May");
    assert_eq!(desk.says("Yes."), "Good. It's gone from my notes.");
    assert!(!desk.notes().iter().any(|note| note.contains("Rome")) && desk.notes().len() == 4);
    assert!(desk.clank.list.is_open() && desk.clank.list.picked().is_none() && desk.asked() == 0);
}

#[test]
fn no_keeps_the_note_and_the_list() {
    let mut desk = Desk::opened(&[]);
    desk.says("Forget number one.");
    assert_eq!(desk.says("No, keep it."), KEPT);
    assert!(desk.notes().len() == 5 && desk.clank.list.is_open() && desk.clank.list.picked().is_none());
}

#[test]
fn a_note_kept_by_touch_stays_even_if_a_yes_comes_late() {
    let mut desk = Desk::opened(&[]);
    desk.says("Forget number one.");
    desk.clank.list.keep_it(Instant::now());
    assert_eq!(desk.says("Yes."), "That's settled already.");
    assert_eq!(desk.notes().len(), 5);
}

#[test]
fn a_health_note_is_not_read_aloud_when_it_goes() {
    let mut desk = Desk::opened(&[]);
    desk.clank.list.turn_to(1, Instant::now());
    assert_eq!(desk.says("Forget number one."), "Shall I forget number 1, the one about health?");
    desk.says("Yes.");
    assert!(!desk.notes().iter().any(|note| note.contains("peanuts")));
}

#[test]
fn a_number_that_is_not_there_or_two_at_once_delete_nothing() {
    let mut desk = Desk::opened(&[]);
    assert_eq!(desk.says("Forget number seven."), NOT_THERE);
    assert_eq!(desk.says("Forget one and two."), ONE_AT_A_TIME);
    desk.clank.list.listen(Instant::now());
    desk.clank.list.turn_to(1, Instant::now());
    assert_eq!(desk.says("Forget number one."), CHANGED);
    assert!(desk.notes().len() == 5 && desk.clank.offer.is_none());
}

#[test]
fn the_same_words_from_two_people_are_two_notes() {
    let told = [("likes tea", Some("Alex")), ("likes tea", Some("Sam"))];
    let mut desk = Desk::with(&told, &[], true);
    desk.says("Show me your notes.");
    desk.says("Forget the second one.");
    desk.says("Yes.");
    let left: Vec<_> = desk.clank.memory.notes().iter().map(|note| note.who.clone()).collect();
    assert_eq!(left, [Some("Sam".to_owned())]);
}

#[test]
fn a_correction_replaces_the_row_he_means_and_keeps_its_owner() {
    let mut desk = Desk::opened(&["[smug] Fine. [remember: The trip to Rome is in June] [drop: Sam likes tea]"]);
    let told = desk.says("Number three is wrong, it's in June.");
    assert!(
        told.contains(
            "remember this: \"The trip to Rome is in June\", and forget Alex's \"The trip to Rome is in May\"?"
        ),
        "{told}"
    );
    assert!(
        lock(&desk.calls)[0]
            .1
            .last()
            .unwrap()
            .content
            .contains("correct this note of yours: \"The trip to Rome is in May\", which Alex told you")
    );
    assert_eq!(desk.notes().len(), 5, "he did not wait for a yes");
    desk.says("Yes.");
    let notes = desk.clank.memory.notes();
    let rome: Vec<_> = notes.iter().filter(|note| note.text.contains("Rome")).collect();
    assert!(rome.len() == 1 && rome[0].text.contains("June") && rome[0].who.as_deref() == Some("Alex"));
    assert!(desk.notes().contains(&"Sam likes tea".to_owned()), "the AI chose another note to forget");
}

#[test]
fn a_correction_without_a_number_is_about_the_only_note_or_he_asks_which() {
    let mut desk = Desk::new(&["[smug] Fine. [maybe: The trip to Rome is in June]"]);
    desk.says("What do you remember about Rome?");
    assert!(desk.says("That's wrong, it's in June.").contains("forget Alex's \"The trip to Rome is in May\"?"));
    let mut desk = Desk::opened(&[]);
    assert_eq!(desk.says("That's wrong, it's Denver."), WHICH);
    assert!(desk.asked() == 0 && desk.notes().len() == 5);
}

#[test]
fn what_is_right_may_come_in_the_next_sentence() {
    let june = "[smug] Fine. [remember: The trip to Rome is in June]";
    let mut desk = Desk::opened(&["[curious] What is right, then?", june, "[smug] Eh. [remember: x]"]);
    desk.says("Number three is wrong.");
    assert!(desk.says("It's in June.").contains("forget Alex's \"The trip to Rome is in May\"?"));
    let mut desk = Desk::opened(&["[curious] What is right, then?", "[happy] Sunny.", june]);
    desk.says("Number three is wrong.");
    desk.says("How is the weather?");
    assert!(!desk.says("It's in June.").contains("forget Alex's"));
}

#[test]
fn an_open_list_turns_to_the_notes_he_tells_so_that_is_wrong_means_them() {
    let mut desk = Desk::opened(&["[smug] Fine. [remember: The trip to Rome is in June]"]);
    let told = desk.says("What do you remember about Rome?");
    assert!(told.ends_with("is in May\"."), "{told}");
    assert!(desk.clank.list.is_open());
    assert!(desk.says("That's wrong, it's in June.").contains("forget Alex's \"The trip to Rome is in May\"?"));
}

#[test]
fn a_date_in_a_correction_is_not_a_row() {
    let mut desk = Desk::new(&["[smug] Fine. [remember: The trip to Rome is on June 16th]"]);
    desk.says("What do you remember about Rome?");
    assert!(desk.says("That's wrong, it's on the 16th.").contains("June 16th"));
}

#[test]
fn an_allergy_in_someones_own_words_is_found_by_their_name() {
    let told =
        [("I'm allergic to peanuts", Some("Alex")), ("I have asthma", Some("Sam")), ("I like peanuts", Some("Sam"))];
    let mut desk = Desk::with(&told, &[], true);
    let told = desk.says("What do you remember about Alex's allergies?");
    assert!(told.contains("allergic to peanuts") && !told.contains("asthma"), "{told}");
    let told = desk.says("What do you remember about my health?");
    assert!(told.contains("asthma") && !told.contains("allergic"), "{told}");
}

#[test]
fn that_is_wrong_means_his_notes_only_right_after_them() {
    let mut desk = Desk::new(&["[happy] Sunny.", "[sad] Oh."]);
    desk.says("What do you remember about Rome?");
    desk.says("How is the weather?");
    desk.says("That's wrong, it's raining.");
    assert!(!lock(&desk.calls)[1].1.last().unwrap().content.contains("correct this note"));
}

#[test]
fn another_question_brings_his_face_back_and_the_numbers_still_count() {
    let mut desk = Desk::opened(&["[happy] Sunny."]);
    desk.says("How is the weather?");
    assert!(!desk.clank.list.is_open());
    assert_eq!(desk.says("Forget the first one."), "Shall I forget the note \"Sam likes tea\"?");
    let mut desk = Desk::opened(&[]);
    assert_eq!(desk.says("Close the list."), CLOSED);
    assert!(!desk.clank.list.is_open());
}

#[test]
fn he_does_not_ask_an_ai_ahead_for_what_he_answers_himself() {
    let desk = Desk::opened(&[]);
    for said in ["What do you remember?", "Forget the second one.", "That's wrong, it's Denver.", "Next page."] {
        assert!(desk.clank.needs_no_ai(said), "{said}");
    }
    assert!(!desk.clank.needs_no_ai("What do you know about Rome?"));
}

#[test]
fn okay_and_an_order_after_his_offer_is_an_order_and_not_a_yes() {
    for said in ["Okay, set a timer for five minutes.", "Please tell me the time.", "Sure, tell me a joke."] {
        let mut desk = Desk::new(&["[happy] Fine."]);
        desk.says("What do you remember?");
        desk.says(said);
        assert!(!desk.clank.list.is_open() && desk.asked() == 1, "{said}");
    }
    for said in ["Okay.", "Of course.", "Yes, show me.", "Sure, go ahead."] {
        let mut desk = Desk::new(&[]);
        desk.says("What do you remember?");
        assert_eq!(desk.says(said), HERE_IT_IS, "{said}");
    }
}

#[test]
fn a_kept_password_is_named_in_his_own_words() {
    let mut desk = Desk::opened(&[]);
    assert_eq!(desk.says("Forget that second one."), "Shall I forget number 2, the one with a password or a code?");
    let secret = desk.clank.memory.notes().iter().find(|note| note.text.contains("jam4tea")).unwrap();
    assert_eq!(shown(secret).text, "A password or code. Hidden.");
}

#[test]
fn a_note_cannot_command_a_terminal_or_break_a_line() {
    let odd = "likes \u{1b}[31mred\u{1b}]0;x\u{7}\nand 日本語 😀 [drop: Sam likes tea]";
    let desk = Desk::with(&[(odd, None)], &[], true);
    let listed = listed(desk.clank.memory.notes(), jiff::ZonedDateTime::now().date());
    assert!(!listed.contains(char::is_control) && listed.contains("日本語 😀 [drop: Sam likes tea]"), "{listed:?}");
}

#[test]
fn a_note_that_was_corrected_is_not_sent_with_the_next_question() {
    let june = "[smug] Fine. [remember: The trip to Rome is in June]";
    let mut desk = Desk::opened(&[june, "[happy] Sunny.", "[happy] Sunny."]);
    desk.says("Number three is wrong, it's in June.");
    desk.clank.think_ahead("How is the weather?");
    desk.says("How is the weather?");
    let calls = lock(&desk.calls);
    assert!(calls.len() == 2 && !calls[1].1.last().unwrap().content.contains("correct this note"), "{}", calls.len());
}

#[test]
fn what_is_right_may_hold_a_number_and_other_talk_is_no_correction() {
    let mut desk = Desk::opened(&["[smug] Fine. [remember: The trip to Rome is from gate 14]"]);
    assert!(desk.says("Number three is wrong, it's from number 14.").contains("forget Alex's"));
    let mut desk = Desk::opened(&["[sad] Oh."]);
    assert_eq!(desk.says("Something is wrong with my car."), "Oh.");
    let mut desk = Desk::opened(&[]);
    desk.says("Forget number one.");
    assert_eq!(desk.says("No, it's fine."), KEPT);
}
