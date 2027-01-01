use super::*;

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
