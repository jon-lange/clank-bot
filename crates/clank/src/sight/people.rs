use crate::fetch::Remote;
use crate::sight::faces::Face;
use crate::sight::net::{Net, Point, Shape, Turn, colors_first};
use crate::{Plain, store};
use anyhow::Result;
use image::RgbImage;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const SIDE: u32 = 112;
pub const PLACES: [Point; 5] =
    [(38.2946, 51.6963), (73.5318, 51.5014), (56.0252, 71.7366), (41.5493, 92.3655), (70.7299, 92.2041)];
const ALIKE: f32 = 0.4;
const NEAR_ENOUGH: f32 = 45.0;
const LOOKS_NEEDED: usize = 6;
const MOMENTS_APART: Duration = Duration::from_millis(700);
const PATIENCE: Duration = Duration::from_secs(30);
const MOST: usize = 30;
const MODEL: Remote = Remote {
    page: "opencv/face_recognition_sface/resolve/3d7082438a6e4551e840c9b2bb60b71e8da4b524",
    file: "face_recognition_sface_2021dec.onnx",
    fingerprint: "0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79",
};

pub type Look = Vec<f32>;

pub struct Recognizer(Net);

impl Recognizer {
    pub fn load(folder: &Path) -> Result<Self> {
        Net::read(&MODEL.bytes(folder)?, Shape::ColorsFirst(SIDE as usize)).map(Self)
    }

    pub fn look(&self, picture: &RgbImage, face: &Face) -> Result<Option<Look>> {
        if face.frame.width < NEAR_ENOUGH {
            return Ok(None);
        }
        let straight = Turn::matching(&face.marks, &PLACES).cut(picture, SIDE);
        let mut look = self.0.run(colors_first(&straight, [0, 1, 2])?)?.swap_remove(0);
        let size = look.iter().map(|value| value * value).sum::<f32>().sqrt().max(f32::EPSILON);
        look.iter_mut().for_each(|value| *value /= size);
        Ok(Some(look))
    }
}

fn alike(one: &[f32], other: &[f32]) -> f32 {
    one.iter().zip(other).map(|(a, b)| a * b).sum()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Known {
    name: String,
    looks: Vec<Look>,
}

struct Meeting {
    name: String,
    looks: Vec<Look>,
    known_as: Vec<String>,
    unlike: usize,
    began: Instant,
    looked: Option<Instant>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Met {
    Friend(String),
    NoGoodLook(String),
    Already(String),
    Taken(String),
}

pub struct People {
    path: PathBuf,
    known: Vec<Known>,
    meeting: Option<Meeting>,
}

fn same(one: &str, other: &str) -> bool {
    one.trim().to_lowercase() == other.trim().to_lowercase()
}

pub fn name_is_taken(name: &str) -> String {
    format!("I already know a {name}. {name} can say: forget {name}.")
}

impl People {
    pub fn open(path: PathBuf) -> Result<Self> {
        Ok(Self { known: store::load(&path)?, path, meeting: None })
    }

    pub fn names(&self) -> Vec<&str> {
        self.known.iter().map(|known| known.name.as_str()).collect()
    }

    pub fn meet(&mut self, name: &str) -> Result<()> {
        let name: String = name.trim().chars().take(40).collect();
        if name.is_empty() {
            return Err(Plain::error("I didn't get the name."));
        }
        if self.known.len() >= MOST && !self.known.iter().any(|known| same(&known.name, &name)) {
            return Err(Plain::error("I know too many faces already. Ask me to forget one."));
        }
        self.meeting = Some(Meeting {
            name,
            looks: Vec::new(),
            known_as: Vec::new(),
            unlike: 0,
            began: Instant::now(),
            looked: None,
        });
        Ok(())
    }

    pub fn stop_meeting(&mut self) {
        self.meeting = None;
    }

    pub fn is_meeting(&self) -> bool {
        self.meeting.is_some()
    }

    pub fn study(&mut self, look: Option<Look>, now: Instant) -> Result<Option<Met>> {
        let known = look.as_ref().and_then(|look| self.who(look)).map(str::to_owned);
        let Some(meeting) = &mut self.meeting else { return Ok(None) };
        let too_soon = meeting.looked.is_some_and(|last| now.duration_since(last) < MOMENTS_APART);
        if look.is_some() && too_soon {
            return Ok(None);
        }
        if look.is_some() {
            meeting.looked = Some(now);
        }
        let owner = self.known.iter().find(|one| same(&one.name, &meeting.name));
        match known {
            Some(name) if !same(&name, &meeting.name) => meeting.known_as.push(name),
            None if owner.is_some() => meeting.unlike += usize::from(look.is_some()),
            _ => meeting.looks.extend(look),
        }
        if let Some(owner) = owner.filter(|_| meeting.unlike + meeting.known_as.len() >= LOOKS_NEEDED) {
            self.meeting = None;
            return Ok(Some(Met::Taken(owner.name.clone())));
        }
        if meeting.known_as.len() >= LOOKS_NEEDED {
            return Ok(self.meeting.take().and_then(|mut meeting| meeting.known_as.pop()).map(Met::Already));
        }
        if meeting.looks.len() >= LOOKS_NEEDED {
            let Some(Meeting { name, looks, .. }) = self.meeting.take() else { return Ok(None) };
            let known = Known { name: name.clone(), looks };
            store::update(&self.path, &mut self.known, |all| {
                all.retain(|other| !same(&other.name, &known.name));
                all.push(known);
            })?;
            return Ok(Some(Met::Friend(name)));
        }
        let late = now.duration_since(meeting.began) > PATIENCE;
        Ok(late.then(|| self.meeting.take()).flatten().map(|meeting| Met::NoGoodLook(meeting.name)))
    }

    pub fn forget(&mut self, name: &str) -> Result<()> {
        self.meeting = None;
        let everyone = same(name, "all");
        let gone = store::update(&self.path, &mut self.known, |all| {
            let before = all.len();
            all.retain(|known| !everyone && !same(&known.name, name));
            before - all.len()
        })?;
        if gone > 0 { Ok(()) } else { Err(Plain::error("I don't know that face.")) }
    }

    pub fn who(&self, look: &[f32]) -> Option<&str> {
        let closeness = |known: &Known| known.looks.iter().map(|one| alike(one, look)).fold(f32::MIN, f32::max);
        let nearest = self.known.iter().map(|known| (closeness(known), known)).max_by(|a, b| a.0.total_cmp(&b.0));
        nearest.filter(|(closeness, _)| *closeness >= ALIKE).map(|(_, known)| known.name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(angle: f32) -> Look {
        vec![angle.cos(), angle.sin()]
    }

    fn study(all: &mut People, angle: f32) -> Option<Met> {
        let start = Instant::now();
        let moments = (0..LOOKS_NEEDED as u32).map(|moment| start + MOMENTS_APART * moment);
        moments.map(|now| all.study(Some(look(angle)), now).unwrap()).last().flatten()
    }

    fn people(folder: &tempfile::TempDir) -> People {
        People::open(folder.path().join("people.json")).unwrap()
    }

    #[test]
    fn he_knows_only_people_who_asked_to_be_known() {
        let folder = tempfile::tempdir().unwrap();
        let (mut all, now) = (people(&folder), Instant::now());
        assert_eq!(all.study(Some(look(0.0)), now).unwrap(), None);
        assert_eq!((all.who(&look(0.0)), folder.path().join("people.json").exists()), (None, false));
        all.meet("Sam").unwrap();
        assert_eq!(study(&mut all, 0.1), Some(Met::Friend("Sam".into())));
        let again = people(&folder);
        assert_eq!((again.who(&look(0.2)), again.who(&look(1.8))), (Some("Sam"), None));
    }

    #[test]
    fn forgetting_removes_the_face_from_the_disk() {
        let folder = tempfile::tempdir().unwrap();
        let mut all = people(&folder);
        all.meet("Sam").unwrap();
        study(&mut all, 0.1);
        assert!(all.forget("Alex").is_err());
        all.forget(" sam").unwrap();
        assert_eq!(std::fs::read_to_string(folder.path().join("people.json")).unwrap(), "[]");
        assert!(people(&folder).names().is_empty());
    }

    #[test]
    fn a_meeting_without_a_good_look_ends() {
        let folder = tempfile::tempdir().unwrap();
        let mut all = people(&folder);
        all.meet("Sam").unwrap();
        assert_eq!(all.study(None, Instant::now()).unwrap(), None);
        let later = Instant::now() + PATIENCE + Duration::from_secs(1);
        assert_eq!(all.study(None, later).unwrap(), Some(Met::NoGoodLook("Sam".into())));
        assert!(!all.is_meeting() && all.names().is_empty());
    }

    #[test]
    fn he_learns_a_face_from_different_moments_and_not_from_one() {
        let folder = tempfile::tempdir().unwrap();
        let (mut all, now) = (people(&folder), Instant::now());
        all.meet("Sam").unwrap();
        for _ in 0..LOOKS_NEEDED * 2 {
            assert_eq!(all.study(Some(look(0.0)), now).unwrap(), None, "one moment was enough");
        }
    }

    #[test]
    fn he_says_which_name_a_face_already_has() {
        let folder = tempfile::tempdir().unwrap();
        let mut all = people(&folder);
        all.meet("Sam").unwrap();
        study(&mut all, 0.0);
        all.meet("Alex").unwrap();
        assert_eq!(study(&mut all, 0.0), Some(Met::Already("Sam".into())));
        assert!(!all.is_meeting() && all.names() == ["Sam"]);
    }

    #[test]
    fn a_face_he_knows_never_gets_a_second_name() {
        let folder = tempfile::tempdir().unwrap();
        let mut all = people(&folder);
        for (name, angle) in [("Sam", 0.0), ("Alex", 0.0), ("Alex", 1.8)] {
            all.meet(name).unwrap();
            study(&mut all, angle);
            assert_eq!(all.who(&look(0.0)), Some("Sam"));
        }
        assert_eq!(all.who(&look(1.8)), Some("Alex"));
    }

    #[test]
    fn a_new_face_cannot_take_a_name_he_knows() {
        let folder = tempfile::tempdir().unwrap();
        let mut all = people(&folder);
        for (name, angle) in [("Sam", 0.0), ("Kim", 3.0), ("sam ", 1.6), ("Sam", 3.0)] {
            all.meet(name).unwrap();
            study(&mut all, angle);
            assert!(!all.is_meeting());
        }
        let who = [0.0, 3.0, 1.6].map(|angle| all.who(&look(angle)).map(str::to_owned));
        assert_eq!(who, [Some("Sam".into()), Some("Kim".into()), None]);
        all.meet("Sam").unwrap();
        assert_eq!(study(&mut all, 0.3), Some(Met::Friend("Sam".into())), "Sam may show his face again");
    }
}
