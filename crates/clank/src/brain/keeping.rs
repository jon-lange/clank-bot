use super::{Brain, Reply};
use crate::brain::asking::is_a_verb;
use crate::brain::memory::{is_same, telling_words};
use crate::brain::orders::asks_to_remember;
use crate::brain::topics::{POLITE, asks_to_forget, has_a_word, is_question, negations, simple, told_us};
use crate::speech::{bare, open_styles, plain, quoted};

pub(super) const NOT_NOTED: &str = "But I haven't noted anything. Say \"remember\" and what I should keep.";
pub(super) const SAME_AS_BEFORE: &str = "Tell me what is right, or say \"forget it\", and the note can go.";
const LONGEST_NOTE: usize = 200;
const AGREES: [&str; 63] = [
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
    "would be handy",
    "would be useful",
    "i would appreciate that",
    "sounds good",
    "sounds great",
    "good idea",
    "great idea",
    "i would like that",
    "i would love that",
    "that works",
    "if you like",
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
const BESIDES: [&str; 27] = [
    "thanks",
    "thank you",
    "you can",
    "you should",
    "you may",
    "i want that",
    "i think",
    "im sure",
    "by me",
    "for me",
    "thats",
    "a",
    "uh",
    "um",
    "actually",
    "well",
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
const ABOUT_NOTES: [&str; 4] = ["remember", "forget", "note", "notes"];
const PROMISES: [&str; 22] = [
    "consider it noted",
    "consider it remembered",
    "i shall not forget",
    "ill not forget",
    "duly noted",
    "i shall remember",
    "im going to remember",
    "ill never forget that",
    "ill never forget it",
    "ill make a mental note",
    "committed to memory",
    "ill store that",
    "ive saved that",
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

const LEADS_TO_A_PROMISE: [&str; 6] = ["ill", "im", "ive", "shall", "adding", "making"];
const KEEPING: [&str; 10] =
    ["remember", "remembering", "forget", "forgetting", "note", "notes", "noting", "memory", "memorize", "memorizing"];
const KEEPING_THAT: [&str; 8] = ["file", "save", "store", "jot", "write", "log", "saving", "storing"];
const POINTS_AT_IT: [&str; 3] = ["that", "this", "it"];
const KEPT: [&str; 6] = ["saved", "stored", "filed", "filed away", "remembered", "memorized"];
const SPEAKS_FOR_THEM: [&str; 8] = ["i", "im", "ive", "id", "my", "we", "weve", "our"];
const POINTS_BACK: [&str; 12] =
    ["i", "we", "you", "he", "she", "they", "that", "which", "where", "when", "who", "what"];
const FARTHEST_VERB: usize = 3;
const NOT_THE_END: [&str; 5] = ["dr", "mr", "mrs", "ms", "st"];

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

fn is_only_a_yes(said: &str) -> bool {
    only_says(&said.replace('’', "'").replace("'d ", " would "), &AGREES, &BESIDES)
}

pub(super) fn consents(said: &str) -> Option<bool> {
    let kept = simple(said);
    let words: Vec<_> = kept.split_whitespace().collect();
    let has = |wanted: &[&str]| words.iter().any(|word| wanted.contains(word));
    let asks = said.contains('?') && !words.ends_with(&["why", "not"]);
    if is_only_a_yes(said) && !asks {
        return Some(true);
    }
    let after = words.iter().find(|word| !BEFORE_IT.contains(word) && !YES.contains(word));
    if has(&REFUSES) || after.is_some_and(|word| *word != "but" && HOLDS_BACK.contains(word)) {
        return Some(false);
    }
    None
}

fn as_promised(told: &str) -> String {
    let words = format!(" {} ", simple(told).split_whitespace().collect::<Vec<_>>().join(" "));
    let words = words.replace(" i will not ", " i wont ").replace(" i will ", " ill ").replace(" i have ", " ive ");
    words.replace(" certainly ", " ").replace(" definitely ", " ").replace(" written that down ", " noted ")
}

pub(super) fn sounds_like_a_promise(told: &str) -> bool {
    let words = as_promised(&told.replace(['\n', '-'], " ")).replace(" let me ", " ill ");
    let is_noted = ["noted", "mental note"].iter().any(|one| words.contains(&format!(" {one} ")));
    let is_short = KEPT.contains(&words.trim());
    let points = |lead: &str| POINTS_AT_IT.iter().any(|it| words.contains(&format!(" {lead} {it} ")));
    let offers = points("i can remember") || points("ill hold on to");
    let mut after = words.split_whitespace().skip_while(|word| !LEADS_TO_A_PROMISE.contains(word)).peekable();
    let mut keeps = false;
    while let Some(word) = after.next() {
        let points = after.peek().is_some_and(|next| POINTS_AT_IT.contains(next));
        keeps |= KEEPING.contains(&word) || KEEPING_THAT.contains(&word) && points;
    }
    is_noted || is_short || offers || keeps || promises_to_remember(told)
}

pub(super) fn promises_to_remember(told: &str) -> bool {
    let is_noted = |part: &str| simple(part).trim() == "noted";
    let told = told.replace(['\n', '-'], " ");
    let words = as_promised(&told);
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
    let is_a_request = is_question(said) || first.is_some_and(|word| REQUESTS.contains(word));
    is_short && is_worth_it && !points && (!is_a_request || asks_to_remember(said))
}

pub(super) fn orders_something_else(said: &str) -> bool {
    let kept = simple(said);
    let order: Vec<_> = kept.split_whitespace().skip_while(|word| POLITE.contains(word)).take(2).collect();
    matches!(order[..], [order, "me" | "us" | "a" | "an" | "the"] if REQUESTS.contains(&order))
}

pub(super) fn only_refuses(said: &str) -> bool {
    let says_no = ["think", "rather", "want", "mind", "need", "thank"];
    let adds_nothing = telling_words(said).iter().all(|word| says_no.contains(&word.as_str()));
    consents(said) == Some(false) && (adds_nothing || !tells_something(said))
}

fn asks_to_keep(sentence: &str, told: &str) -> bool {
    let words = simple(sentence).split_whitespace().collect::<Vec<_>>().join(" ");
    let leads = ["do you want me to", "would you like me to", "want me to", "shall i", "should i", "may i", "can i"];
    let asks = leads.iter().find_map(|lead| words.strip_prefix(lead));
    let about_notes = has_a_word(told, &["remember", "note", "notes"]);
    let keeps = |rest: &str| {
        let next = rest.split_whitespace().next();
        next.map_or(about_notes, |word| ["remember", "note"].contains(&word))
    };
    sentence.trim_end().ends_with('?') && asks.is_some_and(keeps)
}

fn denies_keeping(told: &str) -> bool {
    let speaks_of_it = has_a_word(told, &["remember", "note", "notes", "keep", "store", "save"]);
    speaks_of_it && (!promises_to_remember(told) || negations(told) > 0)
}

fn sentences(told: &str) -> Vec<&str> {
    let (mut found, mut start, mut is_quoted) = (Vec::new(), 0, false);
    for (at, letter) in told.char_indices() {
        is_quoted = match letter {
            '"' => !is_quoted,
            '“' | '”' => letter == '“',
            _ => is_quoted,
        };
        let (before, after) = (&told[start..at], &told[at + letter.len_utf8()..]);
        let goes_on = letter == '.'
            && (after.starts_with(char::is_alphanumeric)
                || before.split_whitespace().last().is_some_and(|word| NOT_THE_END.contains(&bare(word).as_str())));
        if !is_quoted && ['.', '!', '?'].contains(&letter) && !goes_on {
            found.push(&told[start..=at]);
            start = at + 1;
        }
    }
    found.extend(told.get(start..).filter(|rest| !rest.is_empty()));
    found
}

fn without_sentences(told: &str, goes: impl Fn(&str) -> bool) -> String {
    let kept = sentences(told)
        .into_iter()
        .map(|sentence| if goes(&plain(sentence)) { format!(" {}", open_styles(sentence)) } else { sentence.into() });
    kept.collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_a_statement(told: &str) -> bool {
    let words: Vec<_> = told.split_whitespace().map(bare).collect();
    let says = |word: &String, wanted: &[&str]| wanted.contains(&word.as_str());
    let orders_more = told.split_whitespace().zip(&words).zip(words.iter().skip(1)).any(|((raw, word), next)| {
        (raw.ends_with(',') || says(word, &["and", "then", "also", "please"])) && says(next, &REQUESTS)
    });
    if orders_more || asks_to_forget(told) {
        return false;
    }
    if words.first().is_some_and(|word| says(word, &SPEAKS_FOR_THEM)) {
        return tells_something(told);
    }
    let verb = words.iter().skip(1).take(FARTHEST_VERB).position(|word| is_a_verb(word));
    verb.is_some_and(|at| !words[..=at].iter().any(|word| says(word, &POINTS_BACK)))
}

fn told_plainly(said: &str) -> Option<&str> {
    let said = said.trim();
    let is_one = !said.contains('?') && !said.ends_with("...") && !said.ends_with('…') && sentences(said).len() == 1;
    let first = |rest: &str| rest.split_whitespace().next().map(bare).unwrap_or_default();
    let mut rest = said;
    while POLITE.contains(&first(rest).as_str()) {
        rest = rest.split_once(char::is_whitespace)?.1.trim_start();
    }
    let told = rest.split_once(char::is_whitespace).filter(|_| first(rest) == "remember")?.1.trim_start();
    let told = told.strip_prefix("that ").unwrap_or(told).trim_end_matches(['.', '!']);
    let says_he_knows = simple(said).trim_start().starts_with("you remember ");
    (is_one && !says_he_knows && asks_to_remember(said) && is_a_statement(told)).then_some(told)
}

fn promised_fact(told: &str) -> Option<String> {
    let promises = ["I'll remember ", "I will remember ", "I won't forget "];
    let told = told.replace('’', "'");
    let after =
        sentences(&told).into_iter().find_map(|one| promises.iter().find_map(|promise| one.split_once(promise)));
    let fact = after?.1.trim_end_matches(['.', '!', '?']);
    Some(fact.strip_prefix("that ").unwrap_or(fact).trim().into())
}

fn asks_about_his_notes(said: &str) -> bool {
    let mut parts = said.split_inclusive([',', '.', '!', '?']);
    let is_asked = said.trim_end().ends_with('?') && !asks_to_remember(said);
    is_asked && has_a_word(said, &ABOUT_NOTES) && !parts.any(tells_something)
}

impl Reply {
    pub(super) fn guess(&mut self, fact: &str) {
        self.facts.push(fact.trim().into());
        self.unsure.push(fact.trim().into());
    }

    fn take_back_his_own_question(&mut self, said: &str) -> bool {
        let told = self.text.clone();
        let (own, _): (Vec<_>, Vec<_>) =
            sentences(&told).into_iter().partition(|sentence| asks_to_keep(sentence, &told));
        for words in [&mut self.text, &mut self.spoken, &mut self.unsaid] {
            *words = without_sentences(words, |sentence| asks_to_keep(sentence, &told));
        }
        for note in own.iter().filter_map(|question| question.split(['"', '“', '”']).nth(1)) {
            if is_drawn_from(said, note) && !self.facts.iter().any(|fact| is_same(fact, note)) {
                self.guess(note);
            }
        }
        !own.is_empty()
    }

    fn note_down(&mut self, said: &str) {
        match told_plainly(said) {
            Some(note) => self.facts.push(note.into()),
            None => self.guess(said),
        }
    }

    pub(super) fn leave_out_promises_about(&mut self, asked: &[String]) {
        if asked.is_empty() {
            return;
        }
        let (asked, kept) = (telling_words(&asked.join(" ")), telling_words(&self.facts.join(" ")));
        let goes = |sentence: &str| {
            let told = telling_words(sentence);
            let is_about_it = kept.is_empty() || !told.is_disjoint(&asked) && told.is_disjoint(&kept);
            is_about_it && sounds_like_a_promise(sentence)
        };
        for words in [&mut self.text, &mut self.spoken, &mut self.unsaid] {
            *words = without_sentences(words, goes);
        }
    }

    pub(super) fn say_what_was_kept(&mut self, said: &str) {
        let is_unclear = !promises_to_remember(&self.text) || denies_keeping(&self.text);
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

    fn keep_the_correction(&self, said: &str, reply: &mut Reply) {
        reply.take_back_his_own_question(said);
        let told = reply.facts.len();
        reply.facts.retain(|fact| !self.corrects_nothing(said, fact));
        self.aim_at_the_corrected_note(reply);
        if reply.facts.len() < told && reply.facts.is_empty() {
            reply.say(SAME_AS_BEFORE);
        } else if reply.facts.is_empty() && promises_to_remember(&reply.text) {
            reply.say(NOT_NOTED);
        }
    }

    pub(super) fn keep_the_promise(&self, saw_a_photo: bool, waiting: &[String], said: &str, reply: &mut Reply) {
        if self.corrects_a_note() {
            return self.keep_the_correction(said, reply);
        }
        if asks_about_his_notes(said) {
            reply.facts.clear();
        }
        let is_an_order = asks_to_remember(said);
        let asked = reply.take_back_his_own_question(said);
        let promised = asked || promises_to_remember(&reply.text);
        let may_note = !saw_a_photo && tells_something(said);
        if !reply.facts.is_empty() {
            let told = telling_words(said);
            if may_note && reply.facts.iter().all(|fact| told.is_disjoint(&telling_words(fact))) {
                reply.facts.clear();
                reply.note_down(said);
            }
            if is_an_order && denies_keeping(&reply.text) {
                reply.say_instead("");
            }
            return;
        }
        let is_for_a_deed = !reply.timers.is_empty() || !is_an_order && !reply.does_nothing_else();
        if is_for_a_deed || only_refuses(said) {
            return;
        }
        if !waiting.is_empty() && !is_an_order {
            let known = telling_words(&waiting.join(" "));
            let is_news = |fact: &String| is_drawn_from(said, fact) && !telling_words(fact).is_subset(&known);
            if let Some(fact) = promised_fact(&reply.text).filter(is_news) {
                reply.guess(&fact);
            }
            return;
        }
        let is_clear = is_an_order && !has_a_word(said, &["write"]) && !reply.text.ends_with('?');
        let is_clear = is_clear || told_plainly(said).is_some();
        if may_note && (promised || is_clear && !self.already_knows(said)) {
            if denies_keeping(&reply.text) {
                reply.say_instead("");
            }
            reply.note_down(said);
        } else if promised {
            reply.say(NOT_NOTED);
        }
    }
}

#[cfg(test)]
mod tests;
