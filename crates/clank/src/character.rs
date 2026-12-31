use crate::Plain;
use crate::config::Config;
use anyhow::Result;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Character {
    pub name: String,
    pub voice: String,
    pub color: [u8; 3],
    pub humor: u8,
    pub honesty: u8,
    pub hello: Vec<String>,
    pub morning: Vec<String>,
    pub poked: Vec<String>,
    pub mad: Vec<String>,
    pub words: String,
}

const HELLO: &str = "There you are. | You're back. | Finally, company.";
const MORNING: &str = "Good morning.";
const POKED: &str = "Quit poking me. | That's my face. | I felt that.";
const MAD: &str = "Stop poking me! | Enough with the finger! | Hands off my face!";

fn color(value: &str) -> Option<[u8; 3]> {
    let digits = value.strip_prefix('#').filter(|digits| digits.len() == 6)?;
    let [_, red, green, blue] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    Some([red, green, blue])
}

impl Character {
    pub fn load(config: &Config) -> Result<Self> {
        let file = format!("characters/{}.md", config.character);
        let text = std::fs::read_to_string(config.home.join(&file));
        let text = text.map_err(|_| Plain::error(format!("There is no {file}. Check CLANK_CHARACTER in .env.")))?;
        let mut character = Self::read(&text).map_err(|problem| problem.context(file))?;
        if let Some(voice) = &config.voice {
            character.voice.clone_from(voice);
        }
        Ok(character)
    }

    pub fn read(text: &str) -> Result<Self> {
        let text = text.replace("\r\n", "\n");
        let (top, words) = text.split_once("\n\n").unwrap_or((&text, ""));
        let optional = |wanted: &str| {
            let mut pairs = top.lines().filter_map(|line| line.split_once(':'));
            let value = pairs.find(|(name, _)| name.trim() == wanted).map(|(_, value)| value.trim());
            value.filter(|value| !value.is_empty())
        };
        let find = |wanted: &str| {
            optional(wanted).ok_or_else(|| Plain::error(format!("The first lines need \"{wanted}: \" and a value.")))
        };
        let dial = |wanted: &str, usual: u8| {
            let value = optional(wanted).map_or(Some(usual), |value| value.parse().ok().filter(|value| *value <= 100));
            value.ok_or_else(|| Plain::error(format!("The {wanted} must be a number from 0 to 100.")))
        };
        let lines = |wanted: &str, usual: &str| {
            optional(wanted).unwrap_or(usual).split('|').map(|line| line.trim().to_owned()).collect()
        };
        let shade = color(find("color")?).ok_or_else(|| Plain::error("The color must look like #e27048."))?;
        if words.trim().is_empty() {
            return Err(Plain::error("Leave an empty line after the first lines, then describe the character."));
        }
        Ok(Self {
            name: find("name")?.into(),
            voice: find("voice")?.into(),
            color: shade,
            humor: dial("humor", 75)?,
            honesty: dial("honesty", 90)?,
            hello: lines("hello", HELLO),
            morning: lines("morning", MORNING),
            poked: lines("poked", POKED),
            mad: lines("mad", MAD),
            words: words.trim().into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{HOME, Settings};
    use std::path::Path;

    #[test]
    fn every_character_in_the_folder_is_ready_to_use() {
        let files = std::fs::read_dir(Path::new(HOME).join("characters")).unwrap();
        let names: Vec<_> = files.map(|file| file.unwrap().path().file_stem().unwrap().to_owned()).collect();
        assert!(names.len() >= 3);
        for name in names {
            let chosen = Settings::parse(&format!("CLANK_CHARACTER={}", name.to_str().unwrap()));
            let character = Character::load(&Config::from_settings(Path::new(HOME), &chosen)).unwrap();
            assert!(character.words.contains(&format!("You are {}", character.name)));
            for lines in [&character.poked, &character.mad] {
                assert!(lines.len() >= 3, "{} repeats himself when poked", character.name);
                assert!(
                    lines.iter().all(|line| !line.is_empty() && !line.contains('?')),
                    "a poke is no talk: {lines:?}"
                );
            }
        }
    }

    #[test]
    fn a_voice_in_the_settings_wins_and_a_wrong_name_is_explained() {
        let load = |text: &str| Character::load(&Config::from_settings(Path::new(HOME), &Settings::parse(text)));
        assert_eq!(load("").unwrap().name, "Clank");
        assert_eq!(load("CLANK_VOICE=rex").unwrap().voice, "rex");
        assert!(load("CLANK_CHARACTER=nobody").unwrap_err().to_string().contains("CLANK_CHARACTER"));
    }

    #[test]
    fn mistakes_in_a_character_say_what_to_fix() {
        let good = "name: Bo\r\nvoice: rex\r\ncolor: #102030\r\n\r\nYou are Bo.\r\n";
        assert_eq!(Character::read(good).unwrap().color, [16, 32, 48]);
        for (from, to, help) in [
            ("name: Bo", "", "name"),
            ("#102030", "blue", "#e27048"),
            ("You are Bo.", "", "empty line"),
            ("voice: rex", "voice: rex\r\nhumor: 120", "0 to 100"),
        ] {
            let problem = Character::read(&good.replace(from, to)).unwrap_err().to_string();
            assert!(problem.contains(help), "{problem}");
        }
    }
}
