use clank::brain::list::{NoteList, Page};
use clank::brain::memory::Note;
use clank::brain::recall::newest_first;
use clank::face::list::{Target, draw};
use clank::face::{Canvas, SCREEN};
use clank::state::{Phase, View};
use std::path::{Path, PathBuf};
use std::time::Instant;

const LONG: &str = "Sam's sister Alex is getting married in Rome on the last Saturday of May, the train there leaves at 7:40 from platform 9, \
the blue suit is at the cleaner's on Mill Street until Thursday, and somebody has to bring the rings, the speech and the dog, who is called \
Biscuit and does not like violins, church bells or men with hats";

fn note(text: &str, who: Option<&str>, days_ago: i32) -> Note {
    let day = jiff::ZonedDateTime::now().date().saturating_sub(jiff::Span::new().days(days_ago));
    Note { text: text.into(), who: who.map(Into::into), day: Some(day.to_string()) }
}

fn notes(how_many: usize) -> Vec<Note> {
    let told = [
        ("Sam lives in Portland", Some("Sam")),
        ("Alex is allergic to peanuts", Some("Alex")),
        ("The bins go out on Tuesday evening, the green one every second week", None),
        ("Sam likes tea", Some("Sam")),
        ("The flight to Rome is on the 14th of May at 9:25", Some("Alex")),
        ("The spare key is with the neighbors at number 12", Some("Sam")),
        (LONG, Some("Sam")),
    ];
    let one = |at: usize| {
        let (text, who) = told[at % told.len()];
        note(text, who, (how_many - 1 - at) as i32)
    };
    (0..how_many).map(one).collect()
}

fn page(notes: &[Note], at: usize, picked: Option<usize>) -> Page {
    let (list, now) = (NoteList::default(), Instant::now());
    list.open(Path::new("nowhere.json"), notes, newest_first(notes), now);
    list.turn_to(at, now);
    let page = list.step(false, now).unwrap_or_default();
    if let Some(note) = picked.and_then(|at| page.rows.get(at)) {
        list.pick(note, now);
    }
    list.step(false, now).unwrap_or_default()
}

fn main() -> anyhow::Result<()> {
    let folder = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&folder)?;
    let quiet = View { watching: true, ..View::default() };
    let listening = View { phase: Phase::Listening, loudness: 0.3, ..quiet.clone() };
    let (few, many) = (notes(7), notes(300));
    let short = [few.as_slice(), &[note("Sam lives in Denver now", Some("Sam"), 0)]].concat();
    let (list, now) = (NoteList::default(), Instant::now());
    list.open(Path::new("nowhere.json"), &many, newest_first(&many)[..4].to_vec(), now);
    let some = list.step(false, now).unwrap_or_default();
    let pictures = [
        ("about-rome", some, None, &quiet),
        ("empty", page(&[], 0, None), None, &quiet),
        ("first", page(&short, 0, None), None, &listening),
        ("middle-of-300", page(&many, 41, None), None, &quiet),
        ("last", page(&short, 9, None), None, &quiet),
        ("pressed", page(&short, 1, None), Some(Target::Row(1)), &quiet),
        ("confirming", page(&short, 0, Some(0)), None, &quiet),
        ("long-note", page(&few, 0, Some(0)), None, &quiet),
        ("health-note", page(&few, 1, Some(2)), None, &quiet),
    ];
    let mut screen = Canvas::new(SCREEN, 1.0)?;
    for (name, page, held, view) in pictures {
        draw(&mut screen, &page, held, view);
        screen.save(&folder.join(format!("{name}.png")))?;
    }
    Ok(())
}
