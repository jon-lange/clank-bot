use super::*;
use botstack_audio::opus::{Application, Bitrate, Channels, Encoder};
use botstack_audio::{DOWNLINK_FRAME, UPLINK_FRAME, UPLINK_RATE};
use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::Receiver;

const BODIES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../bodies/stackchan");
const PATIENCE: Duration = Duration::from_secs(20);
const AT_ONCE: Duration = Duration::from_millis(600);
const ANOTHER_TOUCH: Duration = Duration::from_millis(450);
const A_MINUTE: Duration = Duration::from_secs(60);

struct RealBody {
    program: Child,
    fingers: Option<ChildStdin>,
    news: Receiver<String>,
    seen: Vec<String>,
}

fn port_for_docker(address: &str) -> String {
    format!("wss://host.docker.internal:{}{}", address.rsplit(':').next().unwrap(), door::PATH)
}

fn spoken_packet() -> Vec<u8> {
    let mut encoder = Encoder::new(UPLINK_RATE, Channels::Mono, Application::Voip).unwrap();
    encoder.set_bitrate(Bitrate::Bits(24_000)).unwrap();
    let question = question();
    let (frames, _) = question.as_chunks::<UPLINK_FRAME>();
    frames.iter().map(|frame| encoder.encode_vec(frame, 255).unwrap()).last().unwrap()
}

impl RealBody {
    fn paired(pairs: &Pairs, address: &str) -> Self {
        pairs.pair("desk", &port_for_docker(address)).unwrap();
        Self::with(&pairs.pairing("desk"))
    }

    fn with(pairing: &std::path::Path) -> Self {
        let block = pairing.with_extension("block");
        let flash = format!("{BODIES}/robot.py");
        let made = Command::new("python3").args([&flash, "pairing"]).args([pairing, &block]).status().unwrap();
        assert!(made.success(), "flash.sh would refuse Clank's own pairing file");
        let mut program = Command::new(format!("{BODIES}/talk.sh"))
            .arg("body")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut fingers = program.stdin.take().unwrap();
        fingers.write_all(&std::fs::read(block).unwrap()).unwrap();
        let packet = spoken_packet();
        fingers.write_all(&[u8::try_from(packet.len()).unwrap()]).unwrap();
        fingers.write_all(&packet).unwrap();
        let lines = BufReader::new(program.stdout.take().unwrap()).lines();
        let (tell, news) = channel();
        std::thread::spawn(move || lines.map_while(Result::ok).try_for_each(|line| tell.send(line)));
        Self { program, fingers: Some(fingers), news, seen: Vec::new() }
    }

    fn touch(&mut self) {
        self.fingers.as_mut().unwrap().write_all(b"t").unwrap();
    }

    fn until(&mut self, wanted: &str) -> usize {
        self.within(PATIENCE, wanted)
    }

    fn within(&mut self, time: Duration, wanted: &str) -> usize {
        let (began, from) = (Instant::now(), self.seen.len());
        while let Ok(line) = self.news.recv_timeout(time.saturating_sub(began.elapsed())) {
            self.seen.push(line);
            if self.seen.last().is_some_and(|line| line == wanted) {
                return self.seen.len() - from;
            }
        }
        panic!("no {wanted:?} within {time:?}: {:?}", &self.seen[from..]);
    }

    fn stay(&mut self, time: Duration) -> &[String] {
        let (began, from) = (Instant::now(), self.seen.len());
        while let Ok(line) = self.news.recv_timeout(time.saturating_sub(began.elapsed())) {
            self.seen.push(line);
        }
        &self.seen[from..]
    }
}

impl Drop for RealBody {
    fn drop(&mut self) {
        self.fingers = None;
        let _ = self.program.wait();
    }
}

#[test]
#[ignore = "needs Docker and the body's software: run bodies/stackchan/talk.sh"]
fn real_body_has_a_whole_talk_with_sound_both_ways_and_follows_his_face() {
    let home = Home::new(&["hello", "hello again", "thanks"], 0.5);
    let mut body = RealBody::paired(&home.pairs, &home.address);
    body.until("face idle");
    body.stay(AT_ONCE);
    assert!(!body.seen.iter().any(|line| line == "microphone on"));
    let began = Instant::now();
    body.touch();
    for _ in 0..2 {
        for step in ["microphone on", "microphone off", "face thinking", "face speaking"] {
            body.until(step);
        }
    }
    for step in ["microphone on", "microphone off", "face idle"] {
        body.until(step);
    }
    assert!(began.elapsed() < Duration::from_secs(9), "he waited in vain for played: {:?}", began.elapsed());
    let sounds: Vec<_> = body.seen.iter().filter_map(|line| line.strip_prefix("sound ")).collect();
    assert!(sounds.iter().all(|count| *count == DOWNLINK_FRAME.to_string()), "{sounds:?}");
    assert!((16..=20).contains(&sounds.len()), "{} packets of his voice came", sounds.len());
    let heard = lock(&home.heard).clone();
    assert!(heard.len() == 3 && heard.iter().all(|level| *level > 0.1), "his ears got {heard:?}");
    let has = |line: &str| body.seen.iter().any(|seen| seen == line);
    assert!(has("mood smug") && has("caption Indeed."), "{:?}", body.seen);
    assert!(has("sending Voice to his StackChan, at home"), "{:?}", body.seen);
    assert!(!body.seen.iter().any(|line| line.starts_with("unknown")), "{:?}", body.seen);
}

#[test]
#[ignore = "needs Docker and the body's software: run bodies/stackchan/talk.sh"]
fn real_body_stops_him_with_a_touch_and_the_next_touch_starts_a_talk() {
    let home = Home::new(&["hello", "hello", "never"], 6.0);
    let mut body = RealBody::paired(&home.pairs, &home.address);
    body.until("face idle");
    body.stay(AT_ONCE);
    for _ in 0..2 {
        body.touch();
        body.until("microphone on");
        body.until("face speaking");
        body.until("sound 1440");
        body.touch();
        body.within(AT_ONCE, "silent");
        body.within(AT_ONCE, "face idle");
        let after = body.stay(AT_ONCE);
        assert!(!after.iter().any(|line| line.starts_with("sound") || line == "microphone on"), "{after:?}");
    }
    home.rests();
    body.touch();
    body.until("microphone on");
    body.stay(ANOTHER_TOUCH);
    body.touch();
    body.within(AT_ONCE, "microphone off");
    assert!(!body.stay(AT_ONCE).iter().any(|line| line == "microphone on"));
}

#[test]
#[ignore = "needs Docker and the body's software: run bodies/stackchan/talk.sh"]
fn real_body_takes_a_stroke_for_one_touch_and_closes_a_microphone_that_stays_open_too_long() {
    let home = Home::new(&[WITHOUT_END, "hello"], 0.1);
    let mut body = RealBody::paired(&home.pairs, &home.address);
    body.until("face idle");
    body.stay(AT_ONCE);
    body.touch();
    body.until("microphone on");
    body.touch();
    let began = Instant::now();
    body.within(A_MINUTE + PATIENCE, "microphone off");
    assert!(began.elapsed() > A_MINUTE - AT_ONCE, "closed after {:?}", began.elapsed());
    home.rests();
    assert!(!body.stay(AT_ONCE).iter().any(|line| line == "microphone on"));
    body.touch();
    body.until("microphone on");
}

#[test]
#[ignore = "needs Docker and the body's software: run bodies/stackchan/talk.sh"]
fn real_body_closes_its_microphone_when_he_is_muted_or_the_link_is_lost_and_comes_back() {
    let home = Home::new(&["hello", "hello", "hello"], 0.1);
    let relay = TcpListener::bind("127.0.0.1:0").unwrap();
    let (near, far) = (relay.local_addr().unwrap().to_string(), home.address.clone());
    let open = Arc::new(Mutex::new(Vec::<TcpStream>::new()));
    let kept = open.clone();
    std::thread::spawn(move || {
        for near in relay.incoming().map_while(Result::ok) {
            let far = TcpStream::connect(&far).unwrap();
            let clones = || (near.try_clone().unwrap(), far.try_clone().unwrap());
            for (mut from, mut to) in [clones(), (clones().1, clones().0)] {
                std::thread::spawn(move || std::io::copy(&mut from, &mut to));
            }
            lock(&kept).extend([near, far]);
        }
    });
    let mut body = RealBody::paired(&home.pairs, &near);
    body.until("face idle");
    body.stay(AT_ONCE);
    body.touch();
    body.until("microphone on");
    home.robot.toggle_mute();
    body.within(AT_ONCE, "microphone off");
    body.within(AT_ONCE, "muted");
    home.robot.toggle_mute();
    body.within(AT_ONCE, "not muted");
    home.rests();
    body.stay(ANOTHER_TOUCH);
    body.touch();
    body.until("microphone on");
    for stream in lock(&open).drain(..) {
        let _ = stream.shutdown(std::net::Shutdown::Both);
    }
    body.until("microphone off");
    body.until("trouble Can't reach your computer");
    body.until("trouble ");
    home.rests();
    assert!(!body.stay(AT_ONCE).iter().any(|line| line == "microphone on"), "the old talk came back");
    body.touch();
    body.until("microphone on");
}

#[test]
#[ignore = "needs Docker and the body's software: run bodies/stackchan/talk.sh"]
fn real_body_says_when_it_was_cancelled_or_another_body_is_connected() {
    let home = Home::new(&["hello"], 0.1);
    let other = home.visit(&home.address, "shelf").unwrap();
    let mut body = RealBody::paired(&home.pairs, &home.address);
    body.until("trouble Another robot is connected");
    drop(other);
    body.until("trouble ");
    home.pairs.cancel("desk").unwrap();
    body.until("trouble Your computer doesn't know me");
}

#[test]
#[ignore = "needs Docker and the body's software: run bodies/stackchan/talk.sh"]
fn real_body_never_talks_to_a_stranger_who_answers_in_his_place() {
    let (home, stranger) = (Home::new(&[], 0.1), Home::new(&[], 0.1));
    home.pairs.pair("desk", &port_for_docker(&stranger.address)).unwrap();
    let mut body = RealBody::with(&home.pairs.pairing("desk"));
    body.until("trouble Can't reach your computer");
    body.within(AT_ONCE, "first try over");
    body.until("trouble Can't reach your computer");
    assert!(!body.seen.iter().any(|line| line == "trouble "), "{:?}", body.seen);
}

#[test]
#[ignore = "needs Docker and the body's software: run bodies/stackchan/talk.sh"]
fn real_body_knows_when_its_first_try_is_over_with_and_without_a_computer() {
    let home = Home::new(&[], 0.1);
    let nobody = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    for (address, outcome) in [(&home.address, "trouble "), (&nobody, "trouble Can't reach your computer")] {
        let mut body = RealBody::paired(&home.pairs, address);
        body.until(outcome);
        body.within(AT_ONCE, "first try over");
    }
}
