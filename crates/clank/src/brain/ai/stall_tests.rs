use super::*;
use crate::brain::Brain;
use crate::brain::tests::{brain, no_photo};
use crate::web::tests::a_server_that_counts_its_lines;
use crate::{lock, sent};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::sync::mpsc::channel;
use std::time::Instant;

type Hear<'a> = &'a mut dyn FnMut(&str);
type Parts = &'static [(u64, &'static str)];

const WHY: &str = "Why is the sky blue?";
const TOO_LONG: &str = "My AI takes too long to answer. Ask me again.";
const PATIENCE: Duration = Duration::from_millis(1500);
const NEVER: Parts = &[(60_000, "[happy] Late.")];
const ONLY_OPENS: Parts = &[(0, ""), (60_000, "[happy] Late.")];
const BREAKS_OFF: Parts = &[(0, "[happy] The air"), (60_000, " scatters it.")];
const SAID_ONE: Parts = &[(0, "[happy] The air scatters it. So"), (60_000, " it is blue.")];
const AT_ONCE: Parts = &[(0, "[happy] Blue light scatters.")];

struct Hurried(Arc<dyn Ai>);

impl Ai for Hurried {
    fn model(&self) -> &str {
        self.0.model()
    }

    fn patience(&self, _: bool) -> Duration {
        PATIENCE
    }

    fn takes_one_at_a_time(&self) -> bool {
        self.0.takes_one_at_a_time()
    }

    fn ask(&self, system: &str, turns: &[Turn], photo: Option<&[u8]>) -> Result<String> {
        self.0.ask(system, turns, photo)
    }

    fn ask_aloud(&self, system: &str, turns: &[Turn], photo: Option<&[u8]>, hear: Hear) -> Result<String> {
        self.0.ask_aloud(system, turns, photo, hear)
    }

    fn ask_afresh(&self, system: &str, turns: &[Turn], photo: Option<&[u8]>, hear: Hear) -> Result<String> {
        self.0.ask_afresh(system, turns, photo, hear)
    }
}

struct Pretend {
    url: &'static str,
    asked: Arc<Mutex<Vec<String>>>,
}

fn question_on(line: &TcpStream) -> String {
    let (mut reader, mut length) = (BufReader::new(line), 0);
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).unwrap();
        if let Some((_, size)) = header.to_lowercase().split_once("content-length:") {
            length = size.trim().parse().unwrap();
        }
        if header.trim().is_empty() {
            break;
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    String::from_utf8(body).unwrap()
}

fn answers_on(mut line: &TcpStream, parts: Parts) -> std::io::Result<()> {
    let (_open, never) = channel::<()>();
    for (at, (pause, words)) in parts.iter().enumerate() {
        let _ = never.recv_timeout(Duration::from_millis(*pause));
        if at == 0 {
            line.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n")?;
        }
        write!(line, "data: {}\n\n", json!({"type": "response.output_text.delta", "delta": words}))?;
    }
    write!(line, "data: {}\n\n", json!({"type": "response.completed"}))
}

fn pretend(answers: &[Parts]) -> Pretend {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = Box::leak(format!("http://{}", door.local_addr().unwrap()).into_boxed_str());
    let (asked, answers) = (Arc::new(Mutex::new(Vec::new())), answers.to_vec());
    let heard = asked.clone();
    std::thread::spawn(move || {
        for (line, parts) in door.incoming().flatten().zip(answers) {
            lock(&heard).push(question_on(&line));
            std::thread::spawn(move || answers_on(&line, parts));
        }
    });
    Pretend { url, asked }
}

impl Pretend {
    fn ai(&self, to: To) -> Arc<dyn Ai> {
        let (site, url) = (self.url, self.url);
        Arc::new(Hurried(Arc::new(Responses { to, site, url, key: Key::new("k"), model: "m".into(), effort: "none" })))
    }

    fn requests(&self) -> usize {
        lock(&self.asked).len()
    }
}

struct Talk {
    clank: Brain,
    _folder: tempfile::TempDir,
}

fn talk(ais: Vec<Arc<dyn Ai>>) -> Talk {
    let folder = tempfile::tempdir().unwrap();
    let (mut clank, _) = brain(&folder, &[]);
    let named = ais.into_iter().zip(["Grok", "Claude"]).map(|(ai, name)| Choice { name: name.into(), ai });
    clank.ais = Ais::open(named.collect(), folder.path().join("pretend.json")).unwrap();
    Talk { clank, _folder: folder }
}

impl Talk {
    fn says(&mut self) -> (String, Duration) {
        let (began, mut early) = (Instant::now(), String::new());
        let reply = self.clank.answer_aloud(WHY, no_photo, &mut |first| early = format!("{} ", first.spoken));
        (reply.map_or_else(|problem| problem.to_string(), |reply| early + &reply.unsaid), began.elapsed())
    }
}

fn answer(answers: &[Parts]) -> (String, usize, Duration) {
    let server = pretend(answers);
    let (said, took) = talk(vec![server.ai(To::Grok)]).says();
    (said, server.requests(), took)
}

#[test]
fn an_ai_that_never_answers_is_given_up_after_two_requests() {
    for silent in [NEVER, ONLY_OPENS, BREAKS_OFF] {
        let (said, asked, took) = answer(&[silent, NEVER]);
        assert_eq!((said.as_str(), asked), (TOO_LONG, 2));
        assert!(took >= PATIENCE && took < PATIENCE * 2, "{took:?}");
    }
}

#[test]
fn another_ai_takes_over_from_one_that_never_answers() {
    let (silent, other) = (pretend(&[NEVER, NEVER]), pretend(&[AT_ONCE]));
    let (said, _) = talk(vec![silent.ai(To::Grok), other.ai(To::Claude)]).says();
    assert_eq!((said.as_str(), silent.requests(), other.requests()), ("Blue light scatters.", 2, 1));
}

#[test]
fn a_second_request_answers_when_the_first_is_silent_or_stops_in_the_middle() {
    for stalled in [NEVER, ONLY_OPENS, BREAKS_OFF] {
        let (said, asked, took) = answer(&[stalled, AT_ONCE]);
        assert_eq!((said.as_str(), asked), ("Blue light scatters.", 2));
        assert!(took < PATIENCE, "{took:?}");
    }
}

#[test]
fn the_first_request_wins_if_it_speaks_first_after_all() {
    const LATE: Parts = &[(800, "[happy] The air scatters it.")];
    let (said, asked, _) = answer(&[LATE, NEVER]);
    assert_eq!((said.as_str(), asked), ("The air scatters it.", 2));
}

#[test]
fn an_ai_that_answers_soon_enough_is_asked_once() {
    const SOON: Parts = &[(150, "[happy] The air scatters it.")];
    let (said, asked, _) = answer(&[SOON, AT_ONCE]);
    assert_eq!((said.as_str(), asked), ("The air scatters it.", 1));
}

#[test]
fn he_says_that_he_starts_again_only_if_the_new_answer_begins_differently() {
    let (said, asked, _) = answer(&[SAID_ONE, AT_ONCE]);
    assert_eq!((said.as_str(), asked), ("The air scatters it. Let me start again. Blue light scatters.", 2));
    const SAME: Parts = &[(0, "[happy] The air scatters it. So it is blue.")];
    assert_eq!(answer(&[SAID_ONE, SAME]).0, "The air scatters it. So it is blue.");
}

#[test]
fn a_long_answer_that_keeps_coming_is_heard_to_its_end() {
    const SLOWLY: Parts = &[
        (0, "[happy] Blue "),
        (200, "light "),
        (200, "scatters "),
        (200, "far "),
        (200, "more "),
        (200, "than "),
        (200, "red "),
        (200, "light "),
        (200, "ever "),
        (200, "does."),
    ];
    let (said, asked, took) = answer(&[SLOWLY, AT_ONCE]);
    assert_eq!((said.as_str(), asked), ("Blue light scatters far more than red light ever does.", 1));
    assert!(took > PATIENCE, "{took:?}");
}

#[test]
fn a_whole_answer_is_not_lost_when_the_one_he_listens_to_stops() {
    const STARTS_TWICE: Parts = &[(0, "[happy] The air"), (700, " scatters"), (60_000, " it.")];
    const SOON: Parts = &[(400, "[happy] Blue light scatters.")];
    let (said, asked, _) = answer(&[STARTS_TWICE, SOON]);
    assert_eq!((said.as_str(), asked), ("Blue light scatters.", 2));
}

#[test]
fn both_requests_are_the_same_and_both_count_as_sent() {
    let (server, words) = (pretend(&[NEVER, AT_ONCE]), Kind::Words.to(To::Xai));
    let mut talk = talk(vec![server.ai(To::Xai)]);
    talk.clank.think_ahead(WHY);
    assert_eq!(talk.says().0, "Blue light scatters.");
    let asked = lock(&server.asked);
    assert!(asked.len() == 2 && asked[0] == asked[1] && asked[0].contains(WHY), "{asked:?}");
    assert_eq!(sent::count(words), 2);
}

#[test]
fn your_own_server_is_asked_once() {
    let server = pretend(&[NEVER, AT_ONCE]);
    let own = OwnServer { url: server.url.into(), key: None, model: "llama".into() };
    let (said, _) = talk(vec![Arc::new(Hurried(Arc::new(own)))]).says();
    assert_eq!((said.as_str(), server.requests()), (TOO_LONG, 1));
}

#[test]
fn another_ai_he_talks_to_or_switches_to_cannot_stall_him_either() {
    let server = pretend(&[NEVER; 6]);
    let mut talk = talk(vec![server.ai(To::Grok)]);
    let stalled = [
        talk.clank.talk_to("Grok", "Hello").unwrap_err(),
        talk.clank.open_chat("Pip", "tea").unwrap_err(),
        talk.clank.ais.switch(&Errand::default(), "Grok").unwrap_err(),
    ];
    assert!(stalled.iter().all(|problem| problem.to_string().contains(TOO_LONG)), "{stalled:?}");
    assert_eq!(server.requests(), 6);
}

#[test]
fn only_the_second_request_opens_a_new_connection() {
    let (url, lines) = a_server_that_counts_its_lines();
    let url = Box::leak(url.into_boxed_str());
    let ai = Responses { to: To::Grok, site: url, url, key: Key::new("k"), model: "m".into(), effort: "none" };
    let opened = |afresh: bool| {
        let _ = if afresh { ai.ask_afresh("", &[], None, &mut |_| {}) } else { ai.ask("", &[], None) };
        lines.load(Ordering::Relaxed)
    };
    assert_eq!([opened(false), opened(false), opened(true)], [1, 1, 2]);
}

#[test]
fn a_timer_is_set_once_even_if_both_requests_answer() {
    const LATE: Parts = &[(600, "[happy] Tea it is. [timer: 10m | tea]")];
    const SOON: Parts = &[(150, "[happy] Tea time. [timer: 10m | green tea]")];
    let server = pretend(&[LATE, SOON]);
    let mut talk = talk(vec![server.ai(To::Grok)]);
    talk.clank.answer("Set a timer for 10 minutes for tea.", no_photo).unwrap();
    let (_open, never) = channel::<()>();
    let _ = never.recv_timeout(Duration::from_millis(300));
    let later = jiff::ZonedDateTime::now() + jiff::SignedDuration::from_mins(11);
    let rung: Vec<_> = (0..2).filter_map(|_| talk.clank.timers.due(&later).unwrap()).collect();
    assert_eq!((rung.len(), server.requests()), (1, 2), "{rung:?}");
}
