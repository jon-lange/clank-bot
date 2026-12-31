use super::*;

const NOON: i64 = 1_798_718_400;

fn sending(kind: Kind, to: To, reach: Reach) -> Sending {
    Sending { parcel: kind.to(to), reach }
}

fn ledger(folder: &tempfile::TempDir) -> Ledger {
    let ledger = Ledger::new();
    *lock(&ledger.path) = Some(folder.path().join("sent.json"));
    ledger
}

#[test]
fn only_an_address_he_is_sure_of_counts_as_home() {
    for (url, reach) in [
        ("https://api.x.ai/v1/responses", Reach::Internet),
        ("wss://api.x.ai/v1/tts?voice=x", Reach::Internet),
        ("http://localhost:11434/v1", Reach::Here),
        ("http://127.0.0.1:8765/notify", Reach::Here),
        ("http://[::1]:1/", Reach::Here),
        ("http://homeassistant.local:8123/api", Reach::Home),
        ("https://192.168.1.5", Reach::Home),
        ("http://[fd00::1]:80/", Reach::Home),
        ("https://home.example", Reach::Internet),
        ("http://8.8.8.8", Reach::Internet),
        ("http://a.local@evil.example/", Reach::Internet),
        ("http://127.0.0.1.evil.example/", Reach::Internet),
        ("nonsense", Reach::Internet),
        ("", Reach::Internet),
    ] {
        assert_eq!(Reach::of(url), reach, "{url}");
    }
}

#[test]
fn every_sign_can_be_read_before_the_next_one_comes() {
    let (words, photo) =
        (sending(Kind::Words, To::Grok, Reach::Internet), sending(Kind::Photo, To::Grok, Reach::Internet));
    let mut signs = Signs { waiting: VecDeque::new(), since: None };
    let start = Instant::now();
    let at = |seconds: f32| start + Duration::from_secs_f32(seconds);
    signs.show(words, at(0.0));
    signs.show(photo, at(0.1));
    signs.show(words, at(0.2));
    let seen = [0.2, 1.9, 2.1, 4.9, 5.1].map(|seconds| signs.at(at(seconds)));
    assert_eq!(seen, [Some(words), Some(words), Some(photo), Some(photo), None]);
    signs.show(words, at(10.0));
    signs.show(words, at(12.0));
    assert_eq!([14.9, 15.1].map(|seconds| signs.at(at(seconds))), [Some(words), None]);
}

#[test]
fn only_what_is_yours_and_leaves_this_computer_gets_a_sign() {
    let shows = |kind: Kind, to: To, reach: Reach| {
        let ledger = Ledger::new();
        ledger.add(sending(kind, to, reach), NOON);
        assert_eq!(ledger.all(NOON).unwrap().len(), 1, "{kind:?} is not on the list");
        lock(&ledger.signs).at(Instant::now()).is_some()
    };
    for one in Sending::all() {
        assert!(shows(one.parcel.kind, one.parcel.to, one.reach), "{one} gets no sign");
    }
    assert!(!shows(Kind::Words, To::OwnAi, Reach::Here));
    assert!(!shows(Kind::Hello, To::Grok, Reach::Internet) && !shows(Kind::Download, To::HuggingFace, Reach::Internet));
    assert!(!shows(Kind::Face, To::Screen, Reach::Home), "the sign would never go away");
}

#[test]
fn the_list_survives_a_restart_and_two_programs_can_write_it() {
    let folder = tempfile::tempdir().unwrap();
    let (robot, command) = (ledger(&folder), ledger(&folder));
    let words = sending(Kind::Words, To::Grok, Reach::Internet);
    for ledger in [&robot, &command, &robot] {
        ledger.add(words, NOON);
        ledger.save(NOON).unwrap();
    }
    robot.add(words, NOON + 5);
    let all = ledger(&folder).all(NOON).unwrap();
    assert_eq!(all, [Entry { when: NOON, what: words, count: 3 }]);
    assert_eq!(robot.all(NOON).unwrap()[0].count, 4, "what is not saved yet is missing");
}

#[test]
fn a_list_that_cannot_be_saved_is_kept_and_tried_again() {
    let folder = tempfile::tempdir().unwrap();
    let blocked = folder.path().join("data");
    std::fs::write(&blocked, "a file where the folder should be").unwrap();
    let ledger = Ledger::new();
    *lock(&ledger.path) = Some(blocked.join("sent.json"));
    ledger.add(sending(Kind::Words, To::Grok, Reach::Internet), NOON);
    assert!(ledger.save(NOON).is_err());
    std::fs::remove_file(&blocked).unwrap();
    ledger.save(NOON).unwrap();
    assert_eq!(ledger.all(NOON).unwrap()[0].count, 1);
}

#[test]
fn the_list_stays_small_and_loses_no_count_within_two_weeks() {
    let every: Vec<_> = Sending::all().collect();
    let mut entries = Vec::new();
    let start = noon(NOON);
    for minute in 0..20 * 24 * 60 {
        let when = start + minute * MINUTE;
        for one in 0..8 {
            entries.push(Entry { when, what: every[(minute as usize + one) % every.len()], count: 1 });
        }
        if minute % 500 == 0 {
            tidy(&mut entries, when);
        }
    }
    let now = start + 20 * 24 * 60 * MINUTE;
    tidy(&mut entries, now);
    assert!(entries.len() <= MOST && serde_json::to_vec_pretty(&entries).unwrap().len() < 200_000, "{}", entries.len());
    let days: std::collections::BTreeSet<_> = entries.iter().map(|entry| local(entry.when).date()).collect();
    assert_eq!(days.len(), DAYS as usize);
    let total = entries.iter().map(|entry| entry.count).sum::<u64>() / 8;
    assert!((13 * 24 * 60..=14 * 24 * 60).contains(&(total as i64)), "{total}");
    let before = entries.clone();
    tidy(&mut entries, now);
    assert_eq!(entries, before);
}

#[test]
fn he_tells_today_in_fixed_words_and_keeps_home_apart() {
    let entry = |when, kind, to, reach, count| Entry { when, what: sending(kind, to, reach), count };
    assert_eq!(told(&[], NOON), "Over the internet today: nothing.");
    let entries = [
        entry(NOON - 86400, Kind::Photo, To::Grok, Reach::Internet, 9),
        entry(NOON, Kind::Words, To::Grok, Reach::Internet, 3),
        entry(NOON, Kind::Town, To::Weather, Reach::Internet, 1),
        entry(NOON, Kind::Hello, To::Grok, Reach::Internet, 7),
        entry(NOON, Kind::Order, To::SmartHome, Reach::Home, 2),
    ];
    let words = "Over the internet today: words to Grok 3 times, town to weather once. Inside your home: order to Home Assistant twice.";
    assert_eq!(told(&entries, NOON), words);
    let list = listed(&entries, NOON);
    assert!(list.contains("\nToday\n") && list.contains("Order to Home Assistant, at home, twice"), "{list}");
    assert!(list.contains("Photo to Grok, 9 times") && list.contains("Hello without words to Grok, 7 times"), "{list}");
}
