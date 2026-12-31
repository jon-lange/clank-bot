use crate::brain::excuse;
use crate::brain::introductions::name_in;
use crate::brain::memory::{Role, Turn};
use crate::brain::topics::{agrees, number_in, skips, town_in};
use crate::config::CODER;
use crate::lock;
use crate::robot::mind::Welcome;
use crate::robot::{PATIENCE, Robot};
use crate::sight::people::{Met, name_is_taken};
use crate::state::{Mood, Phase};
use anyhow::Result;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

const TRIES: usize = 3;
const GLANCE: Duration = Duration::from_millis(100);
const LONGEST_LOOK: Duration = Duration::from_secs(35);
const LATER: &str = "No rush. When you're ready, say: show me around.";
const FACE_LATER: &str = "Fine. If you change your mind, say: remember my face.";
const EYES_LATER: &str = "My eyes are still warming up. In a few minutes, say: remember my face.";
const LOOK_AT_ME: &str = "Look at me, and turn your head a little.";
const NO_GOOD_LOOK: &str = "I couldn't get a good look. Sit closer later, and say: remember my face.";

impl Robot {
    pub(super) fn is_new(&self) -> bool {
        self.brain.memory.turns().is_empty()
            && self.brain.memory.facts().is_empty()
            && lock(&self.eyes.senses.people).names().is_empty()
    }

    pub(super) fn welcome(&mut self) -> Result<()> {
        self.mind.welcome = Welcome::Waiting;
        self.mind.touring = true;
        let done = self.tour();
        self.mind.touring = false;
        self.mind.toured = Some(Instant::now());
        if done? {
            self.mind.welcome = Welcome::Done;
        } else if !self.shared.leaving() && !lock(&self.shared.view).muted {
            self.speak(LATER, LATER);
        }
        Ok(())
    }

    fn tour(&mut self) -> Result<bool> {
        let Some(name) = self.learn_name()? else { return Ok(false) };
        if let Some(name) = &name {
            let mut fact = vec![format!("is called {name}")];
            if !self.brain.memory.in_the_way_of(&fact, Some(name), &[]).is_empty() {
                fact.clear();
            }
            let turns =
                [Turn::new(Role::User, format!("My name is {name}.")), Turn::new(Role::Assistant, "[happy] Noted.")];
            self.brain.save(turns, fact, Some(name))?;
        }
        let done = self.learn_face(name.as_deref())? && self.learn_town()? && self.learn_humor()?;
        if done {
            self.explain();
            let turns = [Turn::new(Role::User, "Show me around."), Turn::new(Role::Assistant, "[happy] That's all.")];
            self.brain.save(turns, Vec::new(), None)?;
        }
        Ok(done)
    }

    fn ask(&mut self, question: &str) -> Result<Option<String>> {
        self.shared.settle(|view| view.mood = Mood::Curious)?;
        self.speak(question, question);
        self.mind.interrupted = false;
        if self.shared.leaving() || lock(&self.shared.view).muted || !self.ears.may_listen() {
            return Ok(None);
        }
        self.shared.stop.store(false, Ordering::Relaxed);
        self.watch(true);
        self.begin(Phase::Listening);
        let sound = self.listen(PATIENCE, false)?;
        if sound.is_empty() || self.shared.stop.load(Ordering::Relaxed) || lock(&self.shared.view).muted {
            return Ok(None);
        }
        self.shared.begin_thinking()?;
        let said = self.transcribe(&sound)?;
        self.brain.errand.check()?;
        self.mind.talked = Some(Instant::now());
        Ok(Some(said).filter(|said| !said.trim().is_empty()))
    }

    fn learn_name(&mut self) -> Result<Option<Option<String>>> {
        let me = self.brain.character.name.clone();
        let mut question =
            format!("Hello! I'm {me}, and this is my desk now. You can skip any question. First: what's your name?");
        for _ in 0..TRIES {
            let Some(said) = self.ask(&question)? else { return Ok(None) };
            if skips(&said) {
                return Ok(Some(None));
            }
            let mut heard = name_in(&said, true);
            while let Some(name) = heard.take() {
                let Some(said) = self.ask(&format!("{name}. Did I hear that right?"))? else { return Ok(None) };
                if agrees(&said) {
                    return Ok(Some(Some(name)));
                }
                heard = name_in(&said, true).filter(|other| *other != name);
            }
            question = "Just your name, please. Once more?".into();
        }
        Ok(Some(None))
    }

    fn learn_face(&mut self, name: Option<&str>) -> Result<bool> {
        let Some(name) = name.filter(|_| self.notice && self.brain.dials.watching()) else { return Ok(true) };
        if !self.eyes.can_recognize() {
            self.speak(EYES_LATER, EYES_LATER);
            return Ok(true);
        }
        let question = format!(
            "Good to meet you, {name}. May I learn your face? I keep numbers that describe it, never a picture. \
Then I know you, and strangers learn nothing about you."
        );
        let Some(said) = self.ask(&question)? else { return Ok(false) };
        if !agrees(&said) {
            self.speak(FACE_LATER, FACE_LATER);
            return Ok(true);
        }
        self.study(name)
    }

    pub(super) fn study(&mut self, name: &str) -> Result<bool> {
        if let Some(Met::Already(old)) = self.look_closely(name)? {
            let question = format!("I know this face as {old}. Shall I call you {name} from now on?");
            let Some(said) = self.ask(&question)? else { return Ok(false) };
            if agrees(&said) {
                self.eyes.senses.forget(&old)?;
                self.look_closely(name)?;
            }
        }
        Ok(true)
    }

    fn look_closely(&mut self, name: &str) -> Result<Option<Met>> {
        let news = self.eyes.senses.introduce(name)?;
        self.speak(LOOK_AT_ME, LOOK_AT_ME);
        self.shared.stop.store(false, Ordering::Relaxed);
        self.begin(Phase::Looking);
        let met = self.hear_from(&news);
        if self.brain.errand.is_dropped() {
            self.eyes.senses.stop_meeting();
        }
        self.brain.errand.check()?;
        match &met {
            Some(Met::Friend(name)) => {
                let words = format!("Got it. I know you now, {name}.");
                self.shared.change(|view| view.mood = Mood::Happy);
                self.speak(&words, &words);
            }
            Some(Met::Already(_)) => {}
            Some(Met::Taken(name)) => {
                let words = name_is_taken(name);
                self.speak(&words, &words);
            }
            Some(Met::NoGoodLook(_)) | None => self.speak(NO_GOOD_LOOK, NO_GOOD_LOOK),
        }
        Ok(met)
    }

    fn hear_from(&self, news: &Receiver<Met>) -> Option<Met> {
        let began = Instant::now();
        while began.elapsed() < LONGEST_LOOK && !self.shared.stop.load(Ordering::Relaxed) && !self.shared.leaving() {
            match news.recv_timeout(GLANCE) {
                Ok(met) => return Some(met),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return None,
            }
        }
        None
    }

    fn learn_town(&mut self) -> Result<bool> {
        if !self.brain.weather.sentence().is_empty() {
            return Ok(true);
        }
        let Some(said) = self.ask("Which town are you in? Then I can tell you the weather.")? else {
            return Ok(false);
        };
        if skips(&said) {
            return Ok(true);
        }
        let words = match self.brain.move_to(&town_in(&said)) {
            Ok(()) => self.brain.weather.sentence(),
            Err(problem) => excuse(&problem),
        };
        self.speak(&words, &words);
        Ok(true)
    }

    fn learn_humor(&mut self) -> Result<bool> {
        let question = "How funny should I be? Zero is all business, a hundred is all jokes.";
        let Some(said) = self.ask(question)? else { return Ok(false) };
        if let Some(humor) = number_in(&said) {
            self.brain.dials.set("humor", &humor.to_string())?;
            let words = match humor {
                0..=30 => "A serious house, then.",
                31..=69 => "Sensible. I can work with that.",
                _ => "Excellent choice.",
            };
            self.speak(words, words);
        }
        Ok(true)
    }

    fn explain(&mut self) {
        let me = &self.brain.character.name;
        let start = if self.wake {
            format!("Say \"Hey {me}\", then just talk. Say my name again to interrupt me, and")
        } else {
            "Touch me or press my button, then talk. Do it again to interrupt me, and say".into()
        };
        let bot = self.brain.bots.names().into_iter().find(|bot| bot != CODER);
        let bot =
            bot.map(|bot| format!(" Your {bot} works for me now: ask me to put you through.")).unwrap_or_default();
        let next = if self.eyes.are_there() { "what's on your desk" } else { "what the weather will do" };
        let words = format!("That's all. {start} good night to send me to sleep.{bot} Now try asking {next}.");
        self.shared.change(|view| view.mood = Mood::Happy);
        self.speak(&words, &words);
    }
}
