use crate::fetch::Remote;
use crate::sight::faces::{Frame, best};
use crate::sight::net::{Net, Point, Shape, Turn, colors_last, fitted};
use anyhow::Result;
use image::{RgbImage, imageops};
use std::collections::VecDeque;
use std::path::Path;
use std::time::{Duration, Instant};

const PALM_SIDE: u32 = 192;
const HAND_SIDE: u32 = 224;
const SURE: f32 = 0.6;
const SAME: f32 = 0.3;
const HAND_BEYOND_PALM: f32 = 2.6;
const REMEMBERS: Duration = Duration::from_millis(2200);
const HELD: Duration = Duration::from_millis(600);
const SWINGS: usize = 3;
const PALMS: Remote = Remote {
    page: "opencv/palm_detection_mediapipe/resolve/233e619dcea1759bf6de707b9b904fe30881ea55",
    file: "palm_detection_mediapipe_2023feb.onnx",
    fingerprint: "78ff51c38496b7fc8b8ebdb6cc8c1abb02fa6c38427c6848254cdaba57fcce7c",
};
const HANDS: Remote = Remote {
    page: "opencv/handpose_estimation_mediapipe/resolve/4b2a0b446e5cf2f11fb6b2c7251091c035d2c1f7",
    file: "handpose_estimation_mediapipe_2023feb.onnx",
    fingerprint: "db0898ae717b76b075d9bf563af315b29562e11f8df5027a1ef07b02bef6d81c",
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Palm,
    ThumbUp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    pub shown: Option<Shown>,
    pub middle: Point,
    pub size: f32,
}

#[derive(Clone, Copy)]
struct Palm {
    frame: Frame,
    wrist: Point,
    knuckle: Point,
    score: f32,
}

fn anchors() -> impl Iterator<Item = Point> {
    [(24, 2), (12, 6)].into_iter().flat_map(|(across, times)| {
        (0..across * across * times)
            .map(move |place| {
                let cell = place / times;
                ((cell % across) as f32 + 0.5, (cell / across) as f32 + 0.5)
            })
            .map(move |(x, y)| (x / across as f32, y / across as f32))
    })
}

fn palms(shapes: &[f32], scores: &[f32], scale: f32) -> Vec<Palm> {
    let side = PALM_SIDE as f32;
    let found = anchors().zip(shapes.as_chunks::<18>().0).zip(scores).filter_map(|((anchor, shape), score)| {
        let score = 1.0 / (1.0 + (-score.clamp(-100.0, 100.0)).exp());
        let point = |at: usize| ((shape[at] + anchor.0 * side) / scale, (shape[at + 1] + anchor.1 * side) / scale);
        let ((x, y), width, height) = (point(0), shape[2] / scale, shape[3] / scale);
        let frame = Frame { x: x - width / 2.0, y: y - height / 2.0, width, height };
        (score >= SURE).then(|| Palm { frame, wrist: point(4), knuckle: point(8), score })
    });
    best(found.collect(), |palm| palm.score, |palm| palm.frame, SAME)
}

fn far((ax, ay): Point, (bx, by): Point) -> f32 {
    (ax - bx).hypot(ay - by)
}

fn shown(joints: &[Point]) -> Option<Shown> {
    let (wrist, size) = (joints[0], far(joints[0], joints[9]));
    let fingers = [5, 9, 13, 17];
    let reach = |joint: usize| far(joints[joint], wrist);
    let straight = fingers.iter().filter(|base| reach(*base + 3) > 1.15 * reach(*base + 1)).count();
    let folded = fingers.iter().filter(|base| reach(*base + 3) < 1.05 * reach(*base + 1)).count();
    let up = |from: usize, to: usize| (joints[from].1 - joints[to].1) / size.max(1.0);
    if straight == 4 && up(0, 12) > 1.2 && far(joints[4], joints[17]) > 0.8 * size {
        return Some(Shown::Palm);
    }
    let above_all = (5..21).all(|joint| joints[4].1 < joints[joint].1);
    (folded == 4 && above_all && up(2, 4) > 0.45).then_some(Shown::ThumbUp)
}

pub struct Hands {
    palms: Net,
    hands: Net,
}

impl Hands {
    pub fn load(folder: &Path) -> Result<Self> {
        Ok(Self {
            palms: Net::read(&PALMS.bytes(folder)?, Shape::ColorsLast(PALM_SIDE as usize))?,
            hands: Net::read(&HANDS.bytes(folder)?, Shape::ColorsLast(HAND_SIDE as usize))?,
        })
    }

    pub fn find(&self, picture: &RgbImage, around: &Frame) -> Result<Option<Hand>> {
        let limit = picture.width().min(picture.height());
        let side = ((around.width * 7.0) as u32).clamp(limit / 3, limit);
        let start = |middle: f32, length: u32| (middle - side as f32 / 2.0).clamp(0.0, (length - side) as f32) as u32;
        let (x, y) = around.middle();
        let (left, top) = (start(x, picture.width()), start(y, picture.height()));
        let near = imageops::crop_imm(picture, left, top, side, side).to_image();
        let (small, scale) = fitted(&near, PALM_SIDE, 0);
        let answers = self.palms.run(colors_last(&small)?)?;
        let Some(palm) = palms(&answers[0], &answers[1], scale).into_iter().next() else { return Ok(None) };
        let hand = self.read(&near, &palm)?;
        Ok(hand.map(|hand| Hand { middle: (hand.middle.0 + left as f32, hand.middle.1 + top as f32), ..hand }))
    }

    fn read(&self, picture: &RgbImage, palm: &Palm) -> Result<Option<Hand>> {
        let (dx, dy) = (palm.knuckle.0 - palm.wrist.0, palm.knuckle.1 - palm.wrist.1);
        let length = dx.hypot(dy).max(1.0);
        let up = (dx / length, dy / length);
        let size = palm.frame.width.max(palm.frame.height);
        let (x, y) = palm.frame.middle();
        let middle = (x + up.0 * size * 0.5, y + up.1 * size * 0.5);
        let half = size * HAND_BEYOND_PALM / 2.0;
        let side = HAND_SIDE as f32;
        let above = (middle.0 + up.0 * half, middle.1 + up.1 * half);
        let turn = Turn::matching(&[middle, above], &[(side / 2.0, side / 2.0), (side / 2.0, 0.0)]);
        let answers = self.hands.run(colors_last(&turn.cut(picture, HAND_SIDE))?)?;
        if answers[1][0] < SURE {
            return Ok(None);
        }
        let joints: Vec<Point> =
            answers[0].as_chunks::<3>().0.iter().map(|joint| turn.back((joint[0], joint[1]))).collect();
        Ok(Some(Hand { shown: shown(&joints), middle: joints[9], size: far(joints[0], joints[9]) }))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Wave,
    Stop,
    Yes,
}

#[derive(Default)]
pub struct Gestures {
    seen: VecDeque<(Instant, Hand)>,
    done: bool,
}

impl Gestures {
    pub fn look(&mut self, hand: Option<Hand>, now: Instant) -> Option<Gesture> {
        while self.seen.front().is_some_and(|(at, _)| now.duration_since(*at) > REMEMBERS) {
            self.seen.pop_front();
        }
        if let Some(hand) = hand.filter(|hand| hand.shown.is_some()) {
            self.seen.push_back((now, hand));
        }
        if self.seen.is_empty() {
            self.done = false;
        }
        let gesture = if self.done { None } else { self.waves().or_else(|| self.holds(now)) };
        self.done |= gesture.is_some();
        gesture
    }

    fn waves(&self) -> Option<Gesture> {
        let palms: Vec<_> =
            self.seen.iter().map(|(_, hand)| hand).filter(|hand| hand.shown == Some(Shown::Palm)).collect();
        let size = palms.first()?.size;
        let (mut turned, mut heading, mut edge) = (0, 0.0, palms.first()?.middle.0);
        for palm in &palms {
            let moved = palm.middle.0 - edge;
            if moved * heading >= 0.0 && moved.abs() < 0.5 * size {
                if moved * heading > 0.0 {
                    edge = palm.middle.0;
                }
            } else if moved.abs() >= 0.5 * size {
                turned += usize::from(moved.signum() != heading);
                (heading, edge) = (moved.signum(), palm.middle.0);
            }
        }
        (turned >= SWINGS).then_some(Gesture::Wave)
    }

    fn holds(&self, now: Instant) -> Option<Gesture> {
        let (_, last) = self.seen.back()?;
        let same = |hand: &Hand| hand.shown == last.shown && far(hand.middle, last.middle) < 0.35 * last.size;
        let steady = self.seen.iter().rev().take_while(|(_, hand)| same(hand));
        let (count, since) = steady.fold((0, now), |(count, _), (at, _)| (count + 1, *at));
        let held = count >= 4 && now.duration_since(since) >= HELD;
        held.then_some(if last.shown == Some(Shown::ThumbUp) { Gesture::Yes } else { Gesture::Stop })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hand(folded: bool, thumb: Point) -> Vec<Point> {
        let mut joints = vec![(100.0, 200.0), (80.0, 180.0), (65.0, 160.0)];
        joints.extend([((65.0 + thumb.0) / 2.0, (160.0 + thumb.1) / 2.0), thumb]);
        for finger in 0..4 {
            let x = 80.0 + finger as f32 * 14.0;
            let tips = if folded { [130.0, 105.0, 125.0, 140.0] } else { [130.0, 100.0, 75.0, 55.0] };
            joints.extend(tips.map(|y| (x, y)));
        }
        joints
    }

    #[test]
    fn an_open_palm_a_thumb_and_a_fist_are_different() {
        assert_eq!(shown(&hand(false, (40.0, 135.0))), Some(Shown::Palm));
        assert_eq!(shown(&hand(true, (62.0, 90.0))), Some(Shown::ThumbUp));
        assert_eq!(shown(&hand(true, (85.0, 145.0))), None);
        let down: Vec<Point> = hand(true, (62.0, 90.0)).into_iter().map(|(x, y)| (x, 400.0 - y)).collect();
        assert_eq!(shown(&down), None);
    }

    fn watch(places: impl Iterator<Item = (Option<Shown>, f32)>) -> Vec<Gesture> {
        let (mut gestures, start) = (Gestures::default(), Instant::now());
        let seen = places.enumerate().filter_map(|(count, (shown, x))| {
            let now = start + Duration::from_millis(100 * count as u64);
            gestures.look(Some(Hand { shown, middle: (x, 0.0), size: 40.0 }), now)
        });
        seen.collect()
    }

    #[test]
    fn a_wave_moves_from_side_to_side_and_counts_once() {
        let wave = (0..20).map(|count| (Some(Shown::Palm), 45.0 * (count as f32 * 1.1).sin()));
        assert_eq!(watch(wave), [Gesture::Wave]);
        let passing = (0..20).map(|count| (Some(Shown::Palm), 15.0 * count as f32));
        assert_eq!(watch(passing), []);
    }

    #[test]
    fn a_held_palm_means_stop_and_a_held_thumb_means_yes() {
        assert_eq!(watch((0..15).map(|_| (Some(Shown::Palm), 5.0))), [Gesture::Stop]);
        assert_eq!(watch((0..15).map(|_| (Some(Shown::ThumbUp), 5.0))), [Gesture::Yes]);
        assert_eq!(watch((0..15).map(|count| ((count == 7).then_some(Shown::Palm), 5.0))), []);
        assert_eq!(watch((0..15).map(|_| (None, 5.0))), []);
    }

    #[test]
    fn a_palm_still_held_when_the_camera_comes_back_does_not_count_again() {
        let (mut gestures, start) = (Gestures::default(), Instant::now());
        let palm = Some(Hand { shown: Some(Shown::Palm), middle: (5.0, 0.0), size: 40.0 });
        let mut look = |hand, tenths: u64| gestures.look(hand, start + Duration::from_millis(100 * tenths));
        assert_eq!((0..15).filter_map(|at| look(palm, at)).collect::<Vec<_>>(), [Gesture::Stop]);
        assert_eq!((100..130).find_map(|at| look(palm, at)), None);
        assert_eq!((200..230).find_map(|at| look(None, at)), None);
        assert_eq!((230..260).find_map(|at| look(palm, at)), Some(Gesture::Stop));
    }
}
