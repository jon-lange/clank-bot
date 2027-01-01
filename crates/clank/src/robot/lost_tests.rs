use super::tests::{Heard, robot};
use super::*;
use crate::Plain;
use crate::audio::sound::Meter;
use crate::bots::Status;
use crate::state::Card;
use std::sync::atomic::{AtomicBool, AtomicUsize};

#[derive(Clone, Default)]
struct Body {
    here: Arc<AtomicBool>,
    dies: Arc<AtomicBool>,
    heard: Heard,
    tried: Heard,
    reached: Heard,
    dies_after: Arc<AtomicUsize>,
}

impl Voice for Body {
    fn say(&mut self, spoken: &str, _: f32, _: &AtomicBool, _: &Arc<Meter>) -> Result<()> {
        lock(&self.tried).push(spoken.into());
        if self.is_there() {
            lock(&self.reached).push(spoken.into());
        }
        let heard = lock(&self.heard).len();
        if self.dies.load(Ordering::Relaxed) && heard >= self.dies_after.load(Ordering::Relaxed) {
            self.here.store(false, Ordering::Relaxed);
        }
        if !self.is_there() {
            return Err(Plain::refusal("I lost the link to my body."));
        }
        lock(&self.heard).push(spoken.into());
        Ok(())
    }

    fn is_there(&self) -> bool {
        self.here.load(Ordering::Relaxed)
    }
}

fn with_a_body(folder: &tempfile::TempDir) -> (Robot, Receiver<Event>, Body) {
    let (mut clank, events, _, _) = robot(folder, "");
    let body = Body::default();
    clank.voice = Box::new(body.clone());
    (clank, events, body)
}

fn goes_on(clank: &mut Robot, events: &Receiver<Event>) {
    for _ in 0..5 {
        clank.keep_time().into_iter().for_each(|event| clank.handle(event));
        clank.show_what_waited();
        events.try_iter().collect::<Vec<_>>().into_iter().for_each(|event| clank.handle(event));
    }
}

#[test]
fn an_answer_of_a_bot_that_nobody_heard_waits_for_the_body_and_is_told_once() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, body) = with_a_body(&folder);
    let id = clank.shared.bots.send("finance", "spending?").unwrap();
    clank.shared.job_changed(&id, Status::Done("Forty.".into())).unwrap();
    goes_on(&mut clank, &events);
    assert_eq!(clank.shared.bots.untold().len(), 1, "it counts as told, but nobody heard it");
    assert_eq!(lock(&body.tried).len(), 1, "he talks to nobody again and again");
    body.here.store(true, Ordering::Relaxed);
    goes_on(&mut clank, &events);
    assert_eq!(*lock(&body.heard), ["Finance. Forty."]);
    assert!(clank.shared.bots.untold().is_empty());
}

#[test]
fn a_body_that_dies_at_every_message_does_not_get_it_for_ever() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, body) = with_a_body(&folder);
    body.dies.store(true, Ordering::Relaxed);
    clank.handle(Event::Card {
        card: Card { title: "Finance".into(), text: "Paid.".into(), from: Sender::Bot },
        aloud: true,
        job: None,
    });
    clank.handle(Event::Ring("Time's up: tea.".into()));
    for _ in 0..9 {
        body.here.store(true, Ordering::Relaxed);
        goes_on(&mut clank, &events);
    }
    let again = "While my body was away: Time's up: tea.";
    assert_eq!(*lock(&body.reached), ["Finance. Paid.", "Finance. Paid.", again, again]);
}

#[test]
fn a_timer_that_breaks_the_link_at_its_second_ring_does_not_ring_for_ever() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, body) = with_a_body(&folder);
    body.dies.store(true, Ordering::Relaxed);
    clank.handle(Event::Ring("Time's up: tea.".into()));
    for _ in 0..9 {
        lock(&body.heard).clear();
        body.dies_after.store(1, Ordering::Relaxed);
        body.here.store(true, Ordering::Relaxed);
        goes_on(&mut clank, &events);
    }
    let reached = lock(&body.reached).clone();
    assert_eq!(reached.len(), 4, "he rings again and again: {reached:?}");
}

#[test]
fn two_messages_for_a_body_that_dies_at_each_do_not_take_turns_for_ever() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, body) = with_a_body(&folder);
    body.dies.store(true, Ordering::Relaxed);
    for words in ["One.", "Two."] {
        clank.shared.card(Sender::Bot, "News", words, true);
    }
    for _ in 0..12 {
        body.here.store(true, Ordering::Relaxed);
        goes_on(&mut clank, &events);
    }
    lock(&body.tried).clear();
    body.here.store(true, Ordering::Relaxed);
    goes_on(&mut clank, &events);
    assert!(lock(&body.tried).is_empty(), "he still repeats {:?}", lock(&body.tried));
}

#[test]
fn a_timer_behind_a_message_that_broke_the_link_still_rings_when_the_body_is_back() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, body) = with_a_body(&folder);
    clank.shared.card(Sender::Bot, "Finance", "Paid.", true);
    clank.handle(Event::Ring("Time's up: tea.".into()));
    body.dies.store(true, Ordering::Relaxed);
    body.here.store(true, Ordering::Relaxed);
    clank.show_what_waited();
    goes_on(&mut clank, &events);
    body.dies.store(false, Ordering::Relaxed);
    body.here.store(true, Ordering::Relaxed);
    lock(&body.heard).clear();
    goes_on(&mut clank, &events);
    let rang = lock(&body.heard).iter().filter(|heard| heard.ends_with("tea.")).count();
    assert_eq!(rang, 3, "the timer is gone, and no body ever heard it: {:?}", lock(&body.tried));
}

#[test]
fn a_timer_that_ends_while_the_body_is_away_rings_when_it_is_back() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, body) = with_a_body(&folder);
    clank
        .brain
        .timers
        .add("1s", "tea", &ZonedDateTime::now().checked_sub(jiff::Span::new().minutes(20)).unwrap())
        .unwrap();
    goes_on(&mut clank, &events);
    assert!(lock(&body.tried).is_empty(), "he rang for nobody");
    body.here.store(true, Ordering::Relaxed);
    goes_on(&mut clank, &events);
    assert_eq!(*lock(&body.heard), ["I was away when this was due: tea."; 3]);
}

#[test]
fn a_timer_cut_off_by_a_lost_body_rings_again_when_it_is_back() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, body) = with_a_body(&folder);
    clank.handle(Event::Ring("Time's up: tea.".into()));
    assert_eq!(lock(&body.tried).len(), 1, "he rang on for nobody");
    body.here.store(true, Ordering::Relaxed);
    goes_on(&mut clank, &events);
    assert_eq!(*lock(&body.heard), ["While my body was away: Time's up: tea."; 3]);
}

#[test]
fn a_body_that_is_away_for_days_leaves_no_endless_list_and_the_answer_of_a_bot_stays_in_it() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, body) = with_a_body(&folder);
    let id = clank.shared.bots.send("finance", "spending?").unwrap();
    clank.shared.job_changed(&id, Status::Done("Forty.".into())).unwrap();
    for number in 0..50 {
        clank.shared.card(Sender::Bot, "News", &number.to_string(), true);
        goes_on(&mut clank, &events);
    }
    body.here.store(true, Ordering::Relaxed);
    goes_on(&mut clank, &events);
    let heard = lock(&body.heard).clone();
    assert_eq!((heard.len(), heard[0].as_str(), heard[19].as_str()), (20, "Finance. Forty.", "News. 49"));
}
