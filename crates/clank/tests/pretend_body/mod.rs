use anyhow::{Context, Result};
use botstack_audio::opus::{Application, Channels, Decoder, Encoder};
use botstack_audio::{DOWNLINK_RATE, UPLINK_FRAME, UPLINK_RATE};
use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::ErrorKind;
use std::net::TcpStream;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tungstenite::client::IntoClientRequest;
use tungstenite::{Message, WebSocket};

const PACKET: Duration = Duration::from_millis(60);
const TICK: Duration = Duration::from_millis(5);
const PATIENCE: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Permission {
    No,
    Asked,
    Given,
}

pub struct Pairing {
    pub key: String,
    pub certificate: String,
}

impl Pairing {
    pub fn read(text: &str) -> Result<Self> {
        let parts: Vec<_> = text.splitn(4, '\n').collect();
        let ["clank-body 1", _, key, certificate] = parts.as_slice() else { anyhow::bail!("this is no pairing") };
        Ok(Self { key: (*key).into(), certificate: (*certificate).into() })
    }
}

pub struct PretendBody {
    socket: WebSocket<StreamOwned<ClientConnection, TcpStream>>,
    encoder: Encoder,
    decoder: Decoder,
    pub questions: VecDeque<Vec<i16>>,
    asking: VecDeque<i16>,
    permission: Permission,
    pub microphone: bool,
    speaking: bool,
    owes_played: bool,
    speaks_since: Instant,
    plays_until: Instant,
    next_packet: Instant,
    pub news: Vec<(Instant, Value)>,
    pub voice: Vec<i16>,
    pub longest_gap: Duration,
    pub asked_at: Vec<Instant>,
    pub answered_at: Vec<Instant>,
}

impl PretendBody {
    pub fn come_in(address: &str, pairing: &Pairing) -> Result<Self> {
        let mut trusted = RootCertStore::empty();
        trusted.add(CertificateDer::from_pem_slice(pairing.certificate.as_bytes())?)?;
        let config = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
            .with_safe_default_protocol_versions()?
            .with_root_certificates(trusted)
            .with_no_client_auth();
        let stream = TcpStream::connect(address)?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(PATIENCE))?;
        let secure = StreamOwned::new(ClientConnection::new(Arc::new(config), "clank.local-body".try_into()?)?, stream);
        let mut request = "wss://clank.local-body/botstack/v1".into_client_request()?;
        request.headers_mut().insert("Authorization", format!("Bearer {}", pairing.key).parse()?);
        let (socket, _) = tungstenite::client(request, secure).map_err(|problem| anyhow::anyhow!("{problem}"))?;
        socket.get_ref().sock.set_read_timeout(Some(TICK))?;
        let now = Instant::now();
        let mut body = Self {
            socket,
            encoder: Encoder::new(UPLINK_RATE, Channels::Mono, Application::Voip)?,
            decoder: Decoder::new(DOWNLINK_RATE, Channels::Mono)?,
            questions: VecDeque::new(),
            asking: VecDeque::new(),
            permission: Permission::No,
            microphone: false,
            speaking: false,
            owes_played: false,
            speaks_since: now,
            plays_until: now,
            next_packet: now,
            news: Vec::new(),
            voice: Vec::new(),
            longest_gap: Duration::ZERO,
            asked_at: Vec::new(),
            answered_at: Vec::new(),
        };
        let sound = |rate: u32| json!({"codec": "opus", "rate": rate, "frame_ms": 60});
        let (mic, speaker) = (sound(UPLINK_RATE), sound(DOWNLINK_RATE));
        body.tell(
            &json!({"type": "hello", "protocol": "botstack/v1", "mic": mic, "speaker": speaker, "features": []}),
        )?;
        body.until("hello", |body| body.has("hello", "protocol", "botstack/v1"))?;
        Ok(body)
    }

    pub fn tell(&mut self, news: &Value) -> Result<()> {
        self.send(Message::text(news.to_string()))
    }

    pub fn send(&mut self, message: Message) -> Result<()> {
        Ok(self.socket.send(message)?)
    }

    pub fn touch(&mut self) -> Result<()> {
        if self.speaking || self.owes_played {
            self.speaking = false;
            return self.tell(&json!({"type": "interrupt"}));
        }
        let stops = self.permission == Permission::Given;
        self.permission = if stops { Permission::No } else { Permission::Asked };
        self.microphone = false;
        let action = if stops { "stop" } else { "start" };
        self.tell(&json!({"type": "talk", "action": action}))
    }

    pub fn packet(&mut self, sound: &[i16]) -> Result<Vec<u8>> {
        Ok(self.encoder.encode_vec(sound, 1500)?)
    }

    pub fn has(&self, kind: &str, field: &str, value: &str) -> bool {
        self.news.iter().any(|(_, news)| news["type"] == kind && news[field] == value)
    }

    pub fn last(&self, kind: &str) -> Option<&Value> {
        self.news.iter().rev().map(|(_, news)| news).find(|news| news["type"] == kind)
    }

    pub fn is_idle(&self) -> bool {
        self.last("state").is_some_and(|state| state["value"] == "idle")
    }

    pub fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) -> Result<()> {
        self.within(PATIENCE, what, done)
    }

    pub fn within(&mut self, time: Duration, what: &str, done: impl Fn(&Self) -> bool) -> Result<()> {
        let began = Instant::now();
        while !done(self) {
            anyhow::ensure!(began.elapsed() < time, "no {what} after {time:?}: {:?}", self.news);
            self.step()?;
        }
        Ok(())
    }

    pub fn stay(&mut self, time: Duration) -> Result<()> {
        let began = Instant::now();
        while began.elapsed() < time {
            self.step()?;
        }
        Ok(())
    }

    fn step(&mut self) -> Result<()> {
        match self.socket.read() {
            Ok(Message::Text(text)) => self.follow(serde_json::from_str(&text)?)?,
            Ok(Message::Binary(packet)) if self.speaking => self.play(&packet)?,
            Ok(Message::Close(_)) => anyhow::bail!("Clank closed the link"),
            Err(tungstenite::Error::Io(problem))
                if matches!(problem.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(problem) => return Err(problem).context("the link is gone"),
            Ok(_) => {}
        }
        if self.microphone && Instant::now() >= self.next_packet {
            self.speak_up()?;
        }
        if self.owes_played && Instant::now() >= self.plays_until {
            self.owes_played = false;
            self.tell(&json!({"type": "played"}))?;
        }
        Ok(())
    }

    fn play(&mut self, packet: &[u8]) -> Result<()> {
        let mut sound = vec![0i16; 5760];
        let count = self.decoder.decode(packet, &mut sound, false)?;
        self.voice.extend(&sound[..count]);
        let now = Instant::now();
        if self.plays_until > self.speaks_since {
            self.longest_gap = self.longest_gap.max(now.saturating_duration_since(self.plays_until));
        }
        self.plays_until = self.plays_until.max(now) + PACKET;
        if self.answered_at.len() < self.asked_at.len() {
            self.answered_at.push(Instant::now());
        }
        Ok(())
    }

    fn speak_up(&mut self) -> Result<()> {
        let was_asking = !self.asking.is_empty();
        let sound: Vec<i16> = (0..UPLINK_FRAME).map(|_| self.asking.pop_front().unwrap_or(0)).collect();
        let packet = self.packet(&sound)?;
        self.send(Message::binary(packet))?;
        self.next_packet += PACKET;
        if was_asking && self.asking.is_empty() {
            self.asked_at.push(Instant::now());
        }
        Ok(())
    }

    fn follow(&mut self, news: Value) -> Result<()> {
        match (news["type"].as_str(), news["value"].as_str(), news["action"].as_str()) {
            (Some("state"), Some(state), _) => {
                self.permission = match (self.permission, state) {
                    (Permission::Asked, "idle") => Permission::Asked,
                    (Permission::No, _) | (_, "idle") => Permission::No,
                    _ => Permission::Given,
                };
                let open = self.permission == Permission::Given && news["mic"] == true;
                if open && !self.microphone {
                    self.asking = self.questions.pop_front().unwrap_or_default().into();
                    self.next_packet = Instant::now();
                }
                self.microphone = open;
            }
            (Some("speech"), _, Some("start")) => {
                (self.speaking, self.owes_played, self.plays_until) = (true, false, Instant::now());
                self.speaks_since = self.plays_until;
            }
            (Some("speech"), _, Some("end")) => (self.speaking, self.owes_played) = (false, true),
            (Some("speech"), _, Some("cancel")) => {
                (self.speaking, self.owes_played, self.plays_until) = (false, true, Instant::now());
            }
            _ => {}
        }
        self.news.push((Instant::now(), news));
        Ok(())
    }
}
