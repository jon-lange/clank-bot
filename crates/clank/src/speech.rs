pub const SOUNDS: [&str; 6] = ["pause", "laugh", "chuckle", "sigh", "tsk", "exhale"];
const SHORTEST_SENTENCE: usize = 4;
const STYLES: [&str; 2] = ["whisper", "emphasis"];

#[derive(Debug, PartialEq, Eq)]
pub enum Piece<'a> {
    Words(&'a str),
    Tag { name: String, value: &'a str },
    Style { name: String, closing: bool },
}

fn tag(inside: &str) -> Option<Piece<'_>> {
    let (name, value) = inside.split_once(':').unwrap_or((inside, ""));
    let name = name.trim();
    let plain = |letter: char| letter.is_ascii_alphabetic() || name.contains('-') && letter.is_ascii_alphanumeric();
    let named = name.starts_with(|letter: char| letter.is_ascii_alphabetic());
    let named = named && name.chars().all(|letter| plain(letter) || letter == '-');
    named.then(|| Piece::Tag { name: name.to_lowercase(), value: value.trim() })
}

fn style(inside: &str) -> Option<Piece<'_>> {
    let name = inside.trim_start_matches('/').trim();
    let named = !name.is_empty() && name.chars().all(|letter| letter.is_ascii_alphabetic() || letter == '-');
    named.then(|| Piece::Style { name: name.to_lowercase(), closing: inside.starts_with('/') })
}

pub fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut found = Vec::new();
    let (mut words, mut at) = (0, 0);
    while let Some(open) = text[at..].find(['[', '<']).map(|offset| at + offset) {
        let (close, read): (char, fn(&str) -> Option<Piece<'_>>) =
            if text[open..].starts_with('[') { (']', tag) } else { ('>', style) };
        let end = text[open..].find(close).map(|offset| open + offset);
        at = open + 1;
        if let Some((end, piece)) = end.and_then(|end| Some((end, read(&text[open + 1..end])?))) {
            found.extend([Piece::Words(&text[words..open]), piece]);
            (words, at) = (end + 1, end + 1);
        }
    }
    found.push(Piece::Words(&text[words..]));
    found
}

pub fn quoted(words: &str) -> String {
    let harmless = |letter: char| match letter {
        '[' | '<' => '(',
        ']' | '>' => ')',
        '"' => '\'',
        letter if letter.is_whitespace() || letter.is_control() => ' ',
        letter => letter,
    };
    format!("\"{}\"", words.chars().map(harmless).collect::<String>())
}

pub fn bare(word: &str) -> String {
    word.chars().filter(|letter| letter.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn tidy(text: &str) -> String {
    let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    for mark in [".", ",", "!", "?"] {
        text = text.replace(&format!(" {mark}"), mark);
    }
    text
}

pub fn speakable(text: &str) -> String {
    let kept = pieces(text).into_iter().map(|piece| match piece {
        Piece::Words(words) => words.into(),
        Piece::Tag { name, .. } if SOUNDS.contains(&name.as_str()) => format!("[{name}]"),
        Piece::Style { name, closing } if STYLES.contains(&name.as_str()) => {
            format!("<{}{name}>", if closing { "/" } else { "" })
        }
        _ => String::new(),
    });
    tidy(&kept.collect::<String>())
}

pub fn open_styles(text: &str) -> String {
    let mut open: Vec<String> = Vec::new();
    for piece in pieces(text) {
        let Piece::Style { name, closing } = piece else { continue };
        if closing && open.last() == Some(&format!("<{name}>")) {
            open.pop();
        } else {
            open.push(format!("<{}{name}>", if closing { "/" } else { "" }));
        }
    }
    open.concat()
}

pub fn first_sentence(raw: &str) -> Option<&str> {
    let ends = raw.char_indices().filter(|(_, letter)| matches!(letter, '.' | '!' | '?')).map(|(at, _)| at + 1);
    let mut whole = ends.map(|end| raw.split_at(end)).filter(|(said, rest)| {
        let open = |opening, closing| said.matches(opening).count() != said.matches(closing).count();
        let styles = pieces(said).into_iter().filter_map(|piece| match piece {
            Piece::Style { closing, .. } => Some(if closing { -1 } else { 1 }),
            _ => None,
        });
        rest.starts_with([' ', '\n', '[']) && !open('[', ']') && !open('<', '>') && styles.sum::<i32>() == 0
    });
    whole.find(|(said, _)| bare(&plain(said)).chars().count() >= SHORTEST_SENTENCE).map(|(said, _)| said)
}

pub fn plain(text: &str) -> String {
    let words = pieces(text).into_iter().filter_map(|piece| match piece {
        Piece::Words(words) => Some(words),
        _ => None,
    });
    tidy(&words.collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_are_spoken_but_not_shown() {
        let raw = "[offended] [Sigh] A HomePod. <whisper>How sad.</whisper> <script>x</script> [bot: a | b]";
        assert_eq!(speakable(raw), "[sigh] A HomePod. <whisper>How sad.</whisper> x");
        assert_eq!(plain(raw), "A HomePod. How sad. x");
    }

    #[test]
    fn only_a_style_that_goes_on_after_the_words_is_left() {
        for (words, left) in
            [("Hi <whisper>you</whisper>.", ""), ("Hi <whisper>you.", "<whisper>"), ("Bye.</whisper>", "</whisper>")]
        {
            assert_eq!(open_styles(words), left);
        }
    }

    #[test]
    fn ordinary_brackets_survive() {
        for words in ["3 < 5 and 7 > 6", "an [unfinished thought", "list[0] é <", "a < b"] {
            assert_eq!(plain(words), words);
        }
    }

    #[test]
    fn the_first_sentence_is_found_as_soon_as_it_is_whole() {
        for (raw, first) in [
            ("[smug] Lima. Everyone", Some("[smug] Lima.")),
            ("[smug] Lima.", None),
            ("[smug] Dr. Who? Obviously", Some("[smug] Dr. Who?")),
            ("It is 3.5 meters", None),
            ("[sad] <whisper>How sad. Really.</whisper> Bye.", None),
            ("[happy] Sure.[timer: 10m | tea", Some("[happy] Sure.")),
            ("[bot: inbox | check mail. Then", None),
            ("[look]", None),
        ] {
            assert_eq!(first_sentence(raw), first, "{raw}");
        }
    }

    proptest::proptest! {
        #[test]
        fn no_tag_from_an_ai_is_ever_shown(before in "[a-z <>\\[\\]é]{0,20}", name in "[a-z]{1,9}", value in "[a-z |:]{0,20}") {
            let shown = plain(&format!("{before} [{name}: {value}]"));
            assert!(!shown.contains(&format!("[{name}:")), "{shown}");
            assert_eq!(plain(&shown.replace(['[', ']', '<', '>'], "")), tidy(&shown.replace(['[', ']', '<', '>'], "")));
        }

        #[test]
        fn any_words_at_all_can_be_read(raw in ".{0,200}") {
            let _ = (plain(&raw), speakable(&raw));
            if let Some(first) = first_sentence(&raw) {
                assert!(speakable(&raw).starts_with(&speakable(first)), "{raw}");
            }
        }
    }
}
