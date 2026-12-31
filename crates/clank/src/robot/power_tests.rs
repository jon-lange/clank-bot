use super::power::{is_his_own_pi, turn_off_within};
use super::tests::{Heard, robot};
use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::mpsc::channel;

type Count = Arc<AtomicUsize>;

fn counted(clank: &mut Robot, works: bool) -> Count {
    let count = Count::default();
    let (times, shared) = (count.clone(), clank.shared.clone());
    clank.power_off = Box::new(move || {
        times.fetch_add(1, Ordering::Relaxed);
        anyhow::ensure!(works, "refused");
        shared.quit();
        Ok(())
    });
    count
}

fn runs_after(press: impl FnOnce(&Shared), prepare: impl FnOnce(&mut Robot)) -> (usize, Vec<String>, View) {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, heard, _) = robot(&folder, "hello");
    let _ = clank.shared.own_pi.set(true);
    let count = counted(&mut clank, true);
    prepare(&mut clank);
    press(&clank.shared);
    let shared = clank.shared.clone();
    let (finished, done) = channel();
    let running = std::thread::spawn(move || {
        clank.run(&events);
        finished.send(())
    });
    done.recv_timeout(Duration::from_secs(20)).expect("he never turned off");
    running.join().unwrap().unwrap();
    let said = lock(&heard).clone();
    (count.load(Ordering::Relaxed), said, shared.view())
}

#[test]
fn turn_off_on_the_screen_says_goodbye_and_turns_off_exactly_once() {
    let hurried = |shared: &Shared| {
        shared.press_turn_off();
        shared.press_turn_off();
        shared.press_talk();
    };
    let (times, said, view) = runs_after(hurried, |_| ());
    assert_eq!(times, 1);
    assert!(said.len() == 1 && said[0].starts_with("Good night."), "{said:?}");
    let shown = view.card.unwrap().title;
    assert!(shown.contains("wait 30 seconds") && shown.contains("Plug me in again"), "{shown}");
}

#[test]
fn the_goodbye_shows_at_once_even_while_he_is_busy_or_asleep() {
    let folder = tempfile::tempdir().unwrap();
    let (clank, _events, _, _) = robot(&folder, "");
    clank.shared.change(|view| (view.phase, view.rest, view.muted) = (Phase::Thinking, Rest::Night, true));
    clank.shared.press_turn_off();
    let view = clank.shared.view();
    assert!(view.card.is_some() && view.rest == Rest::Awake && clank.shared.stop.load(Ordering::Relaxed));
    for (touch, phase) in [(true, Phase::Idle), (false, Phase::Idle), (true, Phase::Speaking)] {
        clank.shared.stop.store(false, Ordering::Relaxed);
        clank.shared.change(|view| (view.phase, view.muted) = (phase, false));
        if touch {
            clank.shared.touch()
        } else {
            clank.shared.clear()
        }
        assert!(clank.shared.view().card.is_some(), "a touch put his goodbye away");
        assert!(!clank.shared.stop.load(Ordering::Relaxed), "a touch cut his goodbye short");
    }
}

#[test]
fn nothing_he_still_finishes_takes_the_goodbye_off_the_screen_before_he_is_off() {
    let folder = tempfile::tempdir().unwrap();
    let (clank, _events, _, _) = robot(&folder, "");
    clank.shared.press_turn_off();
    let words = clank.shared.view().card.unwrap().title;
    clank.shared.change(|view| {
        view.caption = "You: hello".into();
        (view.card, view.photo, view.rest) = (None, Pixmap::new(4, 4).map(Arc::new), Rest::Night);
    });
    let view = clank.shared.view();
    assert_eq!(view.card.map(|card| card.title), Some(words), "someone could unplug him too early");
    assert!(view.photo.is_none() && view.rest == Rest::Awake);
}

struct Nothing;

impl Ears for Nothing {
    fn load(&mut self) -> Result<()> {
        anyhow::bail!("no internet")
    }
    fn hears_name(&mut self) -> Result<bool> {
        anyhow::bail!("no microphone")
    }
    fn rest(&mut self) {}
    fn record(&mut self, _: f32, _: &AtomicBool, _: &crate::audio::sound::Meter) -> Result<Vec<f32>> {
        anyhow::bail!("no microphone")
    }
    fn transcribe(&mut self, _: &[f32]) -> Result<String> {
        anyhow::bail!("no microphone")
    }
}

impl Voice for Nothing {
    fn say(&mut self, _: &str, _: f32, _: &AtomicBool, _: &Arc<crate::audio::sound::Meter>) -> Result<()> {
        anyhow::bail!("no speaker")
    }
}

#[test]
fn it_works_without_microphone_speaker_and_internet() {
    let (times, said, view) = runs_after(Shared::press_turn_off, |clank| {
        (clank.ears, clank.voice, clank.wake) = (Box::new(Nothing), Box::new(Nothing), true);
    });
    assert!(times == 1 && said.is_empty() && view.card.unwrap().title.contains("30 seconds"));
}

#[test]
fn a_refused_shutdown_is_admitted_and_can_be_tried_again() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, heard, _) = robot(&folder, "");
    let count = counted(&mut clank, false);
    for times in 1..3 {
        clank.shared.press_turn_off();
        assert!(clank.obeys_the_panel(), "he left instead of staying on");
        assert_eq!(count.load(Ordering::Relaxed), times);
        assert!(!clank.shared.goes_off() && !clank.shared.leaving() && clank.shared.view().card.is_none());
        assert_eq!(clank.shared.view().phase, Phase::Idle);
    }
    assert_eq!(clank.shared.faults.next(), Some(Step::TurningOff));
    assert!(lock(&heard).iter().any(|words| words.starts_with("Something went wrong")));
}

#[test]
fn a_stuck_robot_is_turned_off_by_his_screen_and_only_once() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, _, _) = robot(&folder, "");
    let count = counted(&mut clank, true);
    assert!(!clank.shared.off_is_overdue(Duration::ZERO), "nobody asked");
    clank.shared.press_turn_off();
    assert!(!clank.shared.off_is_overdue(Duration::from_secs(60)));
    assert!(clank.shared.off_is_overdue(Duration::ZERO) && !clank.shared.off_is_overdue(Duration::ZERO));
    assert!(!clank.obeys_the_panel() && count.load(Ordering::Relaxed) == 0, "it was turned off twice");
}

fn computer(own_pi: bool) -> (Arc<Shared>, Heard, tempfile::TempDir) {
    let folder = tempfile::tempdir().unwrap();
    let (clank, _, heard, _) = robot(&folder, "");
    let _ = clank.shared.own_pi.set(own_pi);
    (clank.shared, heard, folder)
}

#[test]
fn only_his_own_pi_is_ever_shut_down() {
    for (own_pi, times) in [(true, 1), (false, 0)] {
        let (shared, _, _folder) = computer(own_pi);
        let mut asked = 0;
        let shut_down = || {
            asked += 1;
            Ok(())
        };
        turn_off_within(&shared, shut_down, Duration::ZERO, Duration::ZERO).unwrap();
        assert_eq!(asked, times);
        assert!(shared.leaving(), "his program stayed open");
    }
    let (pi, board) = ("Raspberry Pi 5 Model B Rev 1.0\0", "ThinkPad X1");
    assert!(is_his_own_pi(true, pi) == cfg!(target_os = "linux"));
    assert!(!is_his_own_pi(false, pi) && !is_his_own_pi(true, board) && !is_his_own_pi(true, ""));
}

#[test]
fn his_last_words_stay_long_enough_to_read_before_the_shutdown_begins() {
    let (shared, _, _folder) = computer(true);
    let (began, to_read) = (Instant::now(), Duration::from_millis(60));
    let (asked, heard) = channel();
    let shut_down = || Ok(asked.send(began.elapsed())?);
    turn_off_within(&shared, shut_down, to_read, to_read).unwrap();
    assert!(heard.recv().unwrap() >= to_read && began.elapsed() >= to_read * 2);
    let refused = turn_off_within(&shared, || anyhow::bail!("refused"), Duration::ZERO, Duration::from_secs(600));
    assert!(refused.is_err());
}

#[test]
fn on_a_computer_his_goodbye_does_not_ask_to_unplug_it() {
    let (shared, _, _folder) = computer(false);
    shared.press_turn_off();
    assert_eq!(shared.view().card.unwrap().title, "Good night.");
}
