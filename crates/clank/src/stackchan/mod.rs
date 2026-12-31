pub mod door;
pub mod line;
pub mod pair;
pub mod speaker;

use crate::audio::sound::{Loudspeaker, Room};
use crate::config::Config;
use crate::face::remote::home_address;
use crate::robot::Shared;
use crate::stackchan::door::House;
use crate::stackchan::line::{FarRoom, Line};
use crate::stackchan::pair::Pairs;
use crate::stackchan::speaker::FarSpeaker;
use anyhow::Result;
use std::net::TcpListener;
use std::sync::Arc;

pub fn pairs(config: &Config) -> Pairs {
    Pairs::new(config.data("stackchan"))
}

pub fn open(
    pairs: Pairs,
    listener: TcpListener,
    robot: Arc<Shared>,
    name: &str,
) -> Result<(Box<dyn Room>, Box<dyn Loudspeaker>)> {
    let line = Arc::new(Line::default());
    House { pairs, line: line.clone(), robot, name: name.into() }.open(listener)?;
    Ok((Box::new(FarRoom(line.clone())), Box::new(FarSpeaker(line))))
}

pub fn parts(config: &Config, robot: Arc<Shared>, name: &str) -> Result<(Box<dyn Room>, Box<dyn Loudspeaker>)> {
    let port = config.stackchan_port;
    let listener = TcpListener::bind(("0.0.0.0", port))
        .map_err(|problem| anyhow::anyhow!("port {port} is busy. Is Clank already running? ({problem})"))?;
    open(pairs(config), listener, robot, name)
}

pub fn run(config: &Config, words: &[&str]) -> Result<()> {
    let pairs = pairs(config);
    match words {
        ["pair", name] => {
            pairs.pair(name, &format!("wss://{}:{}{}", home_address(), config.stackchan_port, door::PATH))?;
            println!("The body {name} is paired. This file goes to it over the USB cable, and to nobody else,");
            println!("because it holds the body's secret key: {}", pairs.pairing(name).display());
        }
        ["cancel", name] => {
            pairs.cancel(name)?;
            println!("The body {name} can't come in any more.");
        }
        [] => {
            let names = pairs.names();
            println!("Paired bodies: {}", if names.is_empty() { "none yet".into() } else { names.join(", ") });
            println!("clank stackchan pair NAME\nclank stackchan cancel NAME");
        }
        _ => return Err(crate::Plain::error("Say: clank stackchan pair NAME, or: clank stackchan cancel NAME")),
    }
    Ok(())
}

#[cfg(test)]
mod tests;
