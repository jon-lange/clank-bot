use crate::brain::beside::is_about_health;
use crate::brain::topics::{POLITE, has_a_word, number_in};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Row {
    Number(usize),
    Last,
    ThatOne,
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
const SAYS_ONLY_THAT: [&str; 27] = [
    "no", "nope", "that", "thats", "this", "it", "its", "one", "ones", "note", "is", "now", "got", "you", "youve",
    "have", "sorry", "clank", "hey", "oh", "okay", "ok", "wait", "actually", "well", "but", "hmm",
];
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
const ORDINALS: [&str; 6] = ["first", "second", "third", "fourth", "fifth", "sixth"];
const BESIDE_A_ROW: [&str; 29] = [
    "forget", "delete", "erase", "remove", "the", "a", "want", "to", "i", "id", "like", "lets", "also", "yes", "no",
    "from", "your", "my", "list", "and", "about", "please", "clank", "one", "note", "notes", "do", "number",
    "actually",
];
const SAYS_IT_IS_WRONG: [&str; 18] = [
    "wrong",
    "not right",
    "isnt right",
    "incorrect",
    "not correct",
    "isnt correct",
    "not true",
    "isnt true",
    "no longer true",
    "not true anymore",
    "a mistake",
    "out of date",
    "outdated",
    "should be",
    "should say",
    "needs to be",
    "has changed",
    "no its",
];

fn words(said: &str) -> Vec<String> {
    let said = said.to_lowercase().replace(['\'', '’'], "");
    said.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty()).map(Into::into).collect()
}

fn asked(said: &str) -> String {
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
        "fine", "okay", "ok",
    ];
    let starts = ["no", "nope", "nah", "not", "dont", "keep"];
    kept.first().is_some_and(|word| starts.contains(&word.as_str()))
        && kept.iter().all(|word| more.contains(&word.as_str()))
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

fn number(word: &str) -> Option<usize> {
    match word {
        "to" | "too" => Some(2),
        "for" => Some(4),
        _ => word.parse().ok().or_else(|| number_in(word).map(usize::from)),
    }
}

fn ordinal(word: &str) -> Option<usize> {
    let place = ORDINALS.iter().position(|one| *one == word).map(|at| at + 1);
    let digits = ["st", "nd", "rd", "th"].iter().find_map(|end| word.strip_suffix(end)?.parse().ok());
    place.or(digits).or((word == "top").then_some(1))
}

fn scan(said: &str, may_be_bare: bool) -> (Vec<Row>, Vec<String>) {
    let words = words(said);
    let (mut rows, mut others, mut at) = (Vec::new(), Vec::new(), 0);
    while let Some(word) = words.get(at).map(String::as_str) {
        let next = words.get(at + 1).map(String::as_str);
        let goes_on = ["one", "note", "is", "isnt", "and", "should", "needs", "please", "clank"];
        let is_named = next.map_or(may_be_bare, |next| goes_on.contains(&next));
        let skips = 1 + usize::from(next.is_some_and(|next| ["one", "note"].contains(&next)));
        let named = ["number", "note", "nr"].contains(&word).then(|| next.and_then(number)).flatten();
        let (row, step) = match word {
            _ if named.is_some() => (named.map(Row::Number), 2),
            "last" | "bottom" if is_named => (Some(Row::Last), skips),
            "this" | "that" | "it" if may_be_bare => (Some(Row::ThatOne), skips),
            _ if is_named && ordinal(word).is_some() => (ordinal(word).map(Row::Number), skips),
            "one" if may_be_bare && next.is_none_or(|next| next == "and") && rows.is_empty() => {
                (Some(Row::Number(1)), 1)
            }
            _ if may_be_bare
                && word != "one"
                && number(word).is_some_and(|_| !["to", "too", "for"].contains(&word)) =>
            {
                (number(word).map(Row::Number), 1)
            }
            _ => (None, 1),
        };
        match row {
            Some(row) => rows.push(row),
            None => others.push(word.to_owned()),
        }
        at += step;
    }
    (rows, others)
}

pub(super) fn forgets(said: &str) -> Option<Vec<Row>> {
    let (mut rows, others) = scan(said, true);
    if rows.iter().any(|row| *row != Row::ThatOne) {
        rows.retain(|row| *row != Row::ThatOne);
    }
    let is_beside = |word: &String| BESIDE_A_ROW.contains(&word.as_str()) || POLITE.contains(&word.as_str());
    (!rows.is_empty() && others.iter().all(is_beside)).then_some(rows)
}

pub(super) fn corrects(said: &str) -> Option<Vec<Row>> {
    if said.trim_end().ends_with('?') {
        return None;
    }
    let plain = format!(" {} ", words(said).join(" "));
    let all = || scan(said, false).0;
    let wrong = SAYS_IT_IS_WRONG.iter().filter_map(|phrase| {
        let at = plain.find(&format!(" {phrase} "))?;
        Some((at, at + 1 + phrase.len()))
    });
    let Some((from, to)) = wrong.min() else {
        let changes = ["change", "correct", "fix"].iter().any(|word| asked(said).starts_with(word));
        return Some(all()).filter(|rows| changes && !rows.is_empty());
    };
    let first = scan(&plain[..to], false).0;
    let rows = if first.is_empty() { all() } else { first };
    let is_about_that = plain[..from].split_whitespace().all(|word| SAYS_ONLY_THAT.contains(&word));
    (is_about_that || !rows.is_empty()).then_some(rows)
}

#[cfg(test)]
mod tests;
