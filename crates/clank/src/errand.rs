use crate::{Plain, lock};
use anyhow::Result;
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const GLANCE: Duration = Duration::from_millis(20);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    Settled,
    Open,
    Dropped,
}

#[derive(Clone, Default)]
pub struct Errand(Arc<Mutex<State>>);

impl Errand {
    pub fn open() -> Self {
        Self(Arc::new(Mutex::new(State::Open)))
    }

    pub fn give_up(&self) -> bool {
        let mut state = lock(&self.0);
        let was_open = *state == State::Open;
        if was_open {
            *state = State::Dropped;
        }
        was_open
    }

    pub fn settle(&self) -> Result<()> {
        let mut state = lock(&self.0);
        if *state == State::Dropped {
            return Err(Plain::refusal("Never mind."));
        }
        *state = State::Settled;
        Ok(())
    }

    pub fn is_dropped(&self) -> bool {
        *lock(&self.0) == State::Dropped
    }

    pub fn check(&self) -> Result<()> {
        if self.is_dropped() { Err(Plain::refusal("Never mind.")) } else { Ok(()) }
    }

    pub fn act<T>(&self, act: impl FnOnce() -> Result<T>) -> Result<T> {
        self.check()?;
        act()
    }

    pub fn next<T>(&self, news: &Receiver<T>) -> Result<T> {
        loop {
            if let Some(news) = self.glance(news)? {
                return Ok(news);
            }
        }
    }

    pub fn glance<T>(&self, news: &Receiver<T>) -> Result<Option<T>> {
        self.check()?;
        match news.recv_timeout(GLANCE) {
            Ok(news) => Ok(Some(news)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => anyhow::bail!("the work ended without an answer"),
        }
    }

    pub fn wait_for<T: Send + 'static>(&self, work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
        self.check()?;
        let (tell, done) = sync_channel(1);
        std::thread::spawn(move || {
            let _ = tell.send(work());
        });
        self.next(&done)?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn work_that_never_ends_is_left_behind_once_the_errand_is_dropped() {
        let (errand, (started, start), (_open, never)) = (Errand::open(), channel(), channel::<()>());
        let dropped = errand.clone();
        let stops = std::thread::spawn(move || {
            start.recv().unwrap();
            assert!(dropped.give_up() && !dropped.give_up());
        });
        let waited = errand.wait_for(move || {
            started.send(())?;
            Ok(never.recv()?)
        });
        stops.join().unwrap();
        assert!(waited.is_err_and(|problem| Plain::is_refusal(&problem)));
        assert!(errand.wait_for(|| Ok(())).is_err() && errand.act(|| Ok(())).is_err() && errand.settle().is_err());
    }

    #[test]
    fn a_settled_errand_cannot_be_dropped_any_more() {
        for errand in [Errand::default(), Errand::open()] {
            errand.settle().unwrap();
            assert!(!errand.give_up());
            assert_eq!(errand.wait_for(|| Ok(7)).unwrap(), 7);
        }
    }
}
