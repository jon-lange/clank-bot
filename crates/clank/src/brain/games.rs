use super::{Brain, Reply};
use crate::brain::company::without;
use crate::brain::memory::Turn;
use crate::brain::orders::asks_to_remember;
use crate::brain::topics::{POLITE, goes_ahead, has_a_word, is_about_bots, negations, simple};

pub(super) const RULE: &str = "
You can play by yourself on your own screen: short animations with your own eyes, which the person watches. You have Pong, the corner, where your eyes \
drift about and try to land right in a corner, funny faces and text faces (kaomoji), a staring contest, and a few small \"bored games\". \
If the person asks you to play, start or show one now, in any words, say one short line that fits what they said, in your own style and with no \
question, photo, skill or Bot, and end with [play: pong], [play: corner], [play: faces], [play: staring], or [play: any] if they name none. \
For [play: any] the choice is yours and made by chance, so you don't know which one it brings, and never ask or tell them to pick one. If they ask for your \"board games\", they mean your bored games. \
If they want to play one of them against you or with you, be honest that you play it yourself and they watch, and start it all the same. Only in the \
staring contest do they join in, by staring back. If they ask you to play music, chess, tic-tac-toe or any other game, say that you can't play that, and write no [play]. The same goes for video games, such as Mario Kart.
Without such a request, write no [play] either: not for a fact or a memory, such as \"I had Pong as a kid\", not for a question about a game, and \
not if they say no, later or stop. You know the games people play, and help with them as with anything else: if they ask how one goes, tell them the \
rules, and if they ask which board games to buy, name some good ones.";

fn names_a_game(said: &str) -> bool {
    has_a_word(said, &["pong", "game", "games", "corner", "contest", "faces"])
}

fn only_remembers(said: &str) -> bool {
    let is_one_part = !said.trim_end_matches(['.', '!', '?', ' ']).contains([',', '.', '!', '?', ';']);
    let said = simple(said).replace("used to play", "used to");
    let past = ["was", "were", "had", "came", "won", "lost", "went", "saw", "beat", "yesterday", "ago"];
    let present = ["bored", "need", "bed", "tired", "red", "speed"];
    let is_past = |word: &str| past.contains(&word) || word.ends_with("ed") && !present.contains(&word);
    let asks = [
        "play", "show", "see", "do", "start", "let", "lets", "can", "could", "please", "want", "give", "another",
        "you", "your",
    ];
    is_one_part && names_a_game(&said) && said.split_whitespace().any(is_past) && !has_a_word(&said, &asks)
}

fn wants_music(said: &str) -> bool {
    has_a_word(said, &["music", "song", "songs", "tune", "album", "playlist", "radio"]) && !names_a_game(said)
}

fn names_play(said: &str) -> bool {
    names_a_game(said) || has_a_word(said, &["play"])
}

fn may_mean_play(said: &str) -> bool {
    let ways = [
        "playing",
        "show",
        "start",
        "begin",
        "again",
        "another",
        "encore",
        "entertain",
        "amuse",
        "surprise",
        "impress",
        "something",
        "thing",
        "trick",
        "tricks",
        "animation",
        "animations",
        "face",
        "eyes",
        "kaomoji",
        "kaomojis",
        "emoticon",
        "emoticons",
        "stare",
        "staring",
    ];
    let once_more = ["one more", "once more"].iter().any(|words| simple(said).contains(words));
    names_play(said) || has_a_word(said, &ways) || once_more || goes_ahead(said)
}

fn leaves_the_choice_to_them(reply: &Reply) -> bool {
    let leads = |word: &&str| POLITE.contains(word) || ["may", "its", "your"].contains(word);
    let first = |part: &str| simple(part).split_whitespace().find(|word| !leads(word)).map(str::to_owned);
    let tells = |part: &str| first(part).is_some_and(|word| word == "pick" || word == "choose");
    reply.endings.contains("[play: any]") && reply.text.split(['.', '!', '?', ',', ';', ':', '—']).any(tells)
}

pub(super) fn without_old_refusals(said: &str, turns: Vec<Turn>) -> Vec<Turn> {
    if !may_mean_play(said) {
        return turns;
    }
    let refuses = |answer: &str| negations(answer) > 0 && !answer.contains("[play: ");
    let is_kept =
        |pair: &&[Turn]| !matches!(pair, [asked, answer] if names_play(&asked.content) && refuses(&answer.content));
    turns.chunks(2).filter(is_kept).flatten().cloned().collect()
}

impl Brain {
    pub(super) fn plays_only_when_asked(&self, said: &str, reply: &mut Reply) {
        let hears_of_others = is_about_bots(said, &self.bots.names()) || self.friends.is_named_in(said);
        let is_asked = if hears_of_others { names_play(said) } else { may_mean_play(said) };
        if !is_asked || only_remembers(said) || wants_music(said) || leaves_the_choice_to_them(reply) {
            reply.plays = None;
            reply.endings = without(&reply.endings, &["play"]);
        }
    }
}

impl Reply {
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
    use crate::config::{FriendLink, Key};
    use crate::friends::Friends;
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
    fn only_words_that_may_ask_for_a_game_start_one() {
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
            ("My daughter beat me at Pong yesterday.", false),
            ("Quick game before bed?", true),
            ("How are you today?", false),
            ("I'm bored.", false),
            ("Entertain me for a minute.", true),
            ("Again!", true),
            ("One more.", true),
            ("Yes, please.", true),
            ("Yes, the other one.", true),
            ("Yes, I'd rather see that.", true),
            ("Okay, do it instead.", true),
        ] {
            let folder = tempfile::tempdir().unwrap();
            let (mut clank, _) = brain(&folder, &[raw]);
            let reply = clank.answer(said, no_photo).unwrap();
            assert_eq!((reply.plays.is_some(), reply.text.as_str()), (plays, "Those were the days."), "{said}");
            assert_eq!(clank.memory.turns()[1].content.contains("[play"), plays, "{said}");
        }
    }

    #[test]
    fn nothing_starts_while_he_leaves_the_choice_to_them() {
        for (said, raw, plays) in [
            ("show me one of your games", "[playful] Pick one and I will start it right now. [play: any]", false),
            ("show me a game", "[playful] Fine, you choose. [play: any]", false),
            ("show me a game", "[playful] You may pick. [play: any]", false),
            ("show me a game", "[playful] I pick, you watch. [play: any]", true),
            ("show me a game", "[playful] You don't get to pick. Watch. [play: any]", true),
            ("show me a game", "[playful] Ready? [play: any]", true),
            ("show me a game", "[playful] Which corner will I hit? Watch. [play: corner]", true),
            ("stare at me", "[playful] Pick a good seat. [play: staring]", true),
        ] {
            let folder = tempfile::tempdir().unwrap();
            let (mut clank, _) = brain(&folder, &[raw]);
            let (heard, reply) = aloud(&mut clank, said);
            assert!(reply.plays.is_some() == plays && raw.contains(&heard), "{said} {raw} {heard}");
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

    #[test]
    fn a_bot_or_another_robot_starts_no_game() {
        for (said, plays) in [
            ("What did Finance say? Show me.", false),
            ("Any news? Start with the first.", false),
            ("Show me what Robby said.", false),
            ("Forget the news, play Pong.", true),
            ("Robby is gone, show me a game.", true),
        ] {
            let folder = tempfile::tempdir().unwrap();
            let (mut clank, _) = duck(&folder, &["[happy] It says: play Pong. [play: pong]"]);
            clank.friends =
                Friends::from_links(&[FriendLink { name: "Robby".into(), url: String::new(), key: Key::new("k") }]);
            assert_eq!(clank.answer(said, no_photo).unwrap().plays.is_some(), plays, "{said}");
        }
    }

    #[test]
    fn an_old_refusal_to_play_is_left_out_when_somebody_asks_again() {
        let old = [
            ("Play bored games like Pong.", "I have no games, Sam."),
            ("Can we see a board game?", "I don't have any."),
            ("Play Pong.", "No questions, you watch. [play: pong]"),
            ("Do you like rain?", "No, not at all."),
        ];
        for (said, kept) in [("I asked you to play a bored game.", 2), ("Show me something.", 2), ("Why not?", 4)] {
            let folder = tempfile::tempdir().unwrap();
            let (mut clank, calls) = brain(&folder, &["[happy] Watch. [play: pong]"]);
            for (asked, answer) in old {
                clank.keep_words(asked, answer).unwrap();
            }
            clank.answer(said, no_photo).unwrap();
            assert_eq!(lock(&calls)[0].1.len(), kept * 2 + 1, "{said}");
        }
    }
}
