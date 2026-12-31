use super::tests::robot;
use super::*;
use crate::audio::ears::Ears;
use crate::audio::sound::Meter;
use crate::audio::voice::Voice;
use crate::brain::ai::{Ai, Ais, Choice};
use crate::brain::memory::Turn;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::mpsc::{Sender, channel};

const SOON: Duration = Duration::from_secs(5);

struct Slow {
    first: &'static str,
    rest: &'static str,
    spoken: Mutex<Receiver<String>>,
    asked: Arc<AtomicUsize>,
}

impl Ai for Slow {
    fn model(&self) -> &str {
        "slow"
    }
    fn ask(&self, _: &str, _: &[Turn], _: Option<&[u8]>) -> Result<String> {
        self.asked.fetch_add(1, Ordering::Relaxed);
        Ok("[happy] Asked in the usual way.".into())
    }
    fn ask_aloud(&self, _: &str, _: &[Turn], _: Option<&[u8]>, hear: &mut dyn FnMut(&str)) -> Result<String> {
        self.asked.fetch_add(1, Ordering::Relaxed);
        hear(self.first);
        if !self.rest.is_empty() {
            assert_eq!(lock(&self.spoken).recv_timeout(SOON).unwrap(), crate::speech::speakable(self.first));
        }
        Ok(format!("{}{}", self.first, self.rest))
    }
}

struct Telling(Sender<String>, Arc<Mutex<Vec<String>>>);

impl Voice for Telling {
    fn say(&mut self, spoken: &str, _: f32, _: &AtomicBool, _: &Arc<Meter>) -> Result<()> {
        lock(&self.1).push(spoken.into());
        let _ = self.0.send(spoken.into());
        Ok(())
    }
}

struct Early(Vec<&'static str>, &'static str);

impl Ears for Early {
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn hears_name(&mut self) -> Result<bool> {
        Ok(false)
    }
    fn rest(&mut self) {}
    fn record(&mut self, _: f32, _: &AtomicBool, _: &Meter) -> Result<Vec<f32>> {
        Ok(vec![0.1; 16000])
    }
    fn record_and_tell(&mut self, _: f32, _: &AtomicBool, _: &Meter, tell: &mut dyn FnMut(&str)) -> Result<Vec<f32>> {
        self.0.iter().for_each(|said| tell(said));
        Ok(vec![0.1; 16000])
    }
    fn transcribe(&mut self, _: &[f32]) -> Result<String> {
        Ok(self.1.into())
    }
}

struct Talk {
    spoken: Vec<String>,
    asked: usize,
    clank: Robot,
    _folder: tempfile::TempDir,
}

fn talk(early: &[&'static str], said: &'static str, first: &'static str, rest: &'static str) -> Talk {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, _, _) = robot(&folder, "");
    let (tell, spoken) = channel();
    let (heard, asked) = (Arc::default(), Arc::new(AtomicUsize::new(0)));
    let slow = Slow { first, rest, spoken: Mutex::new(spoken), asked: asked.clone() };
    let all = vec![Choice { name: "Grok".into(), ai: Arc::new(slow) }];
    clank.brain.ais = Ais::open(all, folder.path().join("slow.json")).unwrap();
    clank.voice = Box::new(Telling(tell, Arc::clone(&heard)));
    clank.ears = Box::new(Early(early.to_vec(), said));
    clank.handle(Event::Talk);
    let spoken = lock(&heard).clone();
    Talk { spoken, asked: asked.load(Ordering::Relaxed), clank, _folder: folder }
}

#[test]
fn he_speaks_his_first_sentence_while_he_is_still_thinking_of_the_rest() {
    let talk = talk(&[], "Where is Lima?", "[smug] In Peru. ", "Everyone knows that. [set: humor | 60]");
    assert_eq!(talk.spoken, ["In Peru.", "Everyone knows that."]);
    let view = talk.clank.shared.view();
    assert_eq!((view.caption.as_str(), view.mood), ("In Peru. Everyone knows that.", Mood::Smug));
    assert!(talk.clank.brain.dials.report().contains("humor 60"));
}

#[test]
fn thinking_ahead_asks_only_once_when_he_heard_right() {
    let talk = talk(&["Where is Lima?"], "Where is Lima?", "[smug] In Peru.", "");
    assert_eq!((talk.spoken, talk.asked), (vec!["In Peru.".into()], 1));
}

#[test]
fn an_answer_to_half_a_question_is_never_spoken_kept_or_acted_on() {
    let talk = talk(&["Set the humor."], "Set the humor to ten.", "[smug] Done. [set: humor | 60]", "");
    assert_eq!(talk.spoken.len(), 1);
    assert!((1..=2).contains(&talk.asked));
    assert_eq!(talk.clank.brain.memory.turns().len(), 2);
    let unused = self::talk(&["Turn the humor up."], "Never mind.", "[smug] Done. [set: humor | 60]", "");
    assert_eq!(unused.clank.brain.memory.turns()[0].content, "Never mind.");
}

struct Asked(Sender<()>);

impl Ai for Asked {
    fn model(&self) -> &str {
        "asked"
    }
    fn ask(&self, _: &str, _: &[Turn], _: Option<&[u8]>) -> Result<String> {
        self.0.send(())?;
        Ok("Hi.".into())
    }
}

#[test]
fn only_a_question_for_the_ai_is_sent_ahead() {
    for (early, sent) in [("Where is Lima?", true), ("Never mind.", false), ("What do you see?", false), ("", false)] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _events, _, _) = robot(&folder, "");
        let (tell, asked) = channel();
        let all = vec![Choice { name: "Grok".into(), ai: Arc::new(Asked(tell)) }];
        clank.brain.ais = Ais::open(all, folder.path().join("asked.json")).unwrap();
        clank.ears = Box::new(Early(vec![early], ""));
        clank.handle(Event::Talk);
        drop(clank);
        assert_eq!(asked.recv_timeout(SOON).is_ok(), sent, "{early}");
    }
}

struct Crashing;

impl Voice for Crashing {
    fn say(&mut self, _: &str, _: f32, _: &AtomicBool, _: &Arc<Meter>) -> Result<()> {
        panic!("the speaker fell over");
    }
}

#[test]
fn a_crashing_voice_never_leaves_him_hanging() {
    let (done, waiting) = channel();
    std::thread::spawn(move || {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, ..) = robot(&folder, "hello");
        (clank.voice, clank.wake) = (Box::new(Crashing), true);
        clank.speak("Hello.", "Hello.");
        done.send(clank.shared.view().caption).unwrap();
    });
    let caption = waiting.recv_timeout(SOON).expect("he hangs when his voice crashes");
    assert!(caption.starts_with("I can't speak right now."), "{caption}");
}

struct Flowing(&'static str);

impl Ai for Flowing {
    fn model(&self) -> &str {
        "flowing"
    }
    fn ask(&self, _: &str, _: &[Turn], _: Option<&[u8]>) -> Result<String> {
        Ok(self.0.into())
    }
    fn ask_aloud(&self, _: &str, _: &[Turn], _: Option<&[u8]>, hear: &mut dyn FnMut(&str)) -> Result<String> {
        self.0.char_indices().for_each(|(at, _)| hear(&self.0[..at]));
        Ok(self.0.into())
    }
}

#[test]
fn a_promise_waits_until_he_knows_whether_he_asks() {
    for (raw, spoken) in [
        (
            "[happy] I will remember that you like coffee. A fine choice. [maybe: likes coffee]",
            &["A fine choice. Want me to remember that you like coffee?"][..],
        ),
        (
            "[happy] Noted: you like coffee. A fine choice. [maybe: likes coffee]",
            &["A fine choice. Want me to remember that you like coffee?"],
        ),
        (
            "[happy] A fine choice. I will remember that you like coffee. [maybe: likes coffee]",
            &["A fine choice.", "Want me to remember that you like coffee?"],
        ),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _events, heard, _) = robot(&folder, "I like coffee.");
        let all = vec![Choice { name: "Grok".into(), ai: Arc::new(Flowing(raw)) }];
        clank.brain.ais = Ais::open(all, folder.path().join("flowing.json")).unwrap();
        clank.handle(Event::Talk);
        assert_eq!(*lock(&heard), spoken);
        assert_eq!(clank.shared.view().caption, spoken.join(" "));
        clank.ears = Box::new(super::tests::Said("Yes..."));
        clank.handle(Event::Talk);
        assert_eq!(lock(&heard).last().unwrap(), "Got it.");
        assert_eq!(clank.brain.memory.facts(), ["likes coffee"]);
    }
}

struct Noting(Vec<&'static str>, Arc<Mutex<Vec<&'static str>>>);

impl Ears for Noting {
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn hears_name(&mut self) -> Result<bool> {
        Ok(false)
    }
    fn rest(&mut self) {
        lock(&self.1).push("closes");
    }
    fn record(&mut self, _: f32, _: &AtomicBool, _: &Meter) -> Result<Vec<f32>> {
        lock(&self.1).push("listens");
        Ok(vec![0.1; 16000])
    }
    fn transcribe(&mut self, _: &[f32]) -> Result<String> {
        Ok(self.0.remove(0).into())
    }
}

#[test]
fn the_microphone_stays_open_after_only_his_name_and_closes_before_he_thinks() {
    for (lines, done) in [
        (&["Hey Clank.", "Hey Clank."][..], &["listens", "listens", "closes"][..]),
        (&["Hey Clank, hello."], &["listens", "closes"]),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _events, _, _) = robot(&folder, "");
        let noted = Arc::default();
        clank.ears = Box::new(Noting(lines.to_vec(), Arc::clone(&noted)));
        clank.handle(Event::Called);
        assert_eq!(*lock(&noted), done);
    }
}
