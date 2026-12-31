use crate::state::Poke;
use std::time::{Duration, Instant};

const FREE_TAPS: usize = 2;
const ANNOYING: usize = 5;
const MADDENING: usize = 8;
const QUICK: Duration = Duration::from_millis(1500);
const TOO_QUICK_FOR_A_FINGER: Duration = Duration::from_millis(90);
const TOO_QUICK_FOR_WORDS: Duration = Duration::from_millis(600);
const HAND_IS_GONE: Duration = Duration::from_millis(500);
const A_LOOK_LASTS: Duration = Duration::from_millis(1500);
const ANNOYED_LASTS: Duration = Duration::from_secs(3);
const MAD_LASTS: Duration = Duration::from_secs(5);
const FORGIVING_LASTS: Duration = Duration::from_millis(1500);
const MOST_ALOUD: usize = 4;
const LOUD_AGAIN_AFTER: Duration = Duration::from_secs(600);

#[derive(Default)]
pub(super) struct Pokes {
    count: usize,
    last: Option<Instant>,
    complained: Option<Poke>,
    complaining: bool,
    aloud: Vec<Instant>,
}

impl Pokes {
    pub fn tap(&mut self, now: Instant, words: bool) -> bool {
        let quiet = self.quiet_for(now);
        if quiet < TOO_QUICK_FOR_A_FINGER {
            return self.is_poked(now);
        }
        let words = words && quiet >= TOO_QUICK_FOR_WORDS;
        if words || quiet > QUICK && !self.complaining {
            self.forget();
        }
        self.count += 1;
        self.last = Some(now);
        self.is_poked(now)
    }

    pub fn is_poked(&self, now: Instant) -> bool {
        self.count > FREE_TAPS && (self.complaining || self.quiet_for(now) <= QUICK)
    }

    pub fn forget(&mut self) {
        (self.count, self.last, self.complained, self.complaining) = (0, None, None, false);
    }

    pub fn shown(&self, now: Instant) -> Option<Poke> {
        let (step, quiet) = (self.step()?, self.quiet_for(now));
        let lasts = match step {
            Poke::Annoyed => ANNOYED_LASTS,
            Poke::Mad => MAD_LASTS,
            _ => A_LOOK_LASTS,
        };
        if self.complaining || quiet < lasts {
            return Some(step);
        }
        (step == Poke::Mad && quiet < lasts + FORGIVING_LASTS).then_some(Poke::Forgiven)
    }

    pub fn complains(&mut self, now: Instant) -> Option<Poke> {
        let step = self.step().filter(|step| *step != Poke::Look && self.complained != Some(*step))?;
        self.aloud.retain(|when| now.duration_since(*when) < LOUD_AGAIN_AFTER);
        if !self.hand_is_gone(now) || self.quiet_for(now) > QUICK || self.aloud.len() >= MOST_ALOUD {
            return None;
        }
        self.aloud.push(now);
        (self.complained, self.complaining) = (Some(step), true);
        Some(step)
    }

    pub fn hand_is_gone(&self, now: Instant) -> bool {
        self.quiet_for(now) >= HAND_IS_GONE
    }

    pub fn complained(&mut self, now: Instant) {
        if std::mem::take(&mut self.complaining) {
            self.last = Some(now);
        }
    }

    #[cfg(test)]
    pub fn wait(&mut self, time: Duration) {
        self.last = self.last.and_then(|last| last.checked_sub(time));
    }

    fn step(&self) -> Option<Poke> {
        match self.count {
            0..=FREE_TAPS => None,
            count if count < ANNOYING => Some(Poke::Look),
            count if count < MADDENING => Some(Poke::Annoyed),
            _ => Some(Poke::Mad),
        }
    }

    fn quiet_for(&self, now: Instant) -> Duration {
        self.last.map_or(Duration::MAX, |last| now.duration_since(last))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAST: Duration = Duration::from_millis(250);

    struct Hand {
        pokes: Pokes,
        now: Instant,
    }

    impl Hand {
        fn new() -> Self {
            Self { pokes: Pokes::default(), now: Instant::now() }
        }

        fn taps(&mut self, count: usize) -> Vec<bool> {
            let tap = |_| {
                self.now += FAST;
                self.pokes.tap(self.now, false)
            };
            (0..count).map(tap).collect()
        }

        fn after(&mut self, millis: u64) -> Option<Poke> {
            self.now += Duration::from_millis(millis);
            self.pokes.shown(self.now)
        }

        fn says(&mut self) -> Option<Poke> {
            self.now += HAND_IS_GONE;
            let step = self.pokes.complains(self.now);
            self.pokes.complained(self.now);
            step
        }
    }

    #[test]
    fn two_quick_taps_are_free_and_then_he_gets_angrier_step_by_step() {
        let mut hand = Hand::new();
        assert_eq!((hand.taps(2), hand.after(0), hand.says()), (vec![false; 2], None, None));
        assert_eq!((hand.taps(1), hand.after(0), hand.says()), (vec![true], Some(Poke::Look), None));
        assert_eq!(
            (hand.taps(2), hand.after(0), hand.says()),
            (vec![true; 2], Some(Poke::Annoyed), Some(Poke::Annoyed))
        );
        assert_eq!((hand.says(), hand.taps(3)), (None, vec![true; 3]), "he repeats himself");
        assert_eq!((hand.after(0), hand.says(), hand.says()), (Some(Poke::Mad), Some(Poke::Mad), None));
        assert_eq!([hand.after(4400), hand.after(200)], [Some(Poke::Mad), Some(Poke::Forgiven)]);
        assert_eq!((hand.after(1500), hand.taps(2)), (None, vec![false; 2]), "he holds a grudge");
    }

    #[test]
    fn taps_with_a_pause_between_them_are_never_pokes() {
        let mut hand = Hand::new();
        for _ in 0..20 {
            assert_eq!((hand.after(1600), hand.taps(1)), (None, vec![false]));
        }
        hand.taps(8);
        hand.after(1600);
        assert_eq!((hand.taps(2), hand.after(0)), (vec![false; 2], None), "an angry face kept someone waiting");
    }

    #[test]
    fn a_jittery_screen_that_reports_a_tap_twice_does_not_make_him_angry() {
        let mut hand = Hand::new();
        let bounce = Duration::from_millis(40);
        for _ in 0..2 {
            hand.taps(1);
            assert!(!hand.pokes.tap(hand.now + bounce, false), "one tap counted twice");
        }
        assert_eq!((hand.after(40), hand.taps(1)), (None, vec![true]));
        assert!(hand.pokes.tap(hand.now + bounce, false), "a bounce of the third tap opened a talk");
    }

    #[test]
    fn words_between_taps_start_over_but_a_laugh_between_fast_ones_does_not() {
        let mut hand = Hand::new();
        hand.taps(2);
        assert!(hand.pokes.tap(hand.now + FAST, true));
        assert!(!hand.pokes.tap(hand.now + FAST + Duration::from_millis(700), true));
    }

    #[test]
    fn he_waits_until_the_hand_is_gone_and_counts_on_while_he_complains() {
        let mut hand = Hand::new();
        for _ in 0..10 {
            hand.taps(1);
            assert_eq!(hand.pokes.complains(hand.now), None);
        }
        hand.now += HAND_IS_GONE;
        assert_eq!(hand.pokes.complains(hand.now), Some(Poke::Mad));
        assert_eq!((hand.after(4000), hand.taps(1)), (Some(Poke::Mad), vec![true]));
    }

    #[test]
    fn fifty_rounds_are_loud_four_times_and_loud_again_after_ten_minutes() {
        let mut hand = Hand::new();
        let mut round = || {
            hand.now += Duration::from_secs(8);
            hand.taps(9);
            assert_eq!(hand.after(0), Some(Poke::Mad));
            hand.says()
        };
        assert_eq!((0..50).filter_map(|_| round()).count(), 4);
        hand.now += LOUD_AGAIN_AFTER;
        hand.taps(9);
        assert_eq!(hand.says(), Some(Poke::Mad));
    }
}
