use crate::audio::ears::Ears;
use crate::audio::name::without_name;
use crate::audio::voice::Voice;
use crate::brain::topics::{asks_where, trick_in};
use crate::brain::{Reply, excuse};
use crate::faults::Step;
use crate::lock;
use crate::robot::phrases::is_enough;
use crate::robot::{Robot, Shared};
use crate::sight::camera::to_jpeg;
use crate::state::{Phase, Rest, View};
use anyhow::{Result, anyhow};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::time::Instant;
use tiny_skia::{Pixmap, PremultipliedColorU8};

const WATCHING_IS_OFF: &str = "But noticing people is off in my settings.";
pub(super) const CANNOT_WATCH: &str = "But I'm not allowed to watch right now, so I can't do that.";
const EYES_NOT_READY: &str = "But I can't see well enough yet. Ask me again in a minute.";
const REALLY_OFF: &str = "Shall I really turn myself off? Say yes.";

pub(super) struct Mouth<'a> {
    pub voice: &'a mut dyn Voice,
    pub ears: &'a mut dyn Ears,
    pub shared: &'a Shared,
    pub volume: f32,
    pub wake: bool,
}

impl Mouth<'_> {
    pub(super) fn say(self, parts: impl Iterator<Item = String> + Send) -> (Result<()>, bool) {
        let mut parts = parts.take_while(|_| !self.shared.stop.load(Ordering::Relaxed));
        let Some(first) = parts.next() else { return (Ok(()), false) };
        let mut parts = std::iter::once(first).chain(parts);
        let Self { voice, ears, shared, volume, wake } = self;
        let muted = || lock(&shared.view).muted;
        let mut say = || {
            catch_unwind(AssertUnwindSafe(|| voice.say_parts(&mut parts, volume, &shared.stop, &shared.meter)))
                .unwrap_or_else(|_| Err(anyhow!("his voice crashed")))
        };
        if !wake || muted() {
            return (say(), false);
        }
        let finished = AtomicBool::new(false);
        ears.rest();
        let (said, called) = std::thread::scope(|scope| {
            let listening = scope.spawn(|| {
                while !finished.load(Ordering::Relaxed) && !muted() {
                    match ears.hears_name() {
                        Ok(true) if !muted() => {
                            shared.stop.store(true, Ordering::Relaxed);
                            return true;
                        }
                        Ok(_) => {}
                        Err(_) => return false,
                    }
                }
                false
            });
            let said = say();
            finished.store(true, Ordering::Relaxed);
            (said, listening.join().unwrap_or(false))
        });
        if !called {
            ears.rest();
        }
        (said, called)
    }
}

fn picture(photo: &image::RgbImage) -> Option<Pixmap> {
    let mut picture = Pixmap::new(photo.width(), photo.height())?;
    for (to, from) in picture.pixels_mut().iter_mut().zip(photo.pixels()) {
        *to = PremultipliedColorU8::from_rgba(from[0], from[1], from[2], 255)?;
    }
    Some(picture)
}

impl Robot {
    pub(super) fn listen(&mut self, patience: f32, called: bool) -> Result<Vec<f32>> {
        self.brain.get_ready();
        self.voice.get_ready();
        let (brain, eyes, shared) = (&mut self.brain, &self.eyes, &self.shared);
        let may_think = !self.mind.asked_to_turn_off && !self.mind.touring && lock(&shared.view).line.is_none();
        let name = brain.character.name.clone();
        let mut think_ahead = |heard: &str| {
            let said = if called { without_name(heard, &name) } else { heard };
            if may_think && trick_in(said).is_none() && !is_enough(said) && !shared.stop.load(Ordering::Relaxed) {
                brain.sees = eyes.senses.report(asks_where(said));
                brain.think_ahead(said);
            }
        };
        let heard = self.ears.record_and_tell(patience, &shared.stop, &shared.meter, &mut think_ahead);
        shared.faults.check(Step::Hearing, heard)
    }

    pub(super) fn transcribe(&mut self, sound: &[f32]) -> Result<String> {
        self.shared.faults.check(Step::Transcribing, self.ears.transcribe(sound))
    }

    pub(super) fn respond(&mut self, said: &str) -> Result<bool> {
        let began = Instant::now();
        let reply = self.think_and_speak(said)?;
        if reply.silent {
            self.shared.change(|view| view.caption.clear());
            return Ok(true);
        }
        println!("answered and spoken in {:.1}s", began.elapsed().as_secs_f32());
        if reply.watch == Some(true) && !self.notice {
            self.speak(WATCHING_IS_OFF, WATCHING_IS_OFF);
        }
        if let Some((friend, topic)) = &reply.friend {
            self.chat_with(friend, topic)?;
        }
        if reply.off {
            self.mind.asked_to_turn_off = true;
            self.brain.drop_questions();
            self.speak(REALLY_OFF, REALLY_OFF);
        }
        if reply.sleep {
            self.eyes.close();
            self.shared.change(|view| {
                *view = View { rest: Rest::Asked, muted: view.muted, ..View::default() };
            });
        }
        Ok(self.plays(&reply))
    }

    fn think_and_speak(&mut self, said: &str) -> Result<Reply> {
        self.brain.sees = self.eyes.senses.report(asks_where(said));
        let volume = self.brain.dials.volume();
        let (brain, eyes, shared, notice) = (&mut self.brain, &mut self.eyes, &self.shared, self.notice);
        let (voice, ears) = (self.voice.as_mut(), self.ears.as_mut());
        let mouth = Mouth { voice, ears, shared, volume, wake: self.wake };
        let show = |reply: &Reply, view: &mut View| {
            (view.phase, view.mood) = (Phase::Speaking, reply.mood);
            view.caption.clone_from(&reply.text);
        };
        let (reply, (spoken, called)) = std::thread::scope(|scope| {
            let (parts, queue) = channel();
            let speaking = scope.spawn(move || mouth.say(queue.into_iter()));
            let say = |words: &str| {
                if !words.is_empty() && !shared.leaving() {
                    let _ = parts.send(words.to_owned());
                }
            };
            let photo = || {
                shared.present(|view| view.phase = Phase::Looking)?;
                let photo = eyes.photo(|| !lock(&shared.view).muted);
                let photo = shared.faults.check(Step::Watching, photo)?;
                let shown = picture(&photo).map(Arc::new);
                shared.present(|view| (view.phase, view.photo) = (Phase::Thinking, shown))?;
                to_jpeg(&photo)
            };
            let reply = brain.answer_aloud(said, photo, &mut |first| {
                if shared.present(|view| show(first, view)).is_ok() {
                    say(&first.spoken);
                }
            });
            let reply = reply.and_then(|mut reply| {
                if reply.silent {
                    return Ok(reply);
                }
                let may_watch = notice && brain.dials.watching() && !lock(&shared.view).muted;
                brain.errand.check()?;
                act_on_sight(&mut reply, may_watch, eyes);
                shared.settle(|view| {
                    show(&reply, view);
                    view.line = reply.call.clone().or(view.line.take());
                })?;
                say(&reply.unsaid);
                Ok(reply)
            });
            drop(parts);
            (reply, speaking.join().unwrap_or((Ok(()), false)))
        });
        self.mind.interrupted |= called;
        let reply = reply?;
        self.mind.felt = Some(Instant::now());
        self.could_not_speak(spoken, &reply.text);
        Ok(reply)
    }
}

fn act_on_sight(reply: &mut Reply, may_watch: bool, eyes: &mut crate::robot::Eyes) {
    let new = |(trigger, _): &(String, String)| !trigger.eq_ignore_ascii_case("off");
    let wants_eyes = reply.meets.is_some() || reply.lookouts.iter().any(new);
    match reply.watch {
        Some(true) if may_watch => eyes.open(),
        Some(false) => eyes.close(),
        _ => {}
    }
    if wants_eyes && !may_watch {
        return reply.say(CANNOT_WATCH);
    }
    if wants_eyes && !eyes.can_recognize() {
        return reply.say(EYES_NOT_READY);
    }
    let senses = &eyes.senses;
    let met = reply.meets.iter().map(|name| senses.meet(name));
    let forgot = reply.forgets.iter().map(|name| senses.forget(name));
    let waiting = reply.lookouts.iter().map(|(trigger, words)| senses.look_out(trigger, words));
    for problem in met.chain(forgot).chain(waiting).collect::<Vec<_>>().into_iter().filter_map(Result::err) {
        reply.say(&excuse(&problem));
    }
}
