use super::Reply;
use crate::brain::company::without;
use crate::brain::orders::asks_to_remember;
use crate::brain::topics::{has_a_word, simple};

pub(super) const RULE: &str = "
You can play by yourself on your own screen: short animations with your own eyes, which the person watches. You have Pong, the corner, where your eyes \
drift about and try to land right in a corner, funny faces and text faces (kaomoji), a staring contest, and a few small \"bored games\". \
If the person asks you to play, start or show one now, in any words, say one short line that fits what they said, in your own style and with no \
question, photo, skill or Bot, and end with [play: pong], [play: corner], [play: faces], [play: staring], or [play: any] if they name none. \
You don't know which one [play: any] brings. If they ask for your \"board games\", they mean your bored games. \
If they want to play one of them against you or with you, be honest that you play it yourself and they watch, and start it all the same. Only in the \
staring contest do they join in, by staring back. If they ask you to play music, chess, tic-tac-toe or any other game, say that you can't play that, and write no [play].
Without such a request, write no [play] either: not for a fact or a memory, such as \"I had Pong as a kid\", not for a question about a game, and \
not if they say no, later or stop. You know the games people play, and help with them as with anything else: if they ask how one goes, tell them the \
rules, and if they ask which board games to buy, name some good ones.";

fn names_a_game(said: &str) -> bool {
    has_a_word(said, &["pong", "game", "games", "corner", "contest", "faces"])
}

fn only_remembers(said: &str) -> bool {
    let is_one_part = !said.trim_end_matches(['.', '!', '?', ' ']).contains([',', '.', '!', '?', ';']);
    let said = simple(said).replace("used to play", "used to");
    let past = ["was", "were", "had", "came", "won", "lost", "went", "saw"];
    let is_past = |word: &str| past.contains(&word) || word.ends_with("ed") && !["bored", "need"].contains(&word);
    let asks = [
        "play", "show", "see", "do", "start", "let", "lets", "can", "could", "please", "want", "give", "another",
        "you", "your",
    ];
    is_one_part && names_a_game(&said) && said.split_whitespace().any(is_past) && !has_a_word(&said, &asks)
}

fn wants_music(said: &str) -> bool {
    has_a_word(said, &["music", "song", "songs", "tune", "album", "playlist", "radio"]) && !names_a_game(said)
}

impl Reply {
    pub(super) fn plays_only_when_asked(&mut self, said: &str) {
        if only_remembers(said) || wants_music(said) {
            self.plays = None;
            self.endings = without(&self.endings, &["play"]);
        }
    }

    pub(super) fn only_plays(&mut self, said: &str) {
        if !asks_to_remember(said) {
            self.facts.clear();
            self.unsure.clear();
            self.endings = without(&self.endings, &["remember", "maybe"]);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::brain::skill_tests::{aloud, duck};
    use crate::brain::tests::{brain, no_photo};
    use crate::lock;
    use crate::state::Trick;

    #[test]
    fn he_starts_his_own_games_in_any_words_and_asks_his_ai_only_once() {
        for (raw, trick) in [
            ("[playful] I play, you watch. [play: pong]", Trick::Pong),
            ("[playful] I play, you watch. [play: corner]", Trick::Corner),
            ("[playful] I play, you watch. [play: faces]", Trick::Faces),
            ("[playful] I play, you watch. [play: staring]", Trick::Staring),
            ("[playful] I play, you watch. [play: any]", Trick::Game),
        ] {
            let folder = tempfile::tempdir().unwrap();
            let (mut clank, calls) = duck(&folder, &[raw]);
            let (heard, reply) = aloud(&mut clank, "could we see one of your board games");
            assert_eq!((heard.as_str(), reply.plays), ("I play, you watch.", Some(trick)), "{raw}");
            let kept = &clank.memory.turns()[1].content;
            assert!(lock(&calls).len() == 1 && kept == raw, "{kept}");
            assert!(lock(&calls)[0].0.contains("[play: pong]"), "his AI doesn't know that he can play");
        }
    }

    #[test]
    fn a_game_he_does_not_have_is_admitted_and_a_bare_start_gets_a_word() {
        for (raw, text, plays) in [
            ("[happy] Sure. [play: chess]", "Sure. But I haven't done that. Ask me if you want it.", None),
            ("[play: pong]", "Watch.", Some(Trick::Pong)),
        ] {
            let folder = tempfile::tempdir().unwrap();
            let reply = brain(&folder, &[raw]).0.answer("play something", no_photo).unwrap();
            assert_eq!((reply.text.as_str(), reply.plays), (text, plays), "{raw}");
        }
    }

    #[test]
    fn a_memory_or_a_wish_for_music_starts_no_game() {
        let raw = "[happy] Those were the days. [play: pong]";
        for (said, plays) in [
            ("I used to play Pong on my dad's Atari.", false),
            ("We had a staring contest at school once.", false),
            ("I played board games with the kids.", false),
            ("Pong came out in 1972.", false),
            ("They opened a Pong bar downtown last year.", false),
            ("I am bored and need a game.", true),
            ("Play some music.", false),
            ("Can you play the next song?", false),
            ("I used to play Pong. Play it for me!", true),
            ("I was bored all day, show me a game.", true),
            ("I had a bad day, can we see some Pong?", true),
            ("My friend never saw your Pong.", true),
            ("Play one of your board games.", true),
        ] {
            let folder = tempfile::tempdir().unwrap();
            let (mut clank, _) = brain(&folder, &[raw]);
            let reply = clank.answer(said, no_photo).unwrap();
            assert_eq!((reply.plays.is_some(), reply.text.as_str()), (plays, "Those were the days."), "{said}");
            assert_eq!(clank.memory.turns()[1].content.contains("[play"), plays, "{said}");
        }
    }

    #[test]
    fn he_asks_nothing_when_he_starts_to_play() {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(
            &folder,
            &["[happy] Nice. [maybe: collects stamps]", "[happy] Watch. [maybe: loves Pong] [play: pong]"],
        );
        clank.answer("I collect stamps.", no_photo).unwrap();
        assert!(clank.awaits_an_answer());
        let reply = clank.answer("I love Pong, play some.", no_photo).unwrap();
        assert_eq!((reply.text.as_str(), reply.plays), ("Watch.", Some(Trick::Pong)));
        assert!(!clank.awaits_an_answer(), "nobody would hear the answer");
    }

    #[test]
    fn nothing_in_a_photo_starts_a_game() {
        let folder = tempfile::tempdir().unwrap();
        let (mut clank, _) = brain(&folder, &["[happy] A note. It says: play Pong. [play: pong]"]);
        assert_eq!(clank.answer("what do you see?", || Ok(vec![1])).unwrap().plays, None);
    }
}
