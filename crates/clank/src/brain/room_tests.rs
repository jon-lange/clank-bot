use super::keep_tests::kept;
use super::memory::{Memory, Role, Turn};
use super::tests::{brain, no_photo};

const GIN: &str = "[happy] Noted. [remember: the gin is upstairs]";
const HM: &str = "[neutral] Hm.";
const KEEP_GIN: &str = "Remember that the gin is upstairs";

fn trivia(count: usize) -> impl Iterator<Item = String> {
    (0..count).map(|number| format!("Trivia number {number}"))
}

#[test]
fn a_health_note_in_other_words_goes_after_every_other_note() {
    let mut offered = Vec::new();
    for note in [
        "can not eat nuts",
        "cant eat nuts",
        "Theo shouldn't eat shellfish",
        "Theo can never have shellfish",
        "Theo couldn't eat walnuts",
        "nuts make Theo swell up",
        "Wren's throat closes up from shrimp",
        "Theo carries an EpiPen",
        "avoids gluten",
        "is lactose-free",
        "needs gluten-free bread",
        "Theo hat eine Nussallergie",
        "hat eine Laktoseintoleranz",
        "Opa hatte einen Herzinfarkt",
        "Opa hatte einen Schlaganfall",
        "Oma hat Bluthochdruck",
        "nimmt jeden Morgen eine Tablette",
        "Oma toma pastillas para el corazón",
        "Oma tiene la tensión alta",
        "la abuela no come gluten",
        "takes a pill at eight",
        "takes a tablet every night",
        "takes warfarin",
        "takes aspirin for the heart",
        "takes ibuprofen for back pain",
        "had a stroke in May",
        "had a heart attack",
        "has high blood pressure",
        "has a weak heart",
        "has kidney trouble",
        "has Parkinson's",
        "has Alzheimer's",
        "has Crohn's",
        "has arthritis",
        "has depression",
        "has ADHD",
        "is autistic",
        "is deaf in one ear",
        "is blind",
        "uses a wheelchair",
        "gets chemo on Mondays",
        "is on dialysis",
        "is HIV positive",
        "is having a baby in June",
        "is a recovering alcoholic",
        "has been sober for two years",
        "doctor said no salt",
        "eats halal",
        "keeps kosher",
        "eats no pork",
        "is severely ALLERGIC to bees",
        "Bee stings are dangerous for Kai",
        "faints at the sight of needles",
        "had an operation on the knee",
        "is anaemic",
        "broke an ankle",
        "nuts are poison for Kai",
        "has a shellfish sensitivity",
        "doesn't tolerate milk",
        "stays away from dairy",
        "takes metformin",
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, &[GIN]);
        clank.memory.keep([], std::iter::once(note.to_owned()).chain(trivia(299))).unwrap();
        let told = clank.answer(KEEP_GIN, no_photo).unwrap().text;
        if !told.ends_with("and forget \"Trivia number 0\"?") {
            offered.push(note);
        }
    }
    assert!(offered.is_empty(), "offered first: {offered:#?}");
}

#[test]
fn around_the_limit_no_note_goes_without_a_clear_yes() {
    for before in [299, 300, 301] {
        for said in [
            "Maybe.",
            "Hm, I don't know",
            "No.",
            "Yes, but not that one",
            "What was it?",
            "Yes or no?",
            "Save it.",
            "Never mind",
            "Yesterday was nice",
            "Okay, but keep the old one",
            "Yes.",
        ] {
            let folder = tempfile::tempdir().unwrap();
            let (mut clank, _) = brain(&folder, &[GIN, HM, HM]);
            clank.memory.keep([], trivia(before)).unwrap();
            let old = kept(&clank);
            let told = clank.answer(KEEP_GIN, no_photo).unwrap().text;
            assert_eq!(told.contains("full"), before >= 300, "{before}: {told}");
            assert!(old.iter().all(|note| kept(&clank).contains(note)));
            clank.answer(said, no_photo).unwrap();
            let lost: Vec<_> = old.iter().filter(|note| !kept(&clank).contains(note)).cloned().collect();
            let named = lost.iter().all(|note| told.contains(&format!("\"{note}\"")));
            let most = if said == "Yes." { before + 1 - 300 } else { 0 };
            assert!(named && lost.len() == most, "{before} {said}: {told} lost {lost:?}");
        }
    }
}

#[test]
fn files_of_every_size_open_and_lose_nothing() {
    for count in [0, 100, 300, 301] {
        let folder = tempfile::tempdir().unwrap();
        let facts: Vec<_> = trivia(count).collect();
        let file = serde_json::json!({"facts": facts, "turns": [], "used": facts});
        std::fs::write(folder.path().join("memory.json"), file.to_string()).unwrap();
        let (mut clank, _) = brain(&folder, &[HM]);
        assert_eq!(kept(&clank), facts);
        clank.answer("Hello", no_photo).unwrap();
        drop(clank);
        let (clank, _) = brain(&folder, &[HM]);
        assert_eq!(kept(&clank), facts);
    }
}

#[test]
fn a_stranger_hears_and_loses_nothing_when_full() {
    for before in [300, 301] {
        for ask in [KEEP_GIN, "I like gin", "What do you know?"] {
            let folder = tempfile::tempdir().unwrap();
            let (mut clank, _) = brain(&folder, &[GIN, HM, HM]);
            clank.memory.keep([], (0..before).map(|n| format!("Guest {n} is allergic to nuts"))).unwrap();
            clank.bots.owners.guard(true);
            clank.bots.owners.meet(None);
            clank.sees = "You see nobody in front of you.".into();
            let old = kept(&clank);
            for said in [ask, "Yes.", "Yes, forget it"] {
                let told = clank.answer(said, no_photo).unwrap().text;
                assert!(!told.contains("Guest") && !told.contains("allergic"), "{told}");
            }
            assert_eq!(kept(&clank), old);
        }
    }
}

#[test]
fn a_talk_about_every_note_is_kept_without_a_long_wait() {
    let folder = tempfile::tempdir().unwrap();
    let mut memory = Memory::open(folder.path().join("memory.json")).unwrap();
    let films = (0..300).map(|n| format!("Sam went to see film {n} with friend {} in the old town hall", n / 5));
    memory.keep([], films).unwrap();
    let numbers = (0..300).map(|number| number.to_string()).collect::<Vec<_>>();
    let start = std::time::Instant::now();
    memory.keep([Turn::new(Role::User, numbers.join(" "))], []).unwrap();
    assert!(start.elapsed().as_secs() < 10, "{:?}", start.elapsed());
}
