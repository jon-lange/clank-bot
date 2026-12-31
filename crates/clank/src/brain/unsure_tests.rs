use super::keep_tests::kept;
use super::tests::{Calls, brain, no_photo};
use super::*;
use crate::bots::Status;
use crate::bots::tests::bots;
use crate::brain::memory::MOST_FACTS;
use crate::lock;

const HM: &str = "[neutral] Hm.";
const VEGAN: &str = "[happy] Salad. [maybe: is a vegan]";
const CAT: &str = "[happy] Fancy. [maybe: has a cat] [drop: has a dog called Rex]";
const NAGS: &str = "haven't noted";

struct Talk {
    folder: tempfile::TempDir,
    clank: Brain,
    calls: Calls,
}

fn talk(answers: &[&'static str]) -> Talk {
    let folder = tempfile::tempdir().unwrap();
    let (clank, calls) = brain(&folder, answers);
    Talk { folder, clank, calls }
}

impl Talk {
    fn hears(&mut self, said: &str) -> String {
        self.clank.answer(said, no_photo).unwrap().text
    }

    fn sees(&mut self, name: Option<&str>) {
        self.clank.bots.owners.guard(true);
        self.clank.bots.owners.meet(name);
    }

    fn knows(&mut self, notes: impl IntoIterator<Item = String>) {
        self.clank.memory.keep([], notes).unwrap();
    }
}

fn trivia(most: usize) -> impl Iterator<Item = String> {
    (0..most).map(|number| format!("Trivia number {number}"))
}

#[test]
fn a_remark_is_never_stored_without_a_yes() {
    let mut stored = Vec::new();
    for said in [
        "My grandmother doesn't remember that.",
        "I'm a vegan but you needn't remember that.",
        "I'm a vegan but you shouldn't remember that.",
        "All of us remember that.",
        "Remember that time we were lost in Rome.",
        "My teacher always said, remember that you are not alone.",
        "Remember, I told you I was in Rome.",
        "I told my son, don't forget your keys.",
    ] {
        let mut talk = talk(&["[happy] Oh dear."]);
        let told = talk.hears(said);
        if !kept(&talk.clank).is_empty() || told.contains("I'll remember") {
            stored.push((said, told));
        }
    }
    assert!(stored.is_empty(), "{stored:#?}");
}

#[test]
fn a_remark_about_remembering_is_no_order_even_when_the_ai_marks_a_fact() {
    let mut stored = Vec::new();
    for said in [
        "I'm a vegan but you needn't remember that.",
        "I'm a vegan and all of us remember that.",
        "Remember that time I became a vegan?",
        "Remember that time I became a vegan.",
        "I wouldn't want you to remember that I'm a vegan.",
    ] {
        let mut talk = talk(&[VEGAN]);
        talk.hears(said);
        if !kept(&talk.clank).is_empty() {
            stored.push(said);
        }
    }
    assert!(stored.is_empty(), "{stored:#?}");
}

#[test]
fn a_yes_with_other_words_stores_nothing_and_is_asked_again() {
    let mut wrong = Vec::new();
    for said in [
        "Yeah, later.",
        "Yes, maybe later.",
        "Yeah, hold on.",
        "Yeah, ignore that.",
        "Yeah, scratch that.",
        "Yes, that's wrong.",
        "Yeah, delete that.",
        "Yes, I'm joking.",
        "Yes, book it.",
        "Yes, wake me at seven.",
    ] {
        let mut talk = talk(&[VEGAN, HM]);
        talk.hears("I'm a vegan");
        let told = talk.hears(said);
        if !kept(&talk.clank).is_empty() || lock(&talk.calls).len() != 2 || !told.ends_with("\"is a vegan\"?") {
            wrong.push((said, told));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn one_note_too_many_never_gets_in() {
    let mut talk = talk(&[VEGAN, "[happy] Noted. [remember: the gin is upstairs]", HM, HM]);
    talk.sees(Some("Kim"));
    talk.knows(trivia(MOST_FACTS - 1));
    talk.hears("I'm a vegan");
    let told = talk.hears("Remember that the gin is upstairs");
    assert!(told.contains("full") && told.contains("and forget"), "{told}");
    talk.hears("Yes.");
    assert_eq!(talk.clank.memory.notes().len(), MOST_FACTS);
    assert!(kept(&talk.clank).contains(&"is a vegan".into()));
}

#[test]
fn too_many_old_notes_are_never_read_to_a_stranger_or_offered_unasked() {
    let mut talk = talk(&[HM, HM]);
    talk.knows(trivia(101));
    talk.sees(None);
    assert_eq!(talk.hears("Hello there"), "Hm.");
    talk.sees(Some("Kim"));
    assert_eq!(talk.hears("Nice weather"), "Hm.");
}

#[test]
fn no_note_is_offered_as_he_turns_off() {
    let mut talk = talk(&["[happy] Bye. [maybe: is a vegan] [off]", "[happy] I'll remember that. [off]"]);
    assert_eq!(talk.hears("Turn yourself off, I'm a vegan and I go out"), "Bye.");
    let told = talk.hears("Turn yourself off, I'm a vegan and I go out");
    assert!(!told.contains("Want me to"), "{told}");
    assert!(talk.clank.offer.is_none());
}

#[test]
fn a_yes_to_a_finished_job_is_not_a_yes_to_the_note() {
    let mut talk = talk(&[VEGAN, HM]);
    let staff = bots(&talk.folder, "https://example.test").0;
    let id = staff.send("finance", "find a table").unwrap();
    talk.clank.bots = Arc::new(staff);
    talk.hears("I'm a vegan");
    talk.clank.bots.set(&id, Status::Done("Booked. Shall I order you a taxi too?".into())).unwrap();
    talk.clank.bots.told(&id).unwrap();
    assert_eq!(talk.hears("Yes."), "Hm. Want me to remember this: \"is a vegan\"?");
    assert!(kept(&talk.clank).is_empty());
}

#[test]
fn a_yes_to_the_note_sends_no_job() {
    for (yes, sent) in [("Yes, remember that.", 0), ("Remember that.", 0), ("Yes.", 1)] {
        let mut talk = talk(&["[happy] Salad. [maybe: is a vegan] [bot: finance | order the usual lunch]", HM]);
        let (staff, web) = bots(&talk.folder, "https://example.test");
        talk.clank.bots = Arc::new(staff);
        talk.hears("I'm a vegan");
        let told = talk.hears(yes);
        assert_eq!((lock(&web.1).len(), kept(&talk.clank)), (sent, vec!["is a vegan".to_owned()]), "{yes}");
        assert_eq!(told.contains("I sent nothing."), sent == 0, "{told}");
    }
}

#[test]
fn a_yes_to_keeping_deletes_nothing_and_a_deletion_is_said() {
    for yes in
        ["Remember that.", "Save it.", "Yes, save that.", "Note it down.", "Don't forget that.", "Write it down."]
    {
        let mut talk = talk(&[CAT, HM]);
        talk.knows(["has a dog called Rex".to_owned()]);
        talk.hears("I have a cat");
        let told = talk.hears(yes);
        assert_eq!(told, "Good. I'll remember that. The other notes I kept.", "{yes}");
        assert_eq!(kept(&talk.clank), ["has a dog called Rex", "has a cat"], "{yes}");
    }
    let mut talk = talk(&[CAT]);
    talk.knows(["has a dog called Rex".to_owned()]);
    talk.hears("I have a cat");
    assert_eq!(talk.hears("Yes."), "Good. I'll remember that. The old one is gone.");
    assert_eq!(kept(&talk.clank), ["has a cat"]);
}

#[test]
fn with_a_full_memory_a_yes_to_keeping_alone_changes_nothing() {
    let mut talk = talk(&[VEGAN, HM]);
    talk.knows(trivia(MOST_FACTS));
    let before = kept(&talk.clank);
    talk.hears("I'm a vegan");
    talk.hears("Save it.");
    assert_eq!(kept(&talk.clank), before);
}

#[test]
fn a_name_someone_else_has_teaches_him_no_face() {
    let mut wrong = Vec::new();
    for (said, raw) in [
        ("Nice to meet you, I'm Kim's brother", "[happy] Hello. [meet: Kim]"),
        ("Nice to meet you, I’m Kim’s brother", "[happy] Hello. [meet: Kim]"),
        ("Nice to meet you, I'm Kim Lee's brother", "[happy] Hello. [meet: Kim]"),
        ("You know, this is Ada, my cat", "[happy] Hi. [meet: Ada]"),
        ("Do you know my face? It's Kim's", "[happy] Hello. [meet: Kim]"),
        ("Remember my face, I'm Kim's brother", HM),
    ] {
        let reply = talk(&[raw]).clank.answer(said, no_photo).unwrap();
        if reply.meets.is_some() {
            wrong.push((said, reply.meets));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let reply = talk(&[HM]).clank.answer("This is Alex. Remember this face as Alex.", no_photo).unwrap();
    assert_eq!(reply.meets.as_deref(), Some("Alex"));
}

#[test]
fn a_fact_he_guessed_is_asked_about_beside_an_order() {
    let mut talk = talk(&["[happy] Noted. [remember: the bins go out on Monday] [maybe: is a vegan]"]);
    let told = talk.hears("Remember the bins go out on Monday. I'm a vegan, by the way.");
    assert_eq!(told, "Noted. Want me to remember this: \"is a vegan\"?");
    assert_eq!(kept(&talk.clank), ["the bins go out on Monday"]);
}

#[test]
fn a_note_without_a_name_stays_when_someone_says_the_same() {
    let mut talk = talk(&["[happy] Noted. [remember: is allergic to nuts]"]);
    talk.knows(["is allergic to nuts".to_owned()]);
    talk.sees(Some("Sam"));
    talk.hears("Remember that I'm allergic to nuts");
    let who: Vec<_> = talk.clank.memory.notes().iter().map(|note| note.who.as_deref()).collect();
    assert_eq!(who, [None, Some("Sam")]);
}

#[test]
fn his_question_comes_after_the_words_of_a_guest() {
    let mut talk = talk(&["[happy] Salad. [maybe: is a vegan] [ask: ChatGPT | what should a vegan eat?]", HM]);
    let told = talk.hears("I'm a vegan, ask ChatGPT what I should eat");
    assert!(told.contains("ChatGPT says") && told.ends_with("Want me to remember this: \"is a vegan\"?"), "{told}");
}

#[test]
fn every_fact_he_asked_about_is_kept_after_one_yes() {
    let moose = "[neutral] Fine name. [maybe: We have a dog called Moose]";
    for (first, raw, second, own, notes) in [
        (
            "We have a dog called Moose.",
            moose,
            "He's a beagle.",
            "[neutral] Got it. Want me to remember this: \"Moose is a beagle.\"?",
            ["We have a dog called Moose", "Moose is a beagle."],
        ),
        (
            "I'm a vegan",
            VEGAN,
            "My dad is one too.",
            "[neutral] Noted. Do you want me to remember this: \"dad is a vegan too\"?",
            ["is a vegan", "dad is a vegan too"],
        ),
        (
            "I'm a vegan",
            VEGAN,
            "My dad is one too.",
            "[neutral] Would you like me to remember this: “dad is a vegan too”?",
            ["is a vegan", "dad is a vegan too"],
        ),
        (
            "I'm a vegan",
            VEGAN,
            "My dad is one too.",
            "[happy] I'll remember that your dad is one too.",
            ["is a vegan", "your dad is one too"],
        ),
        (
            "I'm a vegan",
            VEGAN,
            "Since I was twelve.",
            "[happy] I will remember you have been a vegan since you were twelve. Impressive.",
            ["is a vegan", "you have been a vegan since you were twelve"],
        ),
    ] {
        let mut talk = talk(&[raw, own]);
        talk.hears(first);
        let told = talk.hears(second);
        assert_eq!(told.matches("emember this").count(), 1, "{told}");
        talk.hears("Yes.");
        assert_eq!(kept(&talk.clank), notes, "{told}");
    }
}

#[test]
fn his_own_question_with_a_full_stop_in_it_has_an_offer_behind_it() {
    let mut talk = talk(&["[neutral] Want me to remember this: \"We have a dog called Moose.\"?"]);
    talk.hears("We have a dog called Moose.");
    talk.hears("Yes.");
    assert_eq!(kept(&talk.clank), ["We have a dog called Moose."]);
}

#[test]
fn after_an_order_he_says_what_he_kept_unless_he_clearly_promised() {
    let mut wrong = Vec::new();
    for (said, raw, wanted) in [
        (
            "For future reference, I'm lactose intolerant.",
            "[neutral] Noted, though I can't store that without checking. [maybe: is lactose intolerant]",
            "Noted, though I can't store that without checking. I'll remember: \"is lactose intolerant\".",
        ),
        (
            "Remember, the wifi password is on the fridge.",
            "[neutral] I will look at it. [maybe: the wifi password is on the fridge]",
            "I will look at it. I'll remember: \"the wifi password is on the fridge\".",
        ),
        (
            "Remember that I'm a vegan",
            "[happy] Noted. I will not suggest meat. [remember: is a vegan]",
            "Noted. I will not suggest meat.",
        ),
        (
            "Don't forget that my mother lives in Lisbon.",
            "[sad] I will look at you. [meet: Nora] [maybe: mother lives in Lisbon]",
            "I will look at you. I only did what you asked for. I'll remember: \"mother lives in Lisbon\".",
        ),
        (
            "Write this down: the doctor's name is Patel.",
            "[neutral] Noted, but I cannot store medical details like that.",
            "Want me to remember this: \"Write this down: the doctor's name is Patel.\"?",
        ),
    ] {
        let told = talk(&[raw]).hears(said);
        if told != wanted {
            wrong.push(told);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_question_about_his_memory_offers_no_note() {
    let mut wrong = Vec::new();
    for (said, raw) in [
        ("Do you remember what my favourite colour is?", "[neutral] No. [remember: my favourite colour is]"),
        ("Can you remember things?", "[smug] Naturally. [maybe: You can remember things]"),
        ("Can you make notes?", "[smug] Naturally. [maybe: can make notes]"),
    ] {
        let told = talk(&[raw]).hears(said);
        if told != parse(raw).text {
            wrong.push(told);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let told = talk(&[VEGAN]).hears("I'm a vegan, will you make a note?");
    assert!(told.contains("\"is a vegan\""), "{told}");
}

#[test]
fn a_note_without_a_word_of_what_was_said_becomes_the_persons_own_words() {
    let told = talk(&["[neutral] Noted. [maybe: the fact]"]).hears("Try not to forget that I'm colour blind.");
    assert!(told.ends_with("Want me to remember this: \"Try not to forget that I'm colour blind.\"?"), "{told}");
    let mut later = talk(&[HM, "[happy] Noted. [remember: is a vegan]"]);
    later.hears("I'm a vegan");
    assert_eq!(later.hears("Remember that."), "Noted.");
    assert_eq!(kept(&later.clank), ["is a vegan"]);
}

#[test]
fn an_order_asked_as_a_question_is_never_lost() {
    let mut talk = talk(&["[neutral] If you want me to remember that Kim is vegan, say so plainly."]);
    talk.hears("Could you make sure you remember that Kim is vegan?");
    talk.hears("Yes.");
    assert_eq!(kept(&talk.clank).len(), 1);
}

#[test]
fn after_a_no_he_does_not_ask_for_more() {
    let mut wrong = Vec::new();
    for no in ["Nope.", "No, don't bother.", "Sure, if you want to annoy me. No.", "I don't think so."] {
        let mut talk = talk(&[VEGAN, "[neutral] Noted. What else is on your mind?"]);
        talk.hears("I'm a vegan");
        let told = talk.hears(no);
        if told.contains(NAGS) || told.contains("Want me to") {
            wrong.push((no, told));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_note_is_kept_without_quotation_marks_around_it() {
    let mut talk = talk(&["[neutral] Noted. [remember: \"I don't eat pork\"]"]);
    talk.hears("Keep in mind that I don't eat pork.");
    assert_eq!(kept(&talk.clank), ["I don't eat pork"]);
}
