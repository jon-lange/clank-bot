pub mod audio;
pub mod body;
pub mod bots;
pub mod brain;
pub mod character;
pub mod checkup;
#[cfg(unix)]
pub mod coder;
pub mod computer;
pub mod config;
pub mod dials;
pub mod errand;
pub mod face;
pub mod faults;
pub mod fetch;
pub mod friends;
pub mod gadgets;
pub mod house;
pub mod mcp;
pub mod neck;
pub mod phone;
pub mod private;
pub mod robot;
pub mod sent;
mod settings;
pub mod sight;
pub mod skills;
pub mod speech;
#[cfg(feature = "stackchan")]
pub mod stackchan;
pub mod state;
pub mod store;
pub mod timers;
pub mod visitors;
pub mod weather;
pub mod web;

use std::sync::{Mutex, MutexGuard, PoisonError};

pub fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug)]
pub struct Plain {
    words: String,
    refusal: bool,
}

impl Plain {
    pub fn error(words: impl Into<String>) -> anyhow::Error {
        Self { words: words.into(), refusal: false }.into()
    }

    pub fn refusal(words: impl Into<String>) -> anyhow::Error {
        Self { words: words.into(), refusal: true }.into()
    }

    pub fn is_refusal(problem: &anyhow::Error) -> bool {
        problem.downcast_ref::<Self>().is_some_and(|plain| plain.refusal)
    }
}

impl std::fmt::Display for Plain {
    fn fmt(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
        out.write_str(&self.words)
    }
}

impl std::error::Error for Plain {}
