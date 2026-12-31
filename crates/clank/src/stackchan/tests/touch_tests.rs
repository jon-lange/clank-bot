use super::*;
use crate::faults::Step;

fn has_state(body: &PretendBody, from: usize, state: &str) -> bool {
    body.news[from..].iter().any(|(_, news)| news["type"] == "state" && news["value"] == state)
}

#[test]
fn a_touch_that_stops_listening_drops_what_he_heard() {
    let home = Home::new(&["hello", "thanks"], 0.1);
    let mut body = home.body();
    body.touch().unwrap();
    body.until("microphone", |body| body.microphone).unwrap();
    body.stay(Duration::from_millis(150)).unwrap();
    body.touch().unwrap();
    body.stay(Duration::from_secs(1)).unwrap();
    assert!(!has_state(&body, 0, "thinking") && body.voice.is_empty() && body.is_idle(), "{:?}", body.news);
    body.news.clear();
    whole_talk(&mut body);
    assert!(!body.voice.is_empty());
}

#[test]
fn a_fault_is_on_the_body_and_the_next_touch_already_starts_a_talk() {
    let home = Home::new(&["hello", "thanks"], 0.1);
    let mut body = home.body();
    home.robot.faults.failed(Step::Weather, &"offline");
    body.until("the fault", |body| body.has("caption", "text", "Weather failed")).unwrap();
    body.touch().unwrap();
    body.until("microphone", |body| body.microphone).unwrap();
}

#[test]
fn a_touch_during_a_question_of_the_first_tour_ends_it_without_an_error() {
    let home = Home::new(&["show me around", "Sam"], 2.0);
    let mut body = home.body();
    body.touch().unwrap();
    body.until("his question", |body| body.voice.len() > 24000 / 2).unwrap();
    let from = body.news.len();
    body.touch().unwrap();
    body.stay(Duration::from_secs(1)).unwrap();
    let texts: Vec<_> = body.news[from..].iter().filter_map(|(_, news)| news["text"].as_str()).collect();
    assert!(body.is_idle() && !has_state(&body, from, "listening"), "{:?}", body.news);
    assert!(!texts.iter().any(|text| text.contains("only after a touch")), "{texts:?}");
}

#[test]
fn he_does_not_believe_that_a_body_without_power_heard_him() {
    let home = Home::new(&[], 0.2);
    let _unplugged = home.body();
    home.robot.card(Sender::Bot, "Finance", "The rent is due.", true);
    let began = Instant::now();
    while !home.robot.view().caption.contains("lost the link") {
        assert!(began.elapsed() < Duration::from_secs(15), "he thinks it was heard: {:?}", home.robot.view().caption);
        wait(Duration::from_millis(20));
    }
}

pub fn halting(home: &Home, every: Duration, stands_still: Duration) -> String {
    let relay = TcpListener::bind("127.0.0.1:0").unwrap();
    let (shaky, steady) = (relay.local_addr().unwrap().to_string(), home.address.clone());
    std::thread::spawn(move || {
        let mut near = relay.accept().unwrap().0;
        let mut far = TcpStream::connect(steady).unwrap();
        let (mut near_too, mut far_too) = (near.try_clone().unwrap(), far.try_clone().unwrap());
        std::thread::spawn(move || std::io::copy(&mut near_too, &mut far_too));
        let (mut bytes, mut paused) = ([0; 4096], Instant::now());
        while let Ok(read @ 1..) = far.read(&mut bytes) {
            if paused.elapsed() > every {
                wait(stands_still);
                paused = Instant::now();
            }
            if near.write_all(&bytes[..read]).is_err() {
                break;
            }
        }
    });
    shaky
}

#[test]
fn a_pause_of_a_second_and_a_half_in_the_network_is_not_heard() {
    let home = Home::new(&["hello", "thanks"], 6.0);
    let shaky = halting(&home, Duration::from_secs(2), Duration::from_millis(1500));
    let mut body = home.visit(&shaky, "desk").unwrap();
    body.questions = (0..2).map(|_| question()).collect();
    body.touch().unwrap();
    body.within(Duration::from_secs(20), "the end", |body| body.has("speech", "action", "end")).unwrap();
    assert!(body.voice.len() > 5 * 24000);
    assert!(body.longest_gap < Duration::from_millis(60), "{:?} of silence", body.longest_gap);
}
