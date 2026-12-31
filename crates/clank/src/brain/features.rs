use super::{Brain, Reply, excuse};
use crate::bots::coding::{BUSY, READ_BACK_FIRST};
use crate::brain::harm::is_about_medicine;
use crate::brain::memory::Turn;
use crate::brain::promises::NOTHING_FORGOTTEN;
use crate::brain::topics::{POLITE, asks_to_forget, asks_to_remember, has_a_word, is_question, names, simple};
use crate::config::CODER;
use anyhow::Result;
use std::time::{Duration, Instant};

const RULE: &str = "\nThis talk may be about a feature or bug in software, for the coder. If so, ask one short question at a time, two at most, and only if \
the answer changes what gets built. Then write only [bot: coder | the whole task, at most 300 characters]. It is read back to them for a \
yes. If it is about anything else, such as an insect, answer as always and write nothing for the coder.";
const A_TALK_LASTS: Duration = Duration::from_secs(120);
const A_READ_BACK_LASTS: Duration = Duration::from_secs(60);
const LONGEST: usize = 300;
const TOO_LONG: &str = "That's too long. Say it in one or two sentences.";
const NOT_UNDERSTOOD: &str = "I didn't get that. Say it once more.";
const SENT: &str = "Sent.";
const AWAY: &str = "Your computer isn't answering. I'll keep this for a day.";
const STOPPED: &str = "I've told the coder to stop.";
const NOT_SENT: &str = "Fine. I won't send it.";
const UNSURE: &str = "I haven't sent that. Say: tell the coder, and your answer.";
const NO_JOB: &str = "The coder has no job now.";

#[derive(Default)]
pub(super) struct Features {
    talked: Option<Instant>,
    read_back: Option<ReadBack>,
}

struct ReadBack {
    words: String,
    answers: Option<String>,
    made: Instant,
}

fn sayable(words: &str) -> String {
    let kept = |letter: &char| {
        let harmless = letter.is_alphanumeric() || letter.is_ascii_punctuation() || "’‘“”–—…€£°".contains(*letter);
        letter.is_whitespace() || harmless && !"[]<>".contains(*letter)
    };
    let words: String = words.chars().filter(kept).collect();
    words.split_whitespace().collect::<Vec<_>>().join(" ").trim_end_matches(['.', ' ']).into()
}

fn agrees_outright(said: &str) -> bool {
    let yes = ["yes", "yeah", "yep", "yup", "go ahead", "do it", "send it"];
    let polite = ["please", "thats right", "that is right", "okay", "ok", "sure", "now", "and", "thanks", "thank you"];
    let kept = simple(said);
    let words: Vec<_> = kept.split_whitespace().collect();
    let (mut rest, mut agreed) = (words.join(" "), false);
    while !rest.is_empty() {
        let after = |phrase: &&str| {
            let after = rest.strip_prefix(*phrase)?;
            (after.is_empty() || after.starts_with(' ')).then(|| after.trim_start().to_owned())
        };
        let agreeing = yes.iter().find_map(after);
        agreed |= agreeing.is_some();
        let Some(after) = agreeing.or_else(|| polite.iter().find_map(after)) else { return false };
        rest = after;
    }
    agreed && !said.contains('?')
}

fn brings_up_a_feature(said: &str, in_a_skill: bool) -> bool {
    let asks_about_it = is_question(said) && !has_a_word(said, &["request", "coder"]);
    let is_bug = has_a_word(said, &["bug", "bugs"]) && !has_a_word(said, &["stuck"]) && !in_a_skill;
    is_bug || (has_a_word(said, &["feature", "features", "coder"]) && !asks_about_it)
}

fn stops_the_coder(said: &str) -> bool {
    let kept = simple(said);
    let order: Vec<_> = kept.split_whitespace().skip_while(|word| POLITE.contains(word)).collect();
    let short = [
        "it", "that", "this", "now", "please", "clank", "thanks", "the", "my", "work", "working", "on", "job",
        "request",
    ];
    let named = ["coder", "coders", "feature"];
    match order.as_slice() {
        ["tell" | "ask", "the", "coder", "to", "stop" | "cancel", rest @ ..] => {
            rest.iter().all(|word| short.contains(word))
        }
        ["stop" | "cancel", rest @ ..] => {
            rest.iter().any(|word| named.contains(word))
                && rest.iter().all(|word| short.contains(word) || named.contains(word))
        }
        _ => false,
    }
}

fn why_not(problem: &anyhow::Error) -> String {
    let words = excuse(problem);
    let words = words.strip_prefix("But ").unwrap_or(&words);
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

fn only(words: &str) -> Reply {
    let mut reply = Reply::default();
    reply.say(words);
    reply
}

impl Brain {
    pub(super) fn follow_the_feature(&mut self, said: &str) {
        if self.bots.coder_may_work().is_err() {
            self.features = Features::default();
            return;
        }
        let in_a_skill = self.memory.turns().last().is_some_and(Turn::is_in_a_skill);
        let wants_a_skill = has_a_word(said, &["stuck"]) || self.skills.is_named_in(said);
        let goes_on = self.features.talked.is_some_and(|talked| talked.elapsed() <= A_TALK_LASTS) && !wants_a_skill;
        self.features.talked = (goes_on || brings_up_a_feature(said, in_a_skill)).then(Instant::now);
    }

    pub(super) fn is_on_a_feature(&self) -> bool {
        self.features.talked.is_some()
    }

    pub(super) fn weighs_his_words(&self, said: &str) -> bool {
        let may_be_an_answer =
            || self.bots.coder_just_asked().is_some() || self.bots.coders_question().is_some() && !is_question(said);
        is_about_medicine(&self.with_what_they_take(said))
            || asks_to_forget(said)
            || self.may_agree_to_the_note(said)
            || self.is_on_a_feature()
            || self.bots.coder_may_work().is_ok() && may_be_an_answer()
    }

    pub(super) fn feature_rule(&self) -> &'static str {
        if self.is_on_a_feature() { RULE } else { "" }
    }

    pub(super) fn reads_a_task_back(&self) -> bool {
        self.features.read_back.is_some()
    }

    pub(super) fn drop_the_read_back(&mut self) {
        self.features.read_back = None;
    }

    pub(super) fn settles_a_feature(&self, said: &str) -> bool {
        (self.reads_a_task_back() && agrees_outright(said)) || stops_the_coder(said)
    }

    pub(super) fn settle_the_feature(&mut self, said: &str) -> Option<Reply> {
        let read_back = self.features.read_back.take();
        if stops_the_coder(said)
            && let Some(words) = self.stop_the_coder(said, read_back.is_some())
        {
            self.features = Features::default();
            return Some(only(&words));
        }
        let read_back = read_back.filter(|one| one.made.elapsed() <= A_READ_BACK_LASTS && agrees_outright(said))?;
        let sent = match &read_back.answers {
            Some(job) => self.bots.tell_the_coder(job, &read_back.words),
            None => self.bots.give_the_coder(&read_back.words),
        };
        if let Err(problem) = sent {
            return Some(only(&why_not(&problem)));
        }
        self.features = Features::default();
        Some(only(if self.bots.coder_is_away() { AWAY } else { SENT }))
    }

    fn stop_the_coder(&self, said: &str, reads_back: bool) -> Option<String> {
        if !self.bots.has_a_coder() {
            return None;
        }
        match self.bots.stop_the_coder() {
            Ok(true) => Some(STOPPED.into()),
            Ok(false) if reads_back => Some(NOT_SENT.into()),
            Ok(false) => names(said, CODER).then(|| NO_JOB.into()),
            Err(problem) => Some(why_not(&problem)),
        }
    }

    pub(super) fn read_back_for_the_coder(&mut self, said: &str, reply: &mut Reply) {
        if !self.bots.has_a_coder() {
            return;
        }
        let is_coder = |name: &str| name.eq_ignore_ascii_case(CODER);
        if reply.call.take_if(|name| is_coder(name)).is_some() {
            reply.say_instead(READ_BACK_FIRST);
        }
        let read_back = if let Some((_, task)) = reply.job.take_if(|(bot, _)| is_coder(bot)) {
            self.checked_task(&task)
        } else if let Some((job, words)) = reply.answers.take_if(|(job, _)| self.bots.is_for_the_coder(job)) {
            let is_meant = names(said, CODER) && self.bots.coder_asks(&job)
                || self.bots.coder_just_asked().is_some_and(|asked| asked == job);
            if is_question(said) && !names(said, "tell") {
                return;
            }
            if !is_meant {
                return reply.say_instead(UNSURE);
            }
            self.bots.coder_may_work().and_then(|()| checked(&words, Some(job)))
        } else {
            if !reply.text.contains('?') {
                self.features.talked = None;
            }
            return;
        };
        match read_back {
            Ok(read_back) => {
                let asks = if read_back.answers.is_some() { "tell the coder" } else { "send this to the coder" };
                let forgets = reply.forgets.take().is_some() || !reply.drops.is_empty() && asks_to_forget(said);
                reply.drops.clear();
                reply.say_instead(if forgets { NOTHING_FORGOTTEN } else { "" });
                reply.say(&format!("Shall I {asks}: {}?", read_back.words));
                self.features = Features { talked: Some(Instant::now()), read_back: Some(read_back) };
                if !asks_to_remember(said) {
                    reply.facts.clear();
                }
            }
            Err(problem) => reply.say_instead(&why_not(&problem)),
        }
    }

    fn checked_task(&self, task: &str) -> Result<ReadBack> {
        self.bots.coder_may_work()?;
        if self.bots.coder_is_busy() {
            return Err(crate::Plain::error(BUSY));
        }
        checked(task, None)
    }

    pub fn how_to_answer(&self, job: &str) -> String {
        let name = &self.character.name;
        if self.bots.coder_asks(job) {
            format!(" Say: Hey {name}, tell the coder, and your answer.")
        } else {
            String::new()
        }
    }
}

fn checked(words: &str, answers: Option<String>) -> Result<ReadBack> {
    let words = sayable(words);
    match words.chars().count() {
        0 => Err(crate::Plain::error(NOT_UNDERSTOOD)),
        1..=LONGEST => Ok(ReadBack { words, answers, made: Instant::now() }),
        _ => Err(crate::Plain::error(TOO_LONG)),
    }
}

#[cfg(test)]
impl Brain {
    pub(super) fn let_time_pass(&mut self, time: Duration) {
        let earlier = |moment: Instant| moment.checked_sub(time).unwrap();
        self.features.talked = self.features.talked.map(earlier);
        if let Some(read_back) = &mut self.features.read_back {
            read_back.made = earlier(read_back.made);
        }
    }
}
