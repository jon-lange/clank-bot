use crate::config::Key;
use crate::faults::Step;
use crate::robot::Shared;
use crate::sent::{self, Kind, Reach, To};
use crate::stackchan::line::{Line, Out, Seat, Speech};
use crate::stackchan::pair::Pairs;
use crate::state::{Mood, Phase, Rest, View};
use anyhow::{Context, Result};
use botstack_audio::Uplink;
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use serde_json::{Value, json};
use std::io::{Error, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use tungstenite::handshake::server::{Callback, ErrorResponse, Request, Response};
use tungstenite::http::StatusCode;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Message, WebSocket};

pub const PATH: &str = "/botstack/v1";
pub const PROTOCOL: &str = "botstack/v1";
const TO_COME_IN: Duration = Duration::from_secs(6);
const SILENT_FOR: Duration = Duration::from_secs(20);
const TO_WRITE: Duration = Duration::from_secs(5);
const TICK: Duration = Duration::from_millis(10);
const LOOK: Duration = Duration::from_millis(30);
const CHECK_THE_KEY: Duration = Duration::from_secs(1);
const BREATHE: Duration = Duration::from_secs(1);
const COUNTED_EVERY: Duration = Duration::from_secs(600);
const LARGEST: usize = 4096;
const MOST_LETTERS: usize = 200;
const MOST_VISITORS: usize = 8;

struct Wire {
    stream: TcpStream,
    until: Instant,
    patient: bool,
}

impl Read for Wire {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        loop {
            if Instant::now() >= self.until {
                return Err(Error::new(ErrorKind::TimedOut, "the body went silent"));
            }
            match self.stream.read(into) {
                Err(problem) if matches!(problem.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                    if !self.patient {
                        return Err(ErrorKind::WouldBlock.into());
                    }
                }
                other => return other,
            }
        }
    }
}

impl Write for Wire {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.stream.write(bytes).map_err(|problem| match problem.kind() {
            ErrorKind::WouldBlock => Error::new(ErrorKind::TimedOut, "the network is too slow"),
            _ => problem,
        })
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

type Socket = WebSocket<StreamOwned<ServerConnection, Wire>>;

struct Guard<'a> {
    pairs: &'a Pairs,
    line: &'a Arc<Line>,
    guest: &'a mut Option<(Key, Seat)>,
}

impl Callback for Guard<'_> {
    fn on_request(self, request: &Request, response: Response) -> Result<Response, ErrorResponse> {
        let refuse = |status: StatusCode| {
            let mut answer = ErrorResponse::new(None);
            *answer.status_mut() = status;
            Err(answer)
        };
        let given = request.headers().get("Authorization").and_then(|value| value.to_str().ok());
        let key = Key::new(given.and_then(|value| value.strip_prefix("Bearer ")).unwrap_or_default());
        let Some(name) = self.pairs.whose(&key) else { return refuse(StatusCode::UNAUTHORIZED) };
        if request.uri().path() != PATH {
            return refuse(StatusCode::NOT_FOUND);
        }
        let Some(seat) = self.line.sit(&name) else { return refuse(StatusCode::CONFLICT) };
        *self.guest = Some((key, seat));
        Ok(response)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Shown {
    state: Value,
    mood: Value,
    caption: Value,
    sign: Value,
    sending: Value,
}

impl Shown {
    fn of(view: &View, microphone: bool) -> Self {
        let microphone = microphone && !view.muted && view.phase == Phase::Listening;
        let state = match view.phase {
            Phase::Looking => Phase::Thinking,
            phase => phase,
        };
        let mood = if view.rest == Rest::Awake { view.mood } else { Mood::Sleepy };
        let fault = view.guilt.filter(|_| view.is_guilty()).map(|step| format!("{step} failed"));
        let words = view.card.as_ref().map_or_else(
            || fault.unwrap_or_else(|| view.caption.clone()),
            |card| if card.text.is_empty() { card.title.clone() } else { format!("{}. {}", card.title, card.text) },
        );
        let caption: String = words.chars().take(MOST_LETTERS).collect();
        let sign = match (view.muted, microphone) {
            (true, _) => "muted",
            (_, true) => "listening",
            _ => "none",
        };
        Self {
            state: json!({"type": "state", "value": state.word(), "mic": microphone}),
            mood: json!({"type": "mood", "value": mood.word()}),
            caption: json!({"type": "caption", "text": caption}),
            sign: json!({"type": "sign", "value": sign}),
            sending: json!({"type": "sending", "text": view.sending.map(|one| one.to_string()).unwrap_or_default()}),
        }
    }

    fn parts(self) -> [Value; 5] {
        [self.state, self.mood, self.caption, self.sign, self.sending]
    }
}

struct Visit<'a> {
    socket: Socket,
    key: Key,
    seat: Seat,
    house: &'a House,
    shown: Shown,
    looked: Instant,
    checked: Instant,
    counted: Option<Instant>,
}

impl Visit<'_> {
    fn send(&mut self, message: Message) -> Result<()> {
        Ok(self.socket.send(message)?)
    }

    fn tell(&mut self, value: &Value) -> Result<()> {
        self.send(Message::text(value.to_string()))
    }

    fn read(&mut self) -> Result<Option<Message>> {
        match self.socket.read() {
            Ok(message) => {
                self.socket.get_mut().sock.until = Instant::now() + SILENT_FOR;
                Ok(Some(message))
            }
            Err(tungstenite::Error::Io(problem)) if problem.kind() == ErrorKind::WouldBlock => Ok(None),
            Err(tungstenite::Error::Io(problem)) if problem.kind() == ErrorKind::UnexpectedEof => {
                anyhow::bail!("it is switched off or restarts")
            }
            Err(problem) => Err(problem.into()),
        }
    }

    fn says_hello(&mut self) -> Result<()> {
        let Some(Message::Text(text)) = self.read()? else { anyhow::bail!("it did not say hello") };
        let hello: Value = serde_json::from_str(&text)?;
        let right = hello["type"] == "hello" && hello["protocol"] == PROTOCOL;
        anyhow::ensure!(right, "it speaks another language than {PROTOCOL}");
        self.tell(&json!({"type": "hello", "protocol": PROTOCOL}))
    }

    fn show(&mut self) -> Result<()> {
        self.looked = Instant::now();
        let view = self.house.robot.view();
        if view.muted {
            self.seat.let_go();
        }
        let now = Shown::of(&view, self.seat.wants_sound());
        if now != self.shown && self.counted.is_none_or(|counted| counted.elapsed() >= COUNTED_EVERY) {
            self.counted = Some(Instant::now());
            sent::begins(Kind::Face.to(To::Body), Reach::Home);
        }
        let before = std::mem::replace(&mut self.shown, now.clone());
        for (now, before) in now.parts().iter().zip(before.parts()) {
            if *now != before {
                self.tell(now)?;
            }
        }
        Ok(())
    }

    fn speak(&mut self) -> Result<()> {
        while let Some(out) = self.seat.next() {
            if matches!(out, Out::Speech(Speech::Start)) {
                self.show()?;
                sent::begins(Kind::Voice.to(To::Body), Reach::Home);
            }
            self.send(match out {
                Out::Sound(packet) => Message::binary(packet),
                Out::Speech(how) => {
                    let action = match how {
                        Speech::Start => "start",
                        Speech::End => "end",
                        Speech::Cancel => "cancel",
                    };
                    Message::text(json!({"type": "speech", "action": action}).to_string())
                }
            })?;
        }
        Ok(())
    }

    fn obey(&mut self, text: &str) {
        let Ok(news) = serde_json::from_str::<Value>(text) else { return };
        let robot = &self.house.robot;
        match (news["type"].as_str(), news["action"].as_str()) {
            (Some("talk"), Some("start")) => {
                self.seat.touched();
                robot.change(|view| view.guilt = None);
                if !robot.touch() {
                    self.seat.let_go();
                }
            }
            (Some("talk"), Some("stop")) | (Some("interrupt"), _) => {
                robot.stop_talk();
                self.seat.let_go();
            }
            (Some("played"), _) => self.seat.played(),
            _ => {}
        }
    }

    fn stay(&mut self) -> Result<()> {
        let mut ears = Uplink::new()?;
        while !self.seat.is_taken() {
            self.speak()?;
            if self.looked.elapsed() >= LOOK {
                self.show()?;
            }
            if self.checked.elapsed() >= CHECK_THE_KEY {
                self.checked = Instant::now();
                anyhow::ensure!(self.house.pairs.whose(&self.key).is_some(), "its key was cancelled");
            }
            match self.read()? {
                Some(Message::Text(text)) => self.obey(&text),
                Some(Message::Binary(packet)) if self.seat.wants_sound() && !packet.is_empty() => {
                    if let Ok(heard) = ears.decode(&packet) {
                        let (pairs, _) = heard.as_chunks::<2>();
                        let sample = |pair: &[u8; 2]| f32::from(i16::from_le_bytes(*pair)) / 32768.0;
                        self.seat.hears(pairs.iter().map(sample).collect());
                    }
                }
                _ => {}
            }
        }
        anyhow::bail!("it never said that he was heard, or the same body came in again")
    }
}

pub struct House {
    pub pairs: Pairs,
    pub line: Arc<Line>,
    pub robot: Arc<Shared>,
}

impl House {
    fn receive(&self, stream: TcpStream, lock: Arc<ServerConfig>) -> Result<()> {
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(TICK))?;
        stream.set_write_timeout(Some(TO_WRITE))?;
        let wire = Wire { stream, until: Instant::now() + TO_COME_IN, patient: true };
        let secure = StreamOwned::new(ServerConnection::new(lock)?, wire);
        let limits = WebSocketConfig::default().max_message_size(Some(LARGEST)).max_frame_size(Some(LARGEST));
        let mut guest = None;
        let guard = Guard { pairs: &self.pairs, line: &self.line, guest: &mut guest };
        let socket = tungstenite::accept_hdr_with_config(secure, guard, Some(limits));
        let socket = socket.map_err(|problem| anyhow::anyhow!("{problem}"))?;
        let (key, seat) = guest.context("nobody came in")?;
        let now = Instant::now();
        let mut visit =
            Visit { socket, key, seat, house: self, shown: Shown::default(), looked: now, checked: now, counted: None };
        visit.says_hello()?;
        visit.socket.get_mut().sock.patient = false;
        visit.show()?;
        visit.seat.ready();
        println!("His StackChan is here.");
        let gone = visit.stay();
        println!("His StackChan is gone.");
        gone
    }

    pub fn open(self, listener: TcpListener) -> Result<()> {
        let lock = self.pairs.lock()?;
        let house = Arc::new(self);
        let visitors = Arc::new(());
        std::thread::spawn(move || {
            let (_open, never) = channel::<()>();
            for stream in listener.incoming() {
                let Ok(stream) = stream else {
                    let _ = never.recv_timeout(BREATHE);
                    continue;
                };
                if Arc::strong_count(&visitors) > MOST_VISITORS {
                    continue;
                }
                let (house, lock, counted) = (house.clone(), lock.clone(), visitors.clone());
                std::thread::spawn(move || {
                    if let Err(problem) = house.receive(stream, lock) {
                        eprintln!("{}: the StackChan's link ended: {problem:#}", Step::Hearing);
                    }
                    drop(counted);
                });
            }
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sent::Sending;
    use crate::state::{Card, Sender};

    #[test]
    fn the_body_shows_his_mood_words_and_whether_he_hears() {
        let mut view = View { mood: Mood::Smug, caption: "Hi.".into(), phase: Phase::Looking, ..View::default() };
        let shown = |view: &View, microphone| Shown::of(view, microphone);
        let now = shown(&view, false);
        assert_eq!((&now.state["value"], &now.mood["value"]), (&json!("thinking"), &json!("smug")));
        assert_eq!((&now.caption["text"], &now.sign["value"]), (&json!("Hi."), &json!("none")));
        assert_eq!(shown(&view, true).state["mic"], false, "the microphone opens only while he listens");
        view.phase = Phase::Listening;
        assert_eq!(shown(&view, true).sign["value"], "listening");
        assert_eq!(now.sending["text"], "");
        view.sending = Sending::all().next();
        view.guilt = Some(Step::Weather);
        view.phase = Phase::Idle;
        let now = shown(&view, false);
        assert_eq!((&now.sending["text"], &now.caption["text"]), (&json!("Words to Grok"), &json!("Weather failed")));
        (view.muted, view.rest) = (true, Rest::Asked);
        view.card = Some(Card { title: "Tea".into(), text: "é".repeat(900), from: Sender::Clank });
        let now = shown(&view, true);
        assert_eq!((&now.sign["value"], &now.state["mic"]), (&json!("muted"), &json!(false)));
        assert_eq!(now.mood["value"], "sleepy");
        assert_eq!(now.caption["text"].as_str().unwrap().chars().count(), MOST_LETTERS);
    }
}
