use crate::face::acts::{
    Act, BOOP, CAUGHT_PLAYING, CORNER, DOUBLE_TAKE, DOUBTFUL, ELEVEN_ELEVEN, GAMES, GOT_IT, HEADS_OR_TAILS, KAOMOJI,
    KEEP_UP, Kind, LANDS, LAUGH, MORNING_STRETCH, NODDING_OFF, PHEW, PONG, STARING_CONTEST, WINK,
};
use crate::face::marks::Look;
use crate::state::{Company, Mood, Phase, Rest, Trick, View};
use crate::store::random;

const QUIET: (f32, f32) = (180.0, 300.0);
const LONG_ALONE: f64 = 2700.0;
const LONG_ALONE_SLOWS: f64 = 4.0;
const UNSEEN: f64 = 2.0;
const HALF_A_DAY: f64 = 12.5 * 3600.0;

type Fits = fn(&View) -> bool;

struct Playing {
    act: &'static Act,
    from: f64,
    pick: f32,
    fits: Fits,
}

#[derive(Clone, Copy, Default)]
struct Moment {
    phase: Phase,
    mood: Mood,
    rest: Rest,
    company: Company,
    trick: Option<Trick>,
}

struct Absence {
    since: f64,
    quiet_for: f64,
}

pub(super) struct Stage {
    pub lively: bool,
    roll: fn() -> f32,
    by_hand: bool,
    playing: Option<Playing>,
    before: Moment,
    seen: f64,
    waits: bool,
    absence: Option<Absence>,
    quiet_since: f64,
    last_game: Option<&'static str>,
    keeps_up_from: f64,
    eleven_from: f64,
}

fn is_open(view: &View) -> bool {
    let covered = view.card.is_some() || view.photo.is_some() || view.guilt.is_some();
    view.rest == Rest::Awake && !view.muted && !covered
}

fn is_free(view: &View) -> bool {
    let quiet = view.caption.is_empty() && view.poked.is_none() && view.staff.is_empty() && !view.busy;
    is_open(view) && view.phase == Phase::Idle && quiet
}

fn is_left_alone(view: &View) -> bool {
    is_free(view) && view.company == Company::Bored
}

fn performs(view: &View) -> bool {
    is_open(view) && view.trick.is_some() && matches!(view.phase, Phase::Idle | Phase::Speaking)
}

fn says(view: &View, mood: Mood) -> bool {
    view.phase == Phase::Speaking && view.mood == mood
}

fn expression(mood: Mood) -> Option<(&'static Act, Fits)> {
    Some(match mood {
        Mood::Doubtful => (&DOUBTFUL, |view| says(view, Mood::Doubtful)),
        Mood::Playful => (&WINK, |view| says(view, Mood::Playful)),
        Mood::Amused => (&LAUGH, |view| says(view, Mood::Amused)),
        Mood::Relieved => (&PHEW, |view| says(view, Mood::Relieved)),
        _ => return None,
    })
}

impl Stage {
    pub fn new(lively: bool) -> Self {
        Self {
            lively,
            roll: || random().unwrap_or_default(),
            by_hand: false,
            playing: None,
            before: Moment::default(),
            seen: 0.0,
            waits: false,
            absence: None,
            quiet_since: 0.0,
            last_game: None,
            keeps_up_from: 0.0,
            eleven_from: 0.0,
        }
    }

    pub fn play_by_hand(&mut self, act: Option<(&'static Act, f32)>, now: f64) {
        self.by_hand = true;
        self.playing = act.map(|(act, pick)| Playing { act, from: now, pick, fits: |_| true });
    }

    pub fn touched(&mut self, eye: Option<f32>, now: f64) {
        if self.waits {
            let fits = |view: &View| is_open(view) && matches!(view.phase, Phase::Idle | Phase::Listening);
            self.playing = eye.map(|pick| Playing { act: &BOOP, from: now, pick, fits });
        }
    }

    pub fn look(&mut self, view: &View, now: f64) -> Option<Look> {
        if !self.by_hand {
            self.direct(view, now);
        }
        let playing = self.playing.as_ref()?;
        let look = (playing.act.look)((now - playing.from) as f32, playing.pick);
        if look.is_none() {
            self.playing = None;
        }
        look
    }

    fn direct(&mut self, view: &View, now: f64) {
        let View { phase, mood, rest, company, trick, .. } = *view;
        let moment = Moment { phase, mood, rest, company, trick };
        if now - std::mem::replace(&mut self.seen, now) > UNSEEN {
            (self.before, self.playing, self.absence) = (moment, None, None);
        }
        let before = std::mem::replace(&mut self.before, moment);
        self.waits = is_open(view) && phase == Phase::Idle;
        self.absence.take_if(|_| company != Company::Bored);
        let was_playing = self.playing.as_ref().is_some_and(|playing| playing.act.kind == Kind::Bored);
        self.playing.take_if(|playing| !(playing.fits)(view));
        if let Some(cue) = self.cue(&before, view, was_playing, now) {
            self.playing = Some(cue);
        }
        if let Some(playing) = &mut self.playing
            && trick == Some(Trick::Toss)
            && now - playing.from >= f64::from(LANDS)
        {
            playing.from = now;
        }
        if self.playing.is_some() || !is_free(view) {
            self.quiet_since = now;
        }
    }

    fn cue(&mut self, before: &Moment, view: &View, was_playing: bool, now: f64) -> Option<Playing> {
        let play = |act, fits: Fits| Some(Playing { act, from: now, pick: 0.0, fits });
        if view.trick != before.trick && performs(view) {
            return self.trick(view.trick?, now);
        }
        let started = view.phase != before.phase;
        if view.phase == Phase::Speaking && (started || view.mood != before.mood) {
            return expression(view.mood).and_then(|(act, fits)| play(act, fits));
        }
        if started && before.phase == Phase::Listening && view.phase == Phase::Thinking && is_open(view) {
            return play(&GOT_IT, |view| is_open(view) && view.phase == Phase::Thinking);
        }
        if !is_free(view) {
            return None;
        }
        if before.rest == Rest::Night {
            return play(&MORNING_STRETCH, is_free);
        }
        if before.company == Company::Bored && view.company == Company::Here && view.trick.is_none() {
            return play(if was_playing { &CAUGHT_PLAYING } else { &DOUBLE_TAKE }, is_free);
        }
        if !self.lively || self.playing.is_some() {
            return None;
        }
        if view.clock.starts_with("11:11") && view.mood == Mood::Neutral && now >= self.eleven_from {
            self.eleven_from = now + HALF_A_DAY;
            return play(&ELEVEN_ELEVEN, is_free);
        }
        if is_left_alone(view) { self.pass_the_time(now) } else { None }
    }

    fn pass_the_time(&mut self, now: f64) -> Option<Playing> {
        let quiet_for = f64::from(QUIET.0 + (QUIET.1 - QUIET.0) * (self.roll)());
        let Some(absence) = &mut self.absence else {
            self.absence = Some(Absence { since: now, quiet_for });
            return Some(Playing { act: &NODDING_OFF, from: now, pick: 0.0, fits: is_left_alone });
        };
        let slower = if now - absence.since > LONG_ALONE { LONG_ALONE_SLOWS } else { 1.0 };
        if now - self.quiet_since < absence.quiet_for * slower {
            return None;
        }
        absence.quiet_for = quiet_for;
        self.game(now, is_left_alone)
    }

    fn game(&mut self, now: f64, fits: Fits) -> Option<Playing> {
        let may =
            |act: &Act| Some(act.name) != self.last_game && (act.name != KEEP_UP.name || now >= self.keeps_up_from);
        let games: Vec<&'static Act> = GAMES.into_iter().filter(|act| may(act)).collect();
        let act = *games.get(((self.roll)() * games.len() as f32) as usize)?;
        self.last_game = Some(act.name);
        if act.name == KEEP_UP.name {
            self.keeps_up_from = now + HALF_A_DAY;
        }
        Some(Playing { act, from: now, pick: (self.roll)(), fits })
    }

    fn trick(&mut self, trick: Trick, now: f64) -> Option<Playing> {
        let (act, from, pick) = match trick {
            Trick::Game => return self.game(now, performs),
            Trick::Pong => (&PONG, now, (self.roll)()),
            Trick::Corner => (&CORNER, now, (self.roll)()),
            Trick::Faces => (&KAOMOJI, now, 0.0),
            Trick::Staring => (&STARING_CONTEST, now, (self.roll)()),
            Trick::Toss => (&HEADS_OR_TAILS, now, 0.0),
            Trick::Landed { heads } => (&HEADS_OR_TAILS, now - f64::from(LANDS), if heads { 0.0 } else { 1.0 }),
        };
        Some(Playing { act, from, pick, fits: performs })
    }
}

#[cfg(test)]
mod tests;
