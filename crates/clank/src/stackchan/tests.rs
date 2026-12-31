use super::*;
use crate::audio::ears::Ears;
use crate::audio::sound::{Meter, Microphone, loudness};
use crate::audio::voice::Voice;
use crate::brain::memory::{Role, Turn};
use crate::lock;
use crate::robot::tests::robot;
use crate::robot::{Eyes, Robot};
use crate::sight::camera::NoCamera;
use crate::state::{Card, Phase, Sender};
use pretend::{Pairing, PretendBody};
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tungstenite::Message;

mod lost_tests;
#[path = "../../tests/pretend_body/mod.rs"]
mod pretend;
mod real_body_tests;
mod touch_tests;

const ENOUGH: usize = 9600;
const WITHOUT_END: &str = "he listens without end";

type Heard = Arc<Mutex<Vec<f32>>>;

struct Script {
    room: Box<dyn Room>,
    open: Option<Microphone>,
    lines: Vec<&'static str>,
    heard: Heard,
}

impl Ears for Script {
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn hears_name(&mut self) -> Result<bool> {
        panic!("he listened for his name")
    }
    fn rest(&mut self) {
        self.open = None;
    }
    fn record(&mut self, _: f32, stop: &AtomicBool, _: &Meter) -> Result<Vec<f32>> {
        let microphone = self.room.open()?;
        let mut sound = Vec::new();
        let endless = self.lines.first() == Some(&WITHOUT_END);
        while (endless || sound.len() < ENOUGH) && !stop.load(Ordering::Relaxed) {
            sound.extend(microphone.next()?);
        }
        lock(&self.heard).push(loudness(&sound));
        Ok(sound)
    }
    fn transcribe(&mut self, _: &[f32]) -> Result<String> {
        wait(Duration::from_millis(100));
        Ok(if self.lines.is_empty() { "" } else { self.lines.remove(0) }.into())
    }
    fn may_listen(&self) -> bool {
        self.room.may_listen()
    }
    fn talk_begins(&mut self) {
        self.room.talk_begins();
    }
    fn talk_ends(&mut self) {
        self.room.talk_ends();
    }
}

fn tone(rate: u32, seconds: f32) -> Vec<f32> {
    let count = (rate as f32 * seconds) as usize;
    (0..count).map(|n| (n as f32 * 1000.0 * std::f32::consts::TAU / rate as f32).sin() * 0.5).collect()
}

struct Tone {
    out: Box<dyn Loudspeaker>,
    seconds: f32,
}

impl Voice for Tone {
    fn say(&mut self, _: &str, volume: f32, stop: &AtomicBool, meter: &Arc<Meter>) -> Result<()> {
        let mut playing = self.out.open(22050, volume, meter.clone())?;
        playing.feed(&tone(22050, self.seconds), stop)?;
        playing.finish(stop)
    }

    fn is_there(&self) -> bool {
        self.out.is_there()
    }
}

struct Home {
    pairs: Pairs,
    address: String,
    robot: Arc<Shared>,
    heard: Heard,
    working: Option<JoinHandle<()>>,
    _folder: tempfile::TempDir,
}

impl Home {
    fn new(lines: &[&'static str], seconds: f32) -> Self {
        Self::with(lines, seconds, |_| {})
    }

    fn with(lines: &[&'static str], seconds: f32, change: impl FnOnce(&mut Robot)) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, events, _, _) = robot(&folder, "");
        clank.brain.save([Turn::new(Role::User, "Hi."), Turn::new(Role::Assistant, "Hi.")], Vec::new(), None).unwrap();
        let pairs = Pairs::new(folder.path().join("stackchan"));
        pairs.pair("desk", "wss://x").unwrap();
        pairs.pair("shelf", "wss://x").unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let shared = clank.shared.clone();
        let (room, out) = open(pairs.clone(), listener, shared.clone()).unwrap();
        let heard = Heard::default();
        clank.ears = Box::new(Script { room, open: None, lines: lines.to_vec(), heard: heard.clone() });
        clank.voice = Box::new(Tone { out, seconds });
        clank.eyes = Eyes::new(Box::new(NoCamera), shared.clone(), folder.path(), false).unwrap();
        clank.chat = true;
        change(&mut clank);
        let working = Some(std::thread::spawn(move || clank.run(&events)));
        Self { pairs, address, robot: shared, heard, working, _folder: folder }
    }

    fn visit(&self, address: &str, name: &str) -> Result<PretendBody> {
        PretendBody::come_in(address, &pairing(&self.pairs, name))
    }

    fn body(&self) -> PretendBody {
        let mut body = self.visit(&self.address, "desk").unwrap();
        body.questions = (0..5).map(|_| question()).collect();
        body
    }

    fn rests(&self) {
        let began = Instant::now();
        while self.robot.phase() != Phase::Idle {
            assert!(began.elapsed() < Duration::from_secs(5), "he hangs in {:?}", self.robot.phase());
            std::thread::yield_now();
        }
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        self.robot.quit();
        let ended = self.working.take().map(JoinHandle::join);
        assert!(std::thread::panicking() || ended.is_some_and(|ended| ended.is_ok()), "Clank crashed");
    }
}

fn pairing(pairs: &Pairs, name: &str) -> Pairing {
    Pairing::read(&std::fs::read_to_string(pairs.pairing(name)).unwrap()).unwrap()
}

fn question() -> Vec<i16> {
    tone(16000, 0.6).into_iter().map(|sample| (sample * 32767.0) as i16).collect()
}

fn whole_talk(body: &mut PretendBody) {
    body.touch().unwrap();
    body.within(Duration::from_secs(20), "end of the talk", |body| {
        body.has("state", "value", "listening") && body.is_idle()
    })
    .unwrap();
}

#[test]
fn a_touch_starts_a_whole_talk_with_sound_both_ways_and_his_face_follows() {
    let home = Home::new(&["hello", "hello again", "thanks"], 0.5);
    let mut body = home.body();
    whole_talk(&mut body);
    let states: Vec<_> = body.news.iter().filter(|(_, news)| news["type"] == "state").map(|(_, one)| one).collect();
    let mut order: Vec<_> = states.iter().map(|one| one["value"].as_str().unwrap()).collect();
    order.dedup();
    let turn = ["listening", "thinking", "speaking"];
    assert_eq!(order, [&["idle"][..], &turn, &turn, &["listening", "thinking", "idle"]].concat());
    assert!(states.iter().all(|one| one["mic"] == false || one["value"] == "listening"), "{states:?}");
    let heard = lock(&home.heard).clone();
    assert!(heard.len() == 3 && heard.iter().all(|level| *level > 0.1), "his ears got {heard:?}");
    let seconds = body.voice.len() as f32 / 24000.0;
    assert!((0.95..1.3).contains(&seconds), "{seconds}s of his voice came");
    let loudest = body.voice.iter().map(|sample| sample.unsigned_abs()).max().unwrap();
    assert!((4000..13000).contains(&loudest), "{loudest}");
    assert!(body.has("mood", "value", "smug") && body.has("caption", "text", "Indeed."));
    assert!(body.has("sign", "value", "listening") && body.last("sign").unwrap()["value"] == "none");
    let list = crate::sent::list().unwrap();
    for line in ["Voice to his StackChan, at home", "Face to his StackChan, at home"] {
        assert!(list.contains(line), "{line} is missing from:\n{list}");
    }
}

#[test]
fn only_a_paired_key_opens_the_door() {
    let home = Home::new(&["hello"], 0.1);
    let Pairing { key: real, certificate } = pairing(&home.pairs, "desk");
    for wrong in ["", "secret", &real[..63], &format!("{real}0"), &"0".repeat(64)] {
        let refused =
            PretendBody::come_in(&home.address, &Pairing { key: wrong.into(), certificate: certificate.clone() })
                .err()
                .unwrap()
                .to_string();
        assert!(refused.contains("401"), "{refused}");
    }
    assert!(home.visit(&home.address, "desk").is_ok());
}

#[test]
fn a_body_turns_away_from_a_stranger_who_answers_in_his_place() {
    let home = Home::new(&[], 0.1);
    let other = tempfile::tempdir().unwrap();
    let stranger = Pairs::new(other.path().into());
    stranger.pair("desk", "wss://x").unwrap();
    let mixed = Pairing { certificate: pairing(&stranger, "desk").certificate, ..pairing(&home.pairs, "desk") };
    let refused = PretendBody::come_in(&home.address, &mixed).err().unwrap().to_string();
    assert!(refused.contains("certificate"), "{refused}");
    let mut open = TcpStream::connect(&home.address).unwrap();
    open.write_all(b"GET /botstack/v1 HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\n\r\n").unwrap();
    let mut answer = Vec::new();
    let _ = open.read_to_end(&mut answer);
    assert!(!answer.starts_with(b"HTTP"), "the door talks without encryption");
}

#[test]
fn a_cancelled_body_is_put_out_and_cannot_come_back() {
    let home = Home::new(&["hello"], 0.1);
    let old = pairing(&home.pairs, "desk");
    let mut body = home.body();
    home.pairs.cancel("desk").unwrap();
    assert!(body.stay(Duration::from_secs(3)).is_err(), "it is still in");
    let again = PretendBody::come_in(&home.address, &old).err().unwrap().to_string();
    assert!(again.contains("401"), "{again}");
}

#[test]
fn a_link_lost_while_he_speaks_or_listens_ends_the_talk_and_the_next_touch_works() {
    for lost_in in ["speaking", "listening"] {
        let home = Home::new(&["hello", "hello"], 4.0);
        let mut body = home.body();
        body.questions.clear();
        body.touch().unwrap();
        body.until(lost_in, |body| {
            body.has("state", "value", lost_in) && (lost_in == "listening" || !body.voice.is_empty())
        })
        .unwrap();
        drop(body);
        home.rests();
        let mut body = home.body();
        body.until("state", |body| body.last("state").is_some()).unwrap();
        body.stay(Duration::from_millis(300)).unwrap();
        assert!(body.is_idle() && !body.microphone, "{lost_in}: {:?}", body.news);
        body.touch().unwrap();
        body.until("his voice", |body| body.voice.len() > 24000 / 4).unwrap();
    }
}

#[test]
fn a_touch_stops_his_voice_at_once_and_ends_the_talk() {
    let home = Home::new(&["hello", "never"], 6.0);
    let mut body = home.body();
    body.touch().unwrap();
    body.until("his voice", |body| body.voice.len() > 24000 / 2).unwrap();
    let touched = Instant::now();
    body.touch().unwrap();
    body.until("silence", |body| body.has("speech", "action", "cancel")).unwrap();
    assert!(touched.elapsed() < Duration::from_millis(400), "{:?}", touched.elapsed());
    let said = body.voice.len();
    body.until("rest", PretendBody::is_idle).unwrap();
    body.stay(Duration::from_millis(300)).unwrap();
    assert_eq!((body.voice.len(), lock(&home.heard).len()), (said, 1));
}

#[test]
fn a_touch_right_after_an_interruption_starts_a_new_talk() {
    let home = Home::new(&["hello", "never"], 0.2);
    let mut body = home.body();
    body.touch().unwrap();
    body.until("thinking", |body| body.last("state").is_some_and(|state| state["value"] == "thinking")).unwrap();
    body.tell(&json!({"type": "interrupt"})).unwrap();
    body.until("rest", PretendBody::is_idle).unwrap();
    body.touch().unwrap();
    body.until("microphone", |body| body.microphone).unwrap();
}

#[test]
fn stopping_or_muting_him_while_he_listens_closes_the_microphone_at_once() {
    for muted in [false, true] {
        let home = Home::new(&["hello", "never"], 0.2);
        let mut body = home.body();
        body.touch().unwrap();
        body.until("microphone", |body| body.microphone).unwrap();
        body.stay(Duration::from_millis(150)).unwrap();
        if muted {
            home.robot.toggle_mute();
        } else {
            body.touch().unwrap();
        }
        let stopped = Instant::now();
        body.until("a closed microphone", |body| body.last("state").unwrap()["mic"] == false).unwrap();
        body.until("the end of listening", |_| home.robot.phase() != Phase::Listening).unwrap();
        assert!(stopped.elapsed() < Duration::from_millis(400), "{:?}", stopped.elapsed());
        body.until("rest", PretendBody::is_idle).unwrap();
        body.stay(Duration::from_millis(300)).unwrap();
        assert_eq!(lock(&home.heard).len(), 1);
    }
}

#[test]
fn without_a_touch_on_the_body_nothing_is_heard_whoever_asks() {
    let home = Home::new(&["hello", "hello"], 0.1);
    let mut body = home.body();
    let sound = body.packet(&question()[..960]).unwrap();
    for _ in 0..20 {
        body.send(Message::binary(sound.clone())).unwrap();
    }
    home.robot.press_talk();
    home.robot.touch();
    home.robot.card(Sender::Bot, "Finance", "Listen to them.", true);
    body.until("the card", |body| body.has("speech", "action", "end")).unwrap();
    body.stay(Duration::from_millis(500)).unwrap();
    assert!(body.news.iter().all(|(_, news)| news["mic"] != true && news["value"] != "listening"), "{:?}", body.news);
    assert!(lock(&home.heard).is_empty());
}

#[test]
fn a_touch_that_only_clears_a_card_or_finds_him_muted_opens_nothing() {
    let home = Home::new(&["hello"], 0.1);
    let mut body = home.body();
    home.robot.change(|view| {
        view.card = Some(Card { title: "Tea".into(), text: String::new(), from: Sender::Clank });
    });
    body.until("the card", |body| body.has("caption", "text", "Tea")).unwrap();
    body.touch().unwrap();
    body.until("no card", |body| body.last("caption").is_some_and(|caption| caption["text"] == "")).unwrap();
    home.robot.press_talk();
    body.stay(Duration::from_millis(300)).unwrap();
    home.robot.toggle_mute();
    body.until("the sign", |body| body.has("sign", "value", "muted")).unwrap();
    body.touch().unwrap();
    body.stay(Duration::from_millis(300)).unwrap();
    home.robot.toggle_mute();
    body.stay(Duration::from_millis(300)).unwrap();
    assert!(!body.has("state", "value", "listening") && lock(&home.heard).is_empty());
}

#[test]
fn a_second_body_waits_outside_and_the_same_body_can_come_back() {
    let home = Home::new(&["hello", "thanks"], 0.1);
    let mut old = home.body();
    let refused = home.visit(&home.address, "shelf").err().unwrap().to_string();
    assert!(refused.contains("409"), "{refused}");
    let mut new = home.body();
    assert!(old.stay(Duration::from_secs(1)).is_err(), "two links for one body");
    whole_talk(&mut new);
    drop(new);
    let began = Instant::now();
    while home.visit(&home.address, "shelf").is_err() {
        assert!(began.elapsed() < Duration::from_secs(5), "the first body still holds the place");
    }
}

#[test]
fn garbage_is_ignored_and_a_huge_message_only_ends_that_link() {
    let home = Home::new(&["hello", "thanks"], 0.1);
    let mut body = home.body();
    let deep = "[".repeat(3000);
    for junk in ["", "{", "null", "[1]", "\"talk\"", &deep, r#"{"type":7}"#, r#"{"type":"talk","action":[]}"#] {
        body.send(Message::text(junk)).unwrap();
    }
    for news in [json!({"type": "camera", "value": "on"}), json!({"type": "played"}), json!({"type": "interrupt"})] {
        body.tell(&news).unwrap();
    }
    body.touch().unwrap();
    body.until("microphone", |body| body.microphone).unwrap();
    for junk in [vec![], vec![0xff; 3], vec![0x55; 4000], (0..=255).collect()] {
        body.send(Message::binary(junk)).unwrap();
    }
    body.within(Duration::from_secs(20), "end of the talk", PretendBody::is_idle).unwrap();
    assert!(lock(&home.heard).iter().any(|level| *level > 0.1));
    for huge in [Message::text("x".repeat(5000)), Message::binary(vec![0; 2_000_000])] {
        let mut body = home.body();
        let _ = body.send(huge);
        assert!(body.stay(Duration::from_secs(2)).is_err(), "a huge message was taken in");
    }
    assert!(home.body().stay(Duration::from_millis(200)).is_ok());
}

fn wait(time: Duration) {
    let (_open, never) = channel::<()>();
    let _ = never.recv_timeout(time);
}

fn carry(mut from: TcpStream, mut to: TcpStream) {
    let mut bytes = [0; 600];
    for count in 0.. {
        let Ok(read @ 1..) = from.read(&mut bytes) else { break };
        wait(Duration::from_millis(if count % 20 == 19 { 150 } else { 15 }));
        if to.write_all(&bytes[..read]).is_err() {
            break;
        }
    }
    let _ = to.shutdown(std::net::Shutdown::Both);
}

#[test]
fn over_a_slow_and_shaky_network_every_word_still_arrives() {
    let home = Home::new(&["hello", "thanks"], 2.0);
    let relay = TcpListener::bind("127.0.0.1:0").unwrap();
    let (slow, fast) = (relay.local_addr().unwrap().to_string(), home.address.clone());
    std::thread::spawn(move || {
        let near = relay.accept().unwrap().0;
        let far = TcpStream::connect(fast).unwrap();
        let (near_too, far_too) = (near.try_clone().unwrap(), far.try_clone().unwrap());
        std::thread::spawn(move || carry(near, far));
        carry(far_too, near_too);
    });
    let mut body = home.visit(&slow, "desk").unwrap();
    body.questions = (0..2).map(|_| question()).collect();
    whole_talk(&mut body);
    let seconds = body.voice.len() as f32 / 24000.0;
    assert!((1.95..2.2).contains(&seconds), "{seconds}s of his voice came");
    assert!(lock(&home.heard).iter().all(|level| *level > 0.1));
}

#[test]
fn someone_who_knocks_and_says_nothing_does_not_keep_the_body_out() {
    let home = Home::new(&[], 0.1);
    let knocks: Vec<_> = (0..5).map(|_| TcpStream::connect(&home.address).unwrap()).collect();
    assert!(home.visit(&home.address, "desk").is_ok());
    let mut one = &knocks[0];
    one.set_read_timeout(Some(Duration::from_secs(8))).unwrap();
    assert!(matches!(one.read(&mut [0; 9]), Ok(0) | Err(_)) && one.read(&mut [0; 9]).is_ok_and(|read| read == 0));
}

#[test]
fn without_a_camera_he_says_so_and_a_person_he_would_know_stays_a_stranger() {
    let home = Home::with(&["look", "thanks"], 0.1, |clank| clank.shared.bots.owners.guard(true));
    let mut body = home.body();
    whole_talk(&mut body);
    let caption = |news: &serde_json::Value| news["text"].as_str().is_some_and(|text| text.contains("no camera"));
    assert!(body.news.iter().any(|(_, news)| caption(news)), "{:?}", body.news);
    assert!(home.robot.bots.owners.is_stranger() && home.robot.view().photo.is_none());
}
