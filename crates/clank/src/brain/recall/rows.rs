use super::matching::{asked, words};
use crate::brain::memory::Note;
use crate::brain::topics::{POLITE, number_in};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Row {
    Number(usize),
    Last,
    ThatOne,
}

impl Row {
    pub(super) fn of(self, notes: &[Note]) -> Option<&Note> {
        match self {
            Self::Number(number) => notes.get(number.checked_sub(1)?),
            Self::Last => notes.last(),
            Self::ThatOne => None,
        }
    }
}

const SAYS_ONLY_THAT: [&str; 27] = [
    "no", "nope", "that", "thats", "this", "it", "its", "one", "ones", "note", "is", "now", "got", "you", "youve",
    "have", "sorry", "clank", "hey", "oh", "okay", "ok", "wait", "actually", "well", "but", "hmm",
];
const ORDINALS: [&str; 6] = ["first", "second", "third", "fourth", "fifth", "sixth"];
const BESIDE_A_ROW: [&str; 45] = [
    "um", "uh", "is", "its", "thats", "isnt", "wrong", "right", "not", "mean", "meant", "sorry", "oh", "wait", "row",
    "but", "no", "forget", "delete", "erase", "remove", "the", "a", "want", "to", "i", "id", "like", "lets", "also",
    "yes", "from", "your", "my", "list", "and", "about", "please", "clank", "one", "note", "notes", "do", "number",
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

const AROUND_A_ROW: [&str; 34] = [
    "yes", "yeah", "yep", "sure", "right", "but", "is", "no", "not", "sorry", "oh", "i", "im", "meant", "mean", "said",
    "talking", "about", "the", "a", "and", "actually", "wait", "what", "please", "hey", "clank", "okay", "ok", "well",
    "um", "uh", "its", "one",
];
const AROUND_READING: [&str; 27] = [
    "read", "me", "us", "out", "aloud", "loud", "again", "the", "what", "whats", "is", "was", "does", "do", "say",
    "says", "about", "on", "in", "of", "for", "your", "my", "list", "can", "you", "please",
];
const PRAISE: [&str; 15] = [
    "right", "correct", "true", "fine", "good", "nice", "great", "okay", "ok", "funny", "perfect", "still", "favorite",
    "gone", "done",
];

fn number(word: &str) -> Option<usize> {
    match word {
        "to" | "too" => Some(2),
        "for" => Some(4),
        _ => word.parse().ok().or_else(|| number_in(word).map(usize::from)),
    }
}

fn is_a_small_word(word: &str) -> bool {
    ["to", "too", "for"].contains(&word)
}

fn ordinal(word: &str) -> Option<usize> {
    let place = ORDINALS.iter().position(|one| *one == word).map(|at| at + 1);
    let digits = ["st", "nd", "rd", "th"].iter().find_map(|end| word.strip_suffix(end)?.parse().ok());
    place.or(digits).or((word == "top").then_some(1))
}

fn scan(said: &str, may_be_bare: bool) -> (Vec<Row>, Vec<String>) {
    let words = words(said);
    let (mut rows, mut others, mut at) = (Vec::new(), Vec::new(), 0);
    let mut is_not_meant = false;
    while let Some(word) = words.get(at).map(String::as_str) {
        let next = words.get(at + 1).map(String::as_str);
        let goes_on =
            ["one", "note", "is", "isnt", "and", "should", "needs", "please", "clank", "say", "says", "again"];
        let is_named = next.map_or(may_be_bare, |next| goes_on.contains(&next));
        let skips = 1 + usize::from(next.is_some_and(|next| ["one", "note"].contains(&next)));
        let named = match word {
            "number" => next.and_then(number),
            "note" | "nr" | "row" => next.filter(|next| !is_a_small_word(next)).and_then(number),
            "no" => next.and_then(|next| next.parse().ok()),
            _ => None,
        };
        let (row, step) = match word {
            _ if named.is_some() => (named.map(Row::Number), 2),
            "last" | "bottom" if is_named => (Some(Row::Last), skips),
            "this" | "that" | "it" if may_be_bare => (Some(Row::ThatOne), skips),
            _ if is_named && ordinal(word).is_some() => (ordinal(word).map(Row::Number), skips),
            "one" if may_be_bare && next.is_none_or(|next| next == "and") && rows.is_empty() => {
                (Some(Row::Number(1)), 1)
            }
            _ if may_be_bare && word != "one" && number(word).is_some_and(|_| !is_a_small_word(word)) => {
                (number(word).map(Row::Number), 1)
            }
            _ => (None, 1),
        };
        match row {
            Some(_) if is_not_meant => {}
            Some(row) => rows.push(row),
            None => others.push(word.to_owned()),
        }
        is_not_meant = word == "not" || is_not_meant && word == "the";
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

pub(super) fn only_a_row(said: &str) -> Option<Vec<Row>> {
    let (mut rows, others) = scan(said, true);
    rows.retain(|row| *row != Row::ThatOne);
    let is_around = others.iter().all(|word| AROUND_A_ROW.contains(&word.as_str()));
    (is_around && rows.len() == 1).then_some(rows)
}

pub(super) fn reads(said: &str) -> Option<Vec<Row>> {
    let asked = asked(said);
    let first = asked.split(' ').next().unwrap_or_default();
    let (rows, others) = scan(&asked, first == "read");
    let is_around = others.iter().all(|word| AROUND_READING.contains(&word.as_str()));
    (is_around && !rows.is_empty() && ["read", "what", "whats"].contains(&first)).then_some(rows)
}

pub(super) fn mentions(said: &str) -> Option<Vec<Row>> {
    let mut rows = scan(said, false).0;
    rows.retain(|row| *row != Row::ThatOne);
    (!rows.is_empty()).then_some(rows)
}

pub(super) fn may_mean_a_row(said: &str, how_many: usize) -> bool {
    scan(said, true).0.iter().any(|row| match row {
        Row::Number(number) => (1..=how_many).contains(number),
        Row::Last => true,
        Row::ThatOne => false,
    })
}

pub(super) fn with_the_row_named(said: &str, name: &str) -> String {
    let Some(rows) = corrects(said).filter(|rows| !rows.is_empty()) else { return said.into() };
    let parts: Vec<_> = said.split_whitespace().collect();
    let sizes = |from: usize| (1..=4.min(parts.len() - from)).rev().map(move |size| from..from + size);
    let is_the_row = |part: &str| {
        let (found, others) = scan(part, true);
        found == rows[..1] && others.iter().all(|word| word == "the")
    };
    let Some(at) = (0..parts.len()).flat_map(sizes).find(|at| is_the_row(&parts[at.clone()].join(" "))) else {
        return said.into();
    };
    let part = parts[at.clone()].join(" ");
    let end = &part[part.trim_end_matches(|letter: char| !letter.is_alphanumeric()).len()..];
    let named = format!("{name}{end}");
    [&parts[..at.start], &[named.as_str()], &parts[at.end..]].concat().join(" ")
}

fn row_at_the_start(said: &str) -> Option<(Vec<Row>, Vec<String>)> {
    let all = words(said);
    let starts = ["no", "sorry", "actually", "so", "the"];
    let is_lead = |word: &&String| POLITE.contains(&word.as_str()) || starts.contains(&word.as_str());
    let said = &all[all.iter().take_while(is_lead).count()..];
    (1..=said.len().min(3)).rev().find_map(|end| {
        let (rows, others) = scan(&said[..end].join(" "), true);
        let is_bare = end == 1 && number(&said[0]).is_some();
        let is_a_row = !is_bare && others.is_empty() && matches!(rows[..], [Row::Number(_) | Row::Last]);
        is_a_row.then(|| (rows, said[end..].to_vec()))
    })
}

fn says_what_it_is(said: &str) -> Option<Vec<Row>> {
    let (rows, rest) = row_at_the_start(said)?;
    let rest: Vec<_> = rest.iter().map(String::as_str).collect();
    let is_now = matches!(rest[..], ["is", _, .., "now"]);
    let is_new = is_now || matches!(rest[..], ["its" | "isnt", _, ..] | ["it" | "is", "is" | "not", _, ..]);
    (is_new && !rest.iter().any(|word| PRAISE.contains(word))).then_some(rows)
}

fn corrected_besides(first: Row, said: &str) -> Option<Row> {
    let mut parts = said.split([',', '.', ';', ':']).flat_map(|part| part.split(" and "));
    parts.find_map(|part| {
        let (rows, rest) = row_at_the_start(part)?;
        let rest: Vec<_> = rest.iter().map(String::as_str).collect();
        let is_corrected = matches!(rest[..], ["is" | "its" | "should" | "needs", _, ..]);
        let is_another = is_corrected && rows != [first] && !rest.iter().any(|word| PRAISE.contains(word));
        rows.first().copied().filter(|_| is_another)
    })
}

pub(super) fn corrects(said: &str) -> Option<Vec<Row>> {
    let mut rows = one_correction(said)?;
    if let [first] = rows[..] {
        rows.extend(corrected_besides(first, said));
    }
    Some(rows)
}

pub(super) fn says_only_that_it_is_wrong(said: &str) -> bool {
    let said = words(said).join(" ");
    SAYS_IT_IS_WRONG.iter().any(|phrase| said.ends_with(phrase))
}

fn one_correction(said: &str) -> Option<Vec<Row>> {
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
        let named = plain.split_once(" to ").map(|(which, _)| scan(which, false).0).filter(|rows| !rows.is_empty());
        let rows = named.unwrap_or_else(all);
        return Some(rows).filter(|rows| changes && !rows.is_empty()).or_else(|| says_what_it_is(said));
    };
    let first = scan(&plain[..to], false).0;
    let before = plain[..from].trim_end().trim_end_matches(" is");
    let rows = if first.is_empty() { only_a_row(before).unwrap_or_else(all) } else { first };
    let is_about_that = plain[..from].split_whitespace().all(|word| SAYS_ONLY_THAT.contains(&word));
    (is_about_that || !rows.is_empty()).then_some(rows)
}

#[cfg(test)]
mod tests;
