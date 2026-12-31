use crate::faults::{STEADY, Step};
use crate::robot::senses::Senses;
use crate::robot::shared::Shared;
use crate::sight::camera::Camera;
use crate::sight::hands::Gestures;
use crate::sight::watch::{Knowledge, Watcher, Watching};
use anyhow::Result;
use image::RgbImage;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const TRY_AGAIN: Duration = Duration::from_secs(60);

pub struct Eyes {
    camera: Box<dyn Camera>,
    pub senses: Arc<Senses>,
    finds_talker: bool,
    knowledge: Arc<OnceLock<Knowledge>>,
    gestures: Arc<Mutex<Gestures>>,
    watching: Option<Watching>,
    since: Option<Instant>,
    blind: Option<Instant>,
}

impl Eyes {
    pub fn new(camera: Box<dyn Camera>, shared: Arc<Shared>, data: &Path, finds_talker: bool) -> Result<Self> {
        let senses = Arc::new(Senses::new(shared, data)?);
        let (knowledge, gestures) = (Arc::default(), Arc::default());
        Ok(Self { camera, senses, finds_talker, knowledge, gestures, watching: None, since: None, blind: None })
    }

    pub fn learn(&self, folder: PathBuf) {
        let (knowledge, faults) = (self.knowledge.clone(), self.senses.faults().clone());
        std::thread::spawn(move || match Knowledge::load(&folder) {
            Ok(known) => drop(knowledge.set(known)),
            Err(problem) => {
                let problem = format!("he can find faces, but can't recognize anything yet: {problem:#}");
                faults.failed(Step::Watching, &problem);
            }
        });
    }

    pub(super) fn are_there(&self) -> bool {
        self.camera.is_there()
    }

    pub(super) fn can_recognize(&self) -> bool {
        self.watching.is_some() && self.knowledge.get().is_some()
    }

    pub(super) fn close(&mut self) {
        if self.watching.take().is_some() {
            self.senses.watching(false);
        }
    }

    pub(super) fn open(&mut self) {
        if self.watching.as_ref().is_some_and(|watching| !watching.ended()) {
            if self.since.is_some_and(|since| since.elapsed() >= STEADY) {
                self.senses.faults().worked(Step::Watching);
            }
            return;
        }
        if self.watching.is_some() {
            self.close();
            self.senses.lost_sight();
            self.senses.faults().failed(Step::Watching, &"the camera stopped. Clank tries again in a minute.");
            self.blind = Some(Instant::now());
        }
        if self.blind.is_some_and(|since| since.elapsed() < TRY_AGAIN) {
            return;
        }
        self.senses.watching(true);
        let (knowledge, people) = (self.knowledge.clone(), self.senses.people.clone());
        let watcher = Watcher::new(knowledge, people, self.senses.clone(), self.finds_talker);
        let watcher = watcher.map(|watcher| watcher.remembering(self.gestures.clone()));
        match watcher.and_then(|watcher| Ok(Watching::start(self.camera.watch()?, watcher))) {
            Ok(watching) => (self.watching, self.since, self.blind) = (Some(watching), Some(Instant::now()), None),
            Err(problem) => {
                self.senses.watching(false);
                self.senses.lost_sight();
                if self.blind.replace(Instant::now()).is_none() {
                    self.senses.faults().failed(Step::Watching, &problem);
                }
            }
        }
    }

    pub(super) fn photo(&mut self, may_watch: impl FnOnce() -> bool) -> Result<RgbImage> {
        let watched = self.watching.is_some();
        self.close();
        let photo = self.camera.photo();
        if watched && may_watch() {
            self.open();
        }
        photo
    }
}

impl Drop for Eyes {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::robot::tests::robot;
    use crate::sight::camera::Frames;
    use crate::sight::talker::tests::pair;
    use crate::state::Phase;
    use std::sync::mpsc::{Sender, channel};

    const LOOK: Duration = Duration::from_millis(200);

    struct Two(Arc<Shared>, Sender<Option<(f32, f32)>>);

    impl Camera for Two {
        fn photo(&mut self) -> Result<RgbImage> {
            Ok(pair(0, [false; 2]))
        }
        fn watch(&mut self) -> Result<Frames> {
            let (shared, looked, (open, pause)) = (self.0.clone(), self.1.clone(), channel::<()>());
            Ok(Box::new((0..).map_while(move |look| {
                let _still_open = &open;
                let _ = pause.recv_timeout(LOOK);
                looked.send(shared.view().toward).ok()?;
                Some(pair(look, [false, true]))
            })))
        }
    }

    struct Dying;

    impl Camera for Dying {
        fn photo(&mut self) -> Result<RgbImage> {
            anyhow::bail!("no camera")
        }
        fn watch(&mut self) -> Result<Frames> {
            Ok(Box::new(std::iter::empty()))
        }
    }

    #[test]
    fn a_camera_that_opens_and_dies_every_minute_is_one_fault() {
        let folder = tempfile::tempdir().unwrap();
        let shared = robot(&folder, "").0.shared;
        let mut eyes = Eyes::new(Box::new(Dying), shared.clone(), folder.path(), false).unwrap();
        let mut told = Vec::new();
        for _ in 0..3 {
            eyes.blind = None;
            eyes.open();
            while !eyes.watching.as_ref().unwrap().ended() {
                std::thread::yield_now();
            }
            eyes.open();
            told.extend(shared.faults.next());
        }
        assert_eq!(told, [Step::Watching]);
    }

    #[test]
    fn a_voice_and_a_moving_mouth_turn_him_only_when_switched_on() {
        for on in [true, false] {
            let folder = tempfile::tempdir().unwrap();
            let shared = robot(&folder, "").0.shared;
            shared.change(|view| view.phase = Phase::Listening);
            shared.meter.set(0.5, true);
            let (looked, toward) = channel();
            let camera = Box::new(Two(shared.clone(), looked));
            let mut eyes = Eyes::new(camera, shared, folder.path(), on).unwrap();
            eyes.open();
            let found = toward.iter().take(10).flatten().next();
            assert_eq!(found.is_some_and(|(left, _)| left < 0.0), on, "{found:?}");
        }
    }
}
