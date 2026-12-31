use crate::brain::memory::{Role, Turn, trim};
use crate::config::FriendLink;
use crate::mcp::{Line, Server};
use crate::sent::To;
use std::sync::Arc;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(75);
const A_CHAT_LASTS: Duration = Duration::from_secs(180);
const REMEMBERED: usize = 11;

#[derive(Default)]
pub struct Friends(Vec<(String, Arc<dyn Line>)>);

impl Friends {
    pub fn new(friends: Vec<(String, Arc<dyn Line>)>) -> Self {
        Self(friends)
    }

    pub fn from_links(links: &[FriendLink]) -> Self {
        let connect = |link: &FriendLink| {
            let (url, key) = (link.url.clone(), Some(link.key.clone()));
            let line = Server { to: To::OtherRobot, url, key, patience: PATIENCE };
            (link.name.clone(), Arc::new(line) as Arc<dyn Line>)
        };
        Self(links.iter().map(connect).collect())
    }

    pub fn find(&self, name: &str) -> Option<Arc<dyn Line>> {
        self.0.iter().find(|(known, _)| known.eq_ignore_ascii_case(name.trim())).map(|(_, line)| line.clone())
    }

    pub fn is_asked(&self, name: &str, said: &str) -> bool {
        let said = said.to_lowercase();
        let words: Vec<_> = said.split(|letter: char| !letter.is_alphanumeric()).collect();
        let name = name.trim().to_lowercase();
        self.find(&name).is_some() && name.split(' ').all(|part| words.contains(&part))
    }

    pub fn is_named_in(&self, said: &str) -> bool {
        self.0.iter().any(|(name, _)| self.is_asked(name, said))
    }

    pub fn rule(&self) -> String {
        if self.0.is_empty() {
            return String::new();
        }
        let names = self.0.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>().join(", ");
        format!(
            "\nOther desk robots you can chat with when the person asks: {names}. End with [friend: name | what to talk about], \
and say only that you are calling them. The chat is then held for you."
        )
    }
}

#[derive(Clone, Default)]
pub struct Banter {
    with: String,
    last: Option<Instant>,
    turns: Vec<Turn>,
}

impl Banter {
    pub fn hear(&mut self, from: &str, words: String) -> &[Turn] {
        if self.with != from || self.last.is_none_or(|last| last.elapsed() > A_CHAT_LASTS) {
            self.turns.clear();
        }
        self.with = from.into();
        self.last = Some(Instant::now());
        self.turns.push(Turn::new(Role::User, words));
        trim(&mut self.turns, REMEMBERED);
        &self.turns
    }

    pub fn said(&mut self, words: &str) {
        self.turns.push(Turn::new(Role::Assistant, words));
    }

    pub fn end(&mut self) {
        *self = Self::default();
    }
}
