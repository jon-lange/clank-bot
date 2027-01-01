use crate::brain::list::{Page, from_whom};
use crate::brain::memory::Note;
use crate::brain::recall::shown;
use crate::face::canvas::{Area, BLACK, CORAL, Canvas, Rgb, SCREEN, SOFT, WHITE};
use crate::face::{signs, words};
use crate::state::View;
use jiff::ZonedDateTime;

const LEFT: f32 = 44.0;
const RIGHT: f32 = SCREEN.0 - LEFT;
const ACROSS: f32 = RIGHT - LEFT;
const FIRST_ROW: f32 = 112.0;
const ROW: f32 = 126.0;
const ROWS_APART: f32 = 134.0;
const TO_NOTE: f32 = 92.0;
const BUTTONS: f32 = 524.0;
const TALL: f32 = 88.0;
const ROUND: f32 = 28.0;
const LARGE: f32 = 48.0;
const NOTE: f32 = 38.0;
const SMALL: f32 = 30.0;
const MANY_PAGES: usize = 10;
const PALE: Rgb = [172, 173, 178];
const SHELL: Rgb = [52, 53, 57];
const PAPER: Rgb = [30, 31, 35];
const COVERED: &str = "About health. Tap to read it.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Close,
    Row(usize),
    Page(usize),
    Forget,
    Keep,
}

struct Button {
    target: Target,
    label: &'static str,
    area: Area,
}

fn button(target: Target, label: &'static str, left: f32, width: f32) -> Button {
    Button { target, label, area: Area { x: left, y: BUTTONS, width, height: TALL } }
}

fn buttons(page: &Page) -> Vec<Button> {
    if page.picked.is_some() {
        let half = (ACROSS - 16.0) / 2.0;
        return vec![
            button(Target::Keep, "Keep it", LEFT, half),
            button(Target::Forget, "Forget it", LEFT + half + 16.0, half),
        ];
    }
    let close = Area { x: RIGHT - 160.0, y: 20.0, width: 160.0, height: 76.0 };
    let mut buttons = vec![Button { target: Target::Close, label: "Close", area: close }];
    let (at, last) = (page.at, page.pages - 1);
    let many = page.pages > MANY_PAGES;
    let wide = if many { 132.0 } else { 190.0 };
    if at > 0 {
        buttons.push(button(Target::Page(at - 1), "Newer", LEFT, wide));
    }
    if at < last {
        buttons.push(button(Target::Page(at + 1), "Older", RIGHT - wide, wide));
    }
    if many && at > 1 {
        buttons.push(button(Target::Page(at.saturating_sub(MANY_PAGES)), "−10", LEFT + wide + 8.0, 84.0));
    }
    if many && at + 1 < last {
        buttons.push(button(Target::Page((at + MANY_PAGES).min(last)), "+10", RIGHT - wide - 92.0, 84.0));
    }
    buttons
}

fn row(at: usize) -> Area {
    Area { x: LEFT, y: FIRST_ROW + at as f32 * ROWS_APART, width: ACROSS, height: ROW }
}

fn is_inside(area: &Area, (x, y): (f32, f32)) -> bool {
    (area.x..area.x + area.width).contains(&x) && (area.y..area.y + area.height).contains(&y)
}

pub fn target(page: &Page, at: (f32, f32)) -> Option<Target> {
    let pressed = buttons(page).into_iter().find(|button| is_inside(&button.area, at)).map(|button| button.target);
    let rows = if page.picked.is_some() { 0 } else { page.rows.len() };
    pressed.or_else(|| (0..rows).find(|one| is_inside(&row(*one), at)).map(Target::Row))
}

fn box_of(canvas: &mut Canvas, area: &Area, color: Rgb) {
    canvas.rounded(area.x, area.y, area.width, area.height, ROUND, color);
}

fn draw_button(canvas: &mut Canvas, button: &Button, is_held: bool) {
    let (fill, letters) = match button.target {
        _ if is_held => (WHITE, BLACK),
        Target::Forget => (CORAL, BLACK),
        _ => (SHELL, WHITE),
    };
    box_of(canvas, &button.area, fill);
    let size = if button.area.width < 250.0 { 40.0 } else { LARGE };
    let left = button.area.x + (button.area.width - canvas.text_width(button.label, size)) / 2.0;
    canvas.text(button.label, left, button.area.y + (button.area.height - size * 1.16) / 2.0, size, letters);
}

fn from(note: &Note) -> String {
    let from = from_whom(note, ZonedDateTime::now().date());
    let mut letters = from.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

fn draw_row(canvas: &mut Canvas, at: usize, note: &Note, is_held: bool) {
    let area = row(at);
    let (fill, letters, pale) = if is_held { (WHITE, BLACK, BLACK) } else { (PAPER, WHITE, SOFT) };
    box_of(canvas, &area, fill);
    let number = (at + 1).to_string();
    let middle = area.x + (TO_NOTE - canvas.text_width(&number, 64.0)) / 2.0;
    canvas.text(&number, middle, area.y + (ROW - 74.0) / 2.0, 64.0, if is_held { BLACK } else { CORAL });
    let note_shown = shown(note);
    let (text, color) = if note_shown.is_covered { (COVERED, pale) } else { (note_shown.text.as_str(), letters) };
    let (left, width) = (area.x + TO_NOTE, ACROSS - TO_NOTE - 20.0);
    let text: Vec<_> = words(text, color).collect();
    let is_short = canvas.wrap(&text, width, NOTE).len() == 1;
    let top = area.y + if is_short { 20.0 } else { 7.0 };
    let size = if is_short { NOTE } else { 33.0 };
    canvas.message(&text, &Area { x: left, y: top, width, height: 79.0 }, &[size]);
    let below = top + if is_short { 50.0 } else { 78.0 };
    let from = canvas.shortened(&from(note), width, SMALL);
    canvas.text(&from, left, below, SMALL, if is_held { BLACK } else { PALE });
}

fn draw_picked(canvas: &mut Canvas, note: &Note) {
    canvas.text("Forget this note?", LEFT, 28.0, 60.0, WHITE);
    let area = Area { x: LEFT, y: 124.0, width: ACROSS, height: 340.0 };
    let text = shown(note).text;
    let text: Vec<_> = words(&text, SOFT).collect();
    canvas.message(&text, &area, &[60.0, 50.0, 42.0, 36.0, SMALL]);
    let from = canvas.shortened(&from(note), ACROSS, SMALL);
    canvas.text(&from, LEFT, 474.0, SMALL, PALE);
}

pub fn draw(canvas: &mut Canvas, page: &Page, held: Option<Target>, view: &View) {
    canvas.clear(BLACK);
    if let Some(note) = &page.picked {
        draw_picked(canvas, note);
    } else {
        let some = format!("{} of {} notes", page.fits, page.total);
        let title = page.word.unwrap_or(if page.fits < page.total { &some } else { "My notes" });
        let size = if title.len() > 12 { LARGE } else { 60.0 };
        canvas.text(title, LEFT, 58.0 - size * 0.58, size, WHITE);
        for (at, note) in page.rows.iter().enumerate() {
            draw_row(canvas, at, note, held == Some(Target::Row(at)));
        }
        if page.rows.is_empty() {
            let words: Vec<_> =
                words("Nothing here yet. Say \"remember\", and I keep what you tell me.", SOFT).collect();
            canvas.message(&words, &Area { x: LEFT, y: 200.0, width: ACROSS, height: 260.0 }, &[LARGE]);
        } else {
            let place = format!("{} of {}", page.at + 1, page.pages);
            let left = (SCREEN.0 - canvas.text_width(&place, 36.0)) / 2.0;
            canvas.text(&place, left, BUTTONS + 22.0, 36.0, SOFT);
        }
    }
    for button in buttons(page) {
        draw_button(canvas, &button, held == Some(button.target));
    }
    signs(canvas, view);
}

#[cfg(test)]
mod tests;
