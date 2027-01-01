use crate::brain::list::Page;
use crate::face::canvas::{BLACK, CORAL, Canvas, Rgb, SCREEN, SOFT, WHITE};
use crate::face::list::{self, Target};
use crate::face::signs;
use crate::robot::Shared;
use crate::state::View;
use std::time::{Duration, Instant};

const HOLD: Duration = Duration::from_secs(2);
const STRAY: f32 = 80.0;
const STAYS: Duration = Duration::from_secs(10);
const SETTLES: Duration = Duration::from_millis(500);
const LEFT: f32 = 44.0;
const TALL: f32 = 200.0;
const ROUND: f32 = 48.0;
const LETTERS: f32 = 84.0;
const SHELL: Rgb = [52, 53, 57];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    TurnOff,
    Cancel,
}

impl Choice {
    const ALL: [Self; 2] = [Self::TurnOff, Self::Cancel];

    fn top(self) -> f32 {
        match self {
            Self::TurnOff => 142.0,
            Self::Cancel => 366.0,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::TurnOff => "Turn off",
            Self::Cancel => "Cancel",
        }
    }

    fn at((x, y): (f32, f32)) -> Option<Self> {
        let inside = |choice: &Self| (choice.top()..choice.top() + TALL).contains(&y);
        Self::ALL.into_iter().find(inside).filter(|_| (LEFT..SCREEN.0 - LEFT).contains(&x))
    }
}

#[derive(Clone, Copy, Default)]
enum Hand {
    #[default]
    Up,
    Touching(Instant, Option<(f32, f32)>),
    Choosing(Option<Choice>),
    OnTheList(Instant, Option<Target>),
    Spent,
}

fn strayed(from: Option<(f32, f32)>, at: Option<(f32, f32)>) -> bool {
    from.zip(at).is_some_and(|(from, at)| (from.0 - at.0).hypot(from.1 - at.1) > STRAY)
}

#[derive(Default)]
pub struct Panel {
    hand: Hand,
    closes: Option<Instant>,
    shown: Option<Page>,
    changed: Option<Instant>,
}

impl Panel {
    pub fn is_open(&self) -> bool {
        self.closes.is_some()
    }

    pub fn notes(&self) -> Option<&Page> {
        self.shown.as_ref()
    }

    pub fn held(&self) -> Option<Target> {
        if let Hand::OnTheList(_, target) = self.hand { target } else { None }
    }

    fn follow_the_list(&mut self, robot: &Shared, now: Instant) {
        let shown = robot.open_notes(now);
        let same = |one: &Page, other: &Page| (&one.rows, &one.picked) == (&other.rows, &other.picked);
        let (is_same, only_turned) = match (&shown, &self.shown) {
            (Some(new), Some(old)) => (same(new, old), new.at != old.at && new.picked == old.picked),
            (new, old) => (new.is_none() && old.is_none(), false),
        };
        if !is_same {
            self.changed = (!only_turned).then_some(now);
            if !matches!(self.hand, Hand::Up | Hand::Choosing(_)) {
                self.hand = Hand::Spent;
            }
        }
        self.shown = shown;
    }

    fn target(&self, at: Option<(f32, f32)>, now: Instant) -> Option<Target> {
        let is_settled = self.changed.is_none_or(|changed| now.duration_since(changed) >= SETTLES);
        self.shown.as_ref().filter(|_| is_settled).zip(at).and_then(|(page, at)| list::target(page, at))
    }

    fn touch_the_list(&self, robot: &Shared, target: Target, now: Instant) {
        let Some(page) = &self.shown else { return };
        match target {
            Target::Close => robot.notes.close(now),
            Target::Page(at) => robot.notes.turn_to(at, now),
            Target::Keep => robot.notes.keep_it(now),
            Target::Forget => robot.forget_the_note(now),
            Target::Row(row) => page.rows.get(row).into_iter().for_each(|note| robot.notes.pick(note, now)),
        }
    }

    pub fn step(&mut self, robot: &Shared, down: bool, at: Option<(f32, f32)>, now: Instant) -> bool {
        self.follow_the_list(robot, now);
        let began = down && matches!(self.hand, Hand::Up);
        let closed = robot.goes_off() || self.closes.take_if(|closes| now >= *closes).is_some();
        if closed {
            self.closes = None;
            self.hand = if down { Hand::Spent } else { Hand::Up };
            return false;
        }
        self.hand = match (self.hand, down) {
            (Hand::Up, true) if self.is_open() => {
                self.closes = Some(now + STAYS);
                Hand::Choosing(at.and_then(Choice::at))
            }
            (Hand::Up, true) if self.shown.is_some() => Hand::OnTheList(now, self.target(at, now)),
            (Hand::Up, true) => Hand::Touching(now, at),
            (Hand::Touching(_, from), true) if strayed(from, at) => {
                robot.tap();
                Hand::Spent
            }
            (Hand::Touching(since, _), true) if now.duration_since(since) >= HOLD => {
                self.closes = Some(now + STAYS);
                Hand::Spent
            }
            (Hand::OnTheList(since, _), true) if now.duration_since(since) >= HOLD => {
                self.closes = Some(now + STAYS);
                Hand::Spent
            }
            (Hand::OnTheList(since, target), true) => {
                Hand::OnTheList(since, target.filter(|target| self.target(at, now) == Some(*target)))
            }
            (Hand::OnTheList(_, Some(target)), false) => {
                self.touch_the_list(robot, target, now);
                Hand::Up
            }
            (Hand::Choosing(choice), true) => {
                Hand::Choosing(choice.filter(|choice| at.is_some_and(|at| Choice::at(at) == Some(*choice))))
            }
            (hand, true) => hand,
            (Hand::Touching(..), false) => {
                robot.tap();
                Hand::Up
            }
            (Hand::Choosing(Some(choice)), false) => {
                self.closes = None;
                if choice == Choice::TurnOff {
                    robot.press_turn_off();
                }
                Hand::Up
            }
            (_, false) => Hand::Up,
        };
        began && !self.is_open() && self.shown.is_none()
    }

    pub fn draw(&self, canvas: &mut Canvas, view: &View, own_pi: bool) {
        canvas.clear(BLACK);
        canvas.text("Turn me off?", LEFT, 36.0, 72.0, WHITE);
        for choice in Choice::ALL {
            let held = matches!(self.hand, Hand::Choosing(Some(held)) if held == choice);
            let (fill, letters) = match choice {
                _ if held => (WHITE, BLACK),
                Choice::TurnOff => (CORAL, BLACK),
                Choice::Cancel => (SHELL, WHITE),
            };
            canvas.rounded(LEFT, choice.top(), SCREEN.0 - 2.0 * LEFT, TALL, ROUND, fill);
            let left = (SCREEN.0 - canvas.text_width(choice.label(), LETTERS)) / 2.0;
            canvas.text(choice.label(), left, choice.top() + 56.0, LETTERS, letters);
        }
        if !own_pi {
            canvas.text("This computer stays on.", LEFT, 578.0, 36.0, SOFT);
        }
        signs(canvas, view);
    }
}

#[cfg(test)]
mod tests;
