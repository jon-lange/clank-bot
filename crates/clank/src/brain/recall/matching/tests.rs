use super::*;

const PEOPLE: [&str; 2] = ["Sam", "Alex"];

#[test]
fn he_knows_when_someone_asks_for_his_notes() {
    let about = |it: &str| Topic::About(it.into());
    for (said, topic, shows) in [
        ("What do you remember?", Topic::All, false),
        ("Hey Clank, what do you remember so far?", Topic::All, false),
        ("So what have you written down?", Topic::All, false),
        ("How many notes do you have?", Topic::All, false),
        ("Tell me what you remember.", Topic::All, false),
        ("What do you know about me?", Topic::Me, false),
        ("What do you remember about me, Clank?", Topic::Me, false),
        ("Tell me everything you know about me.", Topic::Me, false),
        ("What do you know about us?", Topic::All, false),
        ("What do you know about Alex?", Topic::Person("Alex".into()), false),
        ("What do you remember about Rome?", about("rome"), false),
        ("Do you remember anything about the trip to Rome?", about("trip to rome"), false),
        ("What do you remember about my health?", Topic::Health(Whose::Mine), false),
        ("What do you remember about Alex's allergies?", Topic::Health(Whose::Of("Alex".into())), false),
        ("What do you remember about our cat?", about("cat"), false),
        ("Um, what do you remember?", Topic::All, false),
        ("Wait, what stuff do you remember?", Topic::All, false),
        ("What memories do you have?", Topic::All, false),
        ("What did I tell you to remember?", Topic::All, false),
        ("Read me your notes.", Topic::All, false),
        ("List everything you remember.", Topic::All, true),
        ("What do you remember about me and my family?", Topic::Me, false),
        ("What all do you know about me?", Topic::Me, false),
        ("What have I told you about me?", Topic::Me, false),
        ("What do you have written down about me?", Topic::Me, false),
        ("What facts do you know about Alex?", Topic::Person("Alex".into()), false),
        ("I want to see your notes.", Topic::All, true),
        ("Can I see the list?", Topic::All, true),
        ("Let me see what you remember.", Topic::All, true),
        ("Show me your memories.", Topic::All, true),
        ("Show me your notes.", Topic::All, true),
        ("Can you show me what you remember about Rome?", about("rome"), true),
    ] {
        assert_eq!(topic_of(said, &PEOPLE), Some((topic, shows)), "{said}");
    }
}

#[test]
fn other_questions_stay_with_the_ai() {
    for said in [
        "What do you know about Rome?",
        "What do you know?",
        "Do you remember my birthday?",
        "Do you remember when we met?",
        "Remember that I like tea.",
        "What do you remember about what I said yesterday?",
        "What do you remember about our last talk?",
        "What should I remember?",
        "What do you remember about your childhood?",
        "What do you remember about yourself?",
        "What have I told you about Rome?",
        "Remember Rome?",
        "Do you remember me?",
        "Do you remember where I left my keys?",
        "Do you remember the movie with the shark?",
        "Show me the list of countries in Europe.",
        "Read me the news.",
        "Show me Rome.",
        "What time is it?",
        "",
    ] {
        assert_eq!(topic_of(said, &PEOPLE), None, "{said}");
    }
}

#[test]
fn a_number_is_understood_only_when_nothing_else_was_meant() {
    for (said, rows) in [
        ("Forget the second one.", vec![Row::Number(2)]),
        ("Please delete number three", vec![Row::Number(3)]),
        ("Forget number to.", vec![Row::Number(2)]),
        ("Forget 2", vec![Row::Number(2)]),
        ("Forget the 2nd one", vec![Row::Number(2)]),
        ("Yes, forget number one.", vec![Row::Number(1)]),
        ("Can you forget the last one, please?", vec![Row::Last]),
        ("Forget that one.", vec![Row::ThatOne]),
        ("Forget that second one.", vec![Row::Number(2)]),
        ("Actually, forget the second one.", vec![Row::Number(2)]),
        ("Forget number 250.", vec![Row::Number(250)]),
        ("Forget one and three.", vec![Row::Number(1), Row::Number(3)]),
    ] {
        assert_eq!(forgets(said), Some(rows), "{said}");
    }
    for said in ["Forget the second appointment.", "Forget Sam.", "Forget that I like tea.", "Forget everything."] {
        assert_eq!(forgets(said), None, "{said}");
    }
}

#[test]
fn he_hears_that_a_note_is_wrong_and_which_one() {
    for (said, rows) in [
        ("That's wrong, it's Denver.", vec![]),
        ("No, it's Denver.", vec![]),
        ("That one's wrong.", vec![]),
        ("Number two is wrong, it's Denver.", vec![Row::Number(2)]),
        ("The second one isn't right, it's Denver.", vec![Row::Number(2)]),
        ("That's wrong, it starts on the 16th.", vec![]),
        ("The third one should be the second of May.", vec![Row::Number(3)]),
        ("Change number one to Denver.", vec![Row::Number(1)]),
        ("Number two is wrong, it's number 14 Mill Street.", vec![Row::Number(2)]),
        ("The second should be Denver.", vec![Row::Number(2)]),
        ("One thing is wrong: number two.", vec![Row::Number(2)]),
        ("Number one and number two are wrong.", vec![Row::Number(1), Row::Number(2)]),
    ] {
        assert_eq!(corrects(said), Some(rows), "{said}");
    }
    for said in ["Note to self: it's Tuesday.", "Two, it's two o'clock.", "A note for Sam: it's late."] {
        assert_eq!((corrects(said), mentions(said)), (None, None), "{said}");
    }
    for said in ["Is that wrong?", "Change the volume.", "Thanks, good.", "No.", "Something is wrong with my car."] {
        assert_eq!(corrects(said), None, "{said}");
    }
}

#[test]
fn closing_turning_and_refusing_are_whole_sentences() {
    assert!(closes("Close the list, please.") && closes("Close it.") && !closes("Close the blinds."));
    assert_eq!(
        (turns("Next page."), turns("Show me the older ones"), turns("The next train?")),
        (Some(true), Some(true), None)
    );
    assert_eq!(turns("Previous page, please"), Some(false));
    assert!(only_says_no("No, thanks.") && only_says_no("No, keep it.") && !only_says_no("No, it's Denver."));
    assert!(only_says_no("No, it's fine.") && closes("Go back.") && closes("That's all.") && closes("Done."));
}
