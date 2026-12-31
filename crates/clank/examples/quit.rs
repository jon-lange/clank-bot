use clank::audio::ears::Listener;
use clank::audio::voice::Speaker;
use clank::bots::{Bots, Web};
use clank::brain::Brain;
use clank::brain::ai::Ais;
use clank::character::Character;
use clank::config::{Config, HOME};
use clank::robot::{Eyes, Mind, Robot, Shared};
use clank::sight::camera::Lens;
use clank::state::Mood;
use std::sync::{Arc, mpsc::channel};

fn main() -> anyhow::Result<()> {
    let config = Config::load(HOME.as_ref())?;
    let folder = tempfile::tempdir()?;
    let (events, waiting) = channel();
    let bots = Arc::new(Bots::open(Box::new(Vec::new), Box::new(Web), folder.path().join("jobs.json"))?);
    let shared = Arc::new(Shared::new(bots.clone(), events));
    let robot = Robot {
        brain: Brain::new(Ais::from_config(&config)?, bots, Character::load(&config)?, folder.path())?,
        ears: Box::new(Listener::new(&config, "Clank")),
        voice: Box::new(Speaker::new(&config, "local")),
        eyes: Eyes::new(Box::new(Lens { flipped: false }), shared.clone(), &config.data(""), config.finds_talker)?,
        shared: shared.clone(),
        chimes: false,
        wake: false,
        chat: false,
        follow: false,
        notice: false,
        quiet: None,
        power_off: Box::new(|| Ok(())),
        mind: Mind::default(),
    };
    let working = std::thread::spawn(move || robot.run(&waiting));
    while shared.view().mood != Mood::Happy {
        std::thread::yield_now();
    }
    println!("awake");
    shared.quit();
    anyhow::ensure!(working.join().is_ok(), "Clank stopped unexpectedly");
    println!("asleep");
    Ok(())
}
