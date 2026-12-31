use crate::computer::is_the_robot;
use crate::sight::net::{Net, Point, Shape, colors_first, fitted};
use anyhow::Result;
use image::RgbImage;

const MODEL: &[u8] = include_bytes!("../../assets/faces.onnx");
const SIDE: u32 = 640;
const STEPS: [usize; 3] = [8, 16, 32];
const SURE: f32 = 0.7;
const SAME: f32 = 0.3;
const ACROSS_WEBCAM: f32 = 65.0;
const ACROSS_HIS_CAMERA: f32 = 102.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Frame {
    pub fn middle(&self) -> Point {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    pub fn overlap(&self, other: &Self) -> f32 {
        let across = (self.x + self.width).min(other.x + other.width) - self.x.max(other.x);
        let down = (self.y + self.height).min(other.y + other.height) - self.y.max(other.y);
        let shared = across.max(0.0) * down.max(0.0);
        shared / (self.width * self.height + other.width * other.height - shared).max(f32::EPSILON)
    }
}

pub fn best<T>(mut found: Vec<T>, score: impl Fn(&T) -> f32, frame: impl Fn(&T) -> Frame, same: f32) -> Vec<T> {
    found.sort_by(|a, b| score(b).total_cmp(&score(a)));
    let mut kept: Vec<T> = Vec::new();
    for one in found {
        if kept.iter().all(|other| frame(other).overlap(&frame(&one)) < same) {
            kept.push(one);
        }
    }
    kept
}

#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub frame: Frame,
    pub marks: [Point; 5],
    score: f32,
}

pub struct Faces(Net);

impl Faces {
    pub fn new() -> Result<Self> {
        Net::read(MODEL, Shape::ColorsFirst(SIDE as usize)).map(Self)
    }

    pub fn find(&self, picture: &RgbImage) -> Result<Vec<Face>> {
        let (small, scale) = fitted(picture, SIDE, 0);
        let answers = self.0.run(colors_first(&small, [2, 1, 0])?)?;
        let mut found = Vec::new();
        for (level, step) in STEPS.into_iter().enumerate() {
            let [is, there, boxes, marks] = [0, 3, 6, 9].map(|part| &answers[part + level]);
            let row = SIDE as usize / step;
            for place in 0..row * row {
                let score = (is[place].clamp(0.0, 1.0) * there[place].clamp(0.0, 1.0)).sqrt();
                if score < SURE {
                    continue;
                }
                let (column, line) = ((place % row) as f32, (place / row) as f32);
                let step = step as f32 / scale;
                let point = |x: f32, y: f32| ((column + x) * step, (line + y) * step);
                let shape = &boxes[place * 4..place * 4 + 4];
                let (middle, width, height) = (point(shape[0], shape[1]), shape[2].exp() * step, shape[3].exp() * step);
                let frame = Frame { x: middle.0 - width / 2.0, y: middle.1 - height / 2.0, width, height };
                let marks = std::array::from_fn(|mark| {
                    let at = place * 10 + mark * 2;
                    point(marks[at], marks[at + 1])
                });
                found.push(Face { frame, marks, score });
            }
        }
        let mut faces = best(found, |face| face.score, |face| face.frame, SAME);
        faces.sort_by(|a, b| b.frame.width.total_cmp(&a.frame.width));
        Ok(faces)
    }
}

pub fn direction((x, y): Point, (width, height): (u32, u32)) -> Point {
    let across = if is_the_robot() { ACROSS_HIS_CAMERA } else { ACROSS_WEBCAM };
    let reach = (across / 2.0).to_radians().tan() / (width as f32 / 2.0);
    let angle = |place: f32, length: u32| ((length as f32 / 2.0 - place) * reach).atan().to_degrees();
    (angle(x, width), angle(y, height))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use image::{Rgb, imageops};

    pub fn portrait() -> RgbImage {
        saying(0.0)
    }

    pub fn saying(open: f32) -> RgbImage {
        let mut face = RgbImage::from_pixel(170, 170, Rgb([110; 3]));
        let mut oval = |x: f32, y: f32, wide: f32, high: f32, shade: u8| {
            for (across, down, pixel) in face.enumerate_pixels_mut() {
                if ((across as f32 - x) / wide).hypot((down as f32 - y) / high) <= 1.0 {
                    let warm = |part: f32| (f32::from(shade) * part) as u8;
                    *pixel = Rgb([shade, warm(0.86), warm(0.76)]);
                }
            }
        };
        oval(85.0, 170.0, 24.0, 45.0, 165);
        oval(85.0, 72.0, 58.0, 66.0, 45);
        oval(85.0, 88.0, 48.0, 62.0, 205);
        for side in [-1.0, 1.0] {
            oval(85.0 + side * 47.0, 90.0, 6.0, 13.0, 190);
            oval(85.0 + side * 20.0, 78.0, 14.0, 10.0, 160);
            oval(85.0 + side * 20.0, 67.0, 14.0, 3.0, 60);
            oval(85.0 + side * 20.0, 80.0, 10.0, 5.0, 240);
            oval(85.0 + side * 20.0, 80.0, 5.0, 5.0, 35);
        }
        oval(85.0, 108.0, 11.0, 5.0, 165);
        oval(85.0, 127.0 + open / 2.0, 19.0 - open / 3.0, 5.0 + open, 100);
        imageops::blur(&face, 1.5)
    }

    pub fn scene(x: i64, y: i64) -> RgbImage {
        let mut frame = RgbImage::from_pixel(640, 360, Rgb([110; 3]));
        imageops::replace(&mut frame, &portrait(), x, y);
        frame
    }

    #[test]
    fn a_face_is_found_on_the_side_where_it_is() {
        let faces = Faces::new().unwrap();
        assert!(faces.find(&RgbImage::from_pixel(640, 360, Rgb([110; 3]))).unwrap().is_empty());
        let find = |x: i64, y: i64| {
            let found = faces.find(&scene(x, y)).unwrap();
            assert_eq!(found.len(), 1);
            direction(found[0].frame.middle(), (640, 360))
        };
        let (left, right) = (find(20, 100).0, find(440, 100).0);
        assert!(left > 15.0 && right < -10.0, "{left} and {right}");
        let (high, low) = (find(240, 0).1, find(240, 190).1);
        assert!(high > low + 10.0, "{high} and {low}");
    }

    #[test]
    fn the_eyes_are_above_the_mouth_in_the_same_order_every_time() {
        let marks = Faces::new().unwrap().find(&scene(240, 100)).unwrap()[0].marks;
        assert!(marks[0].0 < marks[1].0 && marks[3].0 < marks[4].0, "{marks:?}");
        assert!(marks[0].1 < marks[2].1 && marks[2].1 < marks[3].1, "{marks:?}");
        assert!((marks[0].0 - 305.0).abs() < 10.0 && (marks[0].1 - 180.0).abs() < 10.0, "{marks:?}");
    }
}
