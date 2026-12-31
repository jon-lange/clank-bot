use crate::face::canvas::{BLACK, CORAL, Canvas, Rgb, SCREEN, SOFT, WHITE};
use crate::face::signs;
use crate::robot::Shared;
use crate::state::View;
use std::time::{Duration, Instant};

const HOLD: Duration = Duration::from_secs(2);
const STRAY: f32 = 80.0;
const STAYS: Duration = Duration::from_secs(10);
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
    Spent,
}

fn strayed(from: Option<(f32, f32)>, at: Option<(f32, f32)>) -> bool {
    from.zip(at).is_some_and(|(from, at)| (from.0 - at.0).hypot(from.1 - at.1) > STRAY)
}

#[derive(Default)]
pub struct Panel {
    hand: Hand,
    closes: Option<Instant>,
}

impl Panel {
    pub fn is_open(&self) -> bool {
        self.closes.is_some()
    }

    pub fn step(&mut self, robot: &Shared, down: bool, at: Option<(f32, f32)>, now: Instant) -> bool {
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
            (Hand::Up, true) => Hand::Touching(now, at),
            (Hand::Touching(_, from), true) if strayed(from, at) => {
                robot.touch();
                Hand::Spent
            }
            (Hand::Touching(since, _), true) if now.duration_since(since) >= HOLD => {
                self.closes = Some(now + STAYS);
                Hand::Spent
            }
            (Hand::Choosing(choice), true) => {
                Hand::Choosing(choice.filter(|choice| at.is_some_and(|at| Choice::at(at) == Some(*choice))))
            }
            (hand, true) => hand,
            (Hand::Touching(..), false) => {
                robot.touch();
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
        began && !self.is_open()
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
