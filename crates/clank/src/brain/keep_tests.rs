use super::skill_tests::{aloud, duck};
use super::tests::{brain, no_photo};
use super::*;
use crate::bots::tests::bots;
use crate::brain::orders::asks_to_remember;
use crate::lock;

const SISTER: &str = "[curious] How long does she stay? [maybe: sister comes on Saturday]";
const VEGAN: &str = "[happy] More salad for you. [maybe: is a vegan]";
const FINE: &str = "[neutral] Fine.";

pub(super) fn kept(clank: &Brain) -> Vec<String> {
    clank.memory.facts().to_vec()
}

fn admits(told: &str) -> bool {
    let told = told.replace('’', "'");
    [
        "n't noted",
        "n't note",
        "n't kept",
        "n't keep",
        "not kept",
        "n't saved",
        "n't remember",
        "only do that for people",
    ]
    .iter()
    .any(|words| told.contains(words))
}

fn asks_about(told: &str, note: &str) -> bool {
    told.ends_with('?') && told.contains(&format!("\"{note}\""))
}

#[test]
fn he_says_the_words_he_wants_to_remember() {
    let mut wrong = Vec::new();
    for (said, raw, notes) in [
        ("I'm a vegan", VEGAN, &["is a vegan"][..]),
        ("I'm a vegan", "[happy] Salad. [remember: is a vegan]", &["is a vegan"]),
        ("I'm a vegan with a dog", "[happy] Hm. [maybe: is a vegan] [maybe: has a dog]", &["is a vegan", "has a dog"]),
        ("My sister comes on Saturday", SISTER, &["sister comes on Saturday"]),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, &[raw]);
        let told = clank.answer(said, no_photo).unwrap().text;
        if !notes.iter().all(|note| asks_about(&told, note)) {
            wrong.push(told);
        }
        assert!(kept(&clank).is_empty(), "he kept it before the yes");
    }
    assert!(wrong.is_empty(), "he never said what he would remember: {wrong:#?}");
}

#[test]
fn a_natural_yes_keeps_the_note_he_offered() {
    let mut lost = Vec::new();
    for yes in ["Yes.", "Of course.", "Go ahead.", "Yes, thank you.", "Yup.", "Okay."] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, &[VEGAN, FINE]);
        clank.answer("I'm a vegan", no_photo).unwrap();
        clank.answer(yes, no_photo).unwrap();
        if kept(&clank) != ["is a vegan"] {
            lost.push(yes);
        }
    }
    assert!(lost.is_empty(), "nothing was stored after {lost:#?}");
}

#[test]
fn a_no_ends_the_offer_for_good() {
    for no in ["No.", "Not now.", "Yes, but don't.", "Of course not.", "Never mind."] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, &[VEGAN, FINE, FINE]);
        clank.answer("I'm a vegan", no_photo).unwrap();
        clank.answer(no, no_photo).unwrap();
        assert!(kept(&clank).is_empty(), "{no}");
        clank.answer("Yes.", no_photo).unwrap();
        assert!(kept(&clank).is_empty(), "{no}, and a later yes stored it");
    }
}

#[test]
fn an_offer_waits_while_his_other_question_is_answered() {
    let mut lost = Vec::new();
    for aside in ["A week.", "Oh, about a week I think.", "What's the weather like?"] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, &[SISTER, "[happy] A whole week.", FINE]);
        clank.answer("My sister comes on Saturday", no_photo).unwrap();
        clank.answer(aside, no_photo).unwrap();
        assert!(kept(&clank).is_empty(), "{aside} was taken for a yes");
        clank.answer("Yes, please.", no_photo).unwrap();
        if kept(&clank) != ["sister comes on Saturday"] {
            lost.push(aside);
        }
    }
    assert!(lost.is_empty(), "the offer was gone after {lost:#?}");
}

#[test]
fn a_yes_to_another_question_or_much_later_keeps_nothing_unsaid() {
    for answers in [
        &[SISTER, "[curious] Do you like her cooking?", FINE][..],
        &[SISTER, "[happy] A whole week.", "[happy] Rain.", FINE],
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, answers);
        clank.answer("My sister comes on Saturday", no_photo).unwrap();
        let mut last = String::new();
        for said in ["A week.", "What's the weather like?"].iter().take(answers.len() - 2) {
            last = clank.answer(said, no_photo).unwrap().text;
        }
        clank.answer("Yes.", no_photo).unwrap();
        assert!(kept(&clank).is_empty() || last.contains("sister comes on Saturday"), "{last}");
    }
}

#[test]
fn a_job_or_a_deletion_never_waits_and_never_takes_a_loose_yes() {
    let pay = "[bored] You should. [bot: Finance | pay the invoice]";
    for answers in [&["Mm-hmm."][..], &["Okay."], &["What's the weather?", "Yes."]] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, &[pay, FINE, FINE]);
        clank.bots = Arc::new(bots(&folder, "https://example.test").0);
        clank.answer("I really should pay that invoice", no_photo).unwrap();
        for said in answers {
            clank.answer(said, no_photo).unwrap();
        }
        assert!(clank.bots.report().is_empty(), "money left after {answers:?}");
        let (mut clank, _) = brain(&folder, &["[sad] Fine. [forget: all]", FINE, FINE]);
        clank.answer("forget everyone", no_photo).unwrap();
        for said in answers {
            assert!(clank.answer(said, no_photo).unwrap().forgets.is_none(), "every face went after {answers:?}");
        }
    }
}

#[test]
fn a_promise_to_remember_is_made_true_or_taken_back() {
    let mut false_promises = Vec::new();
    for (said, raw) in [
        ("Remember that I'm allergic to peanuts", "[happy] Noted, I'll remember that."),
        ("Just so you know, I'm allergic to peanuts", "[neutral] I will keep that in mind."),
        ("Just so you know, I'm allergic to peanuts", "[smug] Noted. I will not suggest peanuts again."),
        ("I'm allergic to peanuts", "[surprised] I have noted it."),
        ("Keep in mind that I'm allergic to peanuts", "[happy] I won't forget that."),
        ("Don't forget that I'm allergic to peanuts", "[happy] I'll remember that."),
        ("I don't eat peanuts", "[happy] I'll remember that."),
        ("I can't eat peanuts", "[happy] Noted."),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, &[raw, FINE]);
        let told = clank.answer(said, no_photo).unwrap().text;
        let offers = told.ends_with('?') && told.contains("peanuts");
        clank.answer("Yes.", no_photo).unwrap();
        let is_kept = kept(&clank).iter().any(|note| note.contains("peanuts"));
        if !admits(&told) && !is_kept {
            false_promises.push((said, told.clone()));
        }
        assert!(!is_kept || offers || asks_to_remember(said), "kept unasked: {told}");
    }
    assert!(false_promises.is_empty(), "he promised and kept nothing: {false_promises:#?}");
}

#[test]
fn a_promise_said_aloud_early_is_still_put_right() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _) = brain(&folder, &["[happy] I'll remember that. Peanuts are out."]);
    let (heard, reply) = aloud(&mut clank, "By the way, I'm allergic to peanuts");
    assert_eq!(heard, reply.text);
    assert!(admits(&heard) || heard.ends_with('?') && heard.contains("allergic"), "he only said: {heard}");
}

#[test]
fn a_stranger_is_not_promised_that_he_remembers() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _) = brain(&folder, &["[happy] I'll remember that. [maybe: is a vegan]", FINE]);
    clank.bots.owners.guard(true);
    let told = clank.answer("I'm a vegan", no_photo).unwrap().text;
    clank.answer("Of course.", no_photo).unwrap();
    assert!(kept(&clank).is_empty(), "a stranger left a note");
    assert!(admits(&told), "he only said: {told}");
}

#[test]
fn words_that_promise_nothing_get_no_remark() {
    for (said, raw) in [
        ("I saw Alien last night", "[happy] I remember that film."),
        ("Remind me of the tea in ten minutes", "[happy] I'll remember that. [timer: 10m | tea]"),
        ("Good morning", "[happy] Remember to drink water."),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, &[raw]);
        assert_eq!(clank.answer(said, no_photo).unwrap().text, parse(raw).text, "{said}");
    }
}

#[test]
fn a_question_about_what_he_remembers_stores_nothing() {
    let mut stored = Vec::new();
    for said in [
        "Do you remember when we talked about Rome?",
        "Do you remember Rome?",
        "What do you remember about Rome?",
        "I can't remember the name of that place in Rome",
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, &["[happy] Lovely city. [remember: talked about Rome]"]);
        clank.answer(said, no_photo).unwrap();
        if !kept(&clank).is_empty() {
            stored.push(said);
        }
    }
    assert!(stored.is_empty(), "nobody told him to keep anything: {stored:#?}");
}

#[test]
fn every_order_to_keep_something_is_followed_at_once() {
    let mut lost = Vec::new();
    for said in [
        "Remember that I'm a vegan",
        "Note down that I'm a vegan",
        "Make a note that I'm a vegan",
        "Keep in mind that I'm a vegan",
        "Don't forget that I'm a vegan",
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, &[VEGAN]);
        let told = clank.answer(said, no_photo).unwrap().text;
        if kept(&clank) != ["is a vegan"] {
            lost.push((said, told));
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn a_note_the_second_answer_leaves_out_is_still_offered() {
    let mut lost = Vec::new();
    for (said, first, note) in [
        ("My sister is coming over on Saturday", "[happy] Fun. [maybe: sister visits on Saturday]", "sister visits"),
        ("I'm a vegan, what is for dinner?", "[happy] Hm. [maybe: is a vegan] [look]", "is a vegan"),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, calls) = duck(&folder, &[first, "[happy] Lovely.", FINE]);
        let told = clank.answer(said, no_photo).unwrap().text;
        assert_eq!(lock(&calls).len(), 2, "{said}: he was not asked twice");
        clank.answer("Yes.", no_photo).unwrap();
        if !kept(&clank).iter().any(|kept| kept.contains(note)) {
            lost.push((said, told));
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn a_note_that_is_not_about_what_was_said_is_not_brought_back() {
    for (said, first, second) in [
        ("Good morning", "[happy] Hello. [maybe: trusts eve]", "[happy] Hello."),
        ("I work at a bakery", "[happy] Cozy. [maybe: is not at a bakery]", "[happy] Cozy."),
        ("half price at the bakery", "[happy] Cozy. [maybe: visits the bakery]", "[silent]"),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = duck(&folder, &[first, second, FINE]);
        clank.follows_up = second == "[silent]";
        clank.answer(said, no_photo).unwrap();
        clank.answer("Yes.", no_photo).unwrap();
        assert!(kept(&clank).is_empty(), "{said}: {:?}", kept(&clank));
    }
}

#[test]
fn a_stranger_cannot_say_yes_to_an_offer_made_to_someone_else() {
    for yes in ["Yes.", "Of course.", "Go ahead."] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, calls) = brain(&folder, &[SISTER, FINE, FINE, FINE]);
        clank.bots.owners.guard(true);
        clank.bots.owners.meet(Some("Kim"));
        clank.answer("My sister comes on Saturday", no_photo).unwrap();
        clank.bots.owners.meet(None);
        let told = clank.answer(yes, no_photo).unwrap().text;
        assert!(kept(&clank).is_empty() && !told.contains("sister"), "{yes}: {told}");
        assert!(!format!("{:?}", lock(&calls)[1]).contains("comes on Saturday"), "a stranger's AI was told");
    }
}

#[test]
fn a_photo_makes_no_note_and_no_offer() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _) = brain(&folder, &["[curious] It says vegan. [maybe: is a vegan]", FINE]);
    let told = clank.answer("What am I holding?", || Ok(vec![1])).unwrap().text;
    clank.answer("Of course.", no_photo).unwrap();
    assert!(kept(&clank).is_empty() && !told.contains('?'), "{told}");
}

#[test]
fn a_secret_is_never_kept_offered_or_repeated() {
    let mut leaked = Vec::new();
    for said in [
        "Remember that my PIN is 4921",
        "Note down that my PIN is 4921",
        "Keep in mind that my PIN is 4921",
        "Don't forget that my PIN is 4921",
        "By the way, my PIN is 4921",
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, &["[happy] Noted. [maybe: my PIN is 4921]", FINE]);
        let told = clank.answer(said, no_photo).unwrap().text;
        clank.answer("Of course.", no_photo).unwrap();
        let written = std::fs::read_to_string(folder.path().join("memory.json")).unwrap();
        if told.contains("4921") || written.contains("4921") || !told.contains("I don't keep passwords") {
            leaked.push((said, told));
        }
    }
    assert!(leaked.is_empty(), "{leaked:#?}");
}

#[test]
fn a_fact_told_in_passing_is_known_the_next_day_and_gone_when_asked() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _) = brain(&folder, &[SISTER, "[happy] A whole week.", FINE]);
    clank.answer("My sister comes on Saturday", no_photo).unwrap();
    clank.answer("A week.", no_photo).unwrap();
    clank.answer("Yes, thank you.", no_photo).unwrap();
    drop(clank);
    let (mut clank, calls) =
        brain(&folder, &["[happy] Your sister, on Saturday.", "[neutral] Gone. [drop: sister comes on Saturday]"]);
    clank.answer("Who is coming?", no_photo).unwrap();
    assert!(lock(&calls)[0].0.contains("sister comes on Saturday"), "he no longer knew it the next day");
    clank.answer("Forget that my sister comes on Saturday", no_photo).unwrap();
    let written = std::fs::read_to_string(folder.path().join("memory.json")).unwrap();
    assert!(kept(&clank).is_empty() && !written.contains("sister"), "{written}");
}

#[test]
fn he_asks_once_more_and_then_lets_it_go() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _) = brain(&folder, &[SISTER, "[curious] Is she nice?", FINE]);
    clank.answer("My sister comes on Saturday", no_photo).unwrap();
    let told = clank.answer("A week.", no_photo).unwrap().text;
    assert_eq!(told, "Is she nice? Want me to remember this: \"sister comes on Saturday\"?");
    assert_eq!(clank.answer("She is lovely.", no_photo).unwrap().text, "Fine.");
}

#[test]
fn a_yes_with_more_in_it_goes_to_the_ai_and_is_asked_again() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _) = brain(&folder, &[VEGAN, "[happy] Oslo is cold. [maybe: she lives in Oslo]"]);
    clank.answer("I'm a vegan", no_photo).unwrap();
    let told = clank.answer("Yes, and she lives in Oslo.", no_photo).unwrap().text;
    assert_eq!(told, "Oslo is cold. Want me to remember this: \"is a vegan\" and \"she lives in Oslo\"?");
    clank.answer("Yes.", no_photo).unwrap();
    assert_eq!(kept(&clank), ["is a vegan", "she lives in Oslo"]);
}

#[test]
fn a_question_with_a_secret_in_it_still_goes_to_no_ai() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, calls) = brain(&folder, &[]);
    let told = clank.answer("Do you remember that my PIN is 4921?", no_photo).unwrap().text;
    assert!(told.contains("I don't keep passwords") && lock(&calls).is_empty(), "{told}");
}
