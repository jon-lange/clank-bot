use crate::faults::Step;
use crate::robot::{Robot, Shared};
use crate::state::{Card, Phase, Rest, Sender};
use anyhow::Result;
use std::sync::mpsc::channel;
use std::time::Duration;

const TO_UNPLUG: &str = "Good night. When the words on my screen are gone, wait 30 seconds, then unplug me. \
Plug me in again to wake me up.";
const TO_CLOSE: &str = "Good night.";
const LONG_ENOUGH_TO_READ: Duration = Duration::from_secs(12);
const TO_SHUT_DOWN: Duration = Duration::from_secs(120);

pub fn is_his_own_pi(only_his_face: bool, computer: &str) -> bool {
    cfg!(target_os = "linux") && only_his_face && computer.starts_with("Raspberry Pi")
}

pub fn goodbye(own_pi: bool) -> &'static str {
    if own_pi { TO_UNPLUG } else { TO_CLOSE }
}

fn wait(time: Duration) {
    let (_open, never) = channel::<()>();
    let _ = never.recv_timeout(time);
}

pub fn turn_off(shared: &Shared, shut_down: impl FnOnce() -> Result<()>) -> Result<()> {
    turn_off_within(shared, shut_down, LONG_ENOUGH_TO_READ, TO_SHUT_DOWN)
}

pub(super) fn turn_off_within(
    shared: &Shared,
    shut_down: impl FnOnce() -> Result<()>,
    to_read: Duration,
    to_shut_down: Duration,
) -> Result<()> {
    if shared.on_own_pi() {
        wait(to_read.saturating_sub(shared.off_since()));
        shut_down()?;
        wait(to_shut_down);
    }
    shared.quit();
    Ok(())
}

impl Shared {
    pub(super) fn show_goodbye(&self) -> &'static str {
        let words = goodbye(self.on_own_pi());
        self.change(|view| {
            view.card = Some(Card { title: words.into(), text: String::new(), from: Sender::Clank });
            (view.photo, view.guilt, view.rest) = (None, None, Rest::Awake);
        });
        words
    }
}

impl Robot {
    pub(super) fn obeys_the_panel(&mut self) -> bool {
        if !self.shared.asks_off() {
            return false;
        }
        let done = self.turn_off();
        self.excuse(done);
        self.shared.change(|view| view.phase = Phase::Idle);
        true
    }

    pub(super) fn turn_off(&mut self) -> Result<()> {
        if !self.shared.begin_off() {
            return Ok(());
        }
        let words = self.shared.show_goodbye();
        self.speak("", words);
        self.mind.interrupted = false;
        let done = self.shared.faults.check(Step::TurningOff, (self.power_off)());
        if done.is_err() {
            self.shared.stay_on();
        }
        done
    }
}
