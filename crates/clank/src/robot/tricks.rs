use crate::robot::Robot;
use crate::state::{Mood, Trick};
use crate::store::random;
use anyhow::Result;

const UP_IT_GOES: &str = "Up it goes.";

impl Robot {
    pub(super) fn perform(&mut self, trick: Trick, said: &str) -> Result<()> {
        self.brain.drop_offer();
        self.shared.settle(|view| view.mood = Mood::Neutral)?;
        match trick {
            Trick::Faces | Trick::Pong | Trick::Corner => self.speak("", "Watch."),
            Trick::Staring => self.speak("", "Go."),
            Trick::Game => self.speak("", "This."),
            Trick::Toss | Trick::Landed { .. } => return self.flip_a_coin(said),
        }
        self.shared.change(|view| view.trick = Some(trick));
        Ok(())
    }

    fn flip_a_coin(&mut self, said: &str) -> Result<()> {
        let heads = random()? < 0.5;
        self.shared.change(|view| view.trick = Some(Trick::Toss));
        self.speak(UP_IT_GOES, UP_IT_GOES);
        self.shared.change(|view| view.trick = Some(Trick::Landed { heads }));
        let result = if heads { "Heads." } else { "Tails." };
        self.speak(result, result);
        self.brain.keep_words(said, result)
    }
}
