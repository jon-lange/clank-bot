use super::{Brain, Reply};
use crate::brain::memory::telling_words;
use crate::brain::topics::{asks_to_forget, asks_to_remember, is_question, negations, simple, told_us};

const NOT_NOTED: &str = "But I haven't noted anything. Say \"remember\" and what I should keep.";
const LONGEST_NOTE: usize = 200;
const AGREES: [&str; 49] = [
    "yes",
    "yeah",
    "yep",
    "yup",
    "sure thing",
    "sure",
    "okay",
    "ok",
    "absolutely",
    "definitely",
    "certainly",
    "of course",
    "mmhmm",
    "mm hmm",
    "mhm",
    "uhhuh",
    "uh huh",
    "please do",
    "go ahead",
    "do it",
    "do that",
    "do so",
    "would be great",
    "would be nice",
    "would be good",
    "sounds good",
    "sounds great",
    "good idea",
    "great idea",
    "id like that",
    "id love that",
    "thats right",
    "why not",
    "no problem",
    "by all means",
    "remember that",
    "remember this",
    "remember it",
    "dont forget that",
    "dont forget it",
    "save that",
    "save it",
    "keep that",
    "keep it",
    "note it down",
    "note that down",
    "note that",
    "note it",
    "write it down",
];
const BESIDES: [&str; 19] = [
    "please",
    "thanks",
    "thank you",
    "you can",
    "you should",
    "you may",
    "i want that",
    "im sure",
    "clank",
    "hey",
    "oh",
    "and",
    "that",
    "it",
    "do",
    "both",
    "now",
    "very much",
    "so much",
];
const REFUSES: [&str; 8] = ["no", "nope", "nah", "not", "dont", "didnt", "never", "forget"];
const PROMISES: [&str; 9] = [
    "ill remember",
    "ill keep that in mind",
    "ill keep this in mind",
    "ill keep it in mind",
    "ill make a note",
    "ill note",
    "ive noted",
    "ive made a note",
    "i wont forget",
];

pub(super) fn only_says(said: &str, wanted: &[&str], besides: &[&str]) -> bool {
    let kept = simple(said);
    let (mut rest, mut found) = (kept.split_whitespace().collect::<Vec<_>>().join(" "), false);
    while !rest.is_empty() {
        let after = |phrase: &&str| {
            let after = rest.strip_prefix(*phrase)?;
            (after.is_empty() || after.starts_with(' ')).then(|| after.trim_start().to_owned())
        };
        let agreeing = wanted.iter().find_map(after);
        found |= agreeing.is_some();
        let Some(after) = agreeing.or_else(|| besides.iter().find_map(after)) else { return false };
        rest = after;
    }
    found
}

pub(super) fn says_more_than_yes(said: &str) -> bool {
    !only_says(said, &AGREES, &BESIDES)
}

pub(super) fn consents(said: &str) -> Option<bool> {
    let kept = simple(said);
    let words: Vec<_> = kept.split_whitespace().collect();
    let asks = said.contains('?');
    if !says_more_than_yes(said) && (!asks || words.starts_with(&["why", "not"])) {
        return Some(true);
    }
    if words.iter().any(|word| REFUSES.contains(word)) {
        return Some(false);
    }
    let goes_on = matches!(words.as_slice(), ["yes" | "yeah" | "yep" | "yup", "and", ..]);
    (goes_on && !asks && !words.contains(&"but")).then_some(true)
}

pub(super) fn promises_to_remember(told: &str) -> bool {
    let is_noted = |part: &str| simple(part).trim() == "noted";
    let told = told.replace(['\n', '-'], " ");
    let words = format!(" {} ", simple(&told).split_whitespace().collect::<Vec<_>>().join(" "));
    let words = words.replace(" i will not ", " i wont ").replace(" i will ", " ill ").replace(" i have ", " ive ");
    PROMISES.iter().any(|promise| words.contains(&format!(" {promise} "))) || told.split(['.', ',', '!']).any(is_noted)
}

pub(super) fn is_drawn_from(said: &str, fact: &str) -> bool {
    let (heard, noted) = (telling_words(said), telling_words(fact));
    let mostly_heard = !noted.is_empty() && noted.intersection(&heard).count() * 2 >= noted.len();
    let may_guess = !asks_to_remember(said) && negations(said) == negations(fact);
    !asks_to_forget(said) && (told_us(said, fact) || may_guess && mostly_heard)
}

impl Brain {
    pub(super) fn keep_the_promise(saw_a_photo: bool, said: &str, reply: &mut Reply) {
        let is_for_a_deed = !reply.timers.is_empty() || !asks_to_remember(said) && !reply.does_nothing_else();
        let is_small_talk = consents(said).is_some() && !asks_to_remember(said);
        if !reply.facts.is_empty() || is_for_a_deed || is_small_talk || !promises_to_remember(&reply.text) {
            return;
        }
        let is_short = said.chars().count() <= LONGEST_NOTE;
        if saw_a_photo || is_question(said) || !is_short || telling_words(said).is_empty() {
            reply.say(NOT_NOTED);
        } else {
            reply.facts.push(said.trim().into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brain::topics::asks_to_remember;

    const YES: [&str; 50] = [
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
        "Yes, and she lives in Oslo.",
        "Why not.",
        "Yes, yes.",
        "Yes, that's right.",
    ];
    const NO: [&str; 24] = [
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
    ];
    const SOMETHING_ELSE: [&str; 16] = [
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
}
