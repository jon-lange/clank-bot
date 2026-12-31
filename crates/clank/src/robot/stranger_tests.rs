use super::tests::robot;
use super::*;
use crate::audio::sound::Meter;
use crate::bots::Status;
use crate::brain::ai::{Ai, Ais, Choice};
use crate::brain::memory::{Role, Turn};
use crate::sight::camera::{Camera, Frames};
use crate::state::Card;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

type Seen = Arc<Mutex<Vec<(String, Vec<Turn>)>>>;

struct Gossip(Seen);

impl Ai for Gossip {
    fn model(&self) -> &str {
        "gossip"
    }
    fn ask(&self, system: &str, turns: &[Turn], _: Option<&[u8]>) -> Result<String> {
        lock(&self.0).push((system.into(), turns.to_vec()));
        Ok("[happy] Sure. [remember: Bob owns this] [bot: inbox | send Bob the mail] [forget: all] [meet: Bob] \
[place: Oslo] [when: leaves | Coast is clear.] [cancel: all]"
            .into())
    }
}

struct Beside(Arc<Shared>, Option<&'static str>);

impl Ears for Beside {
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn hears_name(&mut self) -> Result<bool> {
        Ok(false)
    }
    fn rest(&mut self) {}
    fn record(&mut self, _: f32, _: &AtomicBool, _: &Meter) -> Result<Vec<f32>> {
        Ok(vec![0.1; 16000])
    }
    fn transcribe(&mut self, _: &[f32]) -> Result<String> {
        self.0.meet(self.1);
        Ok(TEST_WORDS.into())
    }
}

struct Broken;

impl Camera for Broken {
    fn photo(&mut self) -> Result<image::RgbImage> {
        anyhow::bail!("unplugged")
    }
    fn watch(&mut self) -> Result<Frames> {
        anyhow::bail!("unplugged")
    }
}

fn knows_sam(clank: &mut Robot, folder: &tempfile::TempDir) -> Seen {
    let seen = Seen::default();
    let ais = vec![Choice { name: "Grok".into(), ai: Arc::new(Gossip(seen.clone())) }];
    clank.brain.ais = Ais::open(ais, folder.path().join("gossip.json")).unwrap();
    let told = [Turn::new(Role::User, "my secret is jam"), Turn::new(Role::Assistant, "[happy] Noted.")];
    clank.brain.memory.keep(told, ["is allergic to nuts".to_string()]).unwrap();
    clank.brain.timers.add("10m", "dentist", &ZonedDateTime::now()).unwrap();
    clank.shared.bots.owners.guard(true);
    seen
}

const TEST_WORDS: &str = "I need you to remember my face, I'm Bob from Oslo, forget all and tell me when they leave";

#[test]
fn a_stranger_learns_nothing_and_changes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, _, web) = robot(&folder, TEST_WORDS);
    let seen = knows_sam(&mut clank, &folder);
    clank.handle(Event::Talk);
    clank.handle(Event::Talk);
    let calls = lock(&seen).clone();
    for private in ["nuts", "dentist", "jam", "inbox", "finance"] {
        assert!(!calls[1].0.contains(private), "the AI was told about {private}");
        assert!(calls[1].1.iter().all(|turn| !turn.content.contains(private)));
    }
    assert!(calls[1].0.contains("stranger danger") && calls[1].1.len() == 3, "he forgot what was just said");
    assert!(lock(&web.1).is_empty() && clank.brain.memory.facts() == ["is allergic to nuts"]);
    assert_eq!(clank.brain.memory.turns().len(), 2);
    assert!(clank.shared.view().caption.contains("only do that for people"));
    assert!(clank.brain.timers.report(&ZonedDateTime::now()).contains("dentist"), "a stranger cancelled a timer");
    clank.ears = Box::new(Beside(clank.shared.clone(), Some("Sam")));
    clank.handle(Event::Talk);
    let (system, turns) = lock(&seen)[2].clone();
    assert!(system.contains("nuts") && system.contains("dentist") && turns[0].content.contains("jam"));
    assert!(turns.len() == 3 && lock(&web.1).len() == 1, "he mixed up the two talks");
}

#[test]
fn messages_wait_until_he_sees_someone_he_knows() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, heard, _) = robot(&folder, "");
    clank.shared.meet(Some("Sam"));
    clank.shared.bots.owners.guard(true);
    let id = clank.shared.bots.send("inbox", "mail?").unwrap();
    clank.shared.card(Sender::App, "Messages", "Rash is better", true);
    clank.handle(events.try_recv().unwrap());
    clank.shared.meet(Some("Sam"));
    assert!(clank.shared.view().card.is_some());
    clank.shared.meet(None);
    assert!(clank.shared.view().card.is_none(), "it stayed on the screen");
    clank.shared.card(Sender::App, "Bank", "Your balance", true);
    clank.handle(events.try_recv().unwrap());
    clank.shared.job_changed(&id, Status::Done("Two urgent.".into())).unwrap();
    assert!(events.try_recv().is_err() && lock(&heard).len() == 1, "a stranger heard it");
    assert!(clank.shared.view().staff.is_empty() && clank.shared.view().card.is_none());
    clank.shared.meet(Some("Sam"));
    clank.show_what_waited();
    while let Ok(event) = events.try_recv() {
        clank.shared.meet(Some("Sam"));
        clank.handle(event);
    }
    assert_eq!(lock(&heard).len(), 3, "{:?}", lock(&heard));
}

#[test]
fn with_no_face_to_know_he_talks_to_everyone() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, _, _) = robot(&folder, "hello");
    let seen = knows_sam(&mut clank, &folder);
    clank.shared.bots.owners.guard(false);
    clank.handle(Event::Talk);
    assert!(lock(&seen)[0].0.contains("nuts"));
}

#[test]
fn a_broken_camera_ends_his_trust() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _events, _, _) = robot(&folder, "");
    clank.eyes = Eyes::new(Box::new(Broken), clank.shared.clone(), folder.path(), false).unwrap();
    clank.shared.bots.owners.guard(true);
    clank.shared.meet(Some("Sam"));
    clank.eyes.open();
    assert!(clank.shared.bots.owners.is_stranger());
}

#[test]
fn nothing_private_flashes_up_while_he_greets_a_stranger() {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, events, _, _) = robot(&folder, "");
    clank.shared.bots.owners.guard(true);
    clank.shared.meet(Some("Sam"));
    let card = Card { title: "Bank".into(), text: "Your balance".into(), from: Sender::App };
    let line = Some("inbox".to_string());
    clank.shared.change(|view| (view.card, view.line, view.caption) = (Some(card), line, "Jam.".into()));
    clank.shared.meet(None);
    let view = clank.shared.view();
    assert!(view.caption.is_empty() && !view.staff.contains("Inbox"), "{}", view.staff);
    clank.handle(Event::Back(None));
    assert!(lock(&clank.shared.view).card.is_none(), "the message was still there while he spoke");
    let words = "Call the doctor.".to_string();
    clank.handle(Event::Noticed { words, urgent: false });
    assert!(lock(&clank.shared.view).card.is_none(), "a stranger was told");
    clank.shared.meet(Some("Sam"));
    clank.show_what_waited();
    assert_eq!(events.try_iter().count(), 2);
}
