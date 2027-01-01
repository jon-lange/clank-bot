use crate::config::BotLink;
use crate::lock;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
pub struct Owners {
    here: Mutex<Option<String>>,
    trusted: AtomicBool,
    guarded: AtomicBool,
    with_a_stranger: AtomicBool,
}

impl Owners {
    pub fn meet(&self, name: Option<&str>) -> bool {
        let mut here = lock(&self.here);
        let new = name.is_some() && here.as_deref() != name;
        *here = name.map(str::to_owned);
        new
    }

    pub fn here(&self) -> Option<String> {
        lock(&self.here).clone()
    }

    pub fn trust(&self) {
        self.trusted.store(true, Ordering::Relaxed);
    }

    pub fn guard(&self, knows_faces: bool) {
        self.guarded.store(knows_faces, Ordering::Relaxed);
    }

    pub fn is_stranger(&self) -> bool {
        self.is_guarded() && lock(&self.here).is_none()
    }

    fn is_guarded(&self) -> bool {
        self.guarded.load(Ordering::Relaxed) && !self.trusted.load(Ordering::Relaxed)
    }

    pub fn sees_a_stranger(&self, is_there: bool) {
        self.with_a_stranger.store(is_there, Ordering::Relaxed);
    }

    pub fn is_with_a_stranger(&self) -> bool {
        self.with_a_stranger.load(Ordering::Relaxed) && self.is_guarded()
    }

    pub fn allow(&self, bot: &BotLink) -> bool {
        let Some(owner) = &bot.owner else { return !self.is_stranger() };
        self.trusted.load(Ordering::Relaxed)
            || lock(&self.here).as_ref().is_some_and(|here| here.trim().to_lowercase() == owner.trim().to_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use crate::bots::tests::Fake;
    use crate::bots::{Bots, Status};
    use crate::config::{BotLink, Key};
    use crate::lock;
    use std::sync::{Arc, Mutex};

    #[test]
    fn a_bot_with_an_owner_works_only_while_he_sees_that_person() {
        let folder = tempfile::tempdir().unwrap();
        let link = |name: &str, owner: Option<&str>| BotLink {
            name: name.into(),
            url: "https://example.test".into(),
            key: Key::new("k"),
            owner: owner.map(str::to_owned),
        };
        let links = vec![link("inbox", Some("Sam")), link("shopping", None), link("school", Some("Alex"))];
        let web = Fake(Arc::new(Mutex::new(200)), Arc::default());
        let path = folder.path().join("jobs.json");
        let bots = Bots::open(Box::new(move || links.clone()), Box::new(web.clone()), path).unwrap();
        let refused = |done: anyhow::Result<String>| done.unwrap_err().to_string().contains("belongs to Sam");
        assert_eq!(bots.names(), ["shopping"]);
        assert!(
            refused(bots.send("inbox", "mail?")) && refused(bots.talk("Inbox", "mail?")) && lock(&web.1).is_empty()
        );
        assert!(bots.meet(Some("sam")) && !bots.meet(Some("sam")));
        let id = bots.send("inbox", "mail?").unwrap();
        bots.set(&id, Status::Asking("Which one?".into())).unwrap();
        assert!(bots.report().contains("Which one?") && bots.open_to_see().len() == 1);
        bots.meet(Some("Alex"));
        assert_eq!(bots.names(), ["shopping", "school"]);
        assert!(bots.report().is_empty() && bots.open_to_see().is_empty() && bots.reply(&id, "all").is_err());
        bots.meet(None);
        bots.show_everything();
        assert_eq!(bots.names().len(), 3);
    }
}
