use crate::faults::Step;
use crate::state::{Company, Phase, Rest, View};

const FAR: f32 = 26.0;
const DROOP: f32 = -8.0;
const SHAME: (f32, f32) = (-18.0, -7.0);
const REMEMBERS: f32 = 60.0;
const CALM: std::ops::Range<f32> = 7.0..19.0;
const BORED: std::ops::Range<f32> = 40.0..90.0;

pub struct Idle {
    chance: u32,
    next: f32,
    person: Option<((f32, f32), f32)>,
    company: Company,
    home: bool,
    busy: bool,
    asleep: bool,
    ashamed: Option<bool>,
}

impl Idle {
    pub fn new(seed: u32) -> Self {
        Self {
            chance: seed | 1,
            next: 0.0,
            person: None,
            company: Company::Unknown,
            home: false,
            busy: false,
            asleep: false,
            ashamed: None,
        }
    }

    fn between(&mut self, from: f32, to: f32) -> f32 {
        self.chance ^= self.chance << 13;
        self.chance ^= self.chance >> 17;
        self.chance ^= self.chance << 5;
        from + (to - from) * (self.chance % 1000) as f32 / 1000.0
    }

    pub fn saw(&mut self, place: (f32, f32), now: f32) {
        self.person = Some((place, now));
    }

    fn person(&self, now: f32) -> Option<(f32, f32)> {
        self.person.filter(|(_, at)| now - at <= REMEMBERS).map(|(place, _)| place)
    }

    pub fn next(&mut self, view: &View, at: (f32, f32), now: f32) -> Option<(f32, f32)> {
        if view.rest != Rest::Awake {
            return (!std::mem::replace(&mut self.asleep, true)).then_some((at.0, DROOP));
        }
        let busy = view.phase != Phase::Idle || view.card.is_some() || view.photo.is_some();
        let woke = std::mem::take(&mut self.asleep);
        let began = busy && !std::mem::replace(&mut self.busy, busy);
        self.busy = busy;
        if busy || woke {
            self.next = now + self.between(CALM.start, CALM.end);
            self.ashamed = None;
            return (began || woke).then(|| self.person(now).unwrap_or_default());
        }
        if view.still || view.trick.is_some() {
            return None;
        }
        let ashamed = (view.is_guilty() && view.guilt != Some(Step::Motors)).then(|| view.is_ashamed(now));
        if !view.muted && ashamed != std::mem::replace(&mut self.ashamed, ashamed) {
            self.next = now + self.between(CALM.start, CALM.end);
            let (pan, tilt) = self.person(now).unwrap_or_default();
            return Some(if ashamed == Some(true) { (pan + SHAME.0, tilt + SHAME.1) } else { (pan, tilt) });
        }
        if ashamed.is_some() { None } else { self.glance(view.company, now) }
    }

    fn glance(&mut self, company: Company, now: f32) -> Option<(f32, f32)> {
        let arrived = company == Company::Here && std::mem::replace(&mut self.company, company) != Company::Here;
        self.company = company;
        let person = self.person(now);
        if arrived && let Some(person) = person {
            (self.home, self.next) = (true, now + self.between(CALM.start, CALM.end));
            return Some(person);
        }
        if now < self.next {
            return None;
        }
        let pause = if company == Company::Bored { BORED } else { CALM };
        self.next = now + self.between(pause.start, pause.end);
        if company == Company::Bored {
            return Some((self.between(-FAR, FAR) / 3.0, DROOP));
        }
        self.home = !self.home;
        let (pan, tilt) = person.unwrap_or_default();
        Some(if self.home { (pan, tilt) } else { (pan + self.between(-FAR, FAR), tilt + self.between(-4.0, 5.0)) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::faults::Step;
    use crate::state::{Card, Sender, Trick};

    const SAM: (f32, f32) = (20.0, 2.0);

    fn guilty(step: Step) -> View {
        View { guilt: Some(step), ..View::default() }
    }

    fn moves(idle: &mut Idle, view: &View, seconds: std::ops::Range<u16>) -> Vec<(f32, f32)> {
        let frames = seconds.start * 30..seconds.end * 30;
        frames.filter_map(|frame| idle.next(view, SAM, f32::from(frame) / 30.0)).collect()
    }

    fn with_sam() -> Idle {
        let mut idle = Idle::new(7);
        idle.saw(SAM, 0.0);
        idle.next = 1000.0;
        idle
    }

    fn glances(idle: &mut Idle, company: Company, from: f32) -> Vec<(f32, f32)> {
        (0..18000).filter_map(|frame| idle.glance(company, from + frame as f32 / 30.0)).collect()
    }

    #[test]
    fn he_looks_around_now_and_then_but_never_fidgets() {
        let seen = glances(&mut Idle::new(7), Company::Unknown, 0.0);
        assert!((30..90).contains(&seen.len()), "{} moves in ten minutes", seen.len());
        assert!(seen.iter().any(|(pan, _)| *pan > 8.0) && seen.iter().any(|(pan, _)| *pan < -8.0));
        assert!(seen.iter().all(|(pan, tilt)| pan.abs() <= FAR && tilt.abs() <= 5.0));
    }

    #[test]
    fn he_turns_to_someone_who_arrives_at_once() {
        let mut idle = Idle::new(7);
        glances(&mut idle, Company::Alone, 0.0);
        idle.saw((31.0, 4.0), 601.0);
        assert_eq!(idle.glance(Company::Here, 601.1), Some((31.0, 4.0)));
        assert_eq!(idle.glance(Company::Here, 601.2), None);
    }

    #[test]
    fn he_faces_the_person_to_talk_and_holds_still_until_it_is_over() {
        let mut idle = Idle::new(7);
        idle.saw((-20.0, 2.0), 0.0);
        let talking = View { phase: Phase::Listening, ..View::default() };
        assert_eq!(idle.next(&talking, (9.0, 0.0), 1.0), Some((-20.0, 2.0)));
        assert!((0..900).all(|frame| idle.next(&talking, (9.0, 0.0), 1.0 + frame as f32 / 30.0).is_none()));
    }

    #[test]
    fn asleep_he_bows_once_and_looks_up_when_he_wakes() {
        let mut idle = Idle::new(7);
        let asleep = View { rest: Rest::Night, ..View::default() };
        assert_eq!(idle.next(&asleep, (9.0, 0.0), 1.0), Some((9.0, DROOP)));
        assert!((0..9000).all(|frame| idle.next(&asleep, (9.0, 0.0), frame as f32).is_none()));
        assert_eq!(idle.next(&View::default(), (9.0, DROOP), 9001.0), Some((0.0, 0.0)));
    }

    #[test]
    fn he_holds_still_while_he_watches_for_movement_or_shows_a_trick() {
        let stares = View { trick: Some(Trick::Staring), ..View::default() };
        for still in [View { still: true, ..View::default() }, stares] {
            let mut idle = Idle::new(7);
            assert!((0..9000).all(|frame| idle.next(&still, (9.0, 0.0), frame as f32 / 30.0).is_none()));
        }
    }

    #[test]
    fn left_alone_he_hangs_his_head_and_hardly_moves() {
        let seen = glances(&mut Idle::new(7), Company::Bored, 0.0);
        assert!(seen.len() < 18 && seen.iter().all(|(_, tilt)| *tilt == DROOP));
    }

    #[test]
    fn guilty_he_turns_away_and_down_peeks_and_comes_back() {
        let mut idle = with_sam();
        let seen = moves(&mut idle, &guilty(Step::Thinking), 0..10);
        assert_eq!(seen.len(), 3, "{seen:?}");
        assert!(seen[0].0 < SAM.0 - 10.0 && seen[0].1 < SAM.1 - 3.0, "{seen:?}");
        assert_eq!((seen[1], seen[2]), (SAM, seen[0]));
        assert_eq!(moves(&mut idle, &View::default(), 10..15), [SAM], "he did not come back");
    }

    #[test]
    fn someone_coming_in_does_not_end_his_shame() {
        let mut idle = with_sam();
        assert_eq!(moves(&mut idle, &guilty(Step::Thinking), 0..1).len(), 1);
        let visited = View { company: Company::Here, ..guilty(Step::Thinking) };
        assert!(moves(&mut idle, &visited, 1..5).is_empty());
    }

    #[test]
    fn a_guilty_look_never_moves_him_when_he_should_hold_still() {
        let away = with_sam().next(&guilty(Step::Thinking), SAM, 0.0);
        assert!(away.is_some_and(|(pan, _)| pan < SAM.0));
        let card = Card { title: "Tea".into(), text: String::new(), from: Sender::Clank };
        for calm in [
            View { still: true, ..guilty(Step::Thinking) },
            View { muted: true, ..guilty(Step::Thinking) },
            guilty(Step::Motors),
        ] {
            assert!(moves(&mut with_sam(), &calm, 0..10).is_empty());
        }
        let covered = View { card: Some(card), ..guilty(Step::Thinking) };
        assert_eq!(moves(&mut with_sam(), &covered, 0..10), [SAM]);
        let asleep = View { rest: Rest::Night, ..guilty(Step::Thinking) };
        assert_eq!(moves(&mut with_sam(), &asleep, 0..10), [(SAM.0, DROOP)]);
    }

    #[test]
    fn muted_while_he_is_ashamed_he_stays_put_until_he_listens_again() {
        let mut idle = with_sam();
        assert_eq!(moves(&mut idle, &guilty(Step::Thinking), 0..1).len(), 1);
        assert!(moves(&mut idle, &View { muted: true, ..View::default() }, 1..5).is_empty());
        assert_eq!(moves(&mut idle, &View::default(), 5..10), [SAM]);
    }
}
