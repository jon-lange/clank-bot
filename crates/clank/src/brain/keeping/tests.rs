use super::*;

const YES: [&str; 77] = [
    "Yes.",
    "Yes please.",
    "Yeah.",
    "Yep.",
    "Yup.",
    "Sure.",
    "Sure thing.",
    "Okay.",
    "OK.",
    "Okay, do that.",
    "Of course.",
    "Yes, of course.",
    "Of course you can.",
    "Please do.",
    "Yes, please do.",
    "Go ahead.",
    "Yeah, go ahead.",
    "Do it.",
    "Do that, please.",
    "Absolutely.",
    "Definitely.",
    "Certainly.",
    "Yes, thank you.",
    "Yes, thanks.",
    "Yes, that would be great.",
    "That would be great.",
    "That would be nice.",
    "Sounds good.",
    "Good idea.",
    "I'd like that.",
    "Mm-hmm.",
    "Uh-huh.",
    "Oh yes.",
    "Oh, sure.",
    "Yes, you can.",
    "Yes, you should.",
    "Yes, Clank.",
    "Hey Clank, yes.",
    "Clank, yes please.",
    "Remember that.",
    "Please remember that.",
    "Yes, remember that.",
    "Yes, save that.",
    "Yes, keep it.",
    "Yes, note it down.",
    "Yes, I want that.",
    "Sure, that's a good idea.",
    "Uh, yeah, okay.",
    "Fine by me.",
    "Yeah, that'd be handy.",
    "Oh, yes, that'd be useful, actually.",
    "Yes, I'd appreciate that.",
    "That works.",
    "If you like.",
    "Yes, I think you should.",
    "Why not.",
    "Yes, yes.",
    "Yes, that's right.",
    "Yes, that'd be great.",
    "Yes, that'd be lovely.",
    "You bet.",
    "Sure, go for it.",
    "Yes, go for it.",
    "Alright.",
    "All right.",
    "Alright, yes.",
    "Please.",
    "That's fine.",
    "Yes, that's fine.",
    "Right, yes.",
    "I don't mind.",
    "Fine.",
    "Correct.",
    "Right.",
    "I would like that.",
    "Yes, remember it for me.",
    "Yes, why not?",
];
const NO: [&str; 32] = [
    "No.",
    "No thanks.",
    "No, thank you.",
    "Nope.",
    "Nah.",
    "Not now.",
    "Not yet.",
    "Not really.",
    "Yes, but don't.",
    "Yes, but not now.",
    "Sure, but don't remember it.",
    "Okay, but don’t.",
    "Don't.",
    "Please don't.",
    "Don't remember that.",
    "Of course not.",
    "Absolutely not.",
    "Definitely not.",
    "I'd rather you didn't.",
    "I don't think so.",
    "Never.",
    "Never mind.",
    "Forget it.",
    "No, go ahead without it.",
    "Leave it.",
    "Skip it.",
    "Cancel.",
    "You can't.",
    "Rather keep it to yourself.",
    "Yes and you shouldn't.",
    "Yes, and stop talking.",
    "Wait.",
];
const SOMETHING_ELSE: [&str; 37] = [
    "A week.",
    "On Saturday.",
    "Her name is Ellen.",
    "What's the weather?",
    "Why?",
    "What do you mean?",
    "Okay, turn the lamp on.",
    "Okay, what's the weather?",
    "Please remind me tomorrow.",
    "Go ahead and tell me a joke.",
    "Sure is cold today.",
    "Yesterday was fun.",
    "Right, so about dinner.",
    "Do you remember my birthday?",
    "I like that song.",
    "Mumble.",
    "Yes, and tell me a joke.",
    "Yes, but which one?",
    "Okay?",
    "I can't wait.",
    "They leave on Sunday.",
    "Alright, what's for dinner?",
    "Fine weather today.",
    "Yes, and remind me tomorrow.",
    "Yes, and she lives in Oslo.",
    "Yeah, later.",
    "Yes, maybe later.",
    "Yeah, hold on.",
    "Yeah, ignore that.",
    "Yeah, scratch that.",
    "Yes, that's wrong.",
    "Yeah, delete that.",
    "Yes, I'm joking.",
    "Yes, wake me at seven.",
    "Yes, book it.",
    "Yes, go to sleep.",
    "Yes, we went there with the whole family for two weeks.",
];

fn misread(said: &[&'static str], meant: Option<bool>) -> Vec<String> {
    let wrong = said.iter().filter(|said| consents(said) != meant);
    wrong.map(|said| format!("{said} -> {:?}", consents(said))).collect()
}

#[test]
fn a_natural_yes_is_a_yes() {
    let lost = misread(&YES, Some(true));
    assert!(lost.is_empty(), "{} of {} are lost: {lost:#?}", lost.len(), YES.len());
}

#[test]
fn a_no_stays_a_no_however_kindly_it_is_said() {
    let wrong = misread(&NO, Some(false));
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn nothing_but_a_yes_is_ever_taken_for_one() {
    let taken: Vec<_> = NO.iter().chain(&SOMETHING_ELSE).filter(|said| consents(said) == Some(true)).collect();
    assert!(taken.is_empty(), "{taken:#?}");
}

#[test]
fn an_answer_to_something_else_is_not_a_no() {
    let wrong = misread(&SOMETHING_ELSE, None);
    assert!(wrong.is_empty(), "{} of {}: {wrong:#?}", wrong.len(), SOMETHING_ELSE.len());
}

#[test]
fn every_way_to_tell_him_to_keep_something_is_an_order() {
    let missed: Vec<_> = [
        "Remember that I'm allergic to nuts",
        "Hey Clank, remember I like tea",
        "Can you remember that I like tea?",
        "I want you to remember that Kim is vegan",
        "My sister comes on Saturday, remember that.",
        "Do remember that I like tea",
        "Memorize this: the bins go out on Monday",
        "Note down that I'm allergic to nuts",
        "Please note that I'm vegan",
        "Could you note down that the bins go out on Monday?",
        "Make a note that I'm allergic to nuts",
        "Make a note of that",
        "Write down that Kim is vegan",
        "Write this down: the bins go out on Monday",
        "Keep in mind that I'm allergic to nuts",
        "Keep that in mind",
        "Don't forget that I'm allergic to nuts",
        "Don’t forget that I'm vegan",
        "Do not forget that I'm vegan",
        "Never forget that I'm allergic to nuts",
        "I'm allergic to nuts please remember this",
        "Let's remember that",
        "I'm allergic to nuts, can you remember that?",
        "Can you please remember that I like tea?",
        "Could you make sure you remember that Kim is vegan?",
        "Make sure you remember that Kim is vegan",
        "Store this for me: Kim is vegan",
        "Save that I'm vegan",
        "For future reference, I'm lactose intolerant.",
        "Can you keep a note that my car is on level three?",
        "Put down that Jonas is allergic to bee stings",
        "Try not to forget that I'm colour blind",
        "Would you mind remembering that the cat gets fed at six?",
        "Add a note that I'm scared of heights",
    ]
    .into_iter()
    .filter(|said| !asks_to_remember(said))
    .collect();
    assert!(missed.is_empty(), "{} are missed: {missed:#?}", missed.len());
}

#[test]
fn talk_about_remembering_is_not_an_order() {
    let taken: Vec<_> = [
        "Do you remember when we talked about Rome?",
        "Do you remember my sister?",
        "Hey Clank, do you still remember my name?",
        "Did you remember that I like tea?",
        "What do you remember about me?",
        "Remember when we went to Rome?",
        "I can't remember his name",
        "I don't remember where I parked",
        "I remember the summer of 1987",
        "Don't remember that",
        "You don't need to remember that",
        "I'll never forget that day",
        "I always forget my keys",
        "Did you forget that I like tea?",
        "Forget that I like tea",
        "She left me a note",
        "What does the note say?",
        "I want to write a book",
        "Can you remember my sister's name?",
        "Can you remember what I told you yesterday?",
        "Can you remember if I like tea?",
        "Will you remember me?",
        "Remember Rome?",
        "Remember my sister?",
        "Did I ask you to remember that I like tea?",
        "Who told you to remember that?",
        "I don't want you to remember that",
        "I always remember that",
        "I don't remember that",
        "She told me to remember that",
        "I need to remember to buy milk",
        "My grandmother doesn't remember that",
        "All of us remember that",
        "You shouldn't remember that",
        "I wouldn't want you to remember that",
        "Remember that time we were lost in Rome",
        "My teacher always said, remember that you are not alone.",
        "Remember, I told you I was in Rome.",
        "Remember, you said you like tea.",
        "I told my son, don't forget your keys.",
    ]
    .into_iter()
    .filter(|said| asks_to_remember(said))
    .collect();
    assert!(taken.is_empty(), "{} are taken for orders: {taken:#?}", taken.len());
}

#[test]
fn he_notices_that_he_promised_to_remember() {
    let missed: Vec<_> = [
        "I'll remember that.",
        "I’ll remember that.",
        "I will remember that.",
        "Noted, I'll remember that.",
        "Got it, I'll remember.",
        "I will keep that in mind.",
        "I'll keep it in mind.",
        "I have noted it.",
        "I've noted that.",
        "Noted. I will not suggest meat or fish again.",
        "I've made a note of that.",
        "I'll make a note of it.",
        "I won't forget.",
        "Peanuts are poison to you. I won't forget that.",
    ]
    .into_iter()
    .filter(|told| !promises_to_remember(told))
    .collect();
    assert!(missed.is_empty(), "{} are missed: {missed:#?}", missed.len());
}

#[test]
fn talk_without_a_promise_is_left_alone() {
    for told in [
        "I remember that film.",
        "I can't remember his name.",
        "I won't remember that.",
        "I haven't noted it.",
        "I have no note of that.",
        "Want me to remember this?",
        "Remember to drink water.",
        "You will remember it later.",
        "Keep in mind that it rains.",
        "I'll remind you in ten minutes.",
        "He was a noted painter.",
        "Forget about it.",
        "Tea it is.",
    ] {
        assert!(!promises_to_remember(told), "{told}");
    }
}

#[test]
fn only_words_that_tell_something_are_worth_a_note() {
    for said in [
        "I'm a vegan",
        "By the way, I'm allergic to peanuts",
        "My sister comes on Saturday",
        "The gin is upstairs",
        "Remember that I'm allergic to peanuts",
        "Remember to buy milk",
        "Kim is vegan, remember that",
    ] {
        assert!(tells_something(said), "{said}");
    }
    for said in [
        "Say something nicer",
        "Tell me a story about a fox",
        "Clank, tell me what I am",
        "Remember what I told you about the trip",
        "Remember that",
        "Keep that in mind",
        "About ten years.",
        "Alright.",
        "Is my sister nice?",
        "",
        &format!("I like {}", "very ".repeat(50)),
    ] {
        assert!(!tells_something(said), "{said}");
    }
}
