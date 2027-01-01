use crate::state::Company;
use std::time::{Duration, Instant};

const SURE_AFTER: usize = 3;
const FORGETS_A_GLIMPSE: Duration = Duration::from_secs(4);
const IN_SIGHT: Duration = Duration::from_secs(2);
const GONE_AFTER: Duration = Duration::from_secs(180);
const BORED_AFTER: Duration = Duration::from_secs(900);
const MISSED_AFTER: Duration = Duration::from_secs(1800);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Arrived { missed: bool },
    Left,
    Bored,
}

#[derive(Default)]
pub struct Presence {
    company: Company,
    glimpses: usize,
    seen: Option<Instant>,
    met: bool,
    alone_since: Option<Instant>,
}

impl Presence {
    pub fn company(&self) -> Company {
        self.company
    }

    pub fn is_in_sight(&self, now: Instant) -> bool {
        self.seen.is_some_and(|seen| now.duration_since(seen) <= IN_SIGHT)
    }

    pub fn paused(&mut self) {
        (self.company, self.glimpses, self.seen, self.alone_since) = (Company::Unknown, 0, None, None);
    }

    pub fn body(&mut self, now: Instant) {
        if self.company == Company::Here {
            (self.seen, self.alone_since) = (Some(now), None);
        }
    }

    pub fn look(&mut self, face: bool, now: Instant) -> Option<Change> {
        let quiet = self.seen.map(|seen| now.duration_since(seen));
        if face {
            let fresh = quiet.is_some_and(|quiet| quiet <= FORGETS_A_GLIMPSE);
            self.glimpses = if fresh { self.glimpses + 1 } else { 1 };
            self.seen = Some(now);
            if self.company == Company::Here {
                self.alone_since = None;
                return None;
            }
            if self.glimpses < SURE_AFTER {
                return None;
            }
            let alone = self.alone_since.take().map(|since| now.duration_since(since));
            let missed = self.met && alone.is_some_and(|alone| alone >= MISSED_AFTER);
            (self.company, self.met) = (Company::Here, true);
            return Some(Change::Arrived { missed });
        }
        let since = *self.alone_since.get_or_insert(self.seen.unwrap_or(now));
        let alone = now.duration_since(self.seen.map_or(since, |seen| seen.max(since)));
        match self.company {
            Company::Here if alone >= GONE_AFTER => {
                self.company = Company::Alone;
                Some(Change::Left)
            }
            Company::Unknown => {
                self.company = Company::Alone;
                None
            }
            Company::Alone if alone >= BORED_AFTER => {
                self.company = Company::Bored;
                Some(Change::Bored)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Day(Presence, Instant);

    impl Day {
        fn new() -> Self {
            Self(Presence::default(), Instant::now())
        }

        fn passes(&mut self, seconds: u64, face: bool) -> Vec<Change> {
            let changes = (0..seconds).filter_map(|_| {
                self.1 += Duration::from_secs(1);
                self.0.look(face, self.1)
            });
            changes.collect()
        }
    }

    #[test]
    fn someone_who_walked_off_is_out_of_sight_long_before_he_counts_them_as_gone() {
        let mut day = Day::new();
        assert!(!day.0.is_in_sight(day.1));
        day.passes(5, true);
        assert!(day.0.is_in_sight(day.1));
        day.passes(3, false);
        assert_eq!((day.0.is_in_sight(day.1), day.0.company()), (false, Company::Here));
    }

    #[test]
    fn one_wrong_glimpse_is_not_a_visitor() {
        let mut day = Day::new();
        for _ in 0..10 {
            assert!(day.passes(20, false).is_empty() && day.passes(1, true).is_empty());
        }
        assert_eq!(day.0.company(), Company::Alone);
    }

    #[test]
    fn he_greets_only_someone_he_has_met_and_missed() {
        let mut day = Day::new();
        assert!(day.passes(7200, false).contains(&Change::Bored));
        assert_eq!(day.passes(60, true), [Change::Arrived { missed: false }]);
        assert_eq!(day.passes(300, false), [Change::Left]);
        assert_eq!(day.passes(5, true), [Change::Arrived { missed: false }]);
        assert_eq!(day.passes(3000, false), [Change::Left, Change::Bored]);
        assert_eq!(day.passes(5, true), [Change::Arrived { missed: true }]);
    }

    #[test]
    fn looking_away_for_a_while_is_not_leaving() {
        let mut day = Day::new();
        day.passes(5, true);
        for _ in 0..30 {
            assert!(day.passes(170, false).is_empty() && day.passes(1, true).is_empty());
        }
        assert_eq!(day.0.company(), Company::Here);
    }

    #[test]
    fn someone_with_their_back_turned_is_still_here_but_a_body_alone_is_no_arrival() {
        let mut day = Day::new();
        day.passes(5, false);
        day.0.body(day.1);
        assert_eq!(day.0.company(), Company::Alone);
        day.passes(5, true);
        for _ in 0..10 {
            assert!(day.passes(100, false).is_empty());
            day.0.body(day.1);
        }
        assert_eq!(day.passes(300, false), [Change::Left]);
    }

    #[test]
    fn after_a_pause_he_does_not_pretend_to_have_missed_anyone() {
        let mut day = Day::new();
        day.passes(5, true);
        day.passes(4000, false);
        day.0.paused();
        assert_eq!(day.0.company(), Company::Unknown);
        assert_eq!(day.passes(5, true), [Change::Arrived { missed: false }]);
    }
}
