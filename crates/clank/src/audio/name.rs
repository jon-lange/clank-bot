use crate::Plain;
use anyhow::{Context, Result};
use sherpa_onnx::{KeywordSpotter, KeywordSpotterConfig, OnlineStream};
use std::collections::HashMap;

const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/name");
const EAGER: f32 = 3.0;
const SURE: f32 = 0.05;
const WORDS_BEFORE_NAME: usize = 6;
const QUIET_TICKS: usize = 7;

pub struct Spotter {
    spotter: KeywordSpotter,
    stream: OnlineStream,
}

fn longest_first(word: &str, known: &HashMap<&str, u32>) -> Option<String> {
    let (mut rest, mut pieces) = (word, Vec::new());
    while !rest.is_empty() {
        let ends = rest.char_indices().map(|(at, letter)| at + letter.len_utf8());
        let end = ends.rev().find(|end| known.contains_key(&rest[..*end]))?;
        pieces.push(&rest[..end]);
        rest = &rest[end..];
    }
    Some(pieces.join(" "))
}

fn most_common_first(word: &str, known: &HashMap<&str, u32>) -> Option<String> {
    let mut pieces: Vec<String> = word.chars().map(String::from).collect();
    loop {
        let pairs = pieces.windows(2).enumerate();
        let ranked = pairs.filter_map(|(at, pair)| Some((*known.get(pair.concat().as_str())?, at)));
        let Some((_, at)) = ranked.min() else { break };
        let second = pieces.remove(at + 1);
        pieces[at].push_str(&second);
    }
    pieces.iter().all(|piece| known.contains_key(piece.as_str())).then(|| pieces.join(" "))
}

fn spellings(name: &str, tokens: &str) -> Result<Vec<String>> {
    let pairs = tokens.lines().filter_map(|line| line.rsplit_once(' '));
    let known: HashMap<&str, u32> = pairs.filter_map(|(piece, id)| Some((piece, id.parse().ok()?))).collect();
    let phrase = format!("HEY {}", name.to_uppercase());
    let words: Vec<String> = phrase.split_whitespace().map(|word| format!("▁{word}")).collect();
    let ways = [longest_first, most_common_first];
    let spelled = ways.iter().filter_map(|way| words.iter().map(|word| way(word, &known)).collect::<Option<Vec<_>>>());
    let mut found: Vec<String> = spelled.map(|words| words.join(" ")).collect();
    found.dedup();
    if found.is_empty() || words.len() < 2 {
        return Err(Plain::error(format!("I can't listen for \"{name}\". Use a name with only the letters A to Z.")));
    }
    Ok(found)
}

impl Spotter {
    pub fn new(name: &str) -> Result<Self> {
        let file = |name: &str| Some(format!("{FOLDER}/{name}"));
        let ways = spellings(name, &std::fs::read_to_string(format!("{FOLDER}/tokens.txt"))?)?;
        let lines: Vec<String> = ways.iter().map(|way| format!("{way} :{EAGER} #{SURE} @name")).collect();
        let mut config = KeywordSpotterConfig::default();
        config.model_config.transducer.encoder = file("encoder.onnx");
        config.model_config.transducer.decoder = file("decoder.onnx");
        config.model_config.transducer.joiner = file("joiner.onnx");
        config.model_config.tokens = file("tokens.txt");
        config.model_config.num_threads = 1;
        config.keywords_buf = Some(lines.join("\n") + "\n");
        let spotter = KeywordSpotter::create(&config).context("the name listener did not start")?;
        let stream = spotter.create_stream();
        Ok(Self { spotter, stream })
    }

    pub fn hears(&mut self, sound: &[f32], rate: u32) -> bool {
        self.stream.accept_waveform(rate as i32, sound);
        while self.spotter.is_ready(&self.stream) {
            self.spotter.decode(&self.stream);
            if self.spotter.get_result(&self.stream).is_some_and(|found| !found.keyword.is_empty()) {
                self.forget();
                return true;
            }
        }
        false
    }

    pub fn forget(&mut self) {
        self.stream = self.spotter.create_stream();
    }
}

pub fn has_gone_quiet(sound: &[f32], tick: usize, mut hears_voice: impl FnMut(&[f32]) -> bool) -> bool {
    let quiet = |ticks, now: &[f32]| if hears_voice(now) { 0 } else { ticks + 1 };
    sound.chunks_exact(tick.max(1)).fold(0, quiet) >= QUIET_TICKS
}

pub fn without_name<'a>(said: &'a str, name: &str) -> &'a str {
    let mut at = 0;
    for (place, word) in said.split_inclusive(char::is_whitespace).enumerate() {
        at += word.len();
        let bare = word.trim_matches(|letter: char| !letter.is_alphanumeric());
        if ["hey", "hi", "hay"].iter().any(|hello| bare.eq_ignore_ascii_case(hello)) {
            let rest = said[at..].split_inclusive(char::is_whitespace);
            let name_length = rest.take(name.split_whitespace().count()).map(str::len).sum::<usize>();
            return said[at + name_length..].trim();
        }
        if place > WORDS_BEFORE_NAME {
            break;
        }
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKENS: &str = include_str!("../../assets/name/tokens.txt");

    #[test]
    fn any_plain_name_can_be_listened_for() {
        assert_eq!(spellings("Clank", TOKENS).unwrap(), ["▁HE Y ▁C LA N K", "▁HE Y ▁C L AN K"]);
        for name in ["Juno", "Pip", "Sir Reginald", "Zyx"] {
            assert!(!spellings(name, TOKENS).unwrap().is_empty());
        }
        for name in ["", "R2D2", "名前"] {
            assert!(spellings(name, TOKENS).unwrap_err().to_string().contains("letters A to Z"));
        }
    }

    #[test]
    fn the_room_is_quiet_only_when_nobody_spoke_for_a_moment() {
        let tick = |level: f32| vec![level; 4800];
        let quiet = |ticks: &[f32]| {
            let sound: Vec<f32> = ticks.iter().flat_map(|level| tick(*level)).collect();
            has_gone_quiet(&sound, 4800, |sound| sound.iter().any(|sample| *sample > 0.05))
        };
        assert!(!quiet(&[]) && !quiet(&[0.0; 5]), "he had not listened long enough to know");
        assert!(!quiet(&[[0.0; 10].as_slice(), &[0.1; 2]].concat()), "somebody was speaking");
        assert!(!quiet(&[[0.0; 5].as_slice(), &[0.1; 2], &[0.0; 4]].concat()), "somebody took a short breath");
        assert!(quiet(&[[0.1; 5].as_slice(), &[0.0; 8]].concat()));
    }

    #[test]
    fn the_name_is_taken_off_what_was_said() {
        for (said, left) in [
            ("Hey Clank, what's the time?", "what's the time?"),
            ("Hey, Clang. Look at this.", "Look at this."),
            ("Hey Clank.", ""),
            ("What's the time?", "What's the time?"),
            ("so the bank is. Hey Clank, stop.", "stop."),
            ("I once met a very tall man who said hey you there", "I once met a very tall man who said hey you there"),
            ("", ""),
        ] {
            assert_eq!(without_name(said, "Clank"), left);
        }
        assert_eq!(without_name("Hey Sir Reginald, tea please", "Sir Reginald"), "tea please");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn he_hears_his_own_name_and_no_other() {
        let folder = tempfile::tempdir().unwrap();
        let heard = |name: &str, words: &str| {
            let path = folder.path().join("said.wav");
            let mut say = std::process::Command::new("say");
            let done = say.args(["-v", "Samantha", "--data-format=LEI16@16000", "-o"]).arg(&path).arg(words).status();
            assert!(done.unwrap().success());
            let mut file = hound::WavReader::open(path).unwrap();
            let mut sound: Vec<f32> = file.samples::<i16>().map(|s| f32::from(s.unwrap()) / 32768.0).collect();
            sound.extend([0.0; 8000]);
            let mut spotter = Spotter::new(name).unwrap();
            sound.chunks(1600).filter(|block| spotter.hears(block, 16000)).count()
        };
        assert_eq!(heard("Clank", "Hey Clank, what's the weather like today?"), 1);
        assert_eq!(heard("Marvin", "Hey Marvin, what's the weather like today?"), 1);
        for others in ["Hey Frank, the bank is closed. I drew a blank.", "Hey Siri. Hey Google. Hey Juno, come here."] {
            assert_eq!(heard("Clank", others), 0, "{others}");
        }
    }
}
