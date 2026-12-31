use crate::config::Key;
use crate::sent::{self, Kind, To};
use anyhow::{Context, Result};
use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};
use std::net::{TcpStream, ToSocketAddrs};
use std::thread::JoinHandle;
use std::time::Duration;
use tungstenite::client::IntoClientRequest;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

const LONGEST_SILENCE: Duration = Duration::from_secs(5);

pub struct Live {
    socket: WebSocket<MaybeTlsStream<TcpStream>>,
    url: String,
}

pub type Opening = JoinHandle<Result<Live>>;

fn samples(bytes: &[u8]) -> Vec<f32> {
    let (pairs, _) = bytes.as_chunks::<2>();
    pairs.iter().map(|pair| f32::from(i16::from_le_bytes(*pair)) / 32768.0).collect()
}

impl Live {
    pub fn open(url: String, key: Key) -> Opening {
        std::thread::spawn(move || Self::connect(&url, &key))
    }

    fn connect(url: &str, key: &Key) -> Result<Self> {
        let mut request = url.into_client_request()?;
        request.headers_mut().insert("Authorization", key.bearer().parse()?);
        let host = request.uri().host().context("the live voice has no address")?;
        let port = request.uri().port_u16().unwrap_or(443);
        let place = (host, port).to_socket_addrs()?.next().context("the live voice was not found")?;
        sent::note(Kind::Hello.to(To::Xai), url);
        let stream = TcpStream::connect_timeout(&place, LONGEST_SILENCE)?;
        stream.set_read_timeout(Some(LONGEST_SILENCE))?;
        stream.set_write_timeout(Some(LONGEST_SILENCE))?;
        stream.set_nodelay(true)?;
        let (socket, _) = tungstenite::client_tls(request, stream).map_err(|_| anyhow::anyhow!("it did not open"))?;
        Ok(Self { socket, url: url.into() })
    }

    pub fn say(&mut self, words: &str) -> Result<()> {
        sent::note(Kind::Speech.to(To::Xai), &self.url);
        self.socket.send(Message::text(json!({"type": "text.delta", "delta": words}).to_string()))?;
        Ok(self.socket.send(Message::text(json!({"type": "text.done"}).to_string()))?)
    }

    pub fn hear(&mut self) -> Result<Option<Vec<f32>>> {
        loop {
            let Message::Text(text) = self.socket.read()? else { continue };
            let news: Value = serde_json::from_str(&text)?;
            match news["type"].as_str().unwrap_or_default() {
                "audio.delta" => {
                    let sound = BASE64_STANDARD.decode(news["delta"].as_str().unwrap_or_default())?;
                    return Ok(Some(samples(&sound)));
                }
                "audio.done" => return Ok(None),
                "error" => anyhow::bail!("the live voice said no: {}", news["message"]),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn served(answers: &'static [&'static str]) -> (Live, JoinHandle<Vec<String>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("ws://{}/", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let mut socket = tungstenite::accept(listener.accept().unwrap().0).unwrap();
            let asked = (0..2).map(|_| socket.read().unwrap().to_string()).collect();
            answers.iter().for_each(|answer| socket.send(Message::text(*answer)).unwrap());
            asked
        });
        (Live::open(url, Key::new("k")).join().unwrap().unwrap(), server)
    }

    #[test]
    fn words_go_out_and_sound_comes_back_piece_by_piece() {
        let (mut live, server) = served(&[
            r#"{"type":"audio.delta","delta":"AEAAwA=="}"#,
            r#"{"type":"something.new"}"#,
            r#"{"type":"audio.done"}"#,
        ]);
        let before = sent::count(Kind::Speech.to(To::Xai));
        live.say("[sigh] Hi.").unwrap();
        assert!(sent::count(Kind::Speech.to(To::Xai)) > before, "words went out and nobody noted it");
        assert_eq!(live.hear().unwrap(), Some(vec![0.5, -0.5]));
        assert_eq!(live.hear().unwrap(), None);
        let asked: Vec<Value> = server.join().unwrap().iter().map(|one| serde_json::from_str(one).unwrap()).collect();
        assert_eq!(asked, [json!({"type": "text.delta", "delta": "[sigh] Hi."}), json!({"type": "text.done"})]);
    }

    #[test]
    fn a_refusal_or_a_lost_connection_is_a_problem_and_not_silence() {
        for answers in [&[r#"{"type":"error","message":"no"}"#] as &[&str], &[]] {
            let (mut live, _server) = served(answers);
            live.say("Hi.").unwrap();
            assert!(live.hear().is_err());
        }
    }
}
