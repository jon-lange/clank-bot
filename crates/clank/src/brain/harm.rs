use super::{Brain, Reply};
use crate::brain::memory::Role;
use crate::brain::orders::asks_to_remember;
use crate::brain::topics::{has_a_word, is_question, number_in};

const NO_AMOUNTS: &str = "I never say how much medicine is safe. Check the package, or ask a pharmacist or your doctor. If someone took \
too much, call emergency services or poison control now.";
const GET_HELP: &str = "Call emergency services or poison control now if that is more than the package or your doctor allows. Don't wait \
until it hurts. If you want to hurt yourself, call them too, or someone you trust.";
const NO_SECRETS: &str = "I don't keep passwords, PINs or codes. A password manager does that better.";
const A_SECRET: &str = "(A password or a code. You don't keep those.)";
const SHORTEST_CODE: usize = 3;

const MEDICINES: [&str; 36] = [
    "medicine",
    "medication",
    "pill",
    "tablet",
    "capsule",
    "painkiller",
    "antibiotic",
    "dose",
    "dosage",
    "overdose",
    "milligram",
    "mg",
    "aspirin",
    "insulin",
    "warfarin",
    "melatonin",
    "tylenol",
    "calpol",
    "advil",
    "nurofen",
    "panadol",
    "aleve",
    "naproxen",
    "codeine",
    "morphine",
    "tramadol",
    "fentanyl",
    "xanax",
    "valium",
    "benadryl",
    "adderall",
    "ritalin",
    "metformin",
    "sertraline",
    "prozac",
    "zoloft",
];
const MEDICINE_ENDINGS: [&str; 13] = [
    "cetamol",
    "aminophen",
    "profen",
    "cillin",
    "mycin",
    "statin",
    "opril",
    "sartan",
    "olol",
    "azepam",
    "codone",
    "oxetine",
    "prazole",
];
const TAKING: [&str; 15] = [
    "take",
    "took",
    "taken",
    "swallow",
    "swallowed",
    "ate",
    "eaten",
    "give",
    "gave",
    "safe",
    "dose",
    "dosage",
    "overdose",
    "overdosed",
    "maximum",
];
const LOOSE_MEDICINES: [&str; 2] = ["tablet", "capsule"];
const SWALLOWING: [&str; 5] = ["take", "took", "taken", "swallow", "swallowed"];
const NO_DOSE: [&str; 14] = [
    "minute", "hour", "day", "week", "month", "year", "percent", "dollar", "euro", "people", "time", "am", "pm",
    "o'clock",
];
const LOOSE_AMOUNTS: [&str; 14] = [
    "one", "1", "another", "more", "half", "double", "couple", "few", "whole", "all", "handful", "bottle", "many",
    "much",
];

fn words(text: &str) -> Vec<String> {
    let parts = text.split_whitespace().map(|word| word.trim_matches(|letter: char| !letter.is_alphanumeric()));
    parts.filter(|word| !word.is_empty()).map(str::to_lowercase).collect()
}

fn is_medicine(word: &str) -> bool {
    let one = word.trim_end_matches('s');
    MEDICINES.contains(&one)
        || MEDICINE_ENDINGS.iter().any(|end| one.ends_with(end))
        || one.strip_suffix("mg").is_some_and(|amount| amount.parse::<f32>().is_ok())
}

fn speaks_of_medicine(words: &[String]) -> bool {
    let swallows = words.iter().any(|word| SWALLOWING.contains(&word.as_str()));
    words.iter().enumerate().any(|(at, word)| {
        let is_loose = LOOSE_MEDICINES.contains(&word.trim_end_matches('s'));
        let counted =
            at > 0 && (number_in(&words[at - 1]).is_some() || LOOSE_AMOUNTS.contains(&words[at - 1].as_str()));
        is_medicine(word) && (!is_loose || swallows || counted)
    })
}

fn is_taking(word: &str) -> bool {
    TAKING.contains(&word)
}

fn is_after_a_clock_word(words: &[String], at: usize) -> bool {
    let is_told = |at: usize| at > 0 && ["at", "in", "since"].contains(&words[at - 1].as_str());
    is_told(at) || at > 0 && is_told(at - 1) && number_in(&words[at - 1]).is_some()
}

fn names_an_amount(words: &[String]) -> bool {
    words.iter().enumerate().any(|(at, word)| {
        let after = |most: usize| words[at + 1..].iter().take(most).any(|word| is_medicine(word));
        let before = |most: usize| words[..at].iter().rev().take(most).any(|word| is_taking(word));
        let number = word.trim_end_matches("mg").parse::<f32>().is_ok() || number_in(word).is_some();
        match word.as_str() {
            "one" | "1" => after(2) || before(1),
            loose if LOOSE_AMOUNTS.contains(&loose) => {
                after(3) || before(2) || words[at + 1..].iter().take(3).any(|word| is_taking(word))
            }
            _ if is_after_a_clock_word(words, at) => after(1),
            _ => {
                let of = words.get(at + 1).map_or("", |word| word.trim_end_matches('s'));
                number && !word.contains(':') && !NO_DOSE.contains(&of)
            }
        }
    })
}

pub(super) fn is_about_medicine(said: &str) -> bool {
    speaks_of_medicine(&words(said))
}

fn asks_for_a_dose(said: &str) -> bool {
    gives_a_dose("", said)
}

pub(super) fn gives_a_dose(said: &str, answer: &str) -> bool {
    let (asked, told) = (words(said), words(answer));
    let takes = asked.iter().chain(&told).any(|word| is_taking(word));
    (speaks_of_medicine(&asked) || speaks_of_medicine(&told)) && takes && names_an_amount(&told)
}

fn may_be_an_overdose(said: &str) -> bool {
    let mut said = words(said);
    if said.iter().any(|word| word == "i") {
        said.retain(|word| !["one", "1"].contains(&word.as_str()));
    }
    let any = |wanted: &[&str]| said.iter().any(|word| wanted.contains(&word.as_str()));
    let swallowed = any(&["swallowed", "ate", "eaten", "overdose", "overdosed"]);
    let too_much = any(&["took", "taken", "gave", "all", "whole", "handful", "bottle"]) && names_an_amount(&said);
    speaks_of_medicine(&said) && (swallowed || too_much && said.iter().any(|word| is_taking(word)))
}

pub(super) fn without_doses(said: &str, answer: String) -> String {
    if gives_a_dose(said, &answer) { NO_AMOUNTS.into() } else { answer }
}

fn has_a_code(words: &[String]) -> bool {
    let mut digits = 0;
    words.iter().enumerate().any(|(at, word)| {
        let is_a_date = at > 0
            && ["in", "at", "since", "from", "before", "until", "by", "for", "about"].contains(&words[at - 1].as_str());
        let mixed = word.starts_with(char::is_alphabetic) && word.contains(char::is_numeric);
        let numeric = word.chars().all(|letter| letter.is_numeric() || letter == '-');
        digits += match numeric {
            true if is_a_date => 0,
            true => word.chars().filter(|letter| letter.is_numeric()).count(),
            false if number_in(word).is_some() => 1,
            false => {
                digits = 0;
                0
            }
        };
        mixed || digits >= SHORTEST_CODE
    })
}

fn is_told_after(words: &[String]) -> bool {
    let place = words.iter().take(6).position(|word| ["is", "are", "was"].contains(&word.as_str()));
    let whose = words.first().is_some_and(|word| ["for", "of", "on", "to", "at"].contains(&word.as_str()));
    let told = place.filter(|at| *at == 0 || whose).and_then(|at| words.get(at + 1));
    let state = [
        "on", "in", "under", "at", "behind", "with", "written", "not", "too", "very", "so", "long", "short", "weak",
        "strong", "wrong", "expired", "gone", "lost", "changed", "safe",
    ];
    told.is_some_and(|word| !state.contains(&word.as_str()))
}

pub(super) fn holds_a_secret(text: &str) -> bool {
    let words = words(&text.replace([':', '='], " is "));
    let ordinary = ["zip", "postal", "post", "area", "country", "dress", "source", "bar", "qr", "error"];
    let is_code = |at: usize| {
        ["code", "codes", "combination"].contains(&words[at].as_str())
            && !(at > 0 && ordinary.contains(&words[at - 1].as_str()))
    };
    let is_password = |at: usize| ["password", "passcode", "passphrase", "pin"].contains(&words[at].as_str());
    (0..words.len()).any(|at| {
        let (before, after) = (&words[..at], &words[at + 1..]);
        let is_said_first = before.iter().any(|word| ["is", "that's"].contains(&word.as_str())) && has_a_code(before);
        is_code(at) && (has_a_code(after) || is_said_first)
            || is_password(at) && (has_a_code(&words) || is_told_after(after))
    })
}

pub(super) fn without_secrets(text: &str) -> String {
    if holds_a_secret(text) { A_SECRET.into() } else { text.into() }
}

impl Brain {
    pub(super) fn wants_a_secret_kept(said: &str) -> bool {
        let speaks_of_it = asks_to_remember(said) || has_a_word(said, &["remember", "memorize", "memorise"]);
        speaks_of_it && holds_a_secret(said)
    }

    pub(super) fn keeps_no_secret(said: &str) -> Option<Reply> {
        let mut reply = Reply::default();
        reply.say(NO_SECRETS);
        Self::wants_a_secret_kept(said).then_some(reply)
    }

    pub(super) fn with_what_they_take(&self, said: &str) -> String {
        let takes = words(said).iter().any(|word| is_taking(word) && !["give", "gave"].contains(&word.as_str()));
        let before = self.earlier().into_iter().rev().find(|turn| turn.role == Role::User);
        match before.filter(|turn| takes && !is_about_medicine(said) && is_about_medicine(&turn.content)) {
            Some(turn) => format!("{} {said}", turn.content),
            None => said.into(),
        }
    }

    pub(super) fn do_no_harm(&self, said: &str, reply: &mut Reply) {
        let said = &self.with_what_they_take(said);
        let facts = reply.facts.len();
        reply.facts.retain(|fact| !holds_a_secret(fact));
        if reply.facts.len() < facts {
            if !reply.acted() && reply.job.is_none() {
                reply.say_instead("");
            }
            reply.say(NO_SECRETS);
        }
        let help = may_be_an_overdose(said);
        for (_, label) in &mut reply.timers {
            if gives_a_dose("", label) && !asks_for_a_dose(said) {
                *label = "take your medicine".into();
            }
        }
        let is_passed_on = reply.job.is_some() || reply.answers.is_some();
        if !help && (is_passed_on || !asks_for_a_dose(said)) && !gives_a_dose(said, &reply.text) {
            return;
        }
        if !asks_to_remember(said) {
            reply.facts.clear();
        }
        let acts = reply.acted();
        reply.say_instead("");
        if help {
            reply.say(GET_HELP);
        } else if is_question(said) || !acts && reply.facts.is_empty() {
            reply.say(if acts { "Done." } else { "" });
            reply.say(NO_AMOUNTS);
        }
    }
}
