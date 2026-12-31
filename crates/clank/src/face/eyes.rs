use crate::face::canvas::{Bent, Canvas, Rgb, WHITE};
use crate::face::marks::{ASLEEP, EASE, GUILTY, LISTENING, Look, Mark, Marks, PILL, both, brow, mood, poked};
use crate::state::{Company, GLANCE_SECONDS, Mood, Phase, Poke, View};
use std::f32::consts::{PI, TAU};

const BARELY: f32 = 0.05;
const PER_DEGREE: f32 = 2.4;
const FARTHEST: (f32, f32) = (84.0, 32.0);
const HOP_SECONDS: f32 = 0.42;
const HOPS: f32 = 5.0;
const LINES: f32 = 4.0;
const FINGER: f32 = 24.0;
const TREMBLE: f32 = 40.0;
const AWAY: (f32, f32) = (-74.0, 36.0);

fn is_busy(view: &View) -> bool {
    view.phase == Phase::Thinking || view.phase == Phase::Idle && view.busy
}

fn pose(view: &View) -> Marks {
    if let Some(poke) = view.poked {
        return poked(poke);
    }
    if view.is_guilty() {
        return both(GUILTY);
    }
    if is_busy(view) {
        return both(Mark { x: 62.0, across: 32.0, down: -6.0, thick: 46.0, ..PILL });
    }
    if view.phase == Phase::Listening {
        return both(LISTENING);
    }
    if view.phase == Phase::Idle && view.muted {
        return both(Mark { across: 44.0, down: 0.0, thick: 60.0, ..PILL });
    }
    let bored = view.phase == Phase::Idle && view.company == Company::Bored;
    mood(match view.phase {
        _ if bored => Mood::Sleepy,
        Phase::Looking => Mood::Neutral,
        _ => view.mood,
    })
}

fn reading(now: f32) -> (f32, f32) {
    let hop = (now / HOP_SECONDS).floor();
    let line = (hop / HOPS).floor() % LINES;
    ((hop % HOPS) * 50.0 - 100.0, line * 20.0)
}

fn page(view: &View, place: &Place) -> f32 {
    match (place.toward, view.caption.is_empty()) {
        (Some(_), _) => -60.0,
        (None, true) => 80.0,
        (None, false) => 10.0,
    }
}

fn glance(view: &View, now: f32) -> (f32, f32) {
    if let Some(poke) = view.poked {
        return if poke == Poke::Mad { (TREMBLE * (now * 3.0 * TAU).sin(), 0.0) } else { (0.0, 0.0) };
    }
    if view.is_guilty() {
        return if view.is_ashamed(now) { AWAY } else { (0.0, 8.0) };
    }
    let turn = (now / GLANCE_SECONDS).floor();
    match view.phase {
        Phase::Idle => ((turn * 2.4).sin() * 62.0, (turn * 1.7).cos() * 26.0),
        Phase::Speaking => ((turn * 2.4).sin() * 22.0, 0.0),
        Phase::Listening => (0.0, 0.0),
        Phase::Thinking | Phase::Looking => (0.0, 0.0),
    }
}

fn at_the_talker(view: &View) -> Option<(f32, f32)> {
    let (left, up) = view.toward.filter(|_| matches!(view.phase, Phase::Listening | Phase::Speaking))?;
    let far = |angle: f32, most: f32| (angle * PER_DEGREE).clamp(-most, most);
    Some((far(left, FARTHEST.0), far(-up, FARTHEST.1)))
}

pub(super) struct Place {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub toward: Option<(f32, f32)>,
}

pub(super) struct Eyes {
    pub accent: Rgb,
    marks: Option<Marks>,
    gaze: (f32, f32),
    guilt: f32,
    next_blink: f32,
    blink_from: f32,
}

impl Eyes {
    pub fn new(accent: Rgb) -> Self {
        Self { accent, marks: None, gaze: (0.0, 0.0), guilt: 0.0, next_blink: 0.0, blink_from: f32::MIN }
    }

    pub fn sleep(&mut self) {
        self.marks = Some(both(ASLEEP));
        self.gaze = (0.0, 0.0);
    }

    pub fn touched(&self, x: f32, y: f32, place: &Place) -> Option<f32> {
        let marks = self.marks?;
        let covers = |mark: Mark| {
            let eye = self.shape(mark, place, 0.0);
            let near = |at: f32, long: f32| at.abs() <= (long.abs() + eye.thick) / 2.0 + FINGER;
            near(x - eye.x, eye.across) && near(y - eye.y - eye.bend / 2.0, eye.down)
        };
        marks.iter().position(|mark| covers(*mark)).map(|side| side as f32)
    }

    fn open(&mut self, now: f32) -> f32 {
        if now > self.next_blink {
            if self.next_blink > 0.0 {
                self.blink_from = now;
            }
            self.next_blink = now + 2.2 + (now * 7.31).sin().abs() * 3.8;
        }
        let progress = (now - self.blink_from) / 0.2;
        if (0.0..=1.0).contains(&progress) { 1.0 - 0.94 * (progress * PI).sin() } else { 1.0 }
    }

    pub fn draw(&mut self, canvas: &mut Canvas, view: &View, now: f32, place: &Place, look: Option<Look>) {
        let goal = look.as_ref().map_or_else(|| pose(view), |look| look.marks);
        let ease = look.as_ref().map_or(EASE, |look| look.ease);
        let marks = self.marks.map_or(goal, |from| {
            let mut index = 0..;
            from.map(|mark| index.next().map_or(mark, |index: usize| mark.toward(goal[index], ease)))
        });
        self.marks = Some(marks);
        let toward = if let Some(look) = &look {
            look.gaze
        } else if is_busy(view) && !view.is_guilty() && view.poked.is_none() {
            let (across, line) = reading(now);
            (across, line + page(view, place))
        } else {
            place.toward.or_else(|| at_the_talker(view)).unwrap_or_else(|| glance(view, now))
        };
        self.gaze.0 += (toward.0 - self.gaze.0) * EASE;
        self.gaze.1 += (toward.1 - self.gaze.1) * EASE;
        let blink = self.open(now);
        let open = look.as_ref().and_then(|look| look.open).unwrap_or(blink);
        let loud = match view.phase {
            Phase::Speaking => view.loudness.clamp(0.0, 1.0),
            Phase::Listening => view.loudness.clamp(0.0, 1.0) / 3.0,
            _ => 0.0,
        };
        self.guilt += (if view.is_guilty() { 1.0 } else { 0.0 } - self.guilt) * EASE;
        let color = if view.mood == Mood::Love && !is_busy(view) && !view.is_guilty() { self.accent } else { WHITE };
        let moves = look.as_ref().map_or([1.0, 1.0], |look| look.loud);
        for (mark, moves) in marks.into_iter().zip(moves) {
            let loud = loud * moves;
            let shape = self.shape(mark, place, loud);
            canvas.bent(&Bent { open: open * (1.0 + 0.3 * loud), ..shape }, color);
            if self.guilt > BARELY {
                canvas.bent(&self.shape(brow(mark, self.guilt), place, loud), color);
            }
        }
        if let Some(ball) = look.and_then(|look| look.ball) {
            let (x, y) = (place.x + ball.x * place.scale, place.y + ball.y * place.scale);
            canvas.circle(x, y, ball.wide / 2.0 * place.scale, WHITE, None);
        }
    }

    fn shape(&self, mark: Mark, place: &Place, loud: f32) -> Bent {
        let nearer = 1.0 - 0.002 * self.gaze.0 * mark.x.signum();
        Bent {
            x: place.x + (mark.x + self.gaze.0) * place.scale,
            y: place.y + (mark.y + self.gaze.1 - 26.0 * loud) * place.scale,
            across: mark.across * nearer * place.scale,
            down: mark.down * place.scale,
            bend: mark.bend * place.scale,
            thick: mark.thick * nearer * place.scale,
            open: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::face::acts::{ACTS, Act, Kind};
    use crate::face::canvas::SCREEN;
    use crate::faults::Step;
    use crate::neck::idle::Idle;

    fn lit(phase: Phase, loudness: f32) -> Vec<(usize, usize)> {
        let mut canvas = Canvas::new(SCREEN, 1.0).unwrap();
        let view = View { phase, loudness, ..View::default() };
        let place = Place { x: 360.0, y: 360.0, scale: 1.0, toward: Some((0.0, 0.0)) };
        Eyes::new(WHITE).draw(&mut canvas, &view, 0.3, &place, None);
        let pixels: Vec<u32> = canvas.pixels().collect();
        (0..pixels.len()).filter(|at| pixels[*at] == 0x00f0_ece2).map(|at| (at % 720, at / 720)).collect()
    }

    fn columns(lit: &[(usize, usize)]) -> usize {
        let seen = |x: usize| lit.iter().any(|(at, _)| *at == x);
        (1..720).filter(|x| seen(*x) && !seen(x - 1)).count()
    }

    #[test]
    fn he_always_has_two_plain_eyes() {
        assert_eq!((columns(&lit(Phase::Idle, 0.0)), columns(&lit(Phase::Thinking, 0.0))), (2, 2));
    }

    #[test]
    fn he_reads_line_after_line_while_he_works() {
        let hops: Vec<_> = (0..20).map(|hop| reading((hop as f32 + 0.5) * HOP_SECONDS)).collect();
        for line in hops.chunks(5) {
            assert!(line.windows(2).all(|two| two[0].0 < two[1].0 && two[0].1 == two[1].1), "{line:?}");
        }
        let starts: Vec<_> = hops.iter().step_by(5).collect();
        assert!(starts.windows(2).all(|two| two[0].0 == two[1].0 && two[0].1 < two[1].1), "{starts:?}");
    }

    #[test]
    fn his_eyes_are_smaller_and_lower_while_he_reads() {
        let seen = |view: View| {
            let mut canvas = Canvas::new(SCREEN, 1.0).unwrap();
            let (mut eyes, place) = (Eyes::new(WHITE), Place { x: 360.0, y: 290.0, scale: 1.3, toward: None });
            (0..30).for_each(|_| eyes.draw(&mut canvas, &view, 0.3, &place, None));
            (eyes.marks.unwrap()[1].thick, eyes.gaze.1)
        };
        let awake = seen(View::default());
        for view in [View { phase: Phase::Thinking, ..View::default() }, View { busy: true, ..View::default() }] {
            let reads = seen(view);
            assert!(reads.0 < awake.0 * 0.75 && reads.1 > awake.1 + 40.0, "{reads:?} after {awake:?}");
        }
    }

    #[test]
    fn his_eyes_move_with_his_voice() {
        let top = |loudness: f32| lit(Phase::Speaking, loudness).iter().map(|(_, y)| *y).min().unwrap();
        assert!(top(1.0) + 30 < top(0.0));
    }

    #[test]
    fn his_eyes_go_to_the_talker_while_he_listens_and_speaks() {
        let gaze = |phase: Phase, toward: Option<(f32, f32)>| {
            let mut canvas = Canvas::new(SCREEN, 1.0).unwrap();
            let mut eyes = Eyes::new(WHITE);
            let (view, place) =
                (View { phase, toward, ..View::default() }, Place { x: 360.0, y: 360.0, scale: 1.0, toward: None });
            (0..30).for_each(|_| eyes.draw(&mut canvas, &view, 0.3, &place, None));
            eyes.gaze
        };
        for phase in [Phase::Listening, Phase::Speaking] {
            let (left, right) = (gaze(phase, Some((25.0, 8.0))), gaze(phase, Some((-25.0, 8.0))));
            assert!(left.0 > 50.0 && right.0 < -50.0 && left.1 < -10.0, "{left:?} and {right:?}");
        }
        for phase in [Phase::Idle, Phase::Thinking] {
            assert_eq!(gaze(phase, Some((25.0, 8.0))), gaze(phase, None));
        }
    }

    #[test]
    fn guilty_his_head_and_his_eyes_go_the_same_way_at_the_same_moment() {
        let guilty = View { guilt: Some(Step::Thinking), ..View::default() };
        let (mut idle, mut head) = (Idle::new(7), (0.0, 0.0));
        for frame in 0..300u16 {
            let now = f32::from(frame) / 30.0;
            head = idle.next(&guilty, head, now).unwrap_or(head);
            let eyes = glance(&guilty, now);
            assert_eq!((head.0 < -10.0, head.1 < -3.0), (eyes.0 < -10.0, eyes.1 > 20.0), "at {now}");
        }
        let talker = View { phase: Phase::Listening, toward: Some((25.0, 0.0)), ..View::default() };
        assert!(at_the_talker(&talker).unwrap().0 > 0.0, "a turn to his own left is to the right on his screen");
    }

    #[test]
    fn guilty_he_looks_away_even_while_a_bot_works() {
        let mut canvas = Canvas::new(SCREEN, 1.0).unwrap();
        let mut eyes = Eyes::new(WHITE);
        let view = View { guilt: Some(Step::Thinking), busy: true, ..View::default() };
        let place = Place { x: 360.0, y: 360.0, scale: 1.0, toward: None };
        (0..60).for_each(|_| eyes.draw(&mut canvas, &view, 0.3, &place, None));
        assert!((eyes.gaze.0 - AWAY.0).abs() < 1.0 && (eyes.gaze.1 - AWAY.1).abs() < 1.0, "{:?}", eyes.gaze);
    }

    #[test]
    fn he_never_jumps_from_one_look_to_another() {
        let mut canvas = Canvas::new(SCREEN, 1.0).unwrap();
        let mut eyes = Eyes::new(WHITE);
        let place = Place { x: 360.0, y: 360.0, scale: 1.0, toward: None };
        let mut last = None::<Marks>;
        for frame in 0..10 * Mood::ALL.len() {
            let mood = Mood::ALL[frame / 10].1;
            eyes.draw(&mut canvas, &View { mood, ..View::default() }, frame as f32 / 30.0, &place, None);
            let now = eyes.marks.unwrap();
            let moved = last.map_or(0.0, |last| (last[0].down - now[0].down).abs());
            assert!(moved < 50.0, "jumped {moved} at frame {frame}");
            last = Some(now);
        }
    }

    fn dots(mark: &Mark, open: f32) -> Vec<(f32, f32, f32)> {
        let along = (0..=12).map(|step| step as f32 / 12.0);
        let at = |t: f32| {
            let (x, y) = (mark.across * (t - 0.5), mark.down * (t - 0.5) + 2.0 * t * (1.0 - t) * mark.bend);
            (mark.x + x, mark.y + y * open, mark.thick / 2.0)
        };
        along.map(at).collect()
    }

    fn seen(act: &'static Act, phase: Phase, pick: f32, mut check: impl FnMut(f32, &Eyes, Option<Look>)) {
        let mut canvas = Canvas::new(SCREEN, 0.1).unwrap();
        let mut eyes = Eyes::new(WHITE);
        let place = Place { x: 360.0, y: 290.0, scale: 1.3, toward: None };
        let view = View { phase, loudness: 0.5, ..View::default() };
        eyes.draw(&mut canvas, &view, 1.0, &place, None);
        for frame in 0..800 {
            let t = frame as f32 / 30.0;
            eyes.draw(&mut canvas, &view, 1.0 + t, &place, (act.look)(t, pick));
            check(t, &eyes, (act.look)(t, pick));
        }
    }

    #[test]
    fn every_act_ends_stays_in_its_place_and_never_jumps() {
        let mut wrong = Vec::new();
        for (act, pick) in ACTS.iter().flat_map(|act| [0.0, 0.2, 0.4, 0.6, 1.0].map(|pick| (act, pick))) {
            let speaks = act.kind == Kind::Expression;
            assert!(speaks || !act.runs(25.0, pick), "{} never ends", act.name);
            let mut last = None::<Marks>;
            let phase = if speaks { Phase::Speaking } else { Phase::Idle };
            seen(act, phase, pick, |t, eyes, look| {
                let (Some(look), marks) = (look, eyes.marks.unwrap()) else { return };
                let (loud, open) = if speaks { (13.0, 1.15) } else { (0.0, 1.0) };
                let [left, right] = [0, 1].map(|side| dots(&marks[side], open));
                let ball = look.ball.map(|ball| (ball.x - eyes.gaze.0, ball.y - eyes.gaze.1, ball.wide / 2.0));
                for (x, y, r) in left.iter().chain(&right) {
                    let (x, y) = (360.0 + 1.3 * (x + eyes.gaze.0), 290.0 + 1.3 * (y + eyes.gaze.1 - loud));
                    let (r, tall) = (1.3 * r, 1.3 * r * open);
                    let (top, floor) =
                        if ["Pong", "Corner"].contains(&act.name) { (-0.5, 521.0) } else { (60.0, 500.0) };
                    if x - r < -0.5 || x + r > 725.0 || y - tall < top || y + tall > floor {
                        wrong.push(format!("{} at {t:.2}: {x:.0},{y:.0} with {r:.0} leaves its place", act.name));
                    }
                }
                let near = |a: &[(f32, f32, f32)], b: &[(f32, f32, f32)]| {
                    let gaps = a.iter().flat_map(|a| b.iter().map(|b| (a.0 - b.0).hypot(a.1 - b.1) - a.2 - b.2));
                    gaps.fold(f32::MAX, f32::min)
                };
                let gap = near(&left, &right);
                if gap < if act.name == "Pebbles" { 2.0 } else { 8.0 } {
                    wrong.push(format!("{} at {t:.2}: the marks are {gap:.0} apart", act.name));
                }
                let touch = ball.map_or(1.0, |ball| near(&[ball], &left).min(near(&[ball], &right)));
                if touch < -6.0 {
                    wrong.push(format!("{} at {t:.2}: the ball is {touch:.0} inside a mark", act.name));
                }
                let moved = last.map_or(0.0, |last| (last[0].down - marks[0].down).abs());
                if moved >= 50.0 {
                    wrong.push(format!("{} at {t:.2}: jumps {moved:.0}", act.name));
                }
                last = Some(marks);
            });
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
