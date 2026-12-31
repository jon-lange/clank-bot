use crate::state::{Mood, Poke};
use std::f32::consts::{PI, TAU};

const WIDE: f32 = 100.0;
pub(super) const EASE: f32 = 0.22;

#[derive(Clone, Copy)]
pub(super) struct Mark {
    pub x: f32,
    pub y: f32,
    pub across: f32,
    pub down: f32,
    pub bend: f32,
    pub thick: f32,
}

pub(super) type Marks = [Mark; 2];

pub(super) const PILL: Mark = Mark { x: 78.0, y: 0.0, across: 16.0, down: -112.0, bend: 0.0, thick: 84.0 };
pub(super) const LISTENING: Mark = Mark { x: 86.0, across: 0.0, thick: 100.0, ..PILL };
pub(super) const ASLEEP: Mark = Mark { x: 104.0, across: 100.0, down: 0.0, bend: 23.0, thick: 12.0, ..PILL };

pub(super) const GUILTY: Mark = Mark { x: 68.0, y: 24.0, across: 0.0, down: -26.0, bend: 0.0, thick: 74.0 };

impl Mark {
    pub fn toward(self, goal: Self, ease: f32) -> Self {
        let mix = |from: f32, to: f32| from + (to - from) * ease;
        Self {
            x: mix(self.x, goal.x),
            y: mix(self.y, goal.y),
            across: mix(self.across, goal.across),
            down: mix(self.down, goal.down),
            bend: mix(self.bend, goal.bend),
            thick: mix(self.thick, goal.thick),
        }
    }
}

pub(super) fn both(right: Mark) -> Marks {
    [Mark { x: -right.x, ..right }, right]
}

fn feels(mood: Mood, side: f32) -> Mark {
    let pill = Mark { x: side * PILL.x, ..PILL };
    let wide = Mark { x: side * WIDE, ..pill };
    match mood {
        Mood::Neutral | Mood::Doubtful | Mood::Playful | Mood::Relieved => pill,
        Mood::Curious if side > 0.0 => Mark { y: -20.0, down: -150.0, ..pill },
        Mood::Curious => Mark { down: -76.0, ..pill },
        Mood::Surprised => Mark { x: side * 106.0, across: 0.0, down: -16.0, thick: 150.0, ..pill },
        Mood::Happy | Mood::Amused => Mark { across: 112.0, down: 0.0, bend: -70.0, thick: 44.0, ..wide },
        Mood::Love => Mark { across: 116.0, down: 0.0, bend: -92.0, thick: 60.0, ..wide },
        Mood::Sad => Mark { y: 26.0, across: 84.0, down: side * 50.0, bend: -14.0, thick: 54.0, ..wide },
        Mood::Offended => Mark { across: 92.0, down: side * -56.0, thick: 62.0, ..wide },
        Mood::Smug => Mark { y: side * -9.0, across: 88.0, down: -8.0, thick: 54.0, ..wide },
        Mood::Sleepy => Mark { y: 34.0, across: 100.0, down: 0.0, bend: 34.0, thick: 26.0, ..wide },
    }
}

pub(super) fn mood(mood: Mood) -> Marks {
    [feels(mood, -1.0), feels(mood, 1.0)]
}

pub(super) fn poked(poke: Poke) -> Marks {
    let level = Mark { x: 96.0, y: 14.0, across: 92.0, down: 0.0, thick: 44.0, ..PILL };
    match poke {
        Poke::Look => [Mark { x: -96.0, ..level }, Mark { x: 84.0, y: -8.0, ..PILL }],
        Poke::Annoyed => both(Mark { thick: 48.0, ..level }),
        Poke::Mad => {
            [-1.0, 1.0].map(|side| Mark { x: side * 98.0, across: 104.0, down: side * -92.0, thick: 58.0, ..PILL })
        }
        Poke::Forgiven => mood(Mood::Happy),
    }
}

pub(super) fn brow(eye: Mark, raised: f32) -> Mark {
    let side = eye.x.signum();
    let y = eye.y - 72.0 - 28.0 * raised;
    Mark { x: eye.x + side * 8.0, y, across: 62.0, down: side * 38.0, bend: -6.0, thick: 24.0 * raised }
}

#[derive(Clone, Copy)]
pub(super) struct Ball {
    pub x: f32,
    pub y: f32,
    pub wide: f32,
}

pub(super) struct Look {
    pub marks: Marks,
    pub gaze: (f32, f32),
    pub open: Option<f32>,
    pub ball: Option<Ball>,
    pub ease: f32,
    pub loud: [f32; 2],
}

impl Look {
    pub fn at(marks: Marks) -> Self {
        Self { marks, gaze: (0.0, 0.0), open: Some(1.0), ball: None, ease: EASE, loud: [1.0, 1.0] }
    }

    pub fn looking(self, x: f32, y: f32) -> Self {
        Self { gaze: (x, y), ..self }
    }

    pub fn blinking(self, open: f32) -> Self {
        Self { open: Some(open), ..self }
    }
}

pub(super) fn slide(t: f32, from: f32, to: f32, start: Marks, end: Marks) -> Marks {
    let part = ((t - from) / (to - from)).clamp(0.0, 1.0);
    [start[0].toward(end[0], part), start[1].toward(end[1], part)]
}

pub(super) fn blink(t: f32, from: f32, seconds: f32) -> f32 {
    1.0 - 0.94 * (((t - from) / seconds).clamp(0.0, 1.0) * PI).sin()
}

pub(super) fn shaking(marks: Marks, t: f32, wide: f32) -> Marks {
    marks.map(|mark| Mark { x: mark.x + wide * (t * 3.0 * TAU).sin(), ..mark })
}
