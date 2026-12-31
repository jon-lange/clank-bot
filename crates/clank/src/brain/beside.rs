const CONDITIONS: [&str; 24] = [
    "allerg",
    "alérg",
    "intoler",
    "coeliac",
    "celiac",
    "celíac",
    "zöliak",
    "diabet",
    "asthma",
    "asma",
    "epilep",
    "pregnan",
    "schwanger",
    "embaraz",
    "vegetari",
    "vegan",
    "anaphyla",
    "hives",
    "unverträg",
    "verträgt",
    "sick",
    "ill",
    "poorly",
    "rash",
];
const LIMITS: [&str; 22] = [
    "can't eat",
    "can't have",
    "can't drink",
    "can't take",
    "can't tolerate",
    "cannot eat",
    "cannot have",
    "cannot drink",
    "cannot take",
    "cannot tolerate",
    "must not",
    "mustn't",
    "not allowed",
    "doesn't eat",
    "doesn't drink",
    "don't eat",
    "don't drink",
    "reacts to",
    "darf kein",
    "no puede comer",
    "no puede beber",
    "no puede tomar",
];
const SHORTEST_STEM: usize = 5;

fn is_a_limit(note: &str) -> bool {
    let note = note.to_lowercase().replace('’', "'");
    let is_condition = |word: &str| {
        CONDITIONS.iter().any(|one| if one.len() < SHORTEST_STEM { word == *one } else { word.starts_with(one) })
    };
    note.split(|letter: char| !letter.is_alphanumeric()).any(is_condition)
        || LIMITS.iter().any(|limit| note.contains(limit))
}

const TREATMENTS: [&str; 24] = [
    "illness",
    "disease",
    "medic",
    "medik",
    "médic",
    "pills",
    "tablets",
    "insulin",
    "inhaler",
    "epipen",
    "antibiot",
    "penicill",
    "steroid",
    "surgery",
    "cancer",
    "seizure",
    "dementia",
    "migraine",
    "pacemaker",
    "krank",
    "enferm",
    "blood ",
    "heart condition",
    "heart problem",
];

pub fn is_about_health(note: &str) -> bool {
    is_a_limit(note) || TREATMENTS.iter().any(|word| note.to_lowercase().contains(word))
}
