use crate::brain::beside::is_about_health;
use crate::brain::memory::{Note, telling_words};
use crate::brain::topics::{POLITE, has_a_word, names};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Whose {
    Anyones,
    Mine,
    Of(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Topic {
    All,
    Me,
    Health(Whose),
    Person(String),
    About(String),
}

const ENDS: [&str; 12] =
    ["clank", "please", "now", "then", "again", "today", "so", "far", "exactly", "still", "anyway", "me"];
const ASKS_FOR_NOTES: [&str; 17] = [
    "what do you remember",
    "what do you still remember",
    "what can you remember",
    "what have you remembered",
    "do you remember anything",
    "what do you have in your notes",
    "whats in your notes",
    "what is in your notes",
    "what notes do you have",
    "what memories do you have",
    "what have you noted",
    "what have you noted down",
    "what have you written down",
    "what do you have written down",
    "how many notes do you have",
    "how much do you remember",
    "do you have any notes",
];
const ASKS_ALL: [&str; 8] = [
    "whats in your memory",
    "what is in your memory",
    "what are your notes",
    "what did i tell you to remember",
    "what have i told you to remember",
    "what did i ask you to remember",
    "read your notes",
    "read me your notes",
];
const LEADS_TO_THE_LIST: [&str; 7] =
    ["show me ", "show ", "let me see ", "i want to see ", "id like to see ", "may i see ", "list "];
const THE_LIST: [&str; 12] = [
    "your notes",
    "all your notes",
    "the notes",
    "my notes",
    "the list",
    "your list",
    "the list of notes",
    "the list of your notes",
    "your memory",
    "your memories",
    "what you have noted",
    "what you know",
];
const OPENS_THE_LIST: [&str; 3] = ["open your notes", "open the list", "open the notes"];
const ASKS_WHAT_HE_KNOWS: [&str; 6] = [
    "what do you know",
    "what do you already know",
    "do you know anything",
    "how much do you know",
    "what have i told you",
    "what do you have",
];
const BEFORE_A_QUESTION: [&str; 8] = ["so", "well", "um", "uh", "oh", "wait", "hmm", "actually"];
const ABOUT_THE_TALK: [&str; 22] = [
    "yesterday",
    "earlier",
    "conversation",
    "talk",
    "talked",
    "chat",
    "said",
    "told",
    "asked",
    "discussed",
    "last",
    "before",
    "ago",
    "morning",
    "when",
    "what",
    "how",
    "this",
    "that",
    "it",
    "where",
    "why",
];
pub(super) fn words(said: &str) -> Vec<String> {
    let said = said.to_lowercase().replace(['\'', '’'], "");
    said.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty()).map(Into::into).collect()
}

pub(super) fn asked(said: &str) -> String {
    let words = words(said);
    let mut words: &[String] = words.as_slice();
    while let [first, rest @ ..] = words
        && (POLITE.contains(&first.as_str()) || BEFORE_A_QUESTION.contains(&first.as_str()))
    {
        words = rest;
    }
    while let [rest @ .., last] = words
        && !rest.is_empty()
        && ENDS.contains(&last.as_str())
        && !(last == "me" && rest.last().is_some_and(|before| ["about", "of"].contains(&before.as_str())))
    {
        words = rest;
    }
    let asked = words.join(" ");
    asked.strip_prefix("tell me ").map(str::to_owned).unwrap_or(asked)
}

fn in_order(asked: &str) -> String {
    let told = [
        ("what you remember", "what do you remember"),
        ("everything you remember", "what do you remember"),
        ("what you know", "what do you know"),
        ("everything you know", "what do you know"),
    ];
    let bare = ["what all ", "what else ", "what things ", "what stuff ", "what facts "];
    if let Some(rest) = bare.iter().find_map(|lead| asked.strip_prefix(lead)) {
        return format!("what {rest}");
    }
    let turned = told.iter().find_map(|(from, to)| asked.strip_prefix(from).map(|rest| format!("{to}{rest}")));
    turned.unwrap_or_else(|| asked.to_owned())
}

fn whose(about: &str, people: &[&str]) -> Whose {
    let first = about.split(' ').next().unwrap_or_default();
    let is_theirs =
        |name: &&&str| first.strip_suffix('s').unwrap_or(first) == name.to_lowercase().trim_end_matches('s');
    match people.iter().find(is_theirs) {
        _ if first == "my" => Whose::Mine,
        Some(name) => Whose::Of((*name).to_owned()),
        None => Whose::Anyones,
    }
}

pub(super) fn topic_of(said: &str, people: &[&str]) -> Option<(Topic, bool)> {
    let asked = asked(said);
    let may_i_see = asked.strip_prefix("i see ").filter(|_| has_a_word(said, &["can", "could"]));
    let seen = may_i_see.or_else(|| LEADS_TO_THE_LIST.iter().find_map(|lead| asked.strip_prefix(lead)));
    if seen.is_some_and(|what| THE_LIST.contains(&what)) || OPENS_THE_LIST.contains(&asked.as_str()) {
        return Some((Topic::All, true));
    }
    let shows = seen.is_some();
    let order = in_order(seen.unwrap_or(&asked)).replacen("your notes about", "what do you remember about", 1);
    if ASKS_FOR_NOTES.contains(&order.as_str()) || ASKS_ALL.contains(&order.as_str()) {
        return Some((Topic::All, shows));
    }
    let after = |leads: &[&str]| {
        leads.iter().find_map(|lead| {
            let rest = order.strip_prefix(lead)?;
            [" about ", " of ", " on "].iter().find_map(|about| rest.strip_prefix(about)).map(str::to_owned)
        })
    };
    let (about, only_people) = match after(&ASKS_FOR_NOTES) {
        Some(about) => (about, false),
        None => (after(&ASKS_WHAT_HE_KNOWS)?, true),
    };
    let person = people.iter().find(|name| name.to_lowercase() == about);
    let topic = match about.as_str() {
        "me" | "myself" => Topic::Me,
        about if about.starts_with("me and ") => Topic::Me,
        "us" | "everyone" | "everybody" | "everything" | "anything" => Topic::All,
        _ if person.is_some() => Topic::Person(person.map(|name| (*name).to_owned())?),
        _ if only_people || about.starts_with("you") => return None,
        about if about.ends_with("health") || is_about_health(about) => Topic::Health(whose(about, people)),
        about if about.split(' ').any(|word| ABOUT_THE_TALK.contains(&word)) => return None,
        about if about.split(' ').count() > 5 => return None,
        about => {
            let bare = ["the ", "my ", "our "].iter().find_map(|lead| about.strip_prefix(lead));
            Topic::About(bare.unwrap_or(about).to_owned())
        }
    };
    Some((topic, shows))
}

pub(super) fn is_all_in(words: &str, note: &Note) -> bool {
    let who = note.who.as_deref().unwrap_or_default();
    telling_words(words).is_subset(&telling_words(&format!("{who} {}", note.text)))
}

pub(super) fn fitting(topic: &Topic, notes: &[Note], here: Option<&str>) -> Vec<Note> {
    let of = |person: &str, note: &Note| {
        note.who.as_ref().is_some_and(|who| who.eq_ignore_ascii_case(person)) || names(&note.text, person)
    };
    let kept = |keep: &dyn Fn(&Note) -> bool| notes.iter().filter(|note| keep(note)).cloned().collect();
    match (topic, here) {
        (Topic::All, _) | (Topic::Me, None) => notes.to_vec(),
        (Topic::Me, Some(here)) => kept(&|note| of(here, note)),
        (Topic::Person(name), _) => kept(&|note| of(name, note)),
        (Topic::Health(Whose::Mine), Some(here)) => kept(&|note| is_about_health(&note.text) && of(here, note)),
        (Topic::Health(Whose::Of(name)), _) => kept(&|note| is_about_health(&note.text) && of(name, note)),
        (Topic::Health(_), _) => kept(&|note| is_about_health(&note.text)),
        (Topic::About(words), _) => {
            let asked = telling_words(words);
            let score = |note: &Note| {
                let who = note.who.as_deref().unwrap_or_default();
                telling_words(&format!("{who} {}", note.text)).intersection(&asked).count()
            };
            let best = notes.iter().map(score).max().filter(|best| *best > 0);
            kept(&|note| best == Some(score(note)))
        }
    }
}

pub(super) fn asks_to_show_it(said: &str) -> bool {
    let asked = asked(said);
    let asked = ["yes ", "yeah ", "sure "].iter().find_map(|yes| asked.strip_prefix(yes)).unwrap_or(&asked);
    ["show", "show it", "show them", "show me", "show me the list", "show the list", "let me see", "let me see it"]
        .contains(&asked)
}

pub(super) fn only_says_no(said: &str) -> bool {
    let kept = words(said);
    let more = [
        "no", "nope", "nah", "thanks", "thank", "you", "not", "now", "dont", "keep", "it", "clank", "please", "its",
        "fine", "okay", "ok", "never", "mind", "leave", "as", "is", "that", "nothing",
    ];
    let starts = ["no", "nope", "nah", "not", "dont", "keep", "never", "leave", "nothing"];
    kept.iter()
        .find(|word| !BEFORE_A_QUESTION.contains(&word.as_str()))
        .is_some_and(|word| starts.contains(&word.as_str()))
        && kept.iter().all(|word| more.contains(&word.as_str()) || BEFORE_A_QUESTION.contains(&word.as_str()))
}

pub(super) fn closes(said: &str) -> bool {
    let asked = asked(said);
    let what = ["close", "hide", "put away", "shut"].iter().find_map(|lead| asked.strip_prefix(lead));
    let things = ["", "it", "that", "the list", "your list", "your notes", "the notes", "the note", "list"];
    what.is_some_and(|what| things.contains(&what.trim()))
        || ["done", "im done", "thats all", "go back", "go back to your face"].contains(&asked.as_str())
}

pub(super) fn turns(said: &str) -> Option<bool> {
    let asked = asked(said);
    let asked = ["show me ", "go to "].iter().find_map(|lead| asked.strip_prefix(lead)).unwrap_or(&asked);
    match asked.strip_prefix("the ").unwrap_or(asked) {
        "next" | "next page" | "next ones" | "older" | "older ones" | "older notes" | "more" => Some(true),
        "previous" | "previous page" | "page before" | "newer" | "newer ones" | "newer notes" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
