#![cfg(test)]

use axum::Router;
use axum::http::StatusCode;
use clank::bots::link::{Door, for_this_computer, serve};
use clank::bots::{Bots, Web};
use clank::brain::ai::Ais;
use clank::brain::memory::{Role, Turn};
use clank::config::{BotLink, Config, Settings};
use clank::gadgets::Gadgets;
use clank::house::House;
use clank::{friends::Friends, robot::Shared, sent};
use std::path::Path;
use std::sync::{Arc, Mutex, mpsc::channel};

const MARK: &str = "marzipan";

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn a_helper_on_another_computer_asks_for_its_job(home: &Path) {
    let links = Box::new(|| vec![BotLink::coder("Sam")]);
    let bots = Arc::new(Bots::open(links, Box::new(Web), home.join("coder-jobs.json")).unwrap());
    bots.meet(Some("Sam"));
    bots.give_the_coder(MARK).unwrap();
    let port = free_port();
    let shared = Arc::new(Shared::new(bots, channel().0));
    let _server = serve(vec![Door::private(port, for_this_computer(shared))]).unwrap();
    for _ in 0..3 {
        let mut job = ureq::get(format!("http://127.0.0.1:{port}/coder")).call().unwrap();
        assert!(job.body_mut().read_to_string().unwrap().contains(MARK));
    }
}

#[test]
fn everything_he_sends_is_on_the_list_and_nothing_that_was_in_it() {
    let folder = tempfile::tempdir().unwrap();
    let port = free_port();
    let got = Arc::new(Mutex::new(String::new()));
    let heard = got.clone();
    let accept = move |path: axum::http::Uri, body: String| {
        heard.lock().unwrap().push_str(&format!("{path} {body}\n"));
        let answer = r#"{"choices":[{"message":{"content":"marzipan"}}]}"#;
        async move { (StatusCode::OK, [("content-type", "application/json")], answer) }
    };
    let _server = serve(vec![Door::private(port, Router::new().fallback(accept))]).unwrap();
    let here = format!("http://127.0.0.1:{port}/{MARK}");
    let settings = [
        format!(
            "CLANK_AI=own\nCLANK_OWN_URL={here}\nCLANK_OWN_MODEL={MARK}\nCLANK_OWN_NAME={MARK}\nCLANK_OWN_KEY={MARK}"
        ),
        format!("GROK_BOT_MARZIPAN_URL={here}\nGROK_BOT_MARZIPAN_KEY={MARK}"),
        format!("CLANK_HOUSE_URL={here}\nCLANK_HOUSE_KEY={MARK}\nCLANK_HOUSE_DEVICES=light.{MARK}"),
        format!(
            "CLANK_GADGET_MARZIPAN_URL={here}\nCLANK_GADGET_MARZIPAN_KEY={MARK}\nCLANK_GADGET_MARZIPAN_TOOLS={MARK}"
        ),
        format!("CLANK_FRIEND_MARZIPAN_URL={here}\nCLANK_FRIEND_MARZIPAN_KEY={MARK}"),
    ];
    let config = Config::from_settings(folder.path(), &Settings::parse(&settings.join("\n")));
    let file = config.data("sent.json");
    sent::keep_in(file.clone());

    let ais = Ais::from_config(&config).unwrap();
    let turns = [Turn::new(Role::User, MARK)];
    for photo in [None, Some(MARK.as_bytes())] {
        assert_eq!(ais.now().unwrap().ai.ask(MARK, &turns, photo).unwrap(), MARK);
    }
    let links = config.bots.clone();
    let bots = Bots::open(Box::new(move || links.clone()), Box::new(Web), config.data("jobs.json")).unwrap();
    bots.send(MARK, MARK).unwrap();
    House::new(config.house.clone()).set(MARK, "on").unwrap();
    Gadgets::from_links(&config.gadgets).look(&clank::faults::Faults::default());
    let friend = Friends::from_links(&config.friends).find(MARK).unwrap();
    let _ = friend.call("chat", serde_json::Map::new());
    a_helper_on_another_computer_asks_for_its_job(folder.path());
    sent::finish();

    assert!(got.lock().unwrap().matches(MARK).count() > 8, "the pretend servers were never asked");
    let (list, saved) = (sent::list().unwrap(), std::fs::read_to_string(file).unwrap());
    for line in [
        "Words to your own AI, on this computer, once",
        "Photo to your own AI, on this computer, once",
        "Job to a Bot, on this computer, once",
        "Order to Home Assistant, on this computer, once",
        "Hello without words to a gadget, on this computer, once",
        "Chat to another robot, on this computer, once",
        "Request to your computer, at home, once",
    ] {
        assert!(list.contains(line), "{line} is missing from:\n{list}");
    }
    for told in [list, saved, sent::today().unwrap()] {
        assert!(!told.to_lowercase().contains(MARK) && !told.contains("127.0.0.1"), "{told}");
    }
}
