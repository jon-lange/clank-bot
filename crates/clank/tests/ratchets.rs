#![cfg(test)]

use clank::config::HOME;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const MAX_FILE_LINES: usize = 500;
const LAYERS: [&str; 121] = [
    "computer",
    "faults",
    "private",
    "store",
    "sent",
    "state",
    "errand",
    "speech",
    "phone",
    "phone::bluetooth",
    "settings",
    "config",
    "character",
    "skills",
    "fetch",
    "dials",
    "timers",
    "brain::memory",
    "brain::list",
    "brain::topics",
    "brain::orders",
    "web",
    "mcp",
    "weather",
    "house",
    "gadgets",
    "brain::asked",
    "brain::ai",
    "brain::ahead",
    "neck",
    "neck::idle",
    "bots::owners",
    "bots::new_link",
    "bots",
    "bots::coding",
    "friends",
    "brain",
    "brain::harm",
    "brain::beside",
    "brain::asking",
    "brain::keeping",
    "brain::company",
    "brain::games",
    "brain::thinking",
    "brain::promises",
    "brain::notes",
    "brain::strangers",
    "brain::introductions",
    "brain::offers",
    "brain::recall::hints",
    "brain::recall::matching",
    "brain::recall::rows",
    "brain::recall::wishes",
    "brain::recall",
    "brain::lookback",
    "brain::features",
    "brain::deeds",
    "audio::sound",
    "audio::name",
    "audio::model",
    "audio::ears",
    "audio::live",
    "audio::voice",
    "sight::camera",
    "sight::camera::webcam",
    "sight::net",
    "sight::faces",
    "sight::people",
    "sight::talker",
    "sight::things",
    "sight::prints",
    "sight::hands",
    "sight::desk",
    "sight::lookout",
    "sight::presence",
    "sight::mornings",
    "sight::doubt",
    "sight::watch",
    "face::canvas",
    "face::marks",
    "face::games",
    "face::acts",
    "face::eyes",
    "face::stage",
    "face",
    "face::desk",
    "face::fit",
    "robot::phrases",
    "robot::pokes",
    "robot::shared",
    "robot::senses",
    "robot::eyes",
    "robot::mind",
    "robot",
    "robot::company",
    "robot::answering",
    "robot::speaking",
    "robot::lookback",
    "robot::tricks",
    "robot::welcome",
    "robot::power",
    "robot::notes",
    "face::list",
    "face::panel",
    "neck::motors",
    "bots::link",
    "bots::connect",
    "checkup",
    "coder::work",
    "coder::harness",
    "coder::agent",
    "coder::robot",
    "coder",
    "body",
    "face::remote",
    "visitors",
    "stackchan::pair",
    "stackchan::line",
    "stackchan::speaker",
    "stackchan::door",
    "stackchan",
];
const TOP: &str = "face::window";
const ONLY_SHELVES: [&str; 3] = ["lib", "audio", "sight"];

fn tracked(endings: &[&str]) -> Vec<(String, String)> {
    let list = Command::new("git").args(["ls-files", "-co", "--exclude-standard"]).current_dir(HOME).output().unwrap();
    let names = String::from_utf8(list.stdout).unwrap();
    let wanted = names.lines().filter(|name| endings.iter().any(|ending| name.ends_with(ending)));
    let wanted = wanted.filter(|name| !name.starts_with("vendor/"));
    let there = wanted.filter(|name| Path::new(HOME).join(name).exists());
    there.map(|name| (name.to_owned(), fs::read_to_string(Path::new(HOME).join(name)).unwrap())).collect()
}

fn is_comment(path: &str, line: &str) -> bool {
    let line = line.trim_start();
    if [".sh", ".yml", ".toml"].iter().any(|ending| path.ends_with(ending)) {
        return line.starts_with('#') && !line.starts_with("#!") || line.contains("  # ");
    }
    line.starts_with("//")
        || line.starts_with("/*")
        || [";", ",", "{"].iter().any(|end| line.contains(&format!("{end} // ")))
}

#[test]
fn code_explains_itself_without_comments_or_suppressions() {
    let sources = tracked(&[".rs", ".sh", ".mjs", ".yml", ".toml"]);
    assert!(sources.len() > 30, "the ratchet read too few files");
    for (path, text) in sources {
        assert!(text.lines().count() <= MAX_FILE_LINES, "{path} is over {MAX_FILE_LINES} lines; split it by concern");
        if let Some(line) = text.lines().find(|line| is_comment(&path, line)) {
            panic!("{path}: say this in a name, a type, a test or an error message instead: {line}");
        }
        for banned in ["#[allow", "#[expect", "#![allow"] {
            let itself = path.ends_with("tests/ratchets.rs");
            assert!(itself || !text.contains(banned), "{path} contains {banned}; fix what the lint found");
        }
    }
}

#[test]
fn github_can_read_every_command_of_its_checks() {
    let workflows = tracked(&[".yml"]);
    assert!(!workflows.is_empty(), "the ratchet found no workflow");
    for (path, text) in workflows {
        for command in text.lines().filter_map(|line| line.trim_start().strip_prefix("- run: ")) {
            let is_plain = !command.starts_with(['"', '\'', '|', '>']);
            let breaks_off = command.ends_with(':') || command.contains(": ") || command.contains(" #");
            assert!(!(is_plain && breaks_off), "{path}: put quotes around this command: {command}");
        }
    }
}

fn module(path: &str) -> Option<String> {
    let inside = path.strip_prefix("crates/clank/src/")?.strip_suffix(".rs")?;
    let kept = inside.strip_suffix("/mod").unwrap_or(inside);
    (!kept.ends_with("tests") && kept != "main").then(|| kept.replace('/', "::"))
}

fn rank(module: &str) -> Option<usize> {
    LAYERS.iter().chain([&TOP]).position(|known| *known == module)
}

fn used(text: &str) -> Vec<String> {
    let paths = working_part(text).split("crate::").skip(1);
    let parts = paths.map(|rest| rest.split(|c: char| !c.is_alphanumeric() && c != ':' && c != '_').next().unwrap());
    let named = parts.map(|path| {
        let mut words = path.split("::");
        let (first, second) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
        let whole = format!("{first}::{second}");
        if rank(&whole).is_some() { whole } else { first.to_owned() }
    });
    named.collect()
}

#[test]
fn modules_only_use_earlier_layers() {
    let modules = tracked(&[".rs"]).into_iter().filter_map(|(path, text)| Some((module(&path)?, text)));
    let modules: Vec<_> = modules.filter(|(name, _)| !ONLY_SHELVES.contains(&name.as_str())).collect();
    assert_eq!(modules.len(), LAYERS.len() + 1, "the layer order names a module that is gone");
    for (name, text) in modules {
        let own = rank(&name).unwrap_or_else(|| panic!("place {name} in the layer order in tests/ratchets.rs"));
        assert!(!text.contains("super::super"), "{name}: name the module from crate:: so its layer is checked");
        for other in used(&text) {
            let higher = rank(&other).is_some_and(|place| place > own);
            assert!(!higher, "{name} cannot use {other}, which is above it; pass in what it needs instead");
        }
    }
}

#[test]
fn only_the_screen_on_the_robot_can_press_turn_off() {
    let presses = |(path, text): (String, String)| {
        let real = working_part(&text).contains(".press_turn_off(");
        (real && !path.contains("tests")).then_some(path)
    };
    let found: Vec<_> = tracked(&[".rs"]).into_iter().filter_map(presses).collect();
    assert_eq!(found, ["crates/clank/src/face/panel.rs"], "a phone, a Bot or a program could turn him off");
}

#[test]
fn only_the_screen_on_the_robot_shows_his_notes() {
    for (sign, place) in [
        (".show_on_his_own_screen(", vec!["crates/clank/src/face/window.rs"]),
        (".open_notes(", vec!["crates/clank/src/face/panel.rs"]),
        ("list::draw(", vec!["crates/clank/src/face/window.rs"]),
    ] {
        let found: Vec<_> = holders(&[sign]).into_iter().map(|(path, _)| path).collect();
        assert_eq!(found, place, "a phone, a StackChan, a Bot or another robot could show his notes");
    }
}

#[test]
fn only_a_computer_without_a_stackchan_opens_its_own_microphone_or_camera() {
    let opens = |sign: &str| {
        let real = |text: &str| text.split("#[cfg(test)]").next().unwrap_or_default().contains(sign);
        let sources = tracked(&[".rs"]).into_iter().filter(|(path, _)| path.starts_with("crates/clank/src/"));
        sources
            .filter(|(_, text)| real(text))
            .map(|(path, _)| path.replace("crates/clank/src/", ""))
            .collect::<Vec<_>>()
    };
    assert_eq!(opens("default_input_device"), ["audio/sound.rs"]);
    assert_eq!(opens("ThisRoom"), ["audio/ears.rs", "audio/sound.rs", "checkup.rs"], "ask the body for its microphone");
    assert_eq!(opens("Lens {"), ["sight/camera.rs"], "ask camera::of(config), which knows a body without a camera");
}

fn headings(text: &str) -> Vec<String> {
    let titles = text.lines().filter(|line| line.starts_with('#')).map(|line| line.trim_start_matches('#').trim());
    let kept =
        titles.map(|title| title.to_lowercase().replace(|c: char| !c.is_alphanumeric() && !" -".contains(c), ""));
    kept.map(|title| title.replace(' ', "-")).collect()
}

#[test]
fn every_link_in_the_documents_leads_somewhere() {
    let documents = tracked(&[".md"]);
    assert!(documents.len() > 3, "the ratchet read too few documents");
    for (path, text) in documents {
        let folder = PathBuf::from(HOME).join(&path);
        let links = text.split("](").skip(1).filter_map(|rest| rest.split(')').next());
        for link in links.filter(|link| !link.starts_with("http")) {
            let (file, heading) = link.split_once('#').unwrap_or((link, ""));
            let place = if file.is_empty() { folder.clone() } else { folder.with_file_name(file) };
            assert!(place.exists(), "{path} links to {link}, which is not there");
            let found =
                heading.is_empty() || headings(&fs::read_to_string(&place).unwrap()).contains(&heading.to_owned());
            assert!(found, "{path} links to {link}, but that page has no such heading");
        }
    }
}

fn working_part(text: &str) -> &str {
    let mark = "#[cfg(test)]\n";
    let opens_the_tests = |at: usize| {
        let next = text[at + mark.len()..].lines().next().unwrap_or_default();
        next.trim_start_matches("pub ").starts_with("mod ") && next.ends_with('{')
    };
    let tests = text.match_indices(mark).map(|(at, _)| at).find(|at| opens_the_tests(*at));
    &text[..tests.unwrap_or(text.len())]
}

fn holders(marks: &[&str]) -> Vec<(String, String)> {
    let inside = |path: &str| path.starts_with("crates/clank/src/") && !path.contains("tests");
    let holds = |text: &str| marks.iter().any(|mark| working_part(text).contains(mark));
    tracked(&[".rs"]).into_iter().filter(|(path, text)| inside(path) && holds(text)).collect()
}

#[test]
fn only_a_block_of_tests_at_the_end_is_left_out_of_what_the_ratchets_read() {
    let work = "#[cfg(test)]\nmod tests;\n#[cfg(test)]\nfn helper() {}\nfn leak() { ureq::get(x) }\n";
    for block in ["mod tests {", "pub mod tests {"] {
        assert_eq!(working_part(&format!("{work}#[cfg(test)]\n{block}\n    TcpStream\n}}\n")), work);
    }
    assert_eq!(working_part(work), work);
}

#[test]
fn nothing_goes_out_except_where_it_is_noted_in_the_list_of_what_he_sent() {
    let ways_out = [
        "ureq",
        "tungstenite",
        "TcpStream",
        "UdpSocket",
        "UnixStream",
        "tokio::net",
        "reqwest",
        "hyper",
        "RoleClient",
        "axum::Router",
        "bluer",
    ];
    let src = |name: &&str| format!("crates/clank/src/{name}");
    let known = [
        "audio/live.rs",
        "bots/link.rs",
        "coder/robot.rs",
        "face/remote.rs",
        "fetch.rs",
        "mcp.rs",
        "phone/bluetooth.rs",
        "stackchan/door.rs",
        "visitors.rs",
        "web.rs",
    ];
    let found = holders(&ways_out);
    let names: Vec<_> = found.iter().map(|(path, _)| path.clone()).collect();
    assert_eq!(names, known.iter().map(src).collect::<Vec<_>>(), "send it through web.rs, which notes what goes out");
    let only_reads_the_phone = src(&"phone/bluetooth.rs");
    for (path, text) in found.iter().filter(|(path, _)| *path != only_reads_the_phone) {
        let notes = ["sent::note(", "sent::begins("].iter().any(|call| working_part(text).contains(call));
        assert!(notes, "{path} sends something and does not call sent::note with its kind");
    }
    let web = &found.iter().find(|(path, _)| path.ends_with("/web.rs")).unwrap().1;
    let sends = ["AGENT.", "ureq::get(", "ureq::post("].iter().map(|call| web.matches(call).count()).sum::<usize>();
    assert_eq!(sends, web.matches("sent::note(").count(), "a request in web.rs is not noted");
}

#[test]
fn no_new_program_is_started_before_someone_asked_what_it_sends() {
    let known = [
        "/bin/kill",
        "/usr/bin/caffeinate",
        "claude",
        "clip",
        "cloudflared",
        "espeak-ng",
        "git",
        "pbcopy",
        "powershell",
        "rpicam-still",
        "rpicam-vid",
        "say",
        "ssh",
        "stty",
        "sudo",
        "tailscale",
        "vcgencmd",
    ];
    for (path, text) in holders(&["Command::new(\""]) {
        let started = working_part(&text).split("Command::new(\"").skip(1).filter_map(|rest| rest.split('"').next());
        for program in started {
            assert!(
                known.contains(&program),
                "{path} starts {program}. If it sends something, note it with sent::begins"
            );
        }
    }
}
