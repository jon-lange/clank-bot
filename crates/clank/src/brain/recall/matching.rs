use crate::brain::beside::is_about_health;
use crate::brain::topics::{POLITE, number_in};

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
const ASKS_ALL: [&str; 20] = [
    "what do you remember",
    "what do you still remember",
    "what all do you remember",
    "what else do you remember",
    "what things do you remember",
    "what can you remember",
    "what have you remembered",
    "do you remember anything",
    "what do you have in your notes",
    "whats in your notes",
    "what is in your notes",
    "whats in your memory",
    "what is in your memory",
    "what notes do you have",
    "what have you noted",
    "what have you noted down",
    "what have you written down",
    "how many notes do you have",
    "how much do you remember",
    "do you have any notes",
];
const ASKS_TO_SEE: [&str; 20] = [
    "show me your notes",
    "show me all your notes",
    "show your notes",
    "show me the notes",
    "show me my notes",
    "show me the list",
    "show me your list",
    "show me the list of notes",
    "show me the list of your notes",
    "show me what you remember",
    "show what you remember",
    "show me everything you remember",
    "show me what you know",
    "show me what you have noted",
    "open your notes",
    "open the list",
    "open the notes",
    "list your notes",
    "can i see your notes",
    "let me see your notes",
];
const LEADS_TO_A_TOPIC: [&str; 16] = [
    "what do you remember",
    "what do you still remember",
    "what else do you remember",
    "what can you remember",
    "what have you remembered",
    "do you remember anything",
    "what do you have in your notes",
    "what is in your notes",
    "whats in your notes",
    "what notes do you have",
    "what have you noted",
    "what have you noted down",
    "what have you written down",
    "how many notes do you have",
    "how much do you remember",
    "do you have any notes",
];
const ASKS_WHAT_HE_KNOWS: [&str; 5] = [
    "what do you know",
    "what do you already know",
    "what else do you know",
    "do you know anything",
    "how much do you know",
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
const BESIDE_A_ROW: [&str; 27] = [
    "forget", "delete", "erase", "remove", "the", "a", "want", "to", "i", "id", "like", "lets", "also", "yes", "no",
    "from", "your", "my", "list", "and", "about", "please", "clank", "one", "note", "notes", "do",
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
        && (POLITE.contains(&first.as_str()) || ["so", "well"].contains(&first.as_str()))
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
    let shows = ["show me ", "show ", "let me see ", "can i see "].iter().any(|lead| asked.starts_with(lead));
    if ASKS_TO_SEE.contains(&asked.as_str()) {
        return Some((Topic::All, true));
    }
    let rest = ["show me ", "show "].iter().find_map(|lead| asked.strip_prefix(lead)).unwrap_or(&asked);
    let order = in_order(rest).replacen("your notes about", "what do you remember about", 1);
    if ASKS_ALL.contains(&order.as_str()) {
        return Some((Topic::All, shows));
    }
    let after = |leads: &[&str]| {
        leads.iter().find_map(|lead| {
            let rest = order.strip_prefix(lead)?;
            [" about ", " of ", " on "].iter().find_map(|about| rest.strip_prefix(about)).map(str::to_owned)
        })
    };
    let (about, only_people) = match after(&LEADS_TO_A_TOPIC) {
        Some(about) => (about, false),
        None => (after(&ASKS_WHAT_HE_KNOWS)?, true),
    };
    let person = people.iter().find(|name| name.to_lowercase() == about);
    let topic = match about.as_str() {
        "me" | "myself" => Topic::Me,
        "us" | "everyone" | "everybody" | "everything" | "anything" => Topic::All,
        _ if person.is_some() => Topic::Person(person.map(|name| (*name).to_owned())?),
        _ if only_people => return None,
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
    ["show", "show it", "show them", "show me", "show me the list", "show the list", "let me see", "let me see it"]
        .contains(&asked.as_str())
}

pub(super) fn only_says_no(said: &str) -> bool {
    let kept = words(said);
    let more = ["no", "nope", "nah", "thanks", "thank", "you", "not", "now", "dont", "keep", "it", "clank", "please"];
    let starts = ["no", "nope", "nah", "not", "dont", "keep"];
    kept.first().is_some_and(|word| starts.contains(&word.as_str()))
        && kept.iter().all(|word| more.contains(&word.as_str()))
}

pub(super) fn closes(said: &str) -> bool {
    let asked = asked(said);
    let what = ["close", "hide", "put away", "shut"].iter().find_map(|lead| asked.strip_prefix(lead));
    let things = ["", "it", "that", "the list", "your list", "your notes", "the notes", "the note", "list"];
    what.is_some_and(|what| things.contains(&what.trim()))
        || ["im done", "go back to your face"].contains(&asked.as_str())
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
        _ => number_in(word).map(usize::from),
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
            _ if may_be_bare && word != "one" && number_in(word).is_some() => (number(word).map(Row::Number), 1),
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
    let (rows, others) = scan(said, true);
    let is_beside = |word: &String| BESIDE_A_ROW.contains(&word.as_str()) || POLITE.contains(&word.as_str());
    (!rows.is_empty() && others.iter().all(is_beside)).then_some(rows)
}

pub(super) fn rows_named(said: &str) -> Vec<Row> {
    scan(said, false).0
}

pub(super) fn corrects(said: &str) -> bool {
    let plain = format!(" {} ", words(said).join(" "));
    let changes = ["change", "correct", "fix"].iter().any(|word| asked(said).starts_with(word));
    !said.trim_end().ends_with('?')
        && (SAYS_IT_IS_WRONG.iter().any(|phrase| plain.contains(&format!(" {phrase} ")))
            || changes && !rows_named(said).is_empty())
}

#[cfg(test)]
mod tests;
