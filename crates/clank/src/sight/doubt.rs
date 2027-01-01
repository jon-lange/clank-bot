use std::time::{Duration, Instant};

const SURE_IN_COMPANY: Duration = Duration::from_millis(400);
const SURE_ALONE: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct Doubt(Option<Instant>);

impl Doubt {
    pub fn is_sure(&mut self, unknown: usize, faces: usize, now: Instant) -> bool {
        if unknown == 0 {
            self.0 = None;
            return false;
        }
        let since = *self.0.get_or_insert(now);
        now.duration_since(since) >= if faces > 1 { SURE_IN_COMPANY } else { SURE_ALONE }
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
        assert!(!look(0, 2, 1200) && !look(1, 1, 1800));
        assert!(!look(1, 1, 3600) && look(1, 1, 4900), "somebody else in his place is never noticed");
    }
}
