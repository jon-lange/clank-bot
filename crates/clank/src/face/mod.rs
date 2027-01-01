mod acts;
mod canvas;
pub mod desk;
mod eyes;
pub mod fit;
mod games;
pub mod list;
mod marks;
pub mod panel;
pub mod remote;
mod stage;
pub mod window;

pub use crate::face::acts::{ACTS, Act, Kind};
use crate::face::canvas::{Area, BLACK, Bent, CORAL, GREEN, GREY, RED, Rgb, SOFT, WHITE, Word};
pub use crate::face::canvas::{Canvas, SCREEN};
use crate::face::eyes::{Eyes, Place};
use crate::face::stage::Stage;
use crate::state::{Card, Phase, Rest, Sender, View};

const COLORS: [Rgb; 6] = [CORAL, [95, 168, 211], [108, 194, 74], [236, 180, 72], [169, 132, 220], [224, 122, 160]];
const EDGE: f32 = 44.0;
const ACROSS: f32 = SCREEN.0 - 2.0 * EDGE;
const EYES: f32 = 290.0;
const BOTTOM: f32 = 630.0;
const SMALL: f32 = 42.0;
const LOWEST: f32 = 680.0;
const TINY: f32 = 30.0;
const BADGE: f32 = 92.0;

fn words(text: &str, color: Rgb) -> impl Iterator<Item = Word> {
    text.split_whitespace().map(move |word| (word.to_owned(), color))
}

const LARGE: Place = Place { x: 360.0, y: EYES, scale: 1.3, toward: None };

pub struct Face {
    eyes: Eyes,
    stage: Stage,
}

impl Default for Face {
    fn default() -> Self {
        Self::new(CORAL, true)
    }
}

impl Face {
    pub fn new(accent: Rgb, lively: bool) -> Self {
        Self { eyes: Eyes::new(accent), stage: Stage::new(lively) }
    }

    pub fn play_by_hand(&mut self, act: Option<(&'static Act, f32)>, now: f64) {
        self.stage.play_by_hand(act, now);
    }

    pub fn touched(&mut self, at: Option<(f32, f32)>, now: f64) {
        self.stage.touched(at.and_then(|(x, y)| self.eyes.touched(x, y, &LARGE)), now);
    }

    pub fn draw(&mut self, canvas: &mut Canvas, view: &View, now: f64) {
        let (look, now) = (self.stage.look(view, now), now as f32);
        canvas.clear(BLACK);
        if view.rest != Rest::Awake {
            self.eyes.sleep();
            return asleep(canvas, view);
        }
        let corner = Place { x: 590.0, y: 578.0, scale: 0.34, toward: Some((-60.0, -40.0)) };
        let place = if let Some(photo) = &view.photo {
            let fit = (ACROSS / photo.width() as f32).min(380.0 / photo.height() as f32);
            let (width, height) = (photo.width() as f32 * fit, photo.height() as f32 * fit);
            canvas.image(photo, 360.0 - width / 2.0, 214.0 - height / 2.0, fit, fit);
            corner
        } else if let Some(shown) = &view.card {
            card(canvas, shown, now);
            corner
        } else {
            LARGE
        };
        self.eyes.draw(canvas, view, now, &place, look);
        if view.card.is_none() {
            says(canvas, view, self.eyes.accent);
        }
        status(canvas, view);
    }
}

fn color_of(name: &str) -> Rgb {
    let sum = name.bytes().fold(7usize, |sum, letter| sum.wrapping_mul(31).wrapping_add(usize::from(letter)));
    COLORS[sum % COLORS.len()]
}

fn badge(canvas: &mut Canvas, card: &Card, now: f32) {
    let color = color_of(card.title.split_whitespace().next().unwrap_or_default());
    let (x, y) = (EDGE + BADGE / 2.0, EDGE + BADGE / 2.0);
    if card.from == Sender::App {
        canvas.rounded(EDGE, EDGE, BADGE, BADGE, 30.0, color);
        let letter: String = card.title.chars().take(1).flat_map(char::to_uppercase).collect();
        let wide = canvas.text_width(&letter, 60.0);
        return canvas.text(&letter, x - wide / 2.0, y - 36.0, 60.0, BLACK);
    }
    canvas.circle(x, y, BADGE / 2.0, color, None);
    let look = (now * 0.8).sin() * 5.0;
    for side in [-1.0, 1.0] {
        let eye = Bent {
            x: x + 13.0 + side * 10.0 + look,
            y: y - 8.0,
            across: 2.5,
            down: -13.0,
            bend: 0.0,
            thick: 9.0,
            open: 1.0,
        };
        canvas.bent(&eye, BLACK);
    }
}

fn card(canvas: &mut Canvas, card: &Card, now: f32) {
    let color = color_of(card.title.split_whitespace().next().unwrap_or_default());
    let title: Vec<Word> = words(&card.title, if card.from == Sender::Clank { WHITE } else { color }).collect();
    if card.from == Sender::Clank {
        let whole = Area { x: EDGE, y: 40.0, width: ACROSS, height: 440.0 };
        return canvas.message(&title, &whole, &[96.0, 84.0, 72.0, 60.0, 50.0, 42.0]);
    }
    badge(canvas, card, now);
    let beside = Area { x: EDGE + BADGE + 24.0, y: EDGE + 18.0, width: ACROSS - BADGE - 24.0, height: 60.0 };
    canvas.message(&title, &beside, &[48.0, 40.0, 32.0]);
    let below = Area { x: EDGE, y: 170.0, width: ACROSS, height: 340.0 };
    let text: Vec<Word> = words(&card.text, WHITE).collect();
    canvas.message(&text, &below, &[72.0, 60.0, 50.0, 42.0, 36.0]);
}

fn asleep(canvas: &mut Canvas, view: &View) {
    for side in [-1.0, 1.0] {
        let lid =
            Bent { x: 360.0 + side * 135.0, y: EYES, across: 130.0, down: 0.0, bend: 30.0, thick: 16.0, open: 1.0 };
        canvas.bent(&lid, GREY);
    }
    canvas.text(&view.clock, EDGE, 540.0, 84.0, GREY);
    if view.muted {
        muted(canvas, view);
    } else {
        canvas.text(&view.weather, EDGE, BOTTOM, SMALL, GREY);
    }
    camera(canvas, view);
    sending(canvas, view);
}

fn is_calm(view: &View) -> bool {
    view.phase == Phase::Idle && view.caption.is_empty() && view.card.is_none() && view.photo.is_none()
}

fn says(canvas: &mut Canvas, view: &View, accent: Rgb) {
    let across = if view.photo.is_some() { 400.0 } else { ACROSS };
    let on_a_call = view.phase == Phase::Listening && view.line.is_some();
    if !on_a_call && !view.caption.is_empty() {
        let caption: Vec<Word> = words(&view.caption, SOFT).collect();
        let area = Area { x: EDGE, y: 478.0, width: across, height: 150.0 };
        return canvas.message(&caption, &area, &[SMALL, 36.0, 30.0]);
    }
    let staff = canvas.shortened(&view.staff, across, SMALL);
    canvas.text(&staff, EDGE, 570.0, SMALL, accent);
}

fn muted(canvas: &mut Canvas, view: &View) {
    canvas.circle(EDGE + 13.0, BOTTOM + 25.0, 11.0, RED, Some(4.0));
    let bar = Bent { x: EDGE + 13.0, y: BOTTOM + 25.0, across: 15.0, down: 15.0, bend: 0.0, thick: 4.0, open: 1.0 };
    canvas.bent(&bar, RED);
    let words = if is_seeing(view) { "Not listening" } else { "Not listening or watching" };
    canvas.text(words, EDGE + 40.0, BOTTOM, SMALL, SOFT);
}

fn guilty(canvas: &mut Canvas, view: &View) {
    let words = view.guilt.map(|step| format!("{step} failed")).unwrap_or_default();
    canvas.text(&words, EDGE, BOTTOM, SMALL, SOFT);
}

fn is_seeing(view: &View) -> bool {
    view.watching || view.phase == Phase::Looking
}

fn camera(canvas: &mut Canvas, view: &View) {
    if is_seeing(view) {
        let left = SCREEN.0 - EDGE - canvas.text_width("Camera on", SMALL);
        canvas.circle(left - 24.0, BOTTOM + 25.0, 11.0, RED, None);
        canvas.text("Camera on", left, BOTTOM, SMALL, SOFT);
    }
}

fn sending(canvas: &mut Canvas, view: &View) {
    let Some(sending) = view.sending else { return };
    let (x, y) = (EDGE + 13.0, LOWEST + 16.0);
    for (x, y, across, down) in [(x, y, 0.0, 20.0), (x - 4.0, y - 6.0, 8.0, -8.0), (x + 4.0, y - 6.0, 8.0, 8.0)] {
        canvas.bent(&Bent { x, y, across, down, bend: 0.0, thick: 3.0, open: 1.0 }, GREY);
    }
    canvas.text(&sending.to_string(), EDGE + 40.0, LOWEST, TINY, GREY);
}

fn status(canvas: &mut Canvas, view: &View) {
    let calm = is_calm(view);
    let alone = calm && view.staff.is_empty();
    if alone {
        canvas.text(&view.clock, EDGE, 540.0, 84.0, SOFT);
    }
    match view.phase {
        _ if view.muted => muted(canvas, view),
        _ if view.is_guilty() => guilty(canvas, view),
        Phase::Listening => {
            canvas.circle(EDGE + 11.0, BOTTOM + 25.0, 11.0 + 5.0 * view.loudness, GREEN, None);
            canvas.text("Listening", EDGE + 40.0, BOTTOM, SMALL, GREEN);
        }
        _ if alone => canvas.text(&view.weather, EDGE, BOTTOM, SMALL, GREY),
        _ if calm => canvas.text(&view.clock, EDGE, BOTTOM, SMALL, GREY),
        _ => {}
    }
    camera(canvas, view);
    sending(canvas, view);
}

fn signs(canvas: &mut Canvas, view: &View) {
    let signs = View {
        phase: view.phase,
        muted: view.muted,
        watching: view.watching,
        sending: view.sending,
        ..View::default()
    };
    status(canvas, &signs);
}

#[cfg(test)]
mod screen_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Mood;

    #[test]
    fn every_mood_has_its_own_face() {
        let mut faces: Vec<Vec<u32>> = Vec::new();
        for (name, mood) in Mood::ALL {
            let mut canvas = Canvas::new(SCREEN, 1.0).unwrap();
            let (view, mut face) = (View { mood, phase: Phase::Speaking, ..View::default() }, Face::default());
            (0..18).for_each(|frame| face.draw(&mut canvas, &view, 1.0 + f64::from(frame) / 30.0));
            let pixels: Vec<u32> = canvas.pixels().collect();
            assert!(name == "neutral" || !faces.contains(&pixels), "{name} looks like another mood");
            faces.push(pixels);
        }
    }

    #[test]
    fn a_character_has_its_own_color() {
        let view = View { staff: "Inbox is working".into(), ..View::default() };
        let drawn = |color: Rgb| {
            let mut canvas = Canvas::new(SCREEN, 1.0).unwrap();
            Face::new(color, true).draw(&mut canvas, &view, 1.0);
            canvas.pixels().filter(|pixel| pixel.to_be_bytes()[1..] == color).count()
        };
        assert!(drawn([95, 168, 211]) > 50 && drawn(CORAL) > 50);
    }

    #[test]
    fn a_message_is_as_large_as_it_can_be_and_never_reaches_the_eyes() {
        let lowest = |text: &str| {
            let mut canvas = Canvas::new(SCREEN, 1.0).unwrap();
            let area = Area { x: 44.0, y: 34.0, width: 632.0, height: 316.0 };
            canvas.message(&words(text, WHITE).collect::<Vec<_>>(), &area, &[72.0, 35.0]);
            canvas.pixels().collect::<Vec<_>>().iter().rposition(|pixel| *pixel != 0).unwrap() / 720
        };
        assert!(lowest("Tea") > 34 + 40);
        assert!((250..350).contains(&lowest(&"endless ".repeat(200))));
    }

    #[test]
    fn long_text_stays_on_the_screen_and_says_something() {
        let drawn = |title: &str, text: &str, staff: &str| {
            let card = Card { title: title.into(), text: text.into(), from: Sender::App };
            let card = staff.is_empty().then_some(card);
            let mut canvas = Canvas::new(SCREEN, 1.0).unwrap();
            let view = View { card, staff: staff.into(), watching: true, ..View::default() };
            Face::default().draw(&mut canvas, &view, 1.0);
            canvas.pixels().collect::<Vec<_>>()
        };
        let lit = |pixels: &[u32], across: std::ops::Range<usize>, down: std::ops::Range<usize>| {
            down.flat_map(|y| across.clone().map(move |x| y * 720 + x)).filter(|at| pixels[*at] != 0x0010_1114).count()
        };
        let link =
            drawn("Post", "Track https://www.example.com/track/parcel/1234567890/abcdefghij/today?code=4411", "");
        assert_eq!(lit(&link, 690..720, 0..720), 0);
        let title = drawn("com.example.averyverylongapplicationname Alerts", "Hi", "");
        assert!(lit(&title, 300..690, 60..120) > 50 && lit(&title, 690..720, 0..720) == 0);
        let staff = drawn("", "", "Finance: reading your statements, Inbox: looking for the invoice");
        assert_eq!(lit(&staff, 690..720, 0..720), 0);
    }

    #[test]
    fn emoji_never_become_broken_boxes() {
        let canvas = Canvas::new(SCREEN, 1.0).unwrap();
        let missing = |letter: &char| ab_glyph::Font::glyph_id(canvas.font_for(*letter), *letter).0 == 0;
        assert_eq!(canvas.drawable("🙂❤\u{fe0f}👍🏽🎉😂🫠").collect::<String>(), "😊❤👍🎉😂•");
        assert!(!"😊❤👍🎉😂•".chars().any(|letter| missing(&letter)));
    }

    #[test]
    fn the_robot_always_admits_that_its_camera_is_on() {
        let reds = |view: View| {
            let mut canvas = Canvas::new(SCREEN, 1.0).unwrap();
            Face::default().draw(&mut canvas, &view, 1.0);
            canvas.pixels().filter(|pixel| *pixel == 0x00e6_463c).count()
        };
        for phase in [Phase::Idle, Phase::Listening, Phase::Thinking, Phase::Speaking] {
            assert!(reds(View { phase, watching: true, staff: "x".repeat(300), ..View::default() }) > 200);
            assert_eq!(reds(View { phase, ..View::default() }), 0);
        }
    }

    #[test]
    fn asleep_he_shows_only_the_time_and_a_muted_microphone() {
        let drawn = |muted: bool| {
            let mut canvas = Canvas::new(SCREEN, 1.0).unwrap();
            let view = View { rest: Rest::Asked, clock: "22:41".into(), muted, ..View::default() };
            Face::default().draw(&mut canvas, &view, 1.0);
            let pixels: Vec<u32> = canvas.pixels().collect();
            (pixels.contains(&0x00f0_ece2), pixels.contains(&0x0078_7a80), pixels.contains(&0x00e6_463c))
        };
        assert_eq!((drawn(false), drawn(true)), ((false, true, false), (false, true, true)));
    }

    #[test]
    fn the_time_and_the_weather_are_large_only_while_nothing_else_is_shown() {
        let drawn = |view: View| {
            let mut canvas = Canvas::new(SCREEN, 1.0).unwrap();
            Face::default().draw(&mut canvas, &view, 1.0);
            let pixels: Vec<u32> = canvas.pixels().collect();
            pixels[540 * 720..625 * 720].iter().filter(|pixel| **pixel != 0x0010_1114).count()
        };
        let large = |view: View| drawn(View { clock: "08:15".into(), ..view.clone() }) > drawn(view) + 200;
        let card = Card { title: "Tea".into(), text: String::new(), from: Sender::Clank };
        assert!(large(View::default()) && !large(View { staff: "Inbox is working".into(), ..View::default() }));
        assert!(!large(View { phase: Phase::Thinking, ..View::default() }));
        assert!(!large(View { card: Some(card), ..View::default() }));
    }

    #[test]
    fn long_words_stay_inside_the_screen() {
        let mut canvas = Canvas::new(SCREEN, 1.0).unwrap();
        let view = View { caption: "endless ".repeat(200), staff: "x".repeat(300), ..View::default() };
        Face::default().draw(&mut canvas, &view, 1.0);
        for from in [Sender::Bot, Sender::App, Sender::Clank] {
            let text = format!("{} 日本 🙂 {}", "x".repeat(300), "endless ".repeat(200));
            let card = Some(Card { title: "🙂 endless ".repeat(9), text, from });
            Face::default().draw(&mut canvas, &View { card, ..View::default() }, 1.0);
        }
    }
}
