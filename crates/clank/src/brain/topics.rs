use crate::state::Trick;

pub const POLITE: [&str; 14] =
    ["please", "hey", "ok", "okay", "clank", "can", "could", "would", "will", "you", "and", "then", "now", "just"];

const TO_FORGET: [&str; 4] = ["forget", "delete", "erase", "remove"];

pub fn simple(said: &str) -> String {
    said.chars().filter(|letter| letter.is_alphabetic() || *letter == ' ').collect::<String>().to_lowercase()
}

pub fn is_yes(said: &str) -> bool {
    let kept = simple(said);
    let mut words = kept.split_whitespace();
    let more = [
        "yes", "yeah", "please", "sure", "really", "do", "it", "turn", "off", "yourself", "clank", "go", "ahead", "im",
        "you", "can", "good", "night", "ok", "okay", "that", "remember", "pass", "send", "on",
    ];
    matches!(words.next(), Some("yes" | "yeah" | "yep" | "sure")) && words.all(|word| more.contains(&word))
}

pub fn needs_eyes(said: &str) -> bool {
    let said = said.to_lowercase().replace(|letter: char| !letter.is_alphanumeric(), " ");
    let words = said.split_whitespace().collect::<Vec<_>>().join(" ");
    let sights = [
        "what do you see",
        "what can you see",
        "what are you seeing",
        "what are you looking at",
        "what am i holding",
        "what am i wearing",
        "can you see me",
        "can you see this",
        "do you see me",
        "do you see this",
        "look at me",
        "look at this",
    ];
    sights.iter().any(|sight| words.find(sight).is_some_and(|at| at <= 15))
}

pub fn asks_to_see(said: &str) -> bool {
    let sights = [
        "see", "look", "looks", "looking", "photo", "picture", "read", "this", "that", "these", "those", "here", "it",
        "now", "color", "colour", "wearing", "holding", "camera", "watch", "show", "front", "desk", "room", "eyes",
        "am", "me",
    ];
    has_a_word(said, &sights)
}

pub fn asks_for_everyone(said: &str) -> bool {
    has_a_word(said, &["all", "every", "everyone", "everybody", "faces", "everything"])
}

pub fn asks_for_a_call(said: &str) -> bool {
    let said = said.to_lowercase();
    let words: Vec<_> = said.split(|letter: char| !letter.is_alphanumeric()).collect();
    let ways = ["put", "patch", "connect", "transfer", "talk", "speak", "chat", "call", "phone", "ring", "dial"];
    words.iter().any(|word| ways.contains(word)) || said.contains("get me ")
}

pub fn has_a_word(said: &str, wanted: &[&str]) -> bool {
    said.to_lowercase().split(|letter: char| !letter.is_alphanumeric()).any(|word| wanted.contains(&word))
}

pub fn asks_where(said: &str) -> bool {
    has_a_word(said, &["where", "find", "lost", "seen", "saw", "see", "left", "last", "desk", "missing", "remember"])
}

pub fn asks_to_meet(said: &str) -> bool {
    has_a_word(said, &["face", "recognize", "recognise", "remember", "know", "meet", "name"])
}

pub fn asks_to_learn_a_face(said: &str) -> bool {
    let learn = ["remember", "memorize", "memorise", "learn", "save", "recognize", "recognise", "meet"];
    let first = said.split(|letter: char| !letter.is_alphanumeric()).find(|word| !word.is_empty());
    let only_asks =
        first.is_some_and(|word| ["do", "did", "have", "who", "why"].contains(&word.to_lowercase().as_str()));
    let refuses = said.contains("n't") || said.contains("n’t") || has_a_word(said, &["forget", "stop", "not", "never"]);
    !only_asks && !refuses && has_a_word(said, &learn) && has_a_word(said, &["face"])
}

pub fn asks_for_a_tour(said: &str) -> bool {
    let kept = simple(said);
    let words = kept.split_whitespace().filter(|word| !["please", "clank", "hey", "can", "you"].contains(word));
    let words = words.collect::<Vec<_>>().join(" ");
    ["show me around", "give me a tour", "lets start over", "get to know me"].contains(&words.as_str())
}

pub fn trick_in(said: &str) -> Option<Trick> {
    let leads = [
        "lets ",
        "do you want to ",
        "do ",
        "have ",
        "show me ",
        "a ",
        "another ",
        "how about ",
        "i want to ",
        "i wanna ",
        "i challenge you to ",
    ];
    let ends = [" clank", " please", " for me", " with me"];
    let sentences = said.split(['.', '!', '?']).map(simple);
    let mut sentences = sentences.filter(|one| one.split_whitespace().any(|word| !POLITE.contains(&word)));
    let first = sentences.next()?.replace("you are", "youre");
    if !sentences.all(|one| ["should", "shall"].contains(&one.split_whitespace().next().unwrap_or_default())) {
        return None;
    }
    let asked = first.split_whitespace().skip_while(|word| POLITE.contains(word)).collect::<Vec<_>>().join(" ");
    let mut asked = ends.iter().fold(asked.as_str(), |left, end| left.strip_suffix(end).unwrap_or(left));
    while let Some(rest) = leads.iter().find_map(|lead| asked.strip_prefix(lead)) {
        asked = rest;
    }
    Some(match asked {
        "flip a coin" | "flip the coin" | "flip another coin" | "flip it again" | "flip the coin again" => Trick::Toss,
        "toss a coin" | "toss the coin" | "throw a coin" | "coin flip" | "coin toss" | "heads or tails" => Trick::Toss,
        "kaomoji" | "kaomojis" | "emoticons" | "text faces" | "your faces" | "some faces" => Trick::Faces,
        "make faces" | "make some faces" | "make a face" => Trick::Faces,
        "staring contest" => Trick::Staring,
        "what do you do when youre bored" | "what you do when youre bored" => Trick::Game,
        "play pong" | "play a game of pong" | "game of pong" => Trick::Pong,
        "hit the corner" | "play the corner game" | "corner game" => Trick::Corner,
        _ => return None,
    })
}

pub fn agrees(said: &str) -> bool {
    let yes = ["yes", "yeah", "yep", "yup", "sure", "correct", "right", "okay", "ok", "absolutely", "please"];
    let kept = simple(said);
    let no = ["no", "not", "nope", "dont", "wrong", "never"];
    let words: Vec<_> = kept.split_whitespace().collect();
    words.iter().take(3).any(|word| yes.contains(word)) && !words.iter().any(|word| no.contains(word))
}

pub fn goes_ahead(said: &str) -> bool {
    let kept = simple(said);
    let refusals = ["no", "not", "dont", "never", "keep", "leave", "wait", "remember", "stop", "cancel"];
    let agreed = agrees(said) || ["go ahead", "do it", "get rid of"].iter().any(|start| kept.starts_with(start));
    agreed && !said.contains('?') && !kept.split_whitespace().any(|word| refusals.contains(&word))
}

pub fn skips(said: &str) -> bool {
    let kept = simple(said);
    let words: Vec<_> = kept.split_whitespace().collect();
    words.contains(&"skip")
        || matches!(words.as_slice(), ["later"] | ["not", "now"] | ["no"] | ["no", "thanks"] | ["never", "mind"])
}

pub fn town_in(said: &str) -> String {
    let said = said.trim().trim_end_matches(['.', '!']).replace('’', "'");
    let leads = ["i'm in ", "i am in ", "i live in ", "we're in ", "we live in ", "it's ", "in "];
    let low = said.to_lowercase();
    let lead = leads.iter().find(|lead| low.starts_with(**lead)).map_or(0, |lead| lead.len());
    said.get(lead..).unwrap_or(&said).trim().to_owned()
}

pub fn number_in(said: &str) -> Option<u8> {
    let small = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    let tens = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    let mut total: Option<usize> = None;
    for word in said.to_lowercase().split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty()) {
        let place = |list: &[&str]| list.iter().position(|one| *one == word);
        let value = word.parse().ok().or_else(|| place(&small)).or_else(|| place(&tens).map(|at| (at + 2) * 10));
        match (value, total) {
            (Some(value), Some(so_far)) if so_far >= 20 && so_far % 10 == 0 && value < 10 => {
                return u8::try_from(so_far + value).ok();
            }
            (Some(value), None) => total = Some(value),
            (None, _) if word == "hundred" => return Some(100),
            _ => {}
        }
    }
    total.and_then(|total| u8::try_from(total).ok()).filter(|total| *total <= 100)
}

pub fn asks_to_forget(said: &str) -> bool {
    let refusals = [
        "not", "never", "dont", "cant", "cannot", "wont", "didnt", "doesnt", "shouldnt", "mustnt", "nobody", "how",
        "why", "what", "whats", "always",
    ];
    said.split([',', '.', '!', '?', ';', ':']).map(simple).any(|part| {
        let part = part.replace("why dont you", "").replace("cant you", "");
        let part = part.replace("no need", "never").replace("no one", "nobody");
        let words: Vec<_> = part.split_whitespace().collect();
        let only_tells = |at: usize| {
            let before = &words[..at];
            let refuses = before.iter().any(|word| refusals.contains(word));
            refuses || matches!(before, [.., "i" | "we" | "they"] | [.., "did" | "do" | "does", "you"])
        };
        words.iter().enumerate().any(|(at, word)| TO_FORGET.contains(word) && !only_tells(at))
    })
}

pub fn face_to_forget(said: &str) -> Option<String> {
    let said = said.replace('’', "'");
    said.split([',', '.', '!', '?', ';', ':']).find_map(|part| {
        let [.., order, whose, "face"] = part.split_whitespace().collect::<Vec<_>>()[..] else { return None };
        let whose = if whose == "my" { "all" } else { whose.strip_suffix("'s")? };
        TO_FORGET.contains(&order.to_lowercase().as_str()).then(|| whose.to_owned())
    })
}

pub fn asks_for_all_notes(said: &str) -> bool {
    has_a_word(said, &["all", "everything"]) && !has_a_word(said, &["face", "faces", "everyone", "everybody"])
}

pub fn wants_a_note_gone(said: &str) -> bool {
    let says_nothing = ["it", "that", "this", "about", "please", "now"];
    let is_an_order = |part: String| {
        let words: Vec<_> = part.split_whitespace().collect();
        let Some(at) = words.iter().position(|word| TO_FORGET.contains(word)) else { return false };
        let before = words[..at].rsplit(|word| ["and", "then"].contains(word)).next().unwrap_or_default();
        let is_told = before.iter().all(|word| POLITE.contains(word)) || before.ends_with(&["you", "to"]);
        let names_a_note = words[at] != "remove" || has_a_word(said, &["note", "notes"]);
        is_told && names_a_note && words[at + 1..].iter().any(|word| !says_nothing.contains(word))
    };
    asks_to_forget(said)
        && !has_a_word(said, &["face", "faces"])
        && said.split([',', '.', '!', '?', ';', ':']).map(simple).any(is_an_order)
}

pub fn asks_to_sleep(said: &str) -> bool {
    let kept = simple(said);
    let first = kept.split_whitespace().find(|word| !POLITE.contains(word)).unwrap_or_default();
    let ways =
        ["good night", "goodnight", "go to sleep", "to bed", "for bed", "bedtime clank", "take a nap", "time to sleep"];
    ["sleep", "night", "nap", "rest"].contains(&first)
        || kept.contains("get some rest")
        || ways.iter().any(|words| kept.contains(words))
}

pub fn asks_another_ai(said: &str) -> bool {
    let ais = [
        "ask", "asks", "asking", "opinion", "ai", "ais", "switch", "chatgpt", "gpt", "openai", "claude", "cloud",
        "grok",
    ];
    has_a_word(said, &ais)
}

pub fn asks_an_ai(said: &str) -> bool {
    has_a_word(said, &["ask", "asks", "asking", "say", "says"])
}

pub fn asks_for_a_timer(said: &str) -> bool {
    has_a_word(said, &["timer", "alarm", "remind", "reminder", "wake"])
}

pub fn names(said: &str, name: &str) -> bool {
    let first = name.split([',', ' ']).next().unwrap_or_default().to_lowercase();
    !first.is_empty() && has_a_word(said, &[first.as_str()])
}

pub fn asks_to_remember(said: &str) -> bool {
    let leads = ["do", "yes", "yeah", "also", "always", "but", "to", "try", "must", "should", "have", "need"];
    let orders = [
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
    ];
    said.split([',', '.', '!', '?', ';', ':']).map(simple).any(|part| {
        let words: Vec<_> = part.split_whitespace().collect();
        words.split(|word| ["and", "then", "so", "please"].contains(word)).any(|words| {
            let told = words.windows(2).position(|pair| pair == ["you", "to"]).map_or(0, |at| at + 2);
            let (before, order) = words.split_at(told);
            let refuses = before.iter().any(|word| ["dont", "not", "never"].contains(word));
            let asks = words.windows(2).any(|pair| pair == ["do", "you"]);
            let order = order.iter().skip_while(|word| POLITE.contains(word) || leads.contains(word));
            let order = format!("{} ", order.copied().collect::<Vec<_>>().join(" "));
            let is_one = orders.iter().any(|start| order.starts_with(&format!("{start} ")));
            is_one && !refuses && !asks && !order.starts_with("remember when ")
        })
    })
}

pub fn asks_to_turn_off(said: &str) -> bool {
    has_a_word(said, &["off", "shut", "shutdown", "down", "power", "quit"])
}

pub fn is_question(said: &str) -> bool {
    let starts = ["what", "who", "is", "are", "did", "does", "do", "how", "when", "why", "which", "has", "have"];
    let first = said.split(|letter: char| !letter.is_alphanumeric()).find(|word| !word.is_empty());
    said.trim_end().ends_with('?') || first.is_some_and(|word| starts.contains(&word.to_lowercase().as_str()))
}

pub fn is_about_money(words: &str) -> bool {
    let money =
        ["pay", "buy", "purchase", "order", "transfer", "wire", "approve", "donate", "subscribe", "sell", "spend"];
    has_a_word(words, &money) || (words.contains(['$', '€']) && has_a_word(words, &["send"]))
}

pub fn asks_for_a_job(said: &str, bots: &[String]) -> bool {
    let deeds = [
        "ask",
        "tell",
        "send",
        "check",
        "find",
        "book",
        "research",
        "email",
        "write",
        "draft",
        "schedule",
        "plan",
        "search",
        "forward",
        "arrange",
        "summarize",
    ];
    let said = said.to_lowercase();
    let mut words = said.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty());
    let first = words.find(|word| !POLITE.contains(word));
    let told = ["need you to", "want you to"].iter().any(|phrase| said.contains(phrase));
    told || first.is_some_and(|word| deeds.contains(&word)) || (names_a_bot(&said, bots) && !is_question(&said))
}

pub fn asks_to_switch(said: &str) -> bool {
    let polite = [
        "hey", "clank", "please", "can", "could", "would", "will", "you", "and", "then", "now", "okay", "ok", "just",
        "go", "ahead",
    ];
    let things = ["light", "lights", "lamp", "lamps", "fan", "heater", "heating", "plug", "tv", "television", "blinds"];
    let kept = simple(said);
    let order: Vec<_> = kept.split_whitespace().skip_while(|word| polite.contains(word)).collect();
    let Some(first) = order.first() else { return false };
    let names_a_thing = order.iter().any(|word| things.contains(word));
    let short = order.len() <= 4 && things.contains(first) && order.iter().any(|word| ["on", "off"].contains(word));
    short || (names_a_thing && ["turn", "switch", "dim", "shut", "put"].contains(first))
}

pub fn asks_to_be_told(said: &str) -> bool {
    has_a_word(
        said,
        &[
            "when", "know", "tell", "remind", "if", "once", "until", "watch", "watching", "lookout", "eye", "stop",
            "cancel",
        ],
    )
}

pub fn asks_to_watch(said: &str) -> bool {
    has_a_word(said, &["watch", "watching", "notice", "noticing", "eyes", "camera", "look", "looking"])
}

fn asks_what_this_is(said: &str) -> bool {
    let kept = simple(said);
    let asks_why = kept.starts_with("why") || kept.starts_with("how");
    !asks_why && ["is this", "are these", "whats this", "whos this"].iter().any(|words| kept.contains(words))
}

pub fn is_stuck(said: &str) -> bool {
    let kept = simple(said);
    let ways =
        ["stuck", "dont know why", "do not know why", "doesnt work", "does not work", "cant decide", "cannot decide"];
    ways.iter().any(|words| kept.contains(words))
}

pub fn negations(said: &str) -> usize {
    let no = ["no", "not", "never", "nobody", "nothing", "none", "neither", "nor", "without", "cannot"];
    let said = said.to_lowercase().replace('’', "'");
    let words = said.split(|letter: char| !letter.is_alphanumeric() && letter != '\'');
    words.filter(|word| no.contains(word) || word.ends_with("n't")).count()
}

pub fn told_us(said: &str, fact: &str) -> bool {
    if negations(fact) < negations(said) {
        return false;
    }
    let (said, fact) = (simple(said), simple(fact));
    let heard = |word: &str| {
        let start: String = word.chars().take(4).collect();
        said.split_whitespace().any(|one| one.starts_with(&start))
    };
    fact.split_whitespace().all(|word| ["is", "a", "an", "the", "and", "has", "called"].contains(&word) || heard(word))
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

pub fn names_a_bot(said: &str, bots: &[String]) -> bool {
    let bots = bots.join(" ").to_lowercase();
    let named = bots.split_whitespace().filter(|word| word.len() > 3);
    has_a_word(said, &named.chain(["bot", "bots", "agent", "agents"]).collect::<Vec<_>>())
}

pub fn is_about_bots(said: &str, bots: &[String]) -> bool {
    let said = said.to_lowercase();
    names_a_bot(&said, bots)
        || has_a_word(&said, &["job", "jobs", "task", "tasks", "news", "update", "updates"])
        || ["did they", "have they", "they say", "they said"].iter().any(|phrase| said.contains(phrase))
}

#[cfg(test)]
mod tests;
