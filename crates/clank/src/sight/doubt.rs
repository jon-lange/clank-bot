use std::time::{Duration, Instant};

const SURE_IN_COMPANY: Duration = Duration::from_millis(400);
const SURE_ALONE: Duration = Duration::from_secs(3);

const LINGERS: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct Doubt {
    began: Option<Instant>,
    seen: Option<Instant>,
}

impl Doubt {
    pub fn lingers(&self, now: Instant) -> bool {
        self.seen.is_some_and(|seen| now.duration_since(seen) < LINGERS)
    }

    pub fn looks_away(&mut self) {
        self.began = None;
    }

    pub fn is_sure(&mut self, unknown: usize, faces: usize, now: Instant) -> bool {
        if unknown == 0 {
            self.looks_away();
            return self.lingers(now);
        }
        let since = *self.began.get_or_insert(now);
        if now.duration_since(since) >= if faces > 1 { SURE_IN_COMPANY } else { SURE_ALONE } {
            self.seen = Some(now);
        }
        self.lingers(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stranger_beside_someone_he_knows_is_noticed_at_once_and_a_turned_head_is_not_one() {
        let (now, mut doubt) = (Instant::now(), Doubt::default());
        let mut look = |unknown, faces, millis| doubt.is_sure(unknown, faces, now + Duration::from_millis(millis));
        assert!(!look(1, 2, 0) && look(1, 2, 600), "one bad look is enough, or two are not");
        assert!(!look(0, 2, 5000) && !look(1, 1, 5600));
        assert!(!look(1, 1, 7400) && look(1, 1, 8700), "somebody else in his place is never noticed");
    }

    #[test]
    fn a_stranger_whose_face_is_lost_for_a_moment_is_still_there() {
        let (now, mut doubt) = (Instant::now(), Doubt::default());
        let at = |millis| now + Duration::from_millis(millis);
        assert!(!doubt.is_sure(1, 2, at(0)) && doubt.is_sure(1, 2, at(600)));
        assert!(doubt.lingers(at(800)) && doubt.is_sure(0, 2, at(1200)), "one look without them was enough");
        assert!(!doubt.lingers(at(4000)) && !doubt.is_sure(0, 2, at(4100)), "he never believes that they left");
    }
}
