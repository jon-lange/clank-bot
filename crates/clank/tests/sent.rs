#![cfg(test)]

use axum::Router;
use axum::http::StatusCode;
use clank::bots::link::{Door, serve};
use clank::bots::{Bots, Web};
use clank::brain::ai::Ais;
use clank::brain::memory::{Role, Turn};
use clank::config::{Config, Settings};
use clank::gadgets::Gadgets;
use clank::house::House;
use clank::{friends::Friends, sent};
use std::sync::{Arc, Mutex};

const MARK: &str = "marzipan";

#[test]
fn everything_he_sends_is_on_the_list_and_nothing_that_was_in_it() {
    let folder = tempfile::tempdir().unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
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
    ] {
        assert!(list.contains(line), "{line} is missing from:\n{list}");
    }
    for told in [list, saved, sent::today().unwrap()] {
        assert!(!told.to_lowercase().contains(MARK) && !told.contains("127.0.0.1"), "{told}");
    }
}
