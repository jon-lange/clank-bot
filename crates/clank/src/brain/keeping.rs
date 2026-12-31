use super::{Brain, Reply};
use crate::brain::memory::{is_same, telling_words};
use crate::brain::orders::asks_to_remember;
use crate::brain::topics::{POLITE, asks_to_forget, has_a_word, is_question, negations, simple, told_us};
use crate::speech::quoted;

const NOT_NOTED: &str = "But I haven't noted anything. Say \"remember\" and what I should keep.";
const LONGEST_NOTE: usize = 200;
const AGREES: [&str; 60] = [
    "yes",
    "yeah",
    "yep",
    "yup",
    "sure thing",
    "sure",
    "okay",
    "ok",
    "alright",
    "all right",
    "fine",
    "correct",
    "right",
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
    "please",
    "go ahead",
    "go for it",
    "do it",
    "do that",
    "do so",
    "you bet",
    "i dont mind",
    "would be great",
    "would be nice",
    "would be good",
    "would be lovely",
    "sounds good",
    "sounds great",
    "good idea",
    "great idea",
    "i would like that",
    "i would love that",
    "thats right",
    "thats fine",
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
const BESIDES: [&str; 18] = [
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
const YES: [&str; 4] = ["yes", "yeah", "yep", "yup"];
const BEFORE_IT: [&str; 9] = ["oh", "hey", "clank", "okay", "ok", "right", "alright", "and", "you"];
const REFUSES: [&str; 8] = ["no", "nope", "nah", "not", "dont", "didnt", "never", "forget"];
const HOLDS_BACK: [&str; 11] =
    ["but", "leave", "skip", "cancel", "cant", "cannot", "wont", "shouldnt", "stop", "wait", "rather"];
const REQUESTS: [&str; 29] = [
    "say", "tell", "give", "show", "make", "sing", "play", "read", "find", "ask", "call", "send", "turn", "switch",
    "set", "put", "remind", "explain", "help", "look", "let", "lets", "try", "think", "guess", "describe", "imagine",
    "pretend", "repeat",
];
const IN_AN_ORDER: [&str; 10] =
    ["keep", "mind", "memorize", "write", "store", "save", "make", "sure", "future", "reference"];
const LONGEST_YES: usize = 8;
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
    !only_says(&said.replace('’', "'").replace("'d ", " would "), &AGREES, &BESIDES)
}

pub(super) fn consents(said: &str) -> Option<bool> {
    let kept = simple(said);
    let words: Vec<_> = kept.split_whitespace().collect();
    let has = |wanted: &[&str]| words.iter().any(|word| wanted.contains(word));
    let asks = said.contains('?') && !words.ends_with(&["why", "not"]);
    if !says_more_than_yes(said) && !asks {
        return Some(true);
    }
    let after = words.iter().find(|word| !BEFORE_IT.contains(word) && !YES.contains(word));
    if has(&REFUSES) || after.is_some_and(|word| *word != "but" && HOLDS_BACK.contains(word)) {
        return Some(false);
    }
    let begins = words.iter().find(|word| !BEFORE_IT.contains(word)).is_some_and(|word| YES.contains(word));
    let is_plain = !asks && words.len() <= LONGEST_YES && !has(&HOLDS_BACK) && !has(&REQUESTS);
    (begins && is_plain).then_some(true)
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

pub(super) fn tells_something(said: &str) -> bool {
    let kept = simple(said);
    let words: Vec<_> = kept.split_whitespace().collect();
    let first = words.iter().find(|word| !POLITE.contains(word));
    let points = words.windows(2).any(|pair| {
        ["remember", "forget", "mind", "note", "down", "of"].contains(&pair[0])
            && ["what", "how", "who", "where", "everything", "all"].contains(&pair[1])
    });
    let news = telling_words(said).iter().filter(|word| !IN_AN_ORDER.contains(&word.as_str())).count();
    let tells = has_a_word(said, &["i", "we", "is", "are", "was", "were", "am", "has", "have", "called"]) && news > 0;
    let is_worth_it = tells || news > 2 && has_a_word(said, &["my", "our"]) || news > 0 && asks_to_remember(said);
    let is_short = said.chars().count() <= LONGEST_NOTE;
    is_short && is_worth_it && !points && !is_question(said) && !first.is_some_and(|word| REQUESTS.contains(word))
}

fn only_refuses(said: &str) -> bool {
    let says_no = ["think", "rather", "want", "mind", "need", "thank"];
    consents(said) == Some(false) && telling_words(said).iter().all(|word| says_no.contains(&word.as_str()))
}

fn asks_to_keep(sentence: &str, told: &str) -> bool {
    let words = simple(sentence).split_whitespace().collect::<Vec<_>>().join(" ");
    let asks = ["want me to", "shall i", "should i", "may i", "can i"].iter().find_map(|lead| words.strip_prefix(lead));
    let about_notes = has_a_word(told, &["remember", "note", "notes"]);
    let keeps = |rest: &str| {
        let next = rest.split_whitespace().next();
        next.map_or(about_notes, |word| ["remember", "note"].contains(&word))
    };
    sentence.trim_end().ends_with('?') && asks.is_some_and(keeps)
}

fn denies_keeping(told: &str) -> bool {
    has_a_word(told, &["remember", "note", "notes", "keep"]) && !promises_to_remember(told)
}

impl Reply {
    fn take_back_his_own_question(&mut self, said: &str) -> bool {
        let told = self.text.clone();
        let (own, _): (Vec<_>, Vec<_>) =
            told.split_inclusive(['.', '!', '?']).partition(|sentence| asks_to_keep(sentence, &told));
        for words in [&mut self.text, &mut self.spoken, &mut self.unsaid] {
            let left = words.split_inclusive(['.', '!', '?']).filter(|sentence| !asks_to_keep(sentence, &told));
            *words = left.collect::<String>().trim().into();
        }
        for note in own.iter().filter_map(|question| question.split(['"', '“', '”']).nth(1)) {
            if is_drawn_from(said, note) && !self.facts.iter().any(|fact| is_same(fact, note)) {
                self.facts.push(note.into());
            }
        }
        !own.is_empty()
    }

    pub(super) fn say_what_was_kept(&mut self, said: &str) {
        let has_his_words = self.facts.iter().any(|fact| fact == said.trim()) && !promises_to_remember(&self.text);
        let is_unclear = self.text.is_empty() || denies_keeping(&self.text) || has_his_words;
        if asks_to_remember(said) && !self.facts.is_empty() && is_unclear {
            let notes: Vec<_> = self.facts.iter().map(|fact| quoted(fact)).collect();
            self.say(&format!("I'll remember: {}.", notes.join(" and ")));
        }
    }
}

impl Brain {
    fn already_knows(&self, said: &str) -> bool {
        let told = telling_words(said);
        let denied = negations(said).saturating_sub(usize::from(has_a_word(said, &["forget"])));
        let says_it = |note: &String| told.is_subset(&telling_words(note)) && denied == negations(note);
        self.memory.facts().iter().any(says_it)
    }

    pub(super) fn keep_the_promise(&self, saw_a_photo: bool, waits: bool, said: &str, reply: &mut Reply) {
        let is_an_order = asks_to_remember(said);
        let asked = reply.take_back_his_own_question(said);
        let promised = asked || promises_to_remember(&reply.text);
        let is_for_a_deed = !reply.timers.is_empty() || !is_an_order && !reply.does_nothing_else();
        if !reply.facts.is_empty() {
            if is_an_order && denies_keeping(&reply.text) {
                reply.say_instead("");
            }
            return;
        }
        if is_for_a_deed || waits && !is_an_order || only_refuses(said) {
            return;
        }
        let may_note = !saw_a_photo && tells_something(said);
        let is_clear = is_an_order && !has_a_word(said, &["write"]) && !reply.text.ends_with('?');
        if may_note && (promised || is_clear && !self.already_knows(said)) {
            if denies_keeping(&reply.text) {
                reply.say_instead("");
            }
            reply.facts.push(said.trim().into());
        } else if promised {
            reply.say(NOT_NOTED);
        }
    }
}

#[cfg(test)]
mod tests;
