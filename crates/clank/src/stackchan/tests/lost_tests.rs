use super::*;
use crate::bots::Status;

const TO_NOTICE: Duration = Duration::from_secs(16);

fn until(what: &str, time: Duration, done: impl Fn() -> bool) {
    let began = Instant::now();
    while !done() {
        assert!(began.elapsed() < time, "no {what} after {time:?}");
        wait(Duration::from_millis(20));
    }
}

fn job(home: &Home) {
    let id = home.robot.bots.send("finance", "rent?").unwrap();
    home.robot.job_changed(&id, Status::Done("Paid.".into())).unwrap();
}

#[test]
fn a_message_to_a_body_without_power_is_told_once_it_is_back() {
    let home = Home::new(&[], 0.2);
    let _unplugged = home.body();
    job(&home);
    until("notice", TO_NOTICE, || home.robot.view().caption.contains("lost the link"));
    assert_eq!(home.robot.bots.untold().len(), 1, "it counts as told, but nobody heard it");
    let mut back = home.body();
    back.until("the message", |body| body.has("speech", "action", "end")).unwrap();
    back.stay(Duration::from_secs(1)).unwrap();
    assert!(back.voice.len() > 24000 / 10 && back.has("caption", "text", "Finance. Paid."));
    assert_eq!(back.news.iter().filter(|(_, news)| news["action"] == "start").count(), 1, "he repeats himself");
    assert!(home.robot.bots.untold().is_empty());
}

#[test]
fn a_talk_with_a_body_that_lost_its_power_ends_and_he_does_not_listen_to_it() {
    let home = Home::new(&["hello", "never"], 0.2);
    let mut body = home.body();
    body.touch().unwrap();
    body.until("his voice", |body| !body.voice.is_empty()).unwrap();
    until("notice", TO_NOTICE, || home.robot.view().caption.contains("lost the link"));
    home.rests();
    wait(Duration::from_secs(4));
    assert!(home.robot.view().caption.contains("lost the link"), "{:?}", home.robot.view().caption);
    assert_eq!(lock(&home.heard).len(), 1, "he listened to a body that is gone");
}

#[test]
fn a_message_that_a_person_stops_is_heard_even_if_the_body_never_says_so() {
    let home = Home::new(&[], 0.2);
    let _silent = home.body();
    job(&home);
    until("his voice", TO_NOTICE, || home.robot.phase() == Phase::Speaking);
    wait(Duration::from_millis(500));
    home.robot.stop_talk();
    home.rests();
    until("the note that it was told", Duration::from_secs(1), || home.robot.bots.untold().is_empty());
    assert!(!home.robot.view().caption.contains("lost the link"));
}

#[test]
fn a_network_that_stands_still_for_six_seconds_is_not_a_lost_body() {
    let home = Home::new(&[], 3.0);
    let shaky = touch_tests::halting(&home, Duration::from_secs(2), Duration::from_secs(6));
    let mut body = home.visit(&shaky, "desk").unwrap();
    job(&home);
    let told = |_: &PretendBody| home.robot.bots.untold().is_empty() && home.robot.phase() == Phase::Idle;
    body.within(Duration::from_secs(20), "the end of the message", told).unwrap();
    body.stay(Duration::from_secs(1)).unwrap();
    assert!(!home.robot.view().caption.contains("lost the link"), "{:?}", home.robot.view().caption);
    assert_eq!(body.news.iter().filter(|(_, news)| news["action"] == "start").count(), 1);
}
