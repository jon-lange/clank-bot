use crate::config::Config;
use crate::neck::Neck;
use crate::neck::idle::Idle;
use crate::neck::motors::{Motors, find};
use crate::robot::Shared;
use crate::state::{Phase, View};
use clank_motion::Press;
use std::sync::Arc;
use std::time::Instant;

const CAMERA_TURNS: bool = cfg!(not(target_os = "macos"));

pub struct Body {
    pub neck: Neck,
    motors: Motors,
    idle: Idle,
    phase: Phase,
    lively: bool,
    started: Instant,
    last: Instant,
}

impl Body {
    pub fn new(robot: &Arc<Shared>, config: &Config) -> Self {
        let (pressed, port, faults) = (robot.clone(), config.motors_port.clone(), robot.faults.clone());
        let motors = Motors::start(
            move || find(port.as_deref(), &faults),
            config.neck,
            robot.faults.clone(),
            move |press| match press {
                Press::Tap => pressed.press_talk(),
                Press::Hold => pressed.toggle_mute(),
            },
        );
        Self {
            neck: Neck::default(),
            motors,
            idle: Idle::new(std::process::id()),
            phase: Phase::Idle,
            lively: config.lively,
            started: Instant::now(),
            last: Instant::now(),
        }
    }

    pub fn step(&mut self, robot: &Shared) -> (View, f64) {
        let view = robot.view();
        if view.phase != std::mem::replace(&mut self.phase, view.phase) {
            self.neck.pose(self.phase);
        }
        let (at, now) = (self.neck.at(), self.started.elapsed().as_secs_f64());
        robot.face_toward(if CAMERA_TURNS { at.0 } else { 0.0 });
        if let Some((left, up)) = robot.person() {
            let place = if CAMERA_TURNS { (at.0 + left, at.1 + up) } else { (left, up) };
            self.idle.saw(place, now as f32);
            if matches!(self.phase, Phase::Listening | Phase::Speaking) {
                self.neck.follow((place.0 - at.0, place.1 - at.1));
            }
        }
        if self.lively
            && let Some((pan, tilt)) = self.idle.next(&view, at, now as f32)
        {
            self.neck.face(pan, tilt);
        }
        self.neck.step(self.last.elapsed().as_secs_f32());
        self.last = Instant::now();
        self.motors.aim(self.neck.target());
        (view, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots::tests::bots;
    use crate::config::Settings;
    use crate::faults::Step;

    #[test]
    fn he_hangs_his_head_in_shame_only_when_he_may_be_lively() {
        for lively in [true, false] {
            let folder = tempfile::tempdir().unwrap();
            let shared =
                Arc::new(Shared::new(Arc::new(bots(&folder, "https://example.test").0), std::sync::mpsc::channel().0));
            let config = Config {
                lively,
                motors_port: Some("no such port".into()),
                ..Config::from_settings(folder.path(), &Settings::default())
            };
            let mut body = Body::new(&shared, &config);
            shared.change(|view| view.guilt = Some(Step::Thinking));
            body.step(&shared);
            let (pan, tilt) = body.neck.target();
            assert_eq!((pan < -10.0, tilt < -3.0), (lively, lively));
        }
    }
}
