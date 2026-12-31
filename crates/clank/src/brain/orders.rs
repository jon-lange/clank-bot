use crate::brain::topics::{POLITE, asks_for_a_timer, asks_to_watch, has_a_word, number_in, simple};

const ORDERS: [&str; 30] = [
    "remember",
    "memorize",
    "memorise",
    "note",
    "make a note",
    "take a note",
    "keep a note",
    "add a note",
    "take note",
    "write down",
    "put down that",
    "write this down",
    "write that down",
    "write it down",
    "keep in mind",
    "keep this in mind",
    "keep that in mind",
    "keep it in mind",
    "dont forget",
    "not forget",
    "not to forget",
    "mind remembering",
    "never forget",
    "make sure you remember",
    "make sure to remember",
    "store this",
    "store that",
    "save this",
    "save that",
    "for future reference",
];
const RECALLS: [&str; 11] = [
    "remember when ",
    "remember the time ",
    "remember the day ",
    "remember the night ",
    "remember the year ",
    "remember nothing ",
    "remember that time ",
    "remember i told ",
    "remember i said ",
    "remember you told ",
    "remember you said ",
];
const TELLS_HIM: [&str; 34] = [
    "i",
    "im",
    "id",
    "we",
    "want",
    "wanted",
    "need",
    "would",
    "like",
    "love",
    "ask",
    "asking",
    "telling",
    "expect",
    "trust",
    "its",
    "it",
    "is",
    "be",
    "important",
    "good",
    "great",
    "nice",
    "best",
    "for",
    "just",
    "also",
    "really",
    "still",
    "now",
    "clank",
    "hey",
    "you",
    "to",
];
const TELLS_A_STORY: [&str; 32] = [
    "i",
    "im",
    "ive",
    "id",
    "ill",
    "we",
    "were",
    "weve",
    "he",
    "hes",
    "she",
    "shes",
    "they",
    "theyre",
    "my",
    "our",
    "his",
    "her",
    "their",
    "it",
    "its",
    "the",
    "a",
    "people",
    "everyone",
    "everybody",
    "nobody",
    "if",
    "when",
    "whenever",
    "sometimes",
    "every",
];

fn is_an_order(words: &[&str], is_asked: bool) -> bool {
    let leads = ["do", "yes", "yeah", "also", "always", "but", "to", "try", "must", "should", "have", "need", "lets"];
    let told = words.windows(2).position(|pair| pair == ["you", "to"]).map_or(0, |at| at + 2);
    let (before, order) = words.split_at(told);
    let asks = words.windows(2).any(|pair| pair == ["do", "you"]);
    let order = order.iter().skip_while(|word| POLITE.contains(word) || leads.contains(word));
    let order = format!("{} ", order.copied().collect::<Vec<_>>().join(" "));
    let is_one = ORDERS.iter().any(|start| order.starts_with(&format!("{start} ")));
    let is_clear = !is_asked || !order.starts_with("remember ") || order.starts_with("remember that ");
    let before = before.rsplit(|word| ["and", "then", "so", "but", "please"].contains(word)).next().unwrap_or_default();
    is_one && is_clear && before.iter().all(|word| TELLS_HIM.contains(word)) && !asks
}

fn points_back(part: &str) -> bool {
    let ends = [" and remember that", " and dont forget that", " and dont forget it"];
    let before = ends.iter().find_map(|end| part.trim_end().strip_suffix(end));
    before.is_some_and(|before| {
        !has_a_word(before, &["not", "no", "never", "dont", "neednt", "shouldnt", "wouldnt", "cant"])
    })
}

pub fn asks_to_remember(said: &str) -> bool {
    said.split_inclusive(['.', '!', '?']).any(|sentence| {
        let is_asked = sentence.ends_with('?');
        let whole = simple(sentence);
        let recalls = RECALLS.iter().any(|words| whole.contains(words));
        let asks_you = ["can you", "could you", "will you", "would you"].iter().any(|ask| whole.contains(ask));
        let mut parts = sentence.split([',', ';', ':']).map(simple);
        let (mut is_quoted, mut is_a_story) = (false, false);
        let is_told = parts.any(|part| {
            let words: Vec<_> = part.split_whitespace().collect();
            let goes_on = is_a_story && words.first() == Some(&"then");
            let first = words.iter().find(|word| !["and", "but", "so", "well", "then"].contains(word));
            is_a_story |= first.is_some_and(|word| TELLS_A_STORY.contains(word));
            is_a_story |= words.iter().any(|word| ["i", "we", "he", "she", "they"].contains(word));
            let joins = if is_a_story { &["so", "please"][..] } else { &["and", "then", "so", "please"] };
            let mut clauses = words.split(|word| joins.contains(word));
            let is_told = points_back(&part) || !goes_on && clauses.any(|words| is_an_order(words, is_asked));
            let is_told = is_told && !is_quoted;
            is_quoted |= has_a_word(&part, &["said", "says", "told", "reads", "say", "tell", "goes"]);
            is_told
        });
        is_told && !recalls && (!is_asked || asks_you)
    })
}

fn asks_what_this_is(said: &str) -> bool {
    let kept = simple(said);
    let asks_why = kept.starts_with("why") || kept.starts_with("how");
    !asks_why && ["is this", "are these", "whats this", "whos this"].iter().any(|words| kept.contains(words))
}

fn is_a_short_order(said: &str) -> bool {
    let orders = [
        "be quiet",
        "speak up",
        "talk softer",
        "talk a bit softer",
        "speak softer",
        "speak a bit softer",
        "go to bed",
        "power down",
        "fewer jokes",
        "less jokes",
        "more jokes",
    ];
    let said = said.to_lowercase();
    let words = said.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty());
    let order = words.skip_while(|word| POLITE.contains(word)).collect::<Vec<_>>().join(" ");
    let is_a_timer = [" minute for ", " minutes for ", " hour for ", " hours for "].iter().any(|length| {
        order.split_once(length).is_some_and(|(number, _)| number.split(' ').all(|word| number_in(word).is_some()))
    });
    is_a_timer || orders.iter().any(|one| order.starts_with(one))
}

pub fn asks_to_act(said: &str) -> bool {
    let deeds = [
        "cancel",
        "volume",
        "louder",
        "quieter",
        "humor",
        "funny",
        "funnier",
        "honesty",
        "honest",
        "forget",
        "photo",
        "picture",
        "see",
        "seeing",
        "desk",
        "holding",
        "wearing",
        "sleep",
        "goodnight",
        "weather",
        "rain",
        "switch",
        "call",
        "chatgpt",
        "claude",
        "grok",
    ];
    let kept = simple(said);
    has_a_word(said, &deeds)
        || asks_for_a_timer(said)
        || asks_to_watch(said)
        || asks_to_remember(said)
        || asks_what_this_is(said)
        || is_a_short_order(said)
        || ["good night", "tell me when", "let me know when", "an eye on", "i live in", "shut yourself"]
            .iter()
            .any(|words| kept.contains(words))
}
