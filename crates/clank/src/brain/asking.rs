use crate::brain::beside::is_about_health;
use crate::brain::harm::without_secrets;
use crate::speech::quoted;

const MOST_WORDS: usize = 4;
const ABOUT_THEM: [(&str, &str); 24] = [
    ("likes", "like"),
    ("loves", "love"),
    ("hates", "hate"),
    ("dislikes", "dislike"),
    ("prefers", "prefer"),
    ("enjoys", "enjoy"),
    ("wants", "want"),
    ("needs", "need"),
    ("has", "have"),
    ("owns", "own"),
    ("is", "are"),
    ("am", "are"),
    ("lives", "live"),
    ("works", "work"),
    ("studies", "study"),
    ("teaches", "teach"),
    ("plays", "play"),
    ("collects", "collect"),
    ("speaks", "speak"),
    ("drives", "drive"),
    ("rides", "ride"),
    ("reads", "read"),
    ("drinks", "drink"),
    ("eats", "eat"),
];
const MORE_VERBS: [&str; 14] =
    ["are", "have", "was", "were", "will", "can", "must", "go", "goes", "come", "comes", "isnt", "doesnt", "dont"];
const NOT_SO_PLAIN: [&str; 78] = [
    "i",
    "me",
    "my",
    "mine",
    "myself",
    "we",
    "us",
    "our",
    "you",
    "your",
    "he",
    "him",
    "his",
    "himself",
    "she",
    "her",
    "hers",
    "herself",
    "they",
    "them",
    "their",
    "theirs",
    "it",
    "its",
    "and",
    "or",
    "but",
    "that",
    "who",
    "when",
    "if",
    "because",
    "not",
    "no",
    "never",
    "wife",
    "husband",
    "partner",
    "girlfriend",
    "boyfriend",
    "mother",
    "father",
    "mom",
    "mum",
    "dad",
    "sister",
    "brother",
    "son",
    "daughter",
    "child",
    "children",
    "kids",
    "baby",
    "friend",
    "friends",
    "boss",
    "neighbor",
    "neighbour",
    "yourself",
    "ourselves",
    "themselves",
    "parent",
    "parents",
    "cousin",
    "uncle",
    "aunt",
    "niece",
    "nephew",
    "grandmother",
    "grandfather",
    "grandma",
    "grandpa",
    "spouse",
    "fiance",
    "fiancee",
    "colleague",
    "roommate",
    "flatmate",
];

pub(super) fn is_a_verb(word: &str) -> bool {
    ABOUT_THEM.iter().any(|(verb, _)| *verb == word) || MORE_VERBS.contains(&word)
}

fn told_back(note: &str) -> Option<String> {
    let note = note.trim().trim_end_matches('.').replace('’', "'");
    let is_first = note.starts_with("I ") || note.starts_with("I'm ");
    let note = note.replacen("I'm ", "I am ", 1);
    let mut words = note.strip_prefix("I ").unwrap_or(&note).split_whitespace();
    let first = words.next()?.to_lowercase();
    let (_, verb) = ABOUT_THEM.iter().find(|(one, you)| *one == first || is_first && *you == first)?;
    let rest: Vec<_> = words.collect();
    let is_plain = |word: &&str| {
        word.chars().all(|letter| letter.is_alphanumeric() || letter == '-')
            && !NOT_SO_PLAIN.contains(&word.to_lowercase().as_str())
    };
    let is_a_name = |at: usize| rest[at].starts_with(char::is_uppercase) && (at == 0 || rest[at - 1] != "in");
    let is_plain = rest.iter().all(is_plain) && !(0..rest.len()).any(is_a_name);
    (is_plain && (1..=MOST_WORDS).contains(&rest.len())).then(|| format!("that you {verb} {}", rest.join(" ")))
}

pub(super) fn what_to_remember(note: &str) -> String {
    let safe = without_secrets(note);
    let may_reword = safe == note && !is_about_health(note);
    told_back(note).filter(|_| may_reword).unwrap_or_else(|| format!("this: {}", quoted(&safe)))
}
