use crate::brain::topics::{POLITE, asks_for_a_timer, asks_to_watch, has_a_word, number_in, simple};

const ORDERS: [&str; 25] = [
    "remember",
    "memorize",
    "memorise",
    "note",
    "make a note",
    "take a note",
    "take note",
    "write down",
    "write this down",
    "write that down",
    "write it down",
    "keep in mind",
    "keep this in mind",
    "keep that in mind",
    "keep it in mind",
    "dont forget",
    "not forget",
    "never forget",
    "make sure you remember",
    "make sure to remember",
    "store this",
    "store that",
    "save this",
    "save that",
    "for future reference",
];
const NO_ORDER_AFTER: [&str; 18] = [
    "i", "you", "we", "they", "he", "she", "can", "could", "will", "would", "do", "did", "to", "always", "still",
    "must", "should", "might",
];

fn refuses(words: &[&str]) -> bool {
    words.iter().any(|word| ["dont", "not", "never", "cant", "didnt", "wont"].contains(word))
}

fn is_an_order(words: &[&str], is_asked: bool) -> bool {
    let leads = ["do", "yes", "yeah", "also", "always", "but", "to", "try", "must", "should", "have", "need", "lets"];
    let told = words.windows(2).position(|pair| pair == ["you", "to"]).map_or(0, |at| at + 2);
    let (before, order) = words.split_at(told);
    let asks = words.windows(2).any(|pair| pair == ["do", "you"]);
    let order = order.iter().skip_while(|word| POLITE.contains(word) || leads.contains(word));
    let order = format!("{} ", order.copied().collect::<Vec<_>>().join(" "));
    let is_one = ORDERS.iter().any(|start| order.starts_with(&format!("{start} ")));
    let is_clear = !is_asked || !order.starts_with("remember ") || order.starts_with("remember that ");
    is_one && is_clear && !refuses(before) && !asks && !order.starts_with("remember when ")
}

fn ends_in_an_order(words: &[&str]) -> bool {
    let ends = [&["remember", "that"][..], &["remember", "this"], &["keep", "that", "in", "mind"]];
    ends.iter().any(|end| {
        let before = words.strip_suffix(*end).unwrap_or_default();
        before.len() > 2 && !refuses(before) && !before.last().is_some_and(|word| NO_ORDER_AFTER.contains(word))
    })
}

pub fn asks_to_remember(said: &str) -> bool {
    said.split_inclusive(['.', '!', '?']).any(|sentence| {
        let is_asked = sentence.ends_with('?');
        let whole = simple(sentence);
        let asks_you = ["can you", "could you", "will you", "would you"].iter().any(|ask| whole.contains(ask));
        let mut parts = sentence.split([',', ';', ':']).map(simple);
        (!is_asked || asks_you)
            && parts.any(|part| {
                let words: Vec<_> = part.split_whitespace().collect();
                let mut clauses = words.split(|word| ["and", "then", "so", "please"].contains(word));
                clauses.any(|words| is_an_order(words, is_asked)) || !is_asked && ends_in_an_order(&words)
            })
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
