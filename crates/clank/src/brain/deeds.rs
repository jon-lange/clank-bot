use super::{Brain, Reply, excuse};
use crate::brain::memory::{Saved, Turn};
use crate::errand::Errand;
use crate::faults::Step;
use crate::friends::Banter;
use anyhow::Result;
use jiff::ZonedDateTime;

pub(super) struct Before {
    memory: Saved,
    stranger_talk: Vec<Turn>,
    aside: Vec<Turn>,
    banter: Banter,
}

impl Brain {
    pub fn take_on(&mut self, errand: Errand) {
        (self.errand, self.before) = (errand, None);
    }

    pub(super) fn note_what_was(&mut self) {
        if self.before.is_none() {
            self.before = Some(Before {
                memory: self.memory.remember_this_moment(),
                stranger_talk: self.stranger_talk.clone(),
                aside: self.aside.clone(),
                banter: self.banter.clone(),
            });
        }
    }

    pub fn take_back(&mut self) {
        (self.offer, self.wants_a_name, self.ahead) = (None, None, None);
        self.drop_the_read_back();
        let Some(before) = self.before.take() else { return };
        (self.stranger_talk, self.aside, self.banter) = (before.stranger_talk, before.aside, before.banter);
        let _ = self.faults.blame(Step::Memory, self.memory.go_back(before.memory));
    }

    pub fn pass_on(&self, bot: &str, said: &str) -> Result<String> {
        let (bots, bot, said) = (self.bots.clone(), bot.to_owned(), said.to_owned());
        self.errand.wait_for(move || bots.talk(&bot, &said))
    }

    pub fn move_to(&self, town: &str) -> Result<()> {
        let (weather, town) = (self.weather.clone(), town.to_owned());
        let place = self.errand.wait_for(move || weather.find(&town))?;
        let weather = self.weather.clone();
        self.errand.wait_for(move || weather.settle_in(place))
    }

    fn switch_at_home(&self, name: &str, value: &str) -> Result<()> {
        let (house, name, value) = (self.house.clone(), name.to_owned(), value.to_owned());
        self.errand.wait_for(move || house.set(&name, &value))
    }

    pub(super) fn carry_out(&mut self, now: &ZonedDateTime, reply: &mut Reply) {
        let errand = self.errand.clone();
        let sent = reply.job.clone().map(|(bot, task)| {
            let bots = self.bots.clone();
            errand.wait_for(move || bots.send(&bot, &task).map(drop))
        });
        let replied = reply.answers.clone().map(|(job, words)| {
            let bots = self.bots.clone();
            errand.wait_for(move || bots.reply(&job, &words))
        });
        let called = reply.call.as_ref().filter(|name| self.ais.find(name).is_none());
        let called = called.map(|name| self.bots.known(name).map(drop));
        if reply.call.is_some() {
            self.aside.clear();
        }
        let switched = reply.ai.as_ref().map(|name| self.ais.switch(&errand, name));
        if called.as_ref().is_some_and(Result::is_err) {
            reply.call = None;
        }
        let moved = reply.place.as_ref().map(|town| self.move_to(town));
        self.tell_the_weather(matches!(moved, Some(Ok(()))), reply);
        let cancelled = reply.cancelled.iter().map(|label| errand.act(|| self.timers.cancel(label)));
        let cancelled: Vec<_> = cancelled.collect();
        let set = reply.timers.iter().map(|(when, label)| errand.act(|| self.timers.add(when, label, now)));
        let set: Vec<_> = set.collect();
        let watched = reply.watch.map(|on| errand.act(|| self.dials.watch(on)));
        let at_home = reply.house.iter().map(|(name, value)| self.switch_at_home(name, value));
        let at_home = self.faults.check_all(Step::SmartHome, at_home);
        let turned = reply.dials.iter().map(|(dial, value)| errand.act(|| self.dials.set(dial, value)));
        let done = [sent, replied, called, switched, watched, moved]
            .into_iter()
            .flatten()
            .chain(cancelled)
            .chain(set)
            .chain(turned)
            .chain(at_home);
        for problem in done.collect::<Vec<_>>().into_iter().filter_map(Result::err) {
            reply.say(&excuse(&problem));
        }
    }
}
