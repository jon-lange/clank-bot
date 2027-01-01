const WORD: &[u8] = b"update";

#[derive(Default)]
pub struct Listener {
    matched: Option<usize>,
    begun: bool,
}

impl Listener {
    pub fn hears_update(&mut self, bytes: &[u8]) -> bool {
        bytes.iter().any(|byte| self.hears(*byte))
    }

    fn hears(&mut self, byte: u8) -> bool {
        let matched = if self.begun { self.matched } else { Some(0) };
        let ended = matches!(byte, b'\r' | b'\n');
        self.begun = !ended;
        self.matched = matched.filter(|at| WORD.get(*at) == Some(&byte)).map(|at| at + 1);
        ended && matched == Some(WORD.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_whole_word_on_its_own_line_counts() {
        for (words, expected) in [
            ("update\n", true),
            ("update\r\n", true),
            ("hello\nupdate\n", true),
            ("update", false),
            ("no update\n", false),
            ("updates\n", false),
            ("xupdate\nupdat\n", false),
            ("clank-sound: ready\r\n", false),
        ] {
            assert_eq!(Listener::default().hears_update(words.as_bytes()), expected, "{words:?}");
        }
    }

    #[test]
    fn the_word_may_arrive_in_pieces() {
        let mut listener = Listener::default();
        assert!(!listener.hears_update(b"upd"));
        assert!(listener.hears_update(b"ate\n"));
    }
}
