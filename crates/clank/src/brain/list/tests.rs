use super::*;
use jiff::civil::date;

fn note(text: &str, who: Option<&str>) -> Note {
    Note { text: text.into(), who: who.map(Into::into), day: None }
}

fn many(how_many: usize) -> Vec<Note> {
    (1..=how_many).map(|at| note(&format!("thing {at}"), None)).collect()
}

fn texts(notes: &[Note]) -> Vec<&str> {
    notes.iter().map(|note| note.text.as_str()).collect()
}

fn opened(notes: &[Note], now: Instant) -> NoteList {
    let list = NoteList::default();
    list.open(Path::new("nowhere.json"), notes, notes.to_vec(), now);
    list
}

fn after(now: Instant, seconds: u64) -> Instant {
    now + Duration::from_secs(seconds)
}

#[test]
fn three_hundred_notes_are_a_hundred_pages_and_the_last_one_is_the_end() {
    let (now, notes) = (Instant::now(), many(300));
    let list = opened(&notes, now);
    let page = list.step(false, now).unwrap();
    assert_eq!((texts(&page.rows), page.at, page.pages), (vec!["thing 1", "thing 2", "thing 3"], 0, 100));
    list.turn_to(9999, now);
    assert_eq!(texts(&list.step(false, now).unwrap().rows), ["thing 298", "thing 299", "thing 300"]);
    assert_eq!((list.turn(true, now), list.turn(false, now)), (100, 99));
}

#[test]
fn it_closes_by_itself_after_a_minute_without_a_word_or_a_touch() {
    let now = Instant::now();
    let list = opened(&many(4), now);
    assert!(list.step(false, after(now, 59)).is_some());
    list.turn_to(1, after(now, 59));
    assert!(list.step(false, after(now, 118)).is_some(), "a touch did not count");
    assert!(list.step(true, after(now, 150)).is_some(), "a talk did not count");
    assert!(list.step(false, after(now, 211)).is_none() && !list.is_open());
}

#[test]
fn spoken_numbers_are_the_ones_on_the_screen() {
    let now = Instant::now();
    let list = opened(&many(7), now);
    list.turn_to(1, now);
    list.listen(now);
    let Numbers::Are(rows) = list.numbers(now) else { panic!("no numbers") };
    assert_eq!(texts(&rows), ["thing 4", "thing 5", "thing 6"]);
}

#[test]
fn a_page_that_turned_while_they_spoke_makes_the_numbers_unsure() {
    let now = Instant::now();
    let list = opened(&many(7), now);
    list.listen(now);
    list.turn_to(1, now);
    assert_eq!(list.numbers(now), Numbers::Changed);
    assert!(matches!(list.numbers(now), Numbers::Are(_)), "he asks for ever");
}

#[test]
fn the_numbers_count_for_a_minute_after_it_closed_but_not_after_it_was_wiped() {
    let now = Instant::now();
    let list = opened(&many(2), now);
    list.close(now);
    assert!(matches!(list.numbers(after(now, 50)), Numbers::Are(rows) if rows.len() == 2));
    assert_eq!(list.numbers(after(now, 61)), Numbers::Unknown);
    let list = opened(&many(2), now);
    list.wipe();
    assert_eq!(list.numbers(now), Numbers::Unknown);
}

#[test]
fn an_open_list_follows_what_changes_in_his_notes() {
    let (folder, now) = (tempfile::tempdir().unwrap(), Instant::now());
    let path = folder.path().join("memory.json");
    let mut memory = Memory::open(path.clone()).unwrap();
    memory.keep([], ["likes tea".to_owned(), "likes jam".to_owned(), "has a cat".to_owned()]).unwrap();
    let list = NoteList::default();
    list.open(&path, memory.notes(), memory.notes()[..2].to_vec(), now);
    Memory::open(path).unwrap().keep_and_drop([], ["likes rum".to_owned()], &["likes tea".to_owned()], None).unwrap();
    let page = list.step(false, after(now, 1)).unwrap();
    assert_eq!((texts(&page.rows), page.fits, page.total), (vec!["likes rum", "likes jam"], 2, 3));
}

#[test]
fn a_touch_forgets_exactly_the_note_of_the_person_who_said_it() {
    let (folder, now) = (tempfile::tempdir().unwrap(), Instant::now());
    let path = folder.path().join("memory.json");
    let mut memory = Memory::open(path.clone()).unwrap();
    memory.keep_and_drop([], ["likes tea".to_owned()], &[], Some("Sam")).unwrap();
    memory.keep_and_drop([], ["likes tea".to_owned()], &[], Some("Alex")).unwrap();
    let list = NoteList::default();
    list.open(&path, memory.notes(), memory.notes().to_vec(), now);
    list.forget_it(now).unwrap();
    assert_eq!(Memory::open(path.clone()).unwrap().notes().len(), 2, "a note went without being picked");
    list.pick(&memory.notes()[1], now);
    list.keep_it(now);
    list.forget_it(now).unwrap();
    assert_eq!(Memory::open(path.clone()).unwrap().notes().len(), 2, "a note he was told to keep is gone");
    list.pick(&memory.notes()[1], now);
    list.forget_it(now).unwrap();
    let left = Memory::open(path).unwrap();
    assert_eq!(left.notes().iter().map(|note| note.who.as_deref()).collect::<Vec<_>>(), [Some("Sam")]);
    let page = list.step(false, now).unwrap();
    assert_eq!((page.rows.len(), page.picked, page.word), (1, None, Some(GONE)));
}

#[test]
fn the_day_is_told_in_plain_words() {
    let told = |who: Option<&str>, day: Option<&str>| {
        from_whom(&Note { day: day.map(Into::into), ..note("x", who) }, date(2027, 1, 1))
    };
    assert_eq!(told(Some("Sam"), Some("2027-01-01")), "from Sam, today");
    assert_eq!(told(Some("Sam"), Some("2026-12-31")), "from Sam, yesterday");
    assert_eq!(told(None, Some("2026-12-28")), "28 December 2026");
    assert_eq!(told(Some("Alex"), None), "from Alex");
    assert_eq!(told(None, None), "");
}

#[test]
fn a_page_that_turns_puts_the_question_away() {
    let now = Instant::now();
    let notes = many(7);
    let list = opened(&notes, now);
    list.ask_aloud(&notes[0], now);
    assert_eq!(list.turn(true, now), 2);
    assert!(list.picked().is_none() && !list.is_asking(), "the page turned behind the question");
}
