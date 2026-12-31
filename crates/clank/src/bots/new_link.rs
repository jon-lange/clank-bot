use crate::config::{BotLink, CODER, Key};
use crate::{Plain, store};
use anyhow::Result;
use std::path::Path;

pub struct NewLink(BotLink);

impl NewLink {
    pub fn check_name(name: &str) -> Result<()> {
        let simple = |letter: char| letter.is_ascii_alphanumeric() || letter == ' ';
        if name.is_empty() || name.trim() != name || !name.chars().all(simple) || name.eq_ignore_ascii_case("webhook") {
            return Err(Plain::error("Use only letters, numbers and spaces in a Bot's name."));
        }
        if name.eq_ignore_ascii_case(CODER) {
            return Err(Plain::error("The name coder is kept for your coding agent. Choose another."));
        }
        Ok(())
    }

    pub fn read(name: &str, url: &str, key: &str) -> Result<Self> {
        Self::check_name(name)?;
        let key = key.trim_start_matches("Authorization:").trim().trim_start_matches("Bearer ").trim();
        let one_word =
            |words: &str| !words.is_empty() && !words.contains(|c: char| c.is_whitespace() || "\"'".contains(c));
        if !is_safe(url) || !one_word(url) {
            return Err(Plain::error("That isn't the routine's web address. It starts with https://"));
        }
        if !one_word(key) || key.starts_with("https://") {
            return Err(Plain::error("That isn't the routine's key."));
        }
        Ok(Self(BotLink { name: name.into(), url: url.into(), key: Key::new(key), owner: None }))
    }

    pub fn save(&self, settings: &Path) -> Result<()> {
        let before = match std::fs::read_to_string(settings) {
            Err(problem) if problem.kind() == std::io::ErrorKind::NotFound => String::new(),
            other => other?,
        };
        let name = self.0.name.to_uppercase().replace(' ', "_");
        let (url, key) = (format!("GROK_BOT_{name}_URL="), format!("GROK_BOT_{name}_KEY="));
        let ours = |line: &&str| !line.starts_with(&url) && !line.starts_with(&key);
        let mut after: String = before.lines().filter(ours).map(|line| format!("{line}\n")).collect();
        after.push_str(&format!("{url}{}\n{key}{}\n", self.0.url, self.0.key.reveal()));
        store::write_private(settings, after.as_bytes())
    }
}

pub(super) fn is_safe(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://127.0.0.1:")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_bot_is_saved_privately_and_keeps_the_other_settings() {
        let folder = tempfile::tempdir().unwrap();
        let settings = folder.path().join(".env");
        std::fs::write(&settings, "# mine\nXAI_API_KEY=abc\nGROK_BOT_MY_INBOX_KEY=old").unwrap();
        for key in ["first", "Authorization: Bearer second"] {
            NewLink::read("my inbox", "https://example.test/hook?a=b", key).unwrap().save(&settings).unwrap();
        }
        let text = std::fs::read_to_string(&settings).unwrap();
        assert_eq!(
            text,
            "# mine\nXAI_API_KEY=abc\nGROK_BOT_MY_INBOX_URL=https://example.test/hook?a=b\nGROK_BOT_MY_INBOX_KEY=second\n"
        );
        let found = crate::config::Config::from_settings(folder.path(), &crate::config::Settings::parse(&text)).bots;
        assert_eq!((found[0].name.as_str(), found[0].key.reveal()), ("my inbox", "second"));
        assert!(crate::private::is_private(&settings));
        for (name, url, key) in [
            ("a=b", "https://x", "k"),
            ("a", "http://x", "k"),
            ("a", "https://x", ""),
            ("a", "https://x", "a\nB=1"),
            ("Coder", "https://x", "k"),
        ] {
            assert!(NewLink::read(name, url, key).is_err());
        }
    }
}
