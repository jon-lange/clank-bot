use crate::robot::shared::Event;
use crate::state::Rest;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const MOST_HELD: usize = 20;
const MOST_TURNS: usize = 20;
const A_LINE_LASTS: Duration = Duration::from_secs(300);
const A_TALK_KEEPS_HIM_UP: Duration = Duration::from_secs(120);
const A_QUIET_CARD_STAYS: Duration = Duration::from_secs(4);
const WORDS_STAY: Duration = Duration::from_secs(5);
const TO_READ_A_LETTER: Duration = Duration::from_millis(80);
const GUILT_LASTS: Duration = Duration::from_secs(8);
pub(super) const A_TRICK_LASTS: Duration = Duration::from_secs(20);
const A_MOOD_LASTS: Duration = Duration::from_secs(900);
const A_WELCOME_LASTS: Duration = Duration::from_secs(120);
const A_CARD_KEEPS_HIM_UP: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Welcome {
    #[default]
    Done,
    Due,
    Waiting,
}

#[derive(Default)]
pub struct Mind {
    waiting: VecDeque<Event>,
    held: VecDeque<Event>,
    unheard: VecDeque<Event>,
    cut_off: VecDeque<String>,
    expected: Option<String>,
    turns: usize,
    pub(super) shown: Option<Instant>,
    pub(super) talked: Option<Instant>,
    pub(super) acted: Option<Instant>,
    pub(super) rested: Option<Instant>,
    pub(super) greeted: usize,
    pub(super) complaints: [usize; 2],
    pub(super) felt: Option<Instant>,
    pub(super) guilty: Option<Instant>,
    pub(super) hearing: Option<Instant>,
    pub(super) hushed: bool,
    pub(super) interrupted: bool,
    pub(super) paused: bool,
    pub(super) asked_to_turn_off: bool,
    pub(super) welcome: Welcome,
    pub(super) touring: bool,
    pub(super) toured: Option<Instant>,
}

fn within(moment: Option<Instant>, limit: Duration) -> bool {
    moment.is_some_and(|moment| moment.elapsed() <= limit)
}

fn keep(list: &mut VecDeque<Event>, event: Event) {
    if list.len() >= MOST_HELD {
        let spare = list.iter().position(|event| !matches!(event, Event::Card { job: Some(_), .. } | Event::Ring(_)));
        list.remove(spare.unwrap_or(0));
    }
    list.push_back(event);
}

impl Mind {
    pub(super) fn queue(&mut self, event: Event) {
        if matches!(event, Event::Poked) {
            self.waiting.retain(|waits| !matches!(waits, Event::Talk));
        } else {
            self.waiting.push_back(event);
        }
    }

    pub(super) fn next(&mut self, showing: bool) -> Option<Event> {
        let person = self.waiting.iter().position(|event| !matches!(event, Event::Card { .. }));
        let unread = showing && within(self.shown, A_QUIET_CARD_STAYS);
        self.hushed &= !self.waiting.is_empty();
        self.waiting.remove(person.or((!unread).then_some(0))?)
    }

    pub(super) fn hold(&mut self, event: Event) {
        keep(&mut self.held, event);
    }

    pub(super) fn say_later(&mut self, event: Event) {
        keep(&mut self.unheard, event);
    }

    pub(super) fn was_cut_off_before(&mut self, words: &str) -> bool {
        let before = self.forget_cut_off(words);
        if !before {
            self.cut_off.truncate(MOST_HELD - 1);
            self.cut_off.push_front(words.into());
        }
        before
    }

    pub(super) fn forget_cut_off(&mut self, words: &str) -> bool {
        let before = self.cut_off.len();
        self.cut_off.retain(|cut_off| cut_off != words);
        self.cut_off.len() < before
    }

    pub(super) fn unheard(&mut self) -> VecDeque<Event> {
        std::mem::take(&mut self.unheard)
    }

    pub(super) fn holds(&self) -> bool {
        !self.held.is_empty()
    }

    pub(super) fn release(&mut self) -> VecDeque<Event> {
        std::mem::take(&mut self.held)
    }

    pub(super) fn person_began(&mut self) {
        self.turns = 0;
    }

    pub(super) fn may_go_on(&mut self) -> bool {
        self.turns += 1;
        self.turns <= MOST_TURNS
    }

    pub(super) fn expect(&mut self, job: Option<String>) {
        self.expected = job;
    }

    pub(super) fn was_expecting(&mut self, job: Option<&str>) -> bool {
        job.is_some() && self.expected.take_if(|expected| Some(expected.as_str()) == job).is_some()
    }

    pub(super) fn words_passed(&self, words: &str) -> bool {
        let stay = WORDS_STAY + TO_READ_A_LETTER * words.len() as u32;
        !words.is_empty() && self.rested.is_some() && !within(self.rested, stay)
    }

    pub(super) fn mood_passed(&mut self) -> bool {
        self.felt.take_if(|felt| felt.elapsed() >= A_MOOD_LASTS).is_some()
    }

    pub(super) fn trick_passed(&self) -> bool {
        !within(self.rested, A_TRICK_LASTS)
    }

    pub(super) fn guilt_passed(&self) -> bool {
        !within(self.guilty, GUILT_LASTS)
    }

    pub(super) fn just_met(&self) -> bool {
        within(self.toured, A_WELCOME_LASTS)
    }

    pub(super) fn line_went_quiet(&self) -> bool {
        self.talked.is_some() && !within(self.talked, A_LINE_LASTS)
    }

    pub(super) fn should_sleep(&self, rest: Rest, showing: bool) -> bool {
        let up = within(self.talked, A_TALK_KEEPS_HIM_UP)
            || self.expected.is_some() && within(self.talked, A_LINE_LASTS)
            || showing && within(self.acted, A_CARD_KEEPS_HIM_UP);
        rest == Rest::Awake && !up
    }
}
