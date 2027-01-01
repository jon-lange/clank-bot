use anyhow::{Context, Result};
use clank::audio::ears::{Ears, Listener};
use clank::audio::voice::{Speaker, Voice};
use clank::bots::connect;
use clank::bots::link::{self, Door, Note};
use clank::bots::{Bots, Web};
use clank::brain::Brain;
use clank::brain::ai::Ais;
use clank::brain::memory::Memory;
use clank::brain::recall;
use clank::character::Character;
use clank::computer::{is_his_own_pi, is_the_robot};
use clank::config::{Config, HOME};
use clank::face::{Face, remote, window};
use clank::faults::Step;
use clank::friends::Friends;
use clank::gadgets::Gadgets;
use clank::house::House;
use clank::neck::motors;
use clank::robot::{Eyes, Mind, Robot, Shared, power};
use clank::sent::{self, Kind, To};
use clank::sight::camera::{self, to_jpeg};
use clank::skills::Skills;
use clank::weather::Weather;
use clank::{checkup, store, visitors, web};
use jiff::ZonedDateTime;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, mpsc::RecvTimeoutError, mpsc::channel};
use std::time::Duration;

const GLANCE: Duration = Duration::from_millis(100);
const FINISH_WITHIN: Duration = Duration::from_secs(3);
const TURN_OFF_WITHIN: Duration = Duration::from_secs(45);
const VISITORS_KEY: &str = "visitors-key.txt";
const HELP: &str = "clank                           start Clank in a window
clank --screen                  show only the face, as on the robot
clank ask WORDS                 ask one question in text
clank notify TITLE TEXT [loud]  show a card on a running Clank
clank check                     test every part, one by one
clank see                       print what he sees, until you press Control-C
clank see talker                print whose mouth is moving, to try CLANK_FIND_TALKER
clank motors try                move the head a little each way and watch the button
clank motors update             get the motor board ready for a new program
clank connect NAME              connect one of your Grok Bots, step by step
clank bots                      list your Grok Bots and their jobs
clank bots try NAME             send a Bot a harmless test job
clank gadgets                   list your gadgets and what they offer
clank skills                    list your skills, and say what is wrong with one
clank friends                   show how another robot can chat with this one
clank phone                     show your iPhone's notifications, on the robot
clank screen                    show the address for a phone as his screen
clank notes                     list what he remembers, newest first
clank notes forget NUMBER       forget one of them, after your yes
clank sent                      list what he sent to others: the kind, to whom and when
clank stackchan pair NAME       let a StackChan be his body, or cancel one with: clank stackchan cancel NAME
clank link                      open a public address so Bots can answer, until you press Control-C
clank coder                     run your coding agent for him, on the computer with your code";

fn bots(config: &Config) -> Result<Arc<Bots>> {
    let (home, at_start) = (config.home.clone(), config.bots.clone());
    let links = Box::new(move || Config::load(&home).map_or_else(|_| at_start.clone(), |now| now.bots));
    Ok(Arc::new(Bots::open(links, Box::new(Web), config.data("jobs.json"))?))
}

fn brain(config: &Config, bots: Arc<Bots>) -> Result<Brain> {
    let character = Character::load(config)?;
    let mut brain = Brain::new(Ais::from_config(config)?, bots, character, &config.data(""))?;
    brain.house = House::new(config.house.clone());
    brain.gadgets = Arc::new(Gadgets::from_links(&config.gadgets));
    brain.friends = Friends::from_links(&config.friends);
    brain.skills = Skills::load(&config.home);
    Ok(brain)
}

type Head = (Box<dyn Ears>, Box<dyn Voice>);

fn head(config: &Config, character: &Character, shared: &Arc<Shared>) -> Result<Head> {
    let (ears, voice) = (Listener::new(config, &character.name), Speaker::new(config, &character.voice));
    if !config.stackchan {
        return Ok((Box::new(ears), Box::new(voice)));
    }
    let (room, out) = body::parts(config, shared.clone())?;
    Ok((Box::new(ears.within(room)), Box::new(voice.through(out))))
}

#[cfg(feature = "stackchan")]
use clank::stackchan as body;

#[cfg(not(feature = "stackchan"))]
mod body {
    use super::{Arc, Config, Result, Shared};
    use clank::Plain;
    use clank::audio::sound::{Loudspeaker, Room};

    const LEFT_OUT: &str = "This Clank was built without StackChan. docs/stackchan.md shows how to build it in.";

    pub fn parts(_: &Config, _: Arc<Shared>) -> Result<(Box<dyn Room>, Box<dyn Loudspeaker>)> {
        Err(Plain::error(LEFT_OUT))
    }

    pub fn run(_: &Config, _: &[&str]) -> Result<()> {
        Err(Plain::error(LEFT_OUT))
    }
}

fn stay(name: &str, awake: impl Fn() -> bool) {
    println!("{name} is in his StackChan. Press Control-C to close him.");
    let (_open, never) = channel::<()>();
    while awake() {
        let _ = never.recv_timeout(GLANCE);
    }
}

fn start(config: &Config, whole_robot: bool) -> Result<()> {
    let (events, waiting) = channel();
    let bots = bots(config)?;
    let mut brain = brain(config, bots.clone())?;
    let character = brain.character.clone();
    println!(
        "{} is using {}. Ready to use: {}. Bots: {}.",
        character.name,
        brain.ais.now()?.name,
        brain.ais.names(),
        listed(&bots)
    );
    let shared = Arc::new(Shared::new(bots, events.clone()));
    brain.faults = shared.faults.clone();
    brain.use_list(shared.notes.clone());
    let _ = shared.own_pi.set(is_his_own_pi(!whole_robot));
    let _ = shared.weather.set(brain.weather.clone());
    let _ = shared.clock.set(brain.dials.clock.clone());
    Weather::follow(brain.weather.clone(), shared.faults.clone());
    Gadgets::follow(brain.gadgets.clone(), shared.faults.clone());
    let key = store::secret(&config.data("link-key.txt"))?;
    let mut doors = vec![
        Door::private(config.port, link::for_this_computer(shared.clone())),
        Door::private(config.link_port, link::for_bots(shared.clone(), &key)),
    ];
    if config.phone_screen && !config.stackchan {
        let routes = remote::routes(shared.clone(), Face::new(character.color, config.lively), &screen_key(config)?)?;
        doors.push(Door::for_the_home(config.phone_port, routes));
    }
    if config.visitors {
        let routes = visitors::door(shared.clone(), &store::secret(&config.data(VISITORS_KEY))?);
        doors.push(Door::for_the_home(config.visitors_port, routes));
    }
    let doors = link::serve(doors)?;
    if is_the_robot() {
        show_phone(&doors, &shared, &character.name);
    }
    let eyes = Eyes::new(camera::of(config), shared.clone(), &config.data(""), config.finds_talker)?;
    if config.notice {
        eyes.learn(config.data("models/vision"));
    }
    let leaving = shared.clone();
    let (ears, voice) = head(config, &character, &shared)?;
    let robot = Robot {
        brain,
        ears,
        voice,
        eyes,
        shared: shared.clone(),
        chimes: !config.stackchan,
        wake: config.wake,
        chat: config.chat,
        follow: config.follow,
        notice: config.notice,
        quiet: config.quiet,
        power_off: Box::new(move || turn_off(&leaving)),
        mind: Mind::default(),
    };
    let (finished, done) = channel();
    let working = std::thread::spawn(move || {
        robot.run(&waiting);
        finished.send(())
    });
    let awake = || !working.is_finished() && !turned_off_while_stuck(&shared);
    let shown = if config.stackchan {
        if config.phone_screen {
            println!("His face is on the StackChan now, not on your phone.");
        }
        stay(&character.name, awake);
        Ok(())
    } else if config.phone_screen {
        remote::show(&shared, config, &character, awake);
        Ok(())
    } else {
        window::show(&shared, config, &character, whole_robot, awake)
    };
    shared.quit();
    let stopped = done.recv_timeout(FINISH_WITHIN);
    anyhow::ensure!(stopped != Err(RecvTimeoutError::Disconnected), "Clank stopped unexpectedly");
    shown
}

#[cfg(target_os = "linux")]
fn show_phone(runtime: &tokio::runtime::Runtime, shared: &Arc<Shared>, name: &str) {
    let shared = shared.clone();
    let show = move |card: clank::state::Card| {
        shared.card(card.from, &card.title, &card.text, false);
    };
    clank::phone::bluetooth::watch(runtime, name.into(), show);
}

#[cfg(not(target_os = "linux"))]
fn show_phone(_: &tokio::runtime::Runtime, _: &Arc<Shared>, _: &str) {}

fn pair_phone(config: &Config) -> Result<()> {
    let name = Character::load(config)?.name;
    #[cfg(target_os = "linux")]
    if is_the_robot() {
        return clank::phone::bluetooth::pair(&name);
    }
    Err(clank::Plain::error(format!("{name} can show your iPhone's notifications only on the robot itself.")))
}

#[cfg(unix)]
fn help_with_code(config: &Config) -> Result<()> {
    clank::coder::start(config)
}

#[cfg(not(unix))]
fn help_with_code(_: &Config) -> Result<()> {
    Err(clank::Plain::error("The coding helper doesn't work on Windows yet. It needs a Mac or a Linux PC."))
}

fn turn_off(shared: &Shared) -> Result<()> {
    power::turn_off(shared, || {
        let done = Command::new("sudo").args(["-n", "/usr/bin/systemctl", "poweroff"]).status()?;
        anyhow::ensure!(done.success(), "the Raspberry Pi refused to turn off");
        Ok(())
    })
}

fn turned_off_while_stuck(shared: &Shared) -> bool {
    if !shared.off_is_overdue(TURN_OFF_WITHIN) {
        return false;
    }
    let done = shared.faults.check(Step::TurningOff, turn_off(shared));
    if done.is_err() {
        shared.stay_on();
    }
    done.is_ok()
}

fn listed(bots: &Bots) -> String {
    let others = bots.others().into_iter().map(|(name, owner)| format!("{name} (only for {owner})"));
    let names: Vec<_> = bots.names().into_iter().chain(others).collect();
    if names.is_empty() { "none yet".into() } else { names.join(", ") }
}

fn ask(config: &Config, words: &str) -> Result<()> {
    let mut brain = brain(config, bots(config)?)?;
    brain.gadgets.look(&brain.faults);
    let reply = brain.answer(words, || to_jpeg(&camera::of(config).photo()?))?;
    println!("[{}] {}", reply.mood.word(), reply.text);
    if reply.plays.is_some() {
        println!("He plays on his own screen. Ask him aloud to see it.");
    }
    Ok(())
}

fn notify(config: &Config, title: &str, text: &str, aloud: bool) -> Result<()> {
    let card = Note { title: title.into(), text: text.into(), aloud };
    let url = format!("http://127.0.0.1:{}/notify", config.port);
    let card = serde_json::to_value(card)?;
    let answer = web::post(Kind::Card.to(To::Clank), &url, &[], &card).context("Clank isn't running")?;
    anyhow::ensure!(answer.status().is_success(), "Clank can't take more messages right now");
    Ok(())
}

fn show_bots(config: &Config) -> Result<()> {
    let bots = bots(config)?;
    bots.show_everything();
    let jobs = bots.report();
    println!("Connected: {}\nJobs:{}", listed(&bots), if jobs.is_empty() { " none" } else { &jobs });
    Ok(())
}

fn open_link(config: &Config) -> Result<()> {
    let address = connect::door(config)?;
    connect::explain_connector(config, &address)?;
    address.stay_open()
}

fn show_friends(config: &Config) -> Result<()> {
    let friends: Vec<_> = config.friends.iter().map(|friend| friend.name.as_str()).collect();
    println!("Robots he can call: {}\n", if friends.is_empty() { "none yet".into() } else { friends.join(", ") });
    if !config.visitors {
        return Err(clank::Plain::error(
            "To let others call him, write CLANK_VISITORS=on in .env and start him again.",
        ));
    }
    let key = config.data(VISITORS_KEY);
    store::secret(&key)?;
    visitors::explain(&Character::load(config)?.name, config.visitors_port, &key);
    Ok(())
}

fn screen_key(config: &Config) -> Result<String> {
    store::secret(&config.data("screen-key.txt"))
}

fn show_on_phone(config: &Config) -> Result<()> {
    if !config.phone_screen {
        return Err(clank::Plain::error("Write CLANK_PHONE_SCREEN=on in .env and start Clank again first."));
    }
    remote::explain(config, &screen_key(config)?)
}

fn show_notes(config: &Config) -> Result<()> {
    let memory = Memory::open(config.data("memory.json"))?;
    println!("{}", recall::listed(&recall::newest_first(memory.notes()), ZonedDateTime::now().date()));
    Ok(())
}

fn forget_note(config: &Config, number: &str) -> Result<()> {
    let mut memory = Memory::open(config.data("memory.json"))?;
    let notes = recall::newest_first(memory.notes());
    let wanted = number.parse::<usize>().ok().and_then(|number| number.checked_sub(1));
    let Some(note) = wanted.and_then(|at| notes.get(at)) else {
        return Err(clank::Plain::error(format!("There is no note {number}. The numbers are in: clank notes")));
    };
    println!("{}\nForget this one? Type yes:", recall::in_a_line(note, ZonedDateTime::now().date()));
    let mut typed = String::new();
    std::io::stdin().read_line(&mut typed)?;
    let is_gone = typed.trim().eq_ignore_ascii_case("yes") && memory.forget(note)?;
    println!("{}", if is_gone { "It's gone." } else { "Kept it." });
    Ok(())
}

fn show_sent() -> Result<()> {
    println!("{}", sent::list()?);
    Ok(())
}

fn main() -> Result<()> {
    let done = run();
    sent::finish();
    done
}

fn run() -> Result<()> {
    let home = std::env::var_os("CLANK_HOME").map_or_else(|| PathBuf::from(HOME), PathBuf::from);
    let config = Config::load(&home)?;
    sent::keep_in(config.data("sent.json"));
    let words: Vec<String> = std::env::args().skip(1).collect();
    match words.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => start(&config, true),
        ["--screen"] => start(&config, false),
        ["ask", words @ ..] if !words.is_empty() => ask(&config, &words.join(" ")),
        ["notify", title, text] => notify(&config, title, text, false),
        ["notify", title, text, "loud"] => notify(&config, title, text, true),
        ["check"] => {
            checkup::run(&config);
            Ok(())
        }
        ["see"] => checkup::see(&config, false),
        ["see", "talker"] => checkup::see(&config, true),
        ["motors", "try"] => motors::exercise(config.motors_port.as_deref(), config.neck),
        ["motors", "update"] => motors::prepare_update(config.motors_port.as_deref()),
        ["bots"] => show_bots(&config),
        ["bots", "try", name @ ..] if !name.is_empty() => connect::try_bot(&*bots(&config)?, &name.join(" ")),
        ["connect", name @ ..] if !name.is_empty() => connect::guide(&config, &*bots(&config)?, &name.join(" ")),
        ["gadgets"] => {
            Gadgets::explain(&config.gadgets);
            Ok(())
        }
        ["skills"] => {
            checkup::skills(&config);
            Ok(())
        }
        ["notes"] => show_notes(&config),
        ["notes", "forget", number] => forget_note(&config, number),
        ["sent"] => show_sent(),
        ["friends"] => show_friends(&config),
        ["phone"] => pair_phone(&config),
        ["stackchan", words @ ..] => body::run(&config, words),
        ["screen"] => show_on_phone(&config),
        ["link"] => open_link(&config),
        ["coder"] => help_with_code(&config),
        _ => {
            println!("{HELP}");
            Ok(())
        }
    }
}
