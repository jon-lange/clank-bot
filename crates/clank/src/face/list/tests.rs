use super::*;
use crate::brain::list::NoteList;
use std::path::Path;
use std::time::Instant;

fn note(text: &str) -> Note {
    Note { text: text.into(), who: Some("Sam".into()), day: Some("2026-03-01".into()) }
}

fn page(notes: &[Note], at: usize, picked: Option<usize>) -> Page {
    let (list, now) = (NoteList::default(), Instant::now());
    list.open(Path::new("nowhere.json"), notes, notes.to_vec(), now);
    list.turn_to(at, now);
    if let Some(at) = picked {
        list.pick(&notes[at], now);
    }
    list.step(false, now).unwrap()
}

fn drawn(page: &Page, view: &View) -> Vec<u32> {
    let mut canvas = Canvas::new(SCREEN, 1.0).unwrap();
    draw(&mut canvas, page, None, view);
    canvas.pixels().collect()
}

fn targets(page: &Page) -> Vec<Target> {
    let mut found = Vec::new();
    for y in (0..720).step_by(4) {
        for x in (0..720).step_by(4) {
            let one = target(page, (x as f32, y as f32));
            found.extend(one.filter(|one| !found.contains(one)));
        }
    }
    found
}

#[test]
fn every_page_offers_only_what_it_can_do() {
    let notes: Vec<_> = (0..300).map(|at| note(&format!("thing {at}"))).collect();
    assert_eq!(targets(&page(&[], 0, None)), [Target::Close]);
    let few = &notes[..7];
    assert!(!targets(&page(few, 0, None)).contains(&Target::Page(0)), "a page before the first");
    assert!(
        targets(&page(few, 1, None)).contains(&Target::Page(0))
            && targets(&page(few, 1, None)).contains(&Target::Page(2))
    );
    assert_eq!(targets(&page(few, 2, None)), [Target::Close, Target::Row(0), Target::Page(1)]);
    assert_eq!(targets(&page(few, 0, Some(1))), [Target::Keep, Target::Forget]);
    let middle = targets(&page(&notes, 50, None));
    assert!([40, 49, 51, 60].iter().all(|at| middle.contains(&Target::Page(*at))), "{middle:?}");
}

#[test]
fn every_button_is_as_large_as_a_fingertip_and_leaves_the_camera_sign_free() {
    let notes: Vec<_> = (0..300).map(|at| note(&format!("thing {at}"))).collect();
    for button in buttons(&page(&notes, 50, None)).iter().chain(&buttons(&page(&notes, 0, Some(0)))) {
        assert!(button.area.width >= 80.0 && button.area.height >= 72.0 && button.area.y + button.area.height <= 620.0);
    }
    let watched = drawn(&page(&notes, 50, None), &View { watching: true, ..View::default() });
    assert!(watched.iter().filter(|pixel| **pixel == 0x00e6_463c).count() > 200, "the camera sign is gone");
    assert!(watched[..620 * 720] == drawn(&page(&notes, 50, None), &View::default())[..620 * 720]);
}

#[test]
fn a_health_note_is_covered_until_it_is_tapped_and_a_password_always() {
    let view = View::default();
    let health = |text: &str, picked| drawn(&page(&[note(text)], 0, picked), &view);
    assert!(health("allergic to peanuts", None) == health("allergic to walnuts", None), "passers-by can read it");
    assert!(health("allergic to peanuts", Some(0)) != health("allergic to walnuts", Some(0)));
    for picked in [None, Some(0)] {
        assert!(health("my password is jam4tea", picked) == health("my password is tea4jam", picked));
    }
}

#[test]
fn long_notes_stay_on_the_screen() {
    let long = note(&"x".repeat(400));
    let words = note(&"endless 日本 🙂 ".repeat(80));
    for one in [long, words] {
        for picked in [None, Some(0)] {
            let pixels = drawn(&page(std::slice::from_ref(&one), 0, picked), &View::default());
            let beside = (0..720 * 720).filter(|at| at % 720 >= 690 && pixels[*at] != 0x0010_1114).count();
            assert_eq!(beside, 0);
        }
    }
}
