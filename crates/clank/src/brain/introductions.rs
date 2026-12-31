use super::{Brain, Reply};
use crate::brain::topics::{asks_to_learn_a_face, is_question, names};
use std::time::{Duration, Instant};

const A_NAME_TAKES: Duration = Duration::from_secs(45);
const LONGEST_NAME: usize = 3;
pub(super) const WHAT_NAME: &str = "What name goes with your face?";
const ONLY_WHO_ASKS: &str = "I learn a face only when that person asks me and says their name.";

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Introduction {
    Nameless,
    Named(String),
}

pub(crate) fn name_in(said: &str, alone: bool) -> Option<String> {
    let all: Vec<&str> = said.split_whitespace().collect();
    let kept = |word: &str| word.trim_matches(|letter: char| !letter.is_alphanumeric()).replace('’', "'");
    let words: Vec<String> = all.iter().map(|word| kept(word)).collect();
    let low: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
    let ends = |at: usize| all[at].ends_with([',', '.', '!', '?', ';']);
    let before: [&[&str]; 9] = [
        &["my", "name", "is"],
        &["my", "name's"],
        &["i", "am"],
        &["i'm"],
        &["it's"],
        &["it", "is"],
        &["this", "is"],
        &["call", "me"],
        &["as"],
    ];
    let from = |start: usize, may_be_another: bool| {
        let mut name = Vec::new();
        for at in start..words.len().min(start + LONGEST_NAME) {
            if !words[at].starts_with(char::is_uppercase) || NOT_NAMES.contains(&low[at].as_str()) {
                break;
            }
            if words[at].ends_with("'s") {
                return None;
            }
            name.push(words[at].clone());
            if ends(at) {
                break;
            }
        }
        let next = low.get(start + name.len()).map_or("", String::as_str);
        let is_described = may_be_another && ["my", "our", "his", "her", "a", "an", "the"].contains(&next);
        (!name.is_empty() && !is_described).then(|| name.join(" "))
    };
    let after = |lead: &[&str]| {
        let starts = low.windows(lead.len()).enumerate().filter(|(_, words)| *words == lead);
        let may_be_another = ["this", "it", "it's"].contains(&lead[0]);
        starts.map(|(at, _)| at + lead.len()).find_map(|start| from(start, may_be_another))
    };
    let named = before.iter().find_map(|lead| after(lead));
    let short = alone && words.len() <= LONGEST_NAME;
    named.or_else(|| short.then(|| (0..words.len()).find_map(|start| from(start, false))).flatten())
}

const NOT_NAMES: [&str; 28] = [
    "i", "i'm", "clank", "hey", "yes", "yeah", "no", "nope", "okay", "ok", "well", "it's", "it", "my", "the", "a",
    "this", "that", "what", "why", "who", "how", "never", "nothing", "stop", "you", "oh", "sorry",
];

impl Brain {
    pub(super) fn introduction(&self, said: &str) -> Option<Introduction> {
        if self.with_stranger {
            return None;
        }
        let waiting = self.wants_a_name.is_some_and(|since| since.elapsed() < A_NAME_TAKES);
        match (asks_to_learn_a_face(said), waiting) {
            (true, _) => Some(name_in(said, false).map_or(Introduction::Nameless, Introduction::Named)),
            (false, true) => name_in(said, true).map(Introduction::Named),
            (false, false) => None,
        }
    }

    pub(super) fn introduced(&mut self, said: &str) -> Option<Reply> {
        let introduction = self.introduction(said);
        self.wants_a_name = None;
        let mut reply = Reply::default();
        match introduction? {
            Introduction::Nameless => {
                self.wants_a_name = Some(Instant::now());
                reply.say(WHAT_NAME);
            }
            Introduction::Named(name) => {
                reply.say(&format!("Look at me for a few seconds, {name}."));
                reply.meets = Some(name);
            }
        }
        Some(reply)
    }

    pub(super) fn meet_only_who_gave_a_name(&mut self, said: &str, reply: &mut Reply) {
        if reply.meets.take_if(|name| !names(said, name)).is_some() {
            self.wants_a_name = Some(Instant::now());
            reply.say(WHAT_NAME);
        }
        let introduced = name_in(said, false);
        let is_meant = |name: &String| introduced.as_ref().is_some_and(|found| names(found, name));
        if reply.meets.take_if(|name| !is_meant(name)).is_none() {
            return;
        }
        reply.say_instead("");
        if is_question(said) || !reply.text.is_empty() {
            reply.say(ONLY_WHO_ASKS);
        }
        if !is_question(said) && reply.facts.is_empty() {
            reply.guess(said);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brain::promises::NOTHING_FORGOTTEN;
    use crate::brain::tests::{brain, no_photo};
    use crate::lock;

    #[test]
    fn a_name_is_found_only_where_someone_says_it() {
        for (said, name) in [
            ("John, my name is John.", "John"),
            ("Remember my face, I'm Sam.", "Sam"),
            ("This is Alex. Remember this face as Alex.", "Alex"),
            ("Memorize my face, my name's Mary Ann.", "Mary Ann"),
            ("It’s Jon.", "Jon"),
        ] {
            assert_eq!(name_in(said, false).as_deref(), Some(name), "{said}");
        }
        for said in ["Can you memorize my face?", "Hey Clank, remember my face.", "I'm sitting here.", "It's me.", ""] {
            assert_eq!(name_in(said, false), None, "{said}");
        }
        assert_eq!(name_in("Jon.", true).as_deref(), Some("Jon"));
        assert_eq!(name_in("Oh, Jon.", true).as_deref(), Some("Jon"));
        for said in ["Never mind.", "Yes.", "What time is it in Rome?"] {
            assert_eq!(name_in(said, true), None, "{said}");
        }
    }

    #[test]
    fn he_asks_for_a_name_and_waits_for_it_before_he_learns_a_face() {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, calls) = brain(&folder, &["[happy] Fine."]);
        let asked = clank.answer("Can you memorize my face?", no_photo).unwrap();
        assert_eq!((asked.text.as_str(), asked.meets), (WHAT_NAME, None));
        let told = clank.answer("It's John.", no_photo).unwrap();
        assert_eq!(told.meets.as_deref(), Some("John"));
        assert!(lock(&calls).is_empty(), "the AI had to guess");
        assert_eq!(clank.answer("It's John again on the phone.", no_photo).unwrap().meets, None);
    }

    #[test]
    fn a_name_nobody_said_is_never_learned() {
        let folder = tempfile::tempdir().unwrap();
        let raw = "[curious] What is your name? [meet: their name]";
        let (mut clank, _) = brain(&folder, &[raw]);
        let reply = clank.answer("you should know me by now", no_photo).unwrap();
        assert!(reply.meets.is_none() && reply.text.ends_with(WHAT_NAME));
        assert!(!clank.memory.turns()[1].content.contains("[meet"));
    }

    #[test]
    fn he_never_claims_to_have_cleared_what_he_kept() {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, &["[neutral] Clearing my notes. [forget: all]"]);
        let reply = clank.answer("No memories.", no_photo).unwrap();
        assert!(reply.forgets.is_none() && reply.text.ends_with(NOTHING_FORGOTTEN), "{}", reply.text);
    }
}
