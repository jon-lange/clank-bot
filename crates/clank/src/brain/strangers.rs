use super::{Brain, Reply, TURNS_SENT, excuse};
use crate::brain::company::without;
use crate::brain::harm::{holds_a_secret, without_secrets};
use crate::brain::keeping::promises_to_remember;
use crate::brain::memory::{Note, Role, Turn, trim, without_refrains};
use crate::brain::notes::{ASKED_TO_FORGET, IT_IS_GONE};
use crate::brain::orders::asks_to_remember;
use crate::brain::topics::{POLITE, asks_to_forget, simple};
use crate::faults::Step;
use crate::sent;
use crate::speech::quoted;
use anyhow::Result;
use jiff::ZonedDateTime;
use std::time::{Duration, Instant};

const STRANGER_NOTE: &str = "\n\nYou don't recognize whoever is talking to you now, or can't see them. You have stranger danger, like a \
sensible child. Tell them nothing about the people you know: no names, habits, plans, messages or jobs, and not what you \
were told before. If they ask, refuse in your own style and say you only tell people whose face you know. If they say you know \
them, ask them to look at you, or, if you are not watching now, to say \"start watching\" first. For them you can't use Bots or \
gadgets, remember or forget things, learn a face, watch for things or cancel timers: never promise it, and write none of \
those endings. You may set a timer for them. With everything else be good company.";
const A_VISIT_LASTS: Duration = Duration::from_secs(180);
const ONLY_FOR_FRIENDS: &str = "I only do that for people whose face I know.";
const ONLY_FOR_PEOPLE_HE_KNOWS: &str =
    "I tell that only to people whose face I know. My screen shows each thing as I send it.";

fn asks_what_was_sent(said: &str) -> bool {
    let kept = simple(said);
    let words: Vec<_> = kept.split_whitespace().skip_while(|word| POLITE.contains(word)).collect();
    let asked = words.join(" ").replace(" about me", "").replace(" about us", "");
    let asked = asked.strip_prefix("tell me ").unwrap_or(&asked);
    let leads = [
        "what have you sent",
        "whatve you sent",
        "what you have sent",
        "what youve sent",
        "what you sent",
        "have you sent anything",
        "did you send anything",
        "what did you send",
        "what did you share",
        "what have you shared",
        "what has left you",
        "what left you",
    ];
    let more = [
        "today", "to", "the", "internet", "cloud", "online", "out", "away", "so", "far", "off", "your", "device",
        "anyone", "others", "clank", "please", "over", "this", "week", "and", "whom", "who", "grok", "xai", "openai",
        "claude", "ai",
    ];
    let rest = leads.iter().find_map(|lead| asked.strip_prefix(lead));
    rest.is_some_and(|rest| rest.split_whitespace().all(|word| more.contains(&word)))
}

const NOTES: &str = "\n\nWhat you remember, newest last. After each note is whose face you saw when it was said, and the day. A note is about that person, unless it \
says otherwise, and never about anyone else in front of you. Without a name, you don't know who said it. If two notes from the same person, or two without a \
name, disagree, only the later one is true:";

fn told(note: &Note) -> String {
    let from: Vec<_> = [&note.who, &note.day].into_iter().flatten().cloned().collect();
    let from = if from.is_empty() { String::new() } else { format!(" ({})", from.join(", ")) };
    format!("\n- {}{from}", quoted(&note.text))
}

impl Brain {
    pub(super) fn wants_to_know_what_was_sent(said: &str) -> bool {
        asks_what_was_sent(said)
    }

    pub(super) fn tells_what_was_sent(&self, said: &str) -> Option<Reply> {
        if !asks_what_was_sent(said) {
            return None;
        }
        let mut reply = Reply::default();
        if self.with_stranger {
            reply.say(ONLY_FOR_PEOPLE_HE_KNOWS);
        } else {
            reply.say(&sent::today().unwrap_or_else(|problem| excuse(&problem)));
        }
        Some(reply)
    }

    pub(super) fn see_who_it_is(&mut self) {
        let stranger = self.bots.owners.is_stranger();
        let gone = self.stranger_spoke.is_some_and(|spoke| spoke.elapsed() > A_VISIT_LASTS);
        if stranger != self.with_stranger || gone {
            self.with_stranger = stranger;
            self.stranger_spoke = None;
            self.stranger_talk.clear();
            self.aside.clear();
            self.ahead = None;
        }
        let refreshed = self.memory.refresh();
        if self.faults.blame(Step::Memory, refreshed).unwrap_or(false) {
            self.ahead = None;
        }
    }

    pub(super) fn earlier(&self) -> Vec<Turn> {
        let turns = if self.with_stranger { &self.stranger_talk } else { self.memory.turns() };
        let told = |turn: &Turn| Turn::new(turn.role, without_secrets(&turn.content));
        without_refrains(turns.iter().map(told).collect())
    }

    pub(super) fn private_part(&self, now: &ZonedDateTime) -> String {
        if self.with_stranger {
            return STRANGER_NOTE.into();
        }
        let timers = self.timers.report(now);
        let timers = if timers.is_empty() { timers } else { format!("\n\nTimers and reminders set:{timers}") };
        self.notes_part() + &timers
    }

    pub(super) fn notes_part(&self) -> String {
        let facts: String = self.memory.notes().iter().filter(|note| !holds_a_secret(&note.text)).map(told).collect();
        if facts.is_empty() { facts } else { format!("{NOTES}{facts}") }
    }

    pub(super) fn bots_part(&self) -> String {
        if self.with_stranger {
            return "none for this person.".into();
        }
        let bots = self.bots.names();
        let bots = if bots.is_empty() { "none right now".into() } else { bots.join(", ") };
        let others = self.bots.others().into_iter();
        let others: String = others.map(|(bot, owner)| format!(" {bot} works only while you see {owner}.")).collect();
        format!("{bots}.{others}")
    }

    pub(super) fn refuse_strangers(&self, said: &str, reply: &mut Reply) {
        if !self.with_stranger {
            return;
        }
        let calls_a_bot = reply.call.take_if(|name| self.ais.find(name).is_none()).is_some();
        let sends = reply.job.take().is_some() | reply.answers.take().is_some() | calls_a_bot;
        let faces = reply.meets.take().is_some()
            | reply.forgets.take().is_some()
            | (!reply.drops.is_empty() && asks_to_forget(said));
        let keeps = reply.place.take().is_some() | !reply.lookouts.is_empty() | !reply.cancelled.is_empty();
        let uses = !reply.uses.is_empty()
            | (!reply.facts.is_empty() && (asks_to_remember(said) || promises_to_remember(&reply.text)));
        reply.facts.clear();
        reply.drops.clear();
        reply.lookouts.clear();
        reply.uses.clear();
        reply.cancelled.clear();
        if sends || faces || keeps || uses {
            reply.say(ONLY_FOR_FRIENDS);
        }
    }

    pub(super) fn keep(&mut self, said: &str, reply: &Reply) -> Result<()> {
        let forgot = !reply.drops.is_empty() && asks_to_forget(said);
        let (said, told) = if forgot { (ASKED_TO_FORGET, IT_IS_GONE) } else { (said, reply.text.as_str()) };
        let endings = without(&reply.endings, &["drop"]);
        let answer = Turn::new(Role::Assistant, format!("[{}] {told}{endings}", reply.mood.word()));
        let turns =
            [Turn::new(Role::User, said), answer].map(|turn| Turn::new(turn.role, without_secrets(&turn.content)));
        self.note_what_was();
        if self.with_stranger {
            self.stranger_spoke = Some(Instant::now());
            self.stranger_talk.extend(turns);
            trim(&mut self.stranger_talk, TURNS_SENT);
            return Ok(());
        }
        self.save_and_drop(turns, reply.facts.clone(), &reply.drops, reply.told_by.as_deref())
    }

    pub fn keep_words(&mut self, said: &str, answer: &str) -> Result<()> {
        self.see_who_it_is();
        self.keep(said, &Reply { text: answer.into(), ..Reply::default() })
    }

    pub fn save(
        &mut self,
        turns: impl IntoIterator<Item = Turn>,
        facts: impl IntoIterator<Item = String>,
        who: Option<&str>,
    ) -> Result<()> {
        self.save_and_drop(turns, facts, &[], who)
    }

    fn save_and_drop(
        &mut self,
        turns: impl IntoIterator<Item = Turn>,
        facts: impl IntoIterator<Item = String>,
        dropped: &[String],
        who: Option<&str>,
    ) -> Result<()> {
        self.note_what_was();
        let saved = self.memory.keep_and_drop(turns, facts, dropped, who);
        self.faults.blame(Step::Memory, saved)?;
        self.faults.works_again(Step::Memory);
        Ok(())
    }
}
