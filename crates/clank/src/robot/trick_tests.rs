use super::tests::{Said, robot};
use super::*;
use crate::audio::sound::Meter;
use crate::brain::ai::{Ai, Ais, Choice};
use crate::brain::memory::Turn;
use crate::face::{ACTS, Canvas, Face, Kind, SCREEN};
use crate::state::Trick;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, mpsc::Sender as Tell, mpsc::channel};

struct Watched(Arc<Shared>, Tell<(String, Option<Trick>, String)>);

impl Voice for Watched {
    fn say(&mut self, spoken: &str, _: f32, _: &AtomicBool, _: &Arc<Meter>) -> Result<()> {
        let view = self.0.view();
        Ok(self.1.send((spoken.into(), view.trick, view.caption))?)
    }
}

fn asked(said: &'static str) -> (Robot, Vec<(String, Option<Trick>, String)>) {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _, _, _) = robot(&folder, said);
    let (tell, told) = channel();
    clank.voice = Box::new(Watched(clank.shared.clone(), tell));
    clank.chat = true;
    clank.handle(Event::Talk);
    (clank, told.try_iter().collect())
}

#[test]
fn the_coin_he_says_is_the_coin_he_shows_and_falls_on_both_sides() {
    let mut heads_seen = [0; 2];
    for _ in 0..40 {
        let (clank, told) = asked("Hey, flip a coin.");
        let Some(Trick::Landed { heads }) = clank.shared.view().trick else { panic!("no coin: {told:?}") };
        let result = if heads { "Heads." } else { "Tails." };
        let up = ("Up it goes.".to_owned(), Some(Trick::Toss), "Up it goes.".to_owned());
        assert_eq!(told, [up, (result.into(), Some(Trick::Landed { heads }), result.into())]);
        let turns = clank.brain.memory.turns();
        assert!(turns.len() == 2 && turns[1].content.ends_with(result), "he forgets how it fell");
        heads_seen[usize::from(heads)] += 1;
    }
    assert!(heads_seen.iter().all(|seen| *seen > 3), "{heads_seen:?} is no fair coin");
}

#[test]
fn his_other_tricks_start_after_one_word_and_the_next_event_ends_them() {
    for (said, trick, word) in [
        ("Do your faces.", Trick::Faces, "Watch."),
        ("Staring contest!", Trick::Staring, "Go."),
        ("What do you do when you're bored?", Trick::Game, "This."),
        ("Play Pong.", Trick::Pong, "Watch."),
        ("Hit the corner.", Trick::Corner, "Watch."),
    ] {
        let (mut clank, told) = asked(said);
        assert_eq!(told, [(word.to_owned(), None, String::new())]);
        let view = clank.shared.view();
        assert_eq!((view.trick, view.phase), (Some(trick), Phase::Idle));
        clank.ears = Box::new(Said("hello"));
        clank.handle(Event::Called);
        assert_eq!(clank.shared.view().trick, None);
    }
}

#[test]
fn a_trick_is_forgotten_after_a_while() {
    let (mut clank, _) = asked("Staring contest!");
    clank.keep_time();
    assert!(clank.shared.view().trick.is_some());
    clank.mind.rested = Instant::now().checked_sub(Duration::from_secs(21));
    clank.keep_time();
    assert_eq!(clank.shared.view().trick, None);
}

#[test]
fn asked_aloud_a_trick_reaches_his_face_through_a_real_talk() {
    let view = asked("Do a kaomoji.").0.shared.view();
    let eyes = |view: &View| {
        let (mut canvas, mut face) = (Canvas::new(SCREEN, 0.25).unwrap(), Face::default());
        (0..60).for_each(|frame| face.draw(&mut canvas, view, 1.0 + f64::from(frame) / 30.0));
        canvas.pixels().take(118 * 180).collect::<Vec<u32>>()
    };
    assert!(eyes(&view) != eyes(&View { trick: None, ..view.clone() }), "his face does nothing");
}

struct Asked(Mutex<Tell<()>>);

impl Ai for Asked {
    fn model(&self) -> &str {
        "asked"
    }
    fn ask(&self, _: &str, _: &[Turn], _: Option<&[u8]>) -> Result<String> {
        lock(&self.0).send(())?;
        Ok("[happy] Tails.".into())
    }
}

#[test]
fn no_ai_hears_about_the_coin_not_even_while_he_listens() {
    for (said, asks) in [("Flip a coin.", false), ("How are you?", true)] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _, _, _) = robot(&folder, "");
        let (tell, told) = channel();
        let ai = Choice { name: "Asked".into(), ai: Arc::new(Asked(Mutex::new(tell))) };
        clank.brain.ais = Ais::open(vec![ai], folder.path().join("ai.json")).unwrap();
        clank.ears = Box::new(Hasty(said));
        clank.handle(Event::Talk);
        assert_eq!(told.recv_timeout(Duration::from_millis(200)).is_ok(), asks, "{said}");
    }
}

struct Hasty(&'static str);

impl Ears for Hasty {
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
        tell(self.0);
        Ok(vec![0.1; 16000])
    }
    fn transcribe(&mut self, _: &[f32]) -> Result<String> {
        Ok(self.0.into())
    }
}

struct Offers;

impl Ai for Offers {
    fn model(&self) -> &str {
        "offers"
    }
    fn ask(&self, _: &str, _: &[Turn], _: Option<&[u8]>) -> Result<String> {
        Ok("[neutral] It is due. [bot: inbox | pay the rent]".into())
    }
}

#[test]
fn a_yes_after_a_trick_accepts_no_older_offer() {
    for (between, jobs) in [(None, 1), (Some("Flip a coin."), 0), (Some("Do your faces."), 0)] {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _, heard, web) = robot(&folder, "");
        let ai = Choice { name: "Offers".into(), ai: Arc::new(Offers) };
        clank.brain.ais = Ais::open(vec![ai], folder.path().join("ai.json")).unwrap();
        for said in [Some("The rent is annoying."), between, Some("Yes.")].into_iter().flatten() {
            clank.ears = Box::new(Said(said));
            clank.handle(Event::Talk);
        }
        assert_eq!(lock(&web.1).len(), jobs, "{between:?}: {:?}", lock(&heard));
    }
}

#[test]
fn he_turns_himself_off_with_a_plain_face() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _, _, _) = robot(&folder, "Yes.");
    clank.shared.change(|view| view.mood = Mood::Amused);
    clank.mind.asked_to_turn_off = true;
    clank.exchange(Start::Pressed).unwrap();
    let view = clank.shared.view();
    assert_eq!((view.card.unwrap().title.as_str(), view.mood), ("Good night.", Mood::Neutral));
}

#[test]
fn every_act_is_over_before_a_trick_is_forgotten() {
    for act in ACTS.iter().filter(|act| act.kind != Kind::Expression) {
        for pick in [0.0, 0.3, 0.6, 0.99] {
            assert!(!act.runs(super::mind::A_TRICK_LASTS.as_secs_f32(), pick), "{} is cut off", act.name);
        }
    }
}

const OTHER_WORDS: &str = "Could we see one of your board games?";

fn answered(said: &'static str, raw: &'static str, stops: bool) -> (Robot, Vec<(String, Option<Trick>, String)>) {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _, _, _) = robot(&folder, said);
    let ai = Choice { name: "Scripted".into(), ai: Arc::new(Answers(raw)) };
    clank.brain.ais = Ais::open(vec![ai], folder.path().join("ai.json")).unwrap();
    let (tell, told) = channel();
    let voice = Watched(clank.shared.clone(), tell);
    clank.voice = if stops { Box::new(CutOff(voice)) } else { Box::new(voice) };
    clank.chat = true;
    clank.handle(Event::Talk);
    (clank, told.try_iter().collect())
}

struct Answers(&'static str);

impl Ai for Answers {
    fn model(&self) -> &str {
        "answers"
    }
    fn ask(&self, _: &str, _: &[Turn], _: Option<&[u8]>) -> Result<String> {
        Ok(self.0.into())
    }
}

struct CutOff(Watched);

impl Voice for CutOff {
    fn say(&mut self, spoken: &str, volume: f32, stop: &AtomicBool, meter: &Arc<Meter>) -> Result<()> {
        self.0.say(spoken, volume, stop, meter)?;
        self.0.0.hushed();
        Ok(())
    }
}

#[test]
fn a_game_his_ai_starts_begins_after_his_words_and_he_stops_listening_to_play() {
    let (clank, told) = answered(OTHER_WORDS, "[playful] I play it myself, you watch. [play: pong]", false);
    let words = "I play it myself, you watch.".to_owned();
    assert_eq!(told, [(words.clone(), None, words)], "he speaks once and hears nothing more");
    let view = clank.shared.view();
    assert_eq!((view.trick, view.phase, view.caption.as_str()), (Some(Trick::Pong), Phase::Idle, ""));
}

#[test]
fn he_plays_nothing_when_he_goes_to_sleep_is_stopped_or_waits_for_an_answer() {
    for (said, raw, stops) in [
        ("Good night.", "[sleepy] Good night. [sleep] [play: pong]", false),
        (OTHER_WORDS, "[playful] I play it myself, you watch. [play: pong]", true),
        (OTHER_WORDS, "[happy] Sure. [play: pong] [bot: inbox | pay the rent]", false),
    ] {
        assert_eq!(answered(said, raw, stops).0.shared.view().trick, None, "{raw}");
    }
}

#[test]
fn he_remembers_which_trick_he_just_did_so_again_means_something() {
    let (clank, _) = asked("Hit the corner.");
    let turns = clank.brain.memory.turns();
    assert_eq!(turns.last().map(|turn| turn.content.as_str()), Some("[neutral] Watch. [play: corner]"));
}
