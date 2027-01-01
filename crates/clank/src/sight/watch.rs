use crate::faults::Step;
use crate::lock;
use crate::sight::camera::Frames;
use crate::sight::doubt::Doubt;
use crate::sight::faces::{Face, Faces, direction};
use crate::sight::hands::{Gesture, Gestures, Hand, Hands};
use crate::sight::lookout::{Motion, News};
use crate::sight::net::Point;
use crate::sight::people::{Met, People, Recognizer};
use crate::sight::prints::Prints;
use crate::sight::talker::Talker;
use crate::sight::things::{Thing, Things};
use anyhow::Result;
use image::RgbImage;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const CALM: Duration = Duration::from_millis(600);
const QUICK: Duration = Duration::from_millis(200);
const WHO_EVERY: Duration = Duration::from_secs(4);
const WHO_IS_NEW_EVERY: Duration = Duration::from_secs(1);
const WHO_AT_FIRST: Duration = Duration::from_millis(400);
const EVERYONE_EVERY: Duration = Duration::from_millis(500);
const THINGS_EVERY: Duration = Duration::from_secs(20);
const PRINT_EVERY: Duration = Duration::from_secs(20);

pub struct Knowledge {
    pub recognizer: Recognizer,
    pub hands: Hands,
    pub things: Things,
}

impl Knowledge {
    pub fn load(folder: &Path) -> Result<Self> {
        Ok(Self { recognizer: Recognizer::load(folder)?, hands: Hands::load(folder)?, things: Things::load(folder)? })
    }
}

pub enum Sight {
    Face(Option<Point>),
    Talker(Option<Point>),
    Who(Option<String>),
    Stranger(bool),
    Met(Met),
    Hand(Hand),
    Gesture(Gesture),
    Things(Vec<Thing>, (u32, u32)),
    News(News),
}

pub trait Witness: Send + Sync + 'static {
    fn saw(&self, sight: Sight);
    fn talking(&self) -> bool;
    fn hears_a_voice(&self) -> bool;
    fn called_by_name(&self) -> bool;
    fn facing(&self) -> f32;
    fn watches_a_print(&self) -> bool;
    fn checks_everyone(&self) -> bool {
        false
    }
}

#[derive(Default)]
struct Rhythm {
    face: Option<Instant>,
    mouths: Option<Instant>,
    who: Option<Instant>,
    everyone: Option<Instant>,
    things: Option<Instant>,
    print: Option<Instant>,
}

fn time_for(last: &mut Option<Instant>, every: Duration, now: Instant) -> bool {
    let due = last.is_none_or(|last| now.duration_since(last) >= every);
    if due {
        *last = Some(now);
    }
    due
}

pub struct Watcher {
    faces: Faces,
    knowledge: Arc<OnceLock<Knowledge>>,
    people: Arc<Mutex<People>>,
    witness: Arc<dyn Witness>,
    rhythm: Rhythm,
    nearest: Option<Face>,
    gestures: Arc<Mutex<Gestures>>,
    motion: Motion,
    prints: Option<Prints>,
    named: Option<Option<String>>,
    sure: bool,
    doubt: Doubt,
    talker: Option<Talker>,
}

impl Watcher {
    pub fn new(
        knowledge: Arc<OnceLock<Knowledge>>,
        people: Arc<Mutex<People>>,
        witness: Arc<dyn Witness>,
        finds_talker: bool,
    ) -> Result<Self> {
        Ok(Self {
            faces: Faces::new()?,
            knowledge,
            people,
            witness,
            rhythm: Rhythm::default(),
            nearest: None,
            gestures: Arc::default(),
            motion: Motion::default(),
            prints: None,
            named: None,
            sure: false,
            doubt: Doubt::default(),
            talker: finds_talker.then(Talker::default),
        })
    }

    pub fn remembering(self, gestures: Arc<Mutex<Gestures>>) -> Self {
        Self { gestures, ..self }
    }

    pub fn look(&mut self, picture: &RgbImage, now: Instant) -> Result<()> {
        let pace = if self.witness.talking() || lock(&self.people).is_meeting() { QUICK } else { CALM };
        if time_for(&mut self.rhythm.face, pace, now) {
            self.rhythm.mouths = Some(now);
            let faces = self.faces.find(picture)?;
            self.nearest = faces.first().copied();
            let place = |face: Face| direction(face.frame.middle(), picture.dimensions());
            let talker = self.find_talker(picture, &faces, now).map(place);
            self.witness.saw(Sight::Talker(talker));
            self.witness.saw(Sight::Face(talker.or(self.nearest.map(place))));
            if let Some(news) = self.motion.look(picture, self.witness.facing(), now) {
                self.witness.saw(Sight::News(news));
            }
            let knowledge = self.knowledge.clone();
            if let Some(known) = knowledge.get() {
                self.recognize(known, picture, faces.len() == 1, now)?;
                self.look_for_strangers(known, picture, &faces, now)?;
            }
        }
        self.compare_mouths_between_talks(picture, now)?;
        let knowledge = self.knowledge.clone();
        self.check_the_print(picture, now)?;
        let Some(known) = knowledge.get() else { return Ok(()) };
        if let Some(face) = self.nearest {
            let hand = known.hands.find(picture, &face.frame)?;
            if let Some(hand) = hand {
                self.witness.saw(Sight::Hand(hand));
            }
            if let Some(gesture) = lock(&self.gestures).look(hand, now) {
                self.witness.saw(Sight::Gesture(gesture));
            }
        }
        if !self.witness.talking() && time_for(&mut self.rhythm.things, THINGS_EVERY, now) {
            self.witness.saw(Sight::Things(known.things.find(picture)?, picture.dimensions()));
        }
        Ok(())
    }

    fn find_talker(&mut self, picture: &RgbImage, faces: &[Face], now: Instant) -> Option<Face> {
        let talker = self.talker.as_mut()?;
        if !self.witness.talking() {
            talker.wait(picture, faces, now);
            return None;
        }
        talker.begin(self.witness.called_by_name(), now);
        talker.look(picture, faces, self.witness.hears_a_voice(), now)
    }

    fn compare_mouths_between_talks(&mut self, picture: &RgbImage, now: Instant) -> Result<()> {
        if let Some(talker) = self.talker.as_mut().filter(|talker| talker.sees_several())
            && !self.witness.talking()
            && time_for(&mut self.rhythm.mouths, QUICK, now)
        {
            talker.wait(picture, &self.faces.find(picture)?, now);
        }
        Ok(())
    }

    fn check_the_print(&mut self, picture: &RgbImage, now: Instant) -> Result<()> {
        if !self.witness.watches_a_print() {
            self.prints = None;
            return Ok(());
        }
        if self.witness.talking() || !time_for(&mut self.rhythm.print, PRINT_EVERY, now) {
            return Ok(());
        }
        let prints = match self.prints.take() {
            Some(prints) => prints,
            None => Prints::new()?,
        };
        let failed = self.prints.insert(prints).failed(picture)?;
        self.witness.saw(Sight::News(News::Print { failed }));
        Ok(())
    }

    fn look_for_strangers(
        &mut self,
        known: &Knowledge,
        picture: &RgbImage,
        faces: &[Face],
        now: Instant,
    ) -> Result<()> {
        let knows_nobody = {
            let people = lock(&self.people);
            people.is_meeting() || people.names().is_empty()
        };
        if knows_nobody {
            self.doubt = Doubt::default();
        }
        let in_company = self.witness.talking() && faces.len() > 1;
        if knows_nobody || !self.witness.checks_everyone() && !in_company {
            self.doubt.looks_away();
            self.witness.saw(Sight::Stranger(self.doubt.lingers(now)));
            return Ok(());
        }
        if !time_for(&mut self.rhythm.everyone, EVERYONE_EVERY, now) {
            return Ok(());
        }
        let mut unknown = 0;
        for face in faces {
            let look = known.recognizer.look(picture, face)?;
            let people = lock(&self.people);
            unknown += usize::from(look.as_ref().and_then(|look| people.who(look)).is_none());
        }
        self.witness.saw(Sight::Stranger(self.doubt.is_sure(unknown, faces.len(), now)));
        Ok(())
    }

    fn recognize(&mut self, known: &Knowledge, picture: &RgbImage, alone: bool, now: Instant) -> Result<()> {
        if lock(&self.people).is_meeting() {
            let face = self.nearest.filter(|_| alone);
            let look = face.map(|face| known.recognizer.look(picture, &face)).transpose()?.flatten();
            let met = lock(&self.people).study(look, now)?;
            if let Some(met) = met {
                self.witness.saw(Sight::Met(met));
                self.named = None;
            }
            return Ok(());
        }
        let Some(face) = self.nearest else {
            self.named = None;
            return Ok(());
        };
        let every = match &self.named {
            Some(Some(_)) if self.sure => WHO_EVERY,
            Some(None) if self.sure => WHO_IS_NEW_EVERY,
            _ => WHO_AT_FIRST,
        };
        if lock(&self.people).names().is_empty() || !time_for(&mut self.rhythm.who, every, now) {
            return Ok(());
        }
        let Some(look) = known.recognizer.look(picture, &face)? else { return Ok(()) };
        let name = lock(&self.people).who(&look).map(str::to_owned);
        self.sure = self.named.replace(name.clone()).is_some_and(|before| before == name);
        if self.sure {
            self.witness.saw(Sight::Who(name));
        }
        Ok(())
    }
}

pub struct Watching {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Watching {
    pub fn start(frames: Frames, mut watcher: Watcher) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        let thread = std::thread::spawn(move || {
            for frame in frames {
                if done.load(Ordering::Relaxed) {
                    break;
                }
                if let Err(problem) = watcher.look(&frame, Instant::now()) {
                    eprintln!("{}: Clank can't make sense of what he sees: {problem:#}", Step::Watching);
                    break;
                }
            }
        });
        Self { stop, thread: Some(thread) }
    }

    pub fn ended(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

impl Drop for Watching {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if self.thread.take().is_some_and(|thread| thread.join().is_err()) {
            eprintln!("{} stopped unexpectedly", Step::Watching);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sight::faces::tests::scene;
    use crate::sight::talker::tests::pair;
    use std::sync::mpsc::{Sender, channel};

    struct Printing(Mutex<Vec<bool>>, AtomicBool);

    impl Witness for Printing {
        fn saw(&self, sight: Sight) {
            if let Sight::News(News::Print { failed }) = sight {
                lock(&self.0).push(failed);
            }
        }
        fn talking(&self) -> bool {
            false
        }
        fn hears_a_voice(&self) -> bool {
            false
        }
        fn called_by_name(&self) -> bool {
            false
        }
        fn facing(&self) -> f32 {
            0.0
        }
        fn watches_a_print(&self) -> bool {
            self.1.load(Ordering::Relaxed)
        }
    }

    #[test]
    fn he_judges_a_print_only_while_asked_and_not_all_the_time() {
        let folder = tempfile::tempdir().unwrap();
        let people = People::open(folder.path().join("people.json")).unwrap();
        let printer = Arc::new(Printing(Mutex::default(), AtomicBool::new(false)));
        let mut watcher = Watcher::new(Arc::default(), Arc::new(Mutex::new(people)), printer.clone(), false).unwrap();
        let picture = image::load_from_memory(include_bytes!("../../tests/pictures/failed.jpg")).unwrap().to_rgb8();
        let start = Instant::now();
        let mut look = |second| watcher.look(&picture, start + Duration::from_secs(second)).unwrap();
        look(0);
        assert!(lock(&printer.0).is_empty(), "nobody asked");
        printer.1.store(true, Ordering::Relaxed);
        [30, 31, 60].into_iter().for_each(&mut look);
        assert_eq!(*lock(&printer.0), [true, true]);
    }

    struct Note(Mutex<Sender<bool>>);

    impl Witness for Note {
        fn saw(&self, sight: Sight) {
            if let Sight::Face(place) = sight {
                let _ = lock(&self.0).send(place.is_some());
            }
        }
        fn talking(&self) -> bool {
            false
        }
        fn hears_a_voice(&self) -> bool {
            false
        }
        fn called_by_name(&self) -> bool {
            false
        }
        fn facing(&self) -> f32 {
            0.0
        }
        fn watches_a_print(&self) -> bool {
            false
        }
    }

    fn watcher(folder: &tempfile::TempDir, note: Sender<bool>) -> Watcher {
        let people = People::open(folder.path().join("people.json")).unwrap();
        Watcher::new(Arc::default(), Arc::new(Mutex::new(people)), Arc::new(Note(Mutex::new(note))), false).unwrap()
    }

    #[test]
    fn a_camera_that_stops_is_noticed() {
        let folder = tempfile::tempdir().unwrap();
        let (sender, seen) = channel();
        let watching = Watching::start(Box::new(std::iter::once(RgbImage::new(64, 48))), watcher(&folder, sender));
        assert_eq!(seen.iter().collect::<Vec<_>>(), [false]);
        while !watching.ended() {
            std::thread::yield_now();
        }
    }

    #[test]
    fn watching_ends_with_the_watcher_and_frees_the_camera() {
        let folder = tempfile::tempdir().unwrap();
        let (sender, seen) = channel();
        let (alive, camera) = channel::<()>();
        let endless = std::iter::repeat_with(move || {
            let _still_open = &alive;
            scene(240, 100)
        });
        let watching = Watching::start(Box::new(endless), watcher(&folder, sender));
        assert!(seen.recv_timeout(Duration::from_secs(20)).unwrap());
        drop(watching);
        assert!(camera.recv().is_err(), "the camera was left on");
    }

    struct Talk {
        seen: Mutex<Vec<(Option<Point>, Option<Point>)>>,
        over: AtomicBool,
    }

    impl Witness for Talk {
        fn saw(&self, sight: Sight) {
            match sight {
                Sight::Talker(talker) => lock(&self.seen).push((talker, None)),
                Sight::Face(place) => lock(&self.seen).last_mut().unwrap().1 = place,
                _ => {}
            }
        }
        fn talking(&self) -> bool {
            !self.over.load(Ordering::Relaxed)
        }
        fn hears_a_voice(&self) -> bool {
            true
        }
        fn called_by_name(&self) -> bool {
            true
        }
        fn facing(&self) -> f32 {
            0.0
        }
        fn watches_a_print(&self) -> bool {
            false
        }
    }

    #[test]
    fn he_turns_to_the_talker_only_during_a_talk_and_only_when_switched_on() {
        for on in [true, false] {
            let folder = tempfile::tempdir().unwrap();
            let people = People::open(folder.path().join("people.json")).unwrap();
            let talk = Arc::new(Talk { seen: Mutex::default(), over: AtomicBool::new(false) });
            let people = Arc::new(Mutex::new(people));
            let mut watcher = Watcher::new(Arc::default(), people, talk.clone(), on).unwrap();
            let start = Instant::now();
            let mut look = |look: usize| watcher.look(&pair(look, [false, true]), start + QUICK * look as u32).unwrap();
            (0..10).for_each(&mut look);
            let (talker, place) = *lock(&talk.seen).last().unwrap();
            assert_eq!(talker.is_some_and(|(left, _)| left < 0.0), on);
            assert!(place.is_some() && (!on || place == talker));
            talk.over.store(true, Ordering::Relaxed);
            look(20);
            assert_eq!(lock(&talk.seen).last().unwrap().0, None);
        }
    }

    #[test]
    fn his_name_turns_him_at_once_to_the_one_whose_mouth_just_moved() {
        for on in [true, false] {
            let folder = tempfile::tempdir().unwrap();
            let people = Arc::new(Mutex::new(People::open(folder.path().join("people.json")).unwrap()));
            let talk = Arc::new(Talk { seen: Mutex::default(), over: AtomicBool::new(true) });
            let mut watcher = Watcher::new(Arc::default(), people, talk.clone(), on).unwrap();
            let start = Instant::now();
            let mut look = |tenth: usize, talks: [bool; 2]| {
                watcher.look(&pair(tenth / 2, talks), start + Duration::from_millis(100 * tenth as u64)).unwrap();
            };
            (0..14).for_each(|tenth| look(tenth, [false; 2]));
            (14..24).for_each(|tenth| look(tenth, [false, true]));
            assert!(lock(&talk.seen).iter().all(|(talker, _)| talker.is_none()), "he turned before his name");
            assert_eq!(lock(&talk.seen).len(), 4, "the rest of his watching sped up too");
            talk.over.store(false, Ordering::Relaxed);
            (24..28).for_each(|tenth| look(tenth, [false; 2]));
            let (talker, _) = lock(&talk.seen)[4];
            assert_eq!(talker.is_some_and(|(left, _)| left < 0.0), on);
        }
    }
}
