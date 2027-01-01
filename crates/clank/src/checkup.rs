use crate::Plain;
use crate::audio::ears::{Ears, Listener};
use crate::audio::name::Spotter;
use crate::audio::sound::{Room, ThisRoom, chime, loudness};
use crate::audio::voice::{Speaker, Voice};
use crate::brain::ai::Ais;
use crate::character::Character;
use crate::computer::is_the_robot;
use crate::config::{Config, Provider};
use crate::faults::Faults;
use crate::sight::camera;
use crate::sight::faces::{Faces, Frame};
use crate::sight::people::People;
use crate::sight::watch::{Knowledge, Sight, Watcher, Witness};
use crate::skills;
use crate::speech::quoted;
use anyhow::Result;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

fn microphone() -> Result<String> {
    let microphone = ThisRoom.open()?;
    let mut sound = Vec::new();
    while sound.len() < microphone.rate as usize {
        sound.extend(microphone.next()?);
    }
    let level = loudness(&sound);
    if level == 0.0 {
        return Err(Plain::error("It is connected but completely silent. Check that it isn't muted or blocked."));
    }
    Ok(format!("heard the room at {:.1} percent", level * 100.0))
}

fn talking(config: &Config) -> Result<String> {
    chime(true, 1.0)?;
    Speaker::new(config, &Character::load(config)?.voice).say(
        "This is my voice.",
        1.0,
        &AtomicBool::new(false),
        &Arc::default(),
    )?;
    Ok("played a chime and one sentence; did you hear both?".into())
}

fn hearing(config: &Config) -> Result<String> {
    let name = Character::load(config)?.name;
    Listener::new(config, &name).load()?;
    Spotter::new(&name)?;
    Ok(format!("speech model ready, and he knows the sound of \"Hey {name}\""))
}

fn camera(config: &Config) -> Result<String> {
    let photo = camera::of(config).photo()?;
    Ok(format!("took a {} by {} photo and threw it away", photo.width(), photo.height()))
}

fn vision(config: &Config) -> Result<String> {
    let known = Knowledge::load(&config.data("models/vision"))?;
    let faces = Faces::new()?;
    let picture = image::RgbImage::new(1280, 720);
    let whole = Frame { x: 0.0, y: 0.0, width: 180.0, height: 180.0 };
    let began = Instant::now();
    faces.find(&picture)?;
    let face = began.elapsed().as_millis();
    known.hands.find(&picture, &whole)?;
    let hand = began.elapsed().as_millis() - face;
    known.things.find(&picture)?;
    let things = began.elapsed().as_millis() - face - hand;
    Ok(format!("a look for faces takes {face} ms, for hands {hand} ms and for things {things} ms"))
}

struct Aloud {
    talker: bool,
}

impl Witness for Aloud {
    fn saw(&self, sight: Sight) {
        match sight {
            Sight::Face(Some((left, up))) => println!("a face, {left:.0} degrees left and {up:.0} up"),
            Sight::Face(None) => println!("no face"),
            Sight::Talker(Some((left, _))) => println!("talking: the face {left:.0} degrees left"),
            Sight::Talker(None) if self.talker => println!("talking: nobody he is sure of"),
            Sight::Talker(None) | Sight::Stranger(_) => {}
            Sight::Who(name) => println!("this is {}", name.as_deref().unwrap_or("nobody he knows")),
            Sight::Hand(hand) => {
                let shape = hand.shown.map_or("no sign he knows".into(), |shown| format!("{shown:?}"));
                println!("a hand: {shape}, {:.0} across, {:.0} big", hand.middle.0, hand.size);
            }
            Sight::Gesture(gesture) => println!("a gesture: {gesture:?}"),
            Sight::Things(things, _) => {
                println!("things: {}", things.iter().map(|thing| thing.name).collect::<Vec<_>>().join(", "));
            }
            Sight::News(news) => println!("{news:?}"),
            Sight::Met(met) => println!("{met:?}"),
        }
    }

    fn talking(&self) -> bool {
        self.talker
    }

    fn hears_a_voice(&self) -> bool {
        self.talker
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

pub fn see(config: &Config, talker: bool) -> Result<()> {
    println!("The first time takes a minute, to fetch what he needs to recognize things.");
    let knowledge = Arc::new(OnceLock::from(Knowledge::load(&config.data("models/vision"))?));
    let people = Arc::new(Mutex::new(People::open(config.data("people.json"))?));
    let mut watcher = Watcher::new(knowledge, people, Arc::new(Aloud { talker }), talker)?;
    for picture in camera::of(config).watch()? {
        watcher.look(&picture, Instant::now())?;
    }
    Err(Plain::error("The camera stopped."))
}

fn motors(config: &Config) -> Result<String> {
    let found = crate::neck::motors::find(config.motors_port.as_deref(), &Faults::default())
        .map(|_| "board found; run clank motors try to move the head".into());
    found.ok_or_else(|| Plain::error("No motor board. Check its USB cable, and that Clank's program is on it."))
}

fn healthy(celsius: f32, flags: u32) -> Result<String> {
    let trouble = [
        (0x1, "The power is too weak right now. Use the 27 W power supply."),
        (0x1_0000, "The power was too weak at some point since the start. Use the 27 W power supply."),
        (0xE, "The Pi is too hot and slowing down. Check its fan."),
    ];
    if let Some((_, words)) = trouble.iter().find(|(bits, _)| flags & bits != 0) {
        return Err(Plain::error(*words));
    }
    Ok(format!("{celsius:.0} degrees Celsius, power is steady"))
}

fn computer() -> Result<String> {
    let heat = std::fs::read_to_string("/sys/class/thermal/thermal_zone0/temp")?;
    let asked = std::process::Command::new("vcgencmd").arg("get_throttled").output()?;
    let answer = String::from_utf8(asked.stdout)?;
    let flags = answer.trim().strip_prefix("throttled=0x").unwrap_or_default();
    healthy(heat.trim().parse::<f32>()? / 1000.0, u32::from_str_radix(flags, 16)?)
}

fn thinking(config: &Config) -> Vec<(String, Result<String>)> {
    if config.provider == Provider::Demo {
        return vec![("AI".into(), Err(Plain::error("No AI key yet. Add one to .env.")))];
    }
    Ais::from_config(config).map_or_else(|problem| vec![("AI".into(), Err(problem))], |ais| ais.try_all())
}

fn bots(config: &Config) -> Result<String> {
    if config.bots.is_empty() {
        return Err(Plain::error("None connected yet. docs/grok-bots.md shows how."));
    }
    let names: Vec<_> = config.bots.iter().map(|bot| bot.name.as_str()).collect();
    Ok(format!("{}; run clank bots try NAME to test one", names.join(", ")))
}

fn line(name: &str, result: Result<String>) -> String {
    match result {
        Ok(words) => format!("ok       {name}: {words}"),
        Err(problem) => format!("PROBLEM  {name}: {problem:#}"),
    }
}

pub fn skills(config: &Config) {
    let found = skills::find(&config.home);
    if found.is_empty() {
        println!("No skills yet. docs/skills.md shows how to add one.");
    }
    for one in found {
        let folder = quoted(&one.folder);
        println!("{}", line(&format!("Skill {folder}"), one.skill.map(|skill| quoted(&skill.description))));
    }
}

pub fn run(config: &Config) {
    if is_the_robot() {
        println!("{}", line("Raspberry Pi", computer()));
    }
    if config.stackchan {
        println!("He hears and speaks through his StackChan. This computer's own microphone and camera stay closed.");
    } else {
        println!("{}", line("Microphone", microphone()));
        println!("{}", line("Speaker", talking(config)));
    }
    println!("{}", line("Hearing", hearing(config)));
    println!("{}", line("Camera", camera(config)));
    println!("{}", line("Vision", vision(config)));
    println!("{}", line("Motors", motors(config)));
    for (name, answer) in thinking(config) {
        println!("{}", line(&name, answer));
    }
    println!("{}", line("Grok Bots", bots(config)));
    skills(config);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weak_power_and_heat_are_problems() {
        assert!(healthy(48.2, 0).unwrap().starts_with("48 degrees"));
        for (flags, word) in [(0x1, "right now"), (0x5_0005, "right now"), (0x1_0000, "at some point"), (0x4, "fan")] {
            assert!(healthy(60.0, flags).unwrap_err().to_string().contains(word), "{flags:x}");
        }
    }

    #[test]
    fn a_missing_part_reads_as_a_problem() {
        assert_eq!(line("Motors", Err(Plain::error("No board."))), "PROBLEM  Motors: No board.");
        assert_eq!(line("Camera", Ok("fine".into())), "ok       Camera: fine");
    }
}
