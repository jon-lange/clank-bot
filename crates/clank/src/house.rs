use crate::config::HouseLink;
use crate::faults::Step;
use crate::sent::{Kind, To};
use crate::{Plain, web};
use anyhow::Result;
use serde_json::{Value, json};
use std::sync::Arc;

const KINDS: [&str; 5] = ["light", "switch", "fan", "scene", "input_boolean"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    id: String,
    kind: &'static str,
    name: String,
}

impl Device {
    pub fn read(id: &str) -> Option<Self> {
        let id = id.trim().to_lowercase();
        let (kind, name) = id.split_once('.')?;
        let kind = KINDS.into_iter().find(|known| *known == kind)?;
        let plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';
        let good = !name.is_empty() && name.chars().all(plain);
        good.then(|| Self { kind, name: name.replace('_', " "), id: id.clone() })
    }
}

type Send = dyn Fn(&str, &str, &Value) -> Result<u16> + std::marker::Send + Sync;

#[derive(Clone)]
pub struct House {
    link: Option<HouseLink>,
    devices: Vec<Device>,
    send: Arc<Send>,
}

impl House {
    pub fn new(link: Option<HouseLink>) -> Self {
        Self::through(
            link,
            Box::new(|url, key, body| {
                let order = Kind::Order.to(To::SmartHome);
                Ok(web::post(order, url, &[("Authorization", key)], body)?.status().into())
            }),
        )
    }

    pub fn through(link: Option<HouseLink>, send: Box<Send>) -> Self {
        let listed = link.iter().flat_map(|link| &link.devices);
        let known = listed.filter_map(|id| {
            let device = Device::read(id);
            if device.is_none() {
                eprintln!("Clank can't switch {id}. He knows {}.", KINDS.join(", "));
            }
            device
        });
        Self { devices: known.collect(), link, send: send.into() }
    }

    pub fn names(&self) -> Vec<&str> {
        self.devices.iter().map(|device| device.name.as_str()).collect()
    }

    pub fn is_asked(&self, said: &str) -> bool {
        let said = said.to_lowercase();
        let words: Vec<_> = said.split(|letter: char| !letter.is_alphanumeric()).collect();
        let usual = ["light", "lights", "lamp", "lamps", "dim", "brighter", "darker", "turn", "switch"];
        words.iter().any(|word| usual.contains(word))
            || self.names().iter().any(|name| name.split(' ').any(|part| part.len() > 3 && words.contains(&part)))
    }

    pub fn set(&self, name: &str, value: &str) -> Result<()> {
        let device = self.devices.iter().find(|device| device.name.eq_ignore_ascii_case(name.trim()));
        let (Some(link), Some(device)) = (&self.link, device) else {
            return Err(Plain::refusal(format!("But {name} isn't on my list of things I may switch.")));
        };
        if !web::keeps_a_key_safe(&link.url) {
            return Err(Plain::error("But the address of my smart home isn't a safe one."));
        }
        let mut body = json!({"entity_id": device.id});
        let value = value.trim().trim_end_matches('%').to_lowercase();
        let turn = match (value.as_str(), value.parse::<u8>()) {
            ("on", _) => "turn_on",
            ("off", _) if device.kind != "scene" => "turn_off",
            (_, Ok(percent @ 0..=100)) if device.kind == "light" => {
                body["brightness_pct"] = json!(percent);
                "turn_on"
            }
            _ => return Err(Plain::refusal(format!("But I can't do that with {name}."))),
        };
        let url = format!("{}/api/services/{}/{turn}", link.url.trim_end_matches('/'), device.kind);
        match (self.send)(&url, &link.key.bearer(), &body) {
            Ok(200) => Ok(()),
            Ok(401 | 403) => Err(Plain::error("But my smart home didn't accept the key.")),
            Ok(_) => Err(Plain::error(format!("But my smart home couldn't do that with {name}."))),
            Err(problem) => {
                eprintln!("{}: {problem:#}", Step::SmartHome);
                Err(Plain::error("But I couldn't reach my smart home."))
            }
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::config::Key;
    use crate::lock;
    use std::sync::Mutex;

    pub type Sent = Arc<Mutex<Vec<(String, Value)>>>;

    pub fn house(url: &str, answer: u16) -> (House, Sent) {
        let ids = ["light.desk_lamp", "switch.coffee_machine", "scene.movie_night"];
        let devices = ids.map(str::to_owned).to_vec();
        let sent = Sent::default();
        let kept = sent.clone();
        let link = HouseLink { url: url.into(), key: Key::new("k"), devices };
        let send = move |url: &str, key: &str, body: &Value| {
            assert_eq!(key, "Bearer k");
            lock(&kept).push((url.to_owned(), body.clone()));
            Ok(answer)
        };
        (House::through(Some(link), Box::new(send)), sent)
    }

    #[test]
    fn only_listed_and_harmless_kinds_of_things_can_be_switched() {
        for id in ["lock.front_door", "cover.garage", "alarm_control_panel.home", "light.", "light.a/b", "lamp"] {
            assert_eq!(Device::read(id), None, "{id}");
        }
        let (house, sent) = house("http://homeassistant.local:8123/", 200);
        assert_eq!(house.names(), ["desk lamp", "coffee machine", "movie night"]);
        house.set("Desk Lamp", "off").unwrap();
        house.set("desk lamp", "40%").unwrap();
        house.set("movie night", "on").unwrap();
        for (name, value) in
            [("front door", "on"), ("coffee machine", "40"), ("movie night", "off"), ("desk lamp", "blue")]
        {
            assert!(house.set(name, value).is_err(), "{name} {value}");
        }
        let service = "http://homeassistant.local:8123/api/services";
        assert_eq!(
            *lock(&sent),
            [
                (format!("{service}/light/turn_off"), json!({"entity_id": "light.desk_lamp"})),
                (format!("{service}/light/turn_on"), json!({"entity_id": "light.desk_lamp", "brightness_pct": 40})),
                (format!("{service}/scene/turn_on"), json!({"entity_id": "scene.movie_night"})),
            ]
        );
    }

    #[test]
    fn the_key_never_leaves_the_home_network_in_the_open() {
        for (url, safe) in [
            ("http://192.168.1.5:8123", true),
            ("http://localhost:8123", true),
            ("https://home.example", true),
            ("http://home.example", false),
            ("http://8.8.8.8", false),
            ("http://a.local@evil.example", false),
        ] {
            let (house, sent) = house(url, 200);
            assert_eq!((house.set("desk lamp", "on").is_ok(), lock(&sent).len()), (safe, usize::from(safe)), "{url}");
        }
    }

    #[test]
    fn a_refusal_is_said_out_loud() {
        let problem = |answer| house("https://home.example", answer).0.set("desk lamp", "on").unwrap_err().to_string();
        assert!(problem(401).contains("key") && problem(500).contains("couldn't"));
        assert!(House::new(None).set("desk lamp", "on").is_err() && House::new(None).names().is_empty());
        let house = house("https://home.example", 200).0;
        assert!(
            house.is_asked("Make some coffee.")
                && house.is_asked("Lights off!")
                && !house.is_asked("What's on my mind?")
        );
    }
}
