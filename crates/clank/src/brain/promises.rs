use super::{Brain, Reply};
use crate::brain::company::without;
use crate::brain::orders::asks_to_remember;
use crate::brain::thinking::acts;

pub(super) const NOTHING_FORGOTTEN: &str = "I haven't deleted anything. To do that, say \"forget\" and what.";
const NOT_DONE_UNASKED: &str = "But I haven't done that. Ask me if you want it.";
const ONLY_WHAT_WAS_ASKED: &str = "I only did what you asked for.";

impl Reply {
    fn stands(&self, ending: &str) -> bool {
        match ending {
            "play" => self.plays.is_some(),
            "sleep" => self.sleep,
            "off" => self.off,
            "ai" => self.ai.is_some(),
            "ask" => self.asks.is_some(),
            "bot" => self.job.is_some(),
            "reply" => self.answers.is_some(),
            "call" => self.call.is_some(),
            "friend" => self.friend.is_some(),
            "watch" => self.watch.is_some(),
            "meet" => self.meets.is_some(),
            "forget" => self.forgets.is_some(),
            "place" => self.place.is_some(),
            "weather" => self.weather.is_some(),
            "house" => !self.house.is_empty(),
            "use" => !self.uses.is_empty(),
            "when" => !self.lookouts.is_empty(),
            "cancel" => !self.cancelled.is_empty(),
            "drop" => !self.drops.is_empty(),
            "remember" | "maybe" => !self.facts.is_empty(),
            _ => true,
        }
    }

    pub(super) fn drop_undone_endings(&mut self) -> Vec<String> {
        let names = self.endings.split('[').skip(1).filter_map(|ending| ending.split([':', ']']).next());
        let undone: Vec<String> = names.filter(|name| !self.stands(name)).map(str::to_owned).collect();
        self.endings = without(&self.endings, &undone.iter().map(String::as_str).collect::<Vec<_>>());
        undone
    }
}

impl Brain {
    pub(super) fn take_back_what_nobody_asked(said: &str, looked: bool, reply: &mut Reply) {
        let mut undone = reply.drop_undone_endings();
        if std::mem::take(&mut reply.look) && !looked && reply.skill.is_none() {
            undone.push("look".into());
        }
        let is_left = looked || reply.text.is_empty() || reply.text.ends_with('?');
        let forgets = |name: &String| name == "forget" || name == "drop";
        if undone.iter().any(forgets) && (is_left || undone.iter().all(forgets)) {
            reply.say(NOTHING_FORGOTTEN);
        } else if !undone.is_empty() && !is_left {
            reply.say(if acts(reply) || asks_to_remember(said) && !reply.facts.is_empty() {
                ONLY_WHAT_WAS_ASKED
            } else {
                NOT_DONE_UNASKED
            });
        }
    }
}
