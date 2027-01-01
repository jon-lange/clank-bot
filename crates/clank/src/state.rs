use crate::faults::Step;
use crate::sent::Sending;
use std::sync::Arc;
use tiny_skia::Pixmap;

pub const GLANCE_SECONDS: f32 = 2.7;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Listening,
    Thinking,
    Looking,
    Speaking,
}

impl Phase {
    pub fn word(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Listening => "listening",
            Self::Thinking => "thinking",
            Self::Looking => "looking",
            Self::Speaking => "speaking",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Neutral,
    Happy,
    Curious,
    Surprised,
    Sleepy,
    Sad,
    Love,
    Smug,
    Offended,
    Doubtful,
    Playful,
    Amused,
    Relieved,
}

impl Mood {
    pub const ALL: [(&'static str, Mood); 13] = [
        ("neutral", Mood::Neutral),
        ("happy", Mood::Happy),
        ("curious", Mood::Curious),
        ("surprised", Mood::Surprised),
        ("sleepy", Mood::Sleepy),
        ("sad", Mood::Sad),
        ("love", Mood::Love),
        ("smug", Mood::Smug),
        ("offended", Mood::Offended),
        ("doubtful", Mood::Doubtful),
        ("playful", Mood::Playful),
        ("amused", Mood::Amused),
        ("relieved", Mood::Relieved),
    ];

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.iter().find(|(name, _)| *name == word).map(|(_, mood)| *mood)
    }

    pub fn word(self) -> &'static str {
        Self::ALL.iter().find(|(_, mood)| *mood == self).map_or("neutral", |(name, _)| name)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rest {
    #[default]
    Awake,
    Asked,
    Night,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Company {
    #[default]
    Unknown,
    Here,
    Alone,
    Bored,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trick {
    Faces,
    Staring,
    Game,
    Pong,
    Corner,
    Toss,
    Landed { heads: bool },
}

impl Trick {
    const ALL: [(&str, Self); 5] = [
        ("pong", Self::Pong),
        ("corner", Self::Corner),
        ("faces", Self::Faces),
        ("staring", Self::Staring),
        ("any", Self::Game),
    ];

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.iter().find(|(name, _)| name.eq_ignore_ascii_case(word)).map(|(_, trick)| *trick)
    }

    pub fn word(self) -> Option<&'static str> {
        Self::ALL.iter().find(|(_, trick)| *trick == self).map(|(name, _)| *name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Poke {
    Look,
    Annoyed,
    Mad,
    Forgiven,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sender {
    Bot,
    App,
    Clank,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub title: String,
    pub text: String,
    pub from: Sender,
}

#[derive(Clone, Debug, Default)]
pub struct View {
    pub phase: Phase,
    pub mood: Mood,
    pub guilt: Option<Step>,
    pub trick: Option<Trick>,
    pub poked: Option<Poke>,
    pub caption: String,
    pub loudness: f32,
    pub photo: Option<Arc<Pixmap>>,
    pub card: Option<Card>,
    pub muted: bool,
    pub watching: bool,
    pub sending: Option<Sending>,
    pub company: Company,
    pub toward: Option<(f32, f32)>,
    pub still: bool,
    pub staff: String,
    pub line: Option<String>,
    pub busy: bool,
    pub rest: Rest,
    pub clock: String,
    pub weather: String,
}

impl View {
    pub fn is_guilty(&self) -> bool {
        self.phase == Phase::Idle && !self.muted && self.card.is_none() && self.guilt.is_some()
    }

    pub fn is_ashamed(&self, now: f32) -> bool {
        let peeks = (now / GLANCE_SECONDS) as usize % 3 == 2;
        self.is_guilty() && !peeks
    }
}
