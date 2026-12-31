use super::*;
use crate::faults::Step;
use crate::sent::Sending;
use crate::state::{Company, Mood, Poke};
use std::sync::Arc;
use tiny_skia::Pixmap;

const NOTHING: u32 = 0x0010_1114;
const REDS: u32 = 0x00e6_463c;
const PHASES: [Phase; 5] = [Phase::Idle, Phase::Listening, Phase::Thinking, Phase::Looking, Phase::Speaking];

fn drawn(view: &View) -> Vec<u32> {
    let mut canvas = Canvas::new(SCREEN, 1.0).unwrap();
    Face::default().draw(&mut canvas, view, 1.0);
    canvas.pixels().collect()
}

fn changed(one: &[u32], other: &[u32]) -> Vec<(usize, usize)> {
    (0..one.len()).filter(|at| one[*at] != other[*at]).map(|at| (at % 720, at / 720)).collect()
}

fn scenes() -> Vec<(&'static str, View)> {
    let long = "endless words ".repeat(30);
    let staff = "Finance: reading your statements ".repeat(3);
    let card = |from| Some(Card { title: long.clone(), text: long.clone(), from });
    let photo = || Some(Arc::new(Pixmap::new(640, 480).unwrap()));
    vec![
        ("plain", View::default()),
        ("caption", View { caption: long.clone(), ..View::default() }),
        ("bot", View { staff: staff.clone(), ..View::default() }),
        ("caption and bot", View { caption: long.clone(), staff: staff.clone(), ..View::default() }),
        ("photo", View { photo: photo(), caption: long.clone(), staff: staff.clone(), ..View::default() }),
        ("bot card", View { card: card(Sender::Bot), caption: long.clone(), staff: staff.clone(), ..View::default() }),
        ("app card", View { card: card(Sender::App), caption: long.clone(), ..View::default() }),
        ("own card", View { card: card(Sender::Clank), caption: long.clone(), ..View::default() }),
        ("asleep", View { rest: Rest::Night, ..View::default() }),
        ("sent to sleep", View { rest: Rest::Asked, ..View::default() }),
    ]
}

fn states() -> Vec<(String, View)> {
    let told = |view: View| View { clock: "20:58".into(), weather: "102°  mixed weather".into(), ..view };
    let every = |phase: Phase| {
        scenes()
            .into_iter()
            .map(move |(name, view)| (format!("{name}, {}", phase.word()), View { phase, ..told(view) }))
    };
    PHASES.into_iter().flat_map(every).collect()
}

fn without(states: &[(String, View)], shown: impl Fn(&View) -> bool) -> Vec<&str> {
    states.iter().filter(|(_, view)| !shown(view)).map(|(name, _)| name.as_str()).collect()
}

#[test]
fn the_time_and_the_weather_are_bottom_left_by_day_and_by_night() {
    for rest in [Rest::Awake, Rest::Night, Rest::Asked] {
        let empty = View { rest, ..View::default() };
        let time = View { clock: "12:45 PM".into(), ..empty.clone() };
        let both = View { weather: "102°  mixed weather".into(), ..time.clone() };
        for (name, one, other) in [("time", &time, &empty), ("weather", &both, &time)] {
            let lit = changed(&drawn(one), &drawn(other));
            let left = lit.iter().map(|(x, _)| *x).min().unwrap();
            assert!((40..60).contains(&left), "the {name} starts at {left} while {rest:?}");
            assert!(lit.len() > 200 && lit.iter().all(|(x, y)| *x < 430 && *y > 540), "the {name} is not bottom left");
        }
    }
}

#[test]
fn no_state_says_how_to_wake_or_stop_him() {
    let quiet = |(_, view): &(String, View)| matches!(view.phase, Phase::Idle | Phase::Speaking);
    let states: Vec<_> = states().into_iter().filter(quiet).collect();
    let told = without(&states, |view| {
        let bare = View { clock: String::new(), weather: String::new(), staff: String::new(), ..view.clone() };
        drawn(&bare)[640 * 720..].iter().all(|pixel| *pixel == NOTHING)
    });
    assert!(told.is_empty(), "a hint is on the screen: {told:?}");
}

fn sign(view: &View, across: std::ops::Range<usize>) -> Vec<u32> {
    let pixels = drawn(view);
    (632..690).flat_map(|y| across.clone().map(move |x| y * 720 + x)).map(|at| pixels[at]).collect()
}

fn reds(pixels: &[u32]) -> usize {
    pixels.iter().filter(|pixel| **pixel == REDS).count()
}

#[test]
fn camera_on_is_in_words_whenever_the_camera_is_on() {
    let expected = sign(&View { watching: true, ..View::default() }, 412..720);
    let states = states();
    let seeing = |view: &View, muted: bool| View { watching: view.phase != Phase::Looking, muted, ..view.clone() };
    let silent = without(&states, |view| {
        let off = View { phase: if view.phase == Phase::Looking { Phase::Idle } else { view.phase }, ..view.clone() };
        [true, false].iter().all(|muted| {
            let off = View { muted: *muted, ..off.clone() };
            reds(&drawn(&seeing(view, *muted))) >= reds(&drawn(&off)) + 200
        })
    });
    assert!(silent.is_empty(), "the camera is on and the screen does not say so: {silent:?}");
    let covered =
        without(&states, |view| [true, false].iter().all(|muted| sign(&seeing(view, *muted), 412..720) == expected));
    assert!(covered.is_empty() && reds(&expected) > 200, "something covers the camera sign: {covered:?}");
}

#[test]
fn a_muted_microphone_is_in_words_and_never_denies_the_camera() {
    let muted = View { muted: true, ..View::default() };
    let (off, on) = (sign(&muted, 0..400), sign(&View { watching: true, ..muted }, 0..400));
    assert!(off != on && reds(&off) > 100 && reds(&on) > 100, "muted, he says he is not watching while he is");
    let states = states();
    let hidden = without(&states, |view| {
        let muted = |watching: bool| View { muted: true, watching, ..view.clone() };
        let seen = if view.phase == Phase::Looking { &on } else { &off };
        sign(&muted(false), 0..400) == *seen && sign(&muted(true), 0..400) == on
    });
    assert!(hidden.is_empty(), "the screen does not say that he is muted: {hidden:?}");
}

fn blank(view: &View) -> View {
    let empty = |text: &str| if text.is_empty() { String::new() } else { " ".into() };
    let card = view.card.as_ref().map(|card| Card { title: " ".into(), text: " ".into(), ..card.clone() });
    let (caption, staff) = (empty(&view.caption), empty(&view.staff));
    View { caption, staff, clock: " ".into(), weather: " ".into(), card, ..view.clone() }
}

fn settled(view: &View) -> Vec<u32> {
    let (mut canvas, mut face, blank) = (Canvas::new(SCREEN, 0.25).unwrap(), Face::default(), blank(view));
    (0..10).for_each(|_| face.draw(&mut canvas, &blank, 1.0));
    face.draw(&mut canvas, view, 1.0);
    canvas.pixels().collect()
}

fn touches_his_eyes(view: &View) -> bool {
    let (eyes, all) = (settled(&blank(view)), settled(view));
    let is_eye = |x: usize, y: usize| y < 156 && [0x00f0_ece2, 0x00e2_7048].contains(&eyes[y * 180 + x]);
    let written = (0..all.len()).filter(|at| all[*at] != eyes[*at]).map(|at| (at % 180, at / 180));
    let around = |at: usize| at.saturating_sub(1)..=(at + 1).min(179);
    written.into_iter().any(|(x, y)| around(x).any(|x| around(y).any(|y| is_eye(x, y))))
}

#[test]
fn text_never_touches_his_eyes() {
    let mut touched = Vec::new();
    for (name, view) in states().into_iter().filter(|(_, view)| view.rest == Rest::Awake) {
        for (word, mood) in Mood::ALL {
            for toward in [None, Some((-30.0, -25.0)), Some((30.0, -25.0)), Some((0.0, 25.0))] {
                if touches_his_eyes(&View { mood, loudness: 1.0, toward, ..view.clone() }) {
                    touched.push(format!("{name}, {word}, toward {toward:?}"));
                }
            }
        }
    }
    assert!(touched.is_empty(), "text touches the eyes: {touched:?}");
}

fn eyes_only(view: &View) -> Vec<u32> {
    let mut canvas = Canvas::new(SCREEN, 1.0).unwrap();
    let mut face = Face::default();
    (0..30).for_each(|_| face.draw(&mut canvas, view, 1.0));
    canvas.pixels().take(500 * 720).collect()
}

#[test]
fn his_eyes_alone_tell_listening_thinking_and_muted_from_waiting() {
    let states = [
        View::default(),
        View { phase: Phase::Listening, ..View::default() },
        View { phase: Phase::Thinking, ..View::default() },
        View { muted: true, ..View::default() },
    ];
    let upright = |view: &View| {
        let pixels = eyes_only(view);
        let lit: Vec<_> = (0..pixels.len()).filter(|at| pixels[*at] == 0x00f0_ece2).map(|at| at % 720).collect();
        lit.iter().max().unwrap() - lit.iter().min().unwrap()
    };
    let wide = states.each_ref().map(upright);
    assert!(wide[1].abs_diff(wide[0]) > 10, "listening looks like waiting: {wide:?}");
    let rows = states.each_ref().map(|view| {
        let pixels = eyes_only(view);
        let lit: Vec<_> = (0..500).filter(|y| pixels[y * 720..(y + 1) * 720].contains(&0x00f0_ece2)).collect();
        (lit.len(), lit[0])
    });
    let [waiting, _, thinking, muted] = rows;
    assert!(
        thinking.0 + 40 < waiting.0 && muted.0 + 40 < waiting.0,
        "his eyes stay as open as while waiting: {rows:?}"
    );
    assert!(thinking.1 > muted.1 + 60, "thinking looks like muted: {rows:?}");
}

#[test]
fn only_his_eyes_move_while_he_works() {
    let below = |view: &View, now: f64| {
        let mut canvas = Canvas::new(SCREEN, 1.0).unwrap();
        let mut face = Face::default();
        (0..30).for_each(|_| face.draw(&mut canvas, view, now));
        canvas.pixels().collect::<Vec<u32>>()
    };
    let bot = View { busy: true, staff: "Finance is working".into(), ..View::default() };
    let thinking = View { phase: Phase::Thinking, ..View::default() };
    let photo = View { photo: Some(Arc::new(Pixmap::new(640, 480).unwrap())), ..thinking.clone() };
    for view in [&bot, &thinking, &photo] {
        assert!(changed(&below(view, 0.1), &below(view, 0.8)).len() > 200, "his eyes stand still");
    }
    for view in [&bot, &thinking] {
        assert_eq!(below(view, 0.1)[478 * 720..], below(view, 0.8)[478 * 720..], "something else moves");
    }
    assert!(below(&thinking, 0.1)[478 * 720..].iter().all(|pixel| *pixel == NOTHING), "he writes that he thinks");
}

#[test]
fn his_guilt_names_the_step_in_words_that_cover_nothing() {
    let seen =
        View { watching: true, clock: "20:58".into(), weather: "102°  mixed weather".into(), ..View::default() };
    let sign_alone = sign(&seen, 400..720);
    let mut words = Vec::new();
    for step in Step::ALL {
        let guilty = View { guilt: Some(step), ..seen.clone() };
        let told = sign(&guilty, 0..400);
        assert!(sign(&guilty, 400..720) == sign_alone, "{step} covers the camera sign");
        assert!(!words.contains(&told) && told != sign(&seen, 0..400), "the screen does not name {step}");
        words.push(told);
        let photo = Some(Arc::new(Pixmap::new(640, 480).unwrap()));
        let captioned = View { caption: "endless words ".repeat(30), ..guilty.clone() };
        for view in [View { photo, ..captioned.clone() }, captioned, guilty] {
            assert!(!touches_his_eyes(&view), "{step} touches his eyes");
        }
    }
}

#[test]
fn he_looks_guilty_only_while_nothing_else_is_going_on() {
    let guilty = |view: &View| View { guilt: Some(Step::Thinking), ..view.clone() };
    assert!(eyes_only(&guilty(&View::default())) != eyes_only(&View::default()));
    for (word, mood) in Mood::ALL {
        let feels = View { mood, ..View::default() };
        assert!(eyes_only(&feels) != eyes_only(&guilty(&feels)), "guilty looks like {word}");
    }
    let changes = |view: &View| drawn(view) != drawn(&guilty(view));
    let mut states = states();
    states.retain(|(_, view)| view.phase != Phase::Idle || view.rest != Rest::Awake || view.card.is_some());
    states.push(("muted".into(), View { muted: true, ..View::default() }));
    let changed: Vec<_> = states.iter().filter(|(_, view)| changes(view)).map(|(name, _)| name).collect();
    assert!(states.len() > 40 && changed.is_empty(), "guilt shows over: {changed:?}");
}

#[test]
fn every_step_of_his_anger_has_its_own_face_that_no_words_touch() {
    let steps = [Poke::Look, Poke::Annoyed, Poke::Mad, Poke::Forgiven];
    let mut seen = vec![eyes_only(&View::default())];
    for poke in steps {
        let view = View { poked: Some(poke), ..View::default() };
        let face = eyes_only(&view);
        assert!(!seen.contains(&face), "{poke:?} looks like another step");
        seen.push(face);
        let speaks = View { phase: Phase::Speaking, loudness: 1.0, caption: "endless words ".repeat(30), ..view };
        assert!(!touches_his_eyes(&speaks), "{poke:?} touches the words");
    }
}

#[test]
fn no_game_covers_the_time_the_weather_or_the_camera_sign() {
    let (clock, weather) = ("12:45 PM".into(), "102°  mixed weather".into());
    let view = View { company: Company::Bored, watching: true, clock, weather, ..View::default() };
    let mut canvas = Canvas::new(SCREEN, 0.25).unwrap();
    Face::default().draw(&mut canvas, &view, 1.0);
    let words: Vec<u32> = canvas.pixels().skip(131 * 180).collect();
    for (act, pick) in ACTS.iter().filter(|act| act.kind == Kind::Bored).flat_map(|act| [(act, 0.0), (act, 0.7)]) {
        let mut face = Face::default();
        face.play_by_hand(Some((act, pick)), 1.0);
        for frame in (0..600).take_while(|frame| act.runs(*frame as f32 / 30.0, pick)) {
            face.draw(&mut canvas, &view, 1.0 + frame as f64 / 30.0);
            assert!(canvas.pixels().skip(131 * 180).eq(words.iter().copied()), "{} at frame {frame}", act.name);
        }
    }
}

#[test]
fn a_poke_in_the_eye_squeezes_that_eye_shut_wherever_it_is() {
    let height = |pixels: &[u32], left: bool| {
        let lit = |y: &usize| (0..720).any(|x| (x < 360) == left && pixels[y * 720 + x] == 0x00f0_ece2);
        (0..500).filter(lit).count()
    };
    let poked = |at: Option<(f32, f32)>| {
        let (mut canvas, mut face) = (Canvas::new(SCREEN, 1.0).unwrap(), Face::default());
        face.draw(&mut canvas, &View::default(), 1.0);
        face.touched(at, 1.0);
        (0..4).for_each(|_| face.draw(&mut canvas, &View::default(), 1.05));
        let pixels: Vec<u32> = canvas.pixels().collect();
        [height(&pixels, true), height(&pixels, false)]
    };
    let [left, right] = poked(Some((259.0, 290.0)));
    assert!(left + 60 < right, "{left} and {right}");
    let [left, right] = poked(Some((461.0, 330.0)));
    assert!(right + 60 < left, "{left} and {right}");
    for beside in [None, Some((360.0, 290.0)), Some((259.0, 480.0)), Some((40.0, 40.0))] {
        let [left, right] = poked(beside);
        assert!(left.abs_diff(right) < 12 && left > 200, "{beside:?}: {left} and {right}");
    }
}

#[test]
fn no_reaction_or_expression_beside_a_caption_touches_the_words() {
    let words = "endless words ".repeat(30);
    let speaks = |mood: Mood| View { phase: Phase::Speaking, mood, loudness: 1.0, ..View::default() };
    let moods = [Mood::Doubtful, Mood::Playful, Mood::Amused, Mood::Relieved];
    let mut plays = moods.map(|mood| (format!("{mood:?}"), View::default(), speaks(mood))).to_vec();
    let hears = View { phase: Phase::Listening, toward: Some((0.0, -25.0)), loudness: 1.0, ..View::default() };
    plays.push(("Got it".into(), hears.clone(), View { phase: Phase::Thinking, ..hears }));
    for (name, before, during) in plays {
        let play = |caption: &str| {
            let (mut canvas, mut face) = (Canvas::new(SCREEN, 0.25).unwrap(), Face::default());
            let mut draw = |frame: i32| {
                let view = View { caption: caption.into(), ..if frame < 30 { &before } else { &during }.clone() };
                face.draw(&mut canvas, &view, 1.0 + f64::from(frame) / 30.0);
                canvas.pixels().collect::<Vec<u32>>()
            };
            (0..120).map(&mut draw).skip(30).collect::<Vec<_>>()
        };
        for (frame, (eyes, all)) in play(" ").iter().zip(play(&words)).enumerate() {
            let low = eyes[118 * 180..157 * 180].iter().any(|pixel| *pixel != NOTHING);
            assert!(!low, "{name} reaches the words at frame {frame}");
            assert!(all[..118 * 180] == eyes[..118 * 180], "the words reach {name} at frame {frame}");
        }
    }
}

#[test]
fn the_sign_of_what_he_sends_has_a_strip_of_its_own_in_every_state() {
    const STRIP: usize = 676 * 720;
    let (longest, _) = Sending::all().map(|one| (one, one.to_string().len())).max_by_key(|(_, long)| *long).unwrap();
    let watching = |view: View| View { watching: true, ..view };
    let guilty = View { guilt: Some(Step::Thinking), ..View::default() };
    let muted = View { muted: true, ..View::default() };
    let more = [("guilty".into(), guilty), ("muted".into(), muted)];
    for (name, view) in states().into_iter().chain(more).map(|(name, view)| (name, watching(view))) {
        let (without, with) = (drawn(&view), drawn(&View { sending: Some(longest), ..view }));
        assert!(without[STRIP..].iter().all(|pixel| *pixel == NOTHING), "{name} reaches into the strip");
        assert!(with[..STRIP] == without[..STRIP], "the sign covers something: {name}");
        assert!(with[STRIP..] != without[STRIP..], "no sign: {name}");
    }
}

#[test]
fn every_kind_of_sending_has_a_sign_of_its_own_that_fits_on_the_screen() {
    let mut seen = Vec::new();
    for sending in Sending::all() {
        let sign = drawn(&View { sending: Some(sending), ..View::default() });
        let edge = |at: &usize| at % 720 >= 720 - EDGE as usize || at / 720 >= 716;
        assert!((0..sign.len()).filter(edge).all(|at| sign[at] == NOTHING), "{sending} is cut off");
        assert!(!seen.contains(&sign), "{sending} looks like another one");
        seen.push(sign);
    }
}
