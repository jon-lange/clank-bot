use crate::Plain;
pub use crate::brain::asked::{Ai, Asked};
use crate::brain::memory::{Role, Turn};
use crate::config::{Config, Key, Provider};
use crate::errand::Errand;
use crate::faults::Step;
use crate::sent::{Kind, Parcel, To};
use crate::web::Line;
use crate::{speech, store, web};
use anyhow::Result;
use base64::{Engine, prelude::BASE64_STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const GUEST_RULES: &str = "Your words are spoken aloud by a small desk robot, so answer in one to three short sentences \
of plain speech, with no lists, markdown, links or emoji.";

const USUAL_PATIENCE: Duration = Duration::from_secs(10);
const PATIENCE_WITH_A_THINKER: Duration = Duration::from_secs(30);

fn parcel(photo: Option<&[u8]>, to: To) -> Parcel {
    if photo.is_some() { Kind::Photo } else { Kind::Words }.to(to)
}

fn messages(turns: &[Turn], picture: Option<Value>, text_type: &str) -> Vec<Value> {
    let mut messages: Vec<Value> = turns.iter().map(|turn| json!(turn)).collect();
    if let (Some(picture), Some(last)) = (picture, messages.last_mut()) {
        last["content"] = json!([picture, {"type": text_type, "text": last["content"]}]);
    }
    messages
}

struct Responses {
    to: To,
    site: &'static str,
    url: &'static str,
    key: Key,
    model: String,
    effort: &'static str,
}

impl Responses {
    fn body(&self, system: &str, turns: &[Turn], photo: Option<&[u8]>) -> Value {
        let picture = photo.map(|photo| {
            let data = BASE64_STANDARD.encode(photo);
            json!({"type": "input_image", "image_url": format!("data:image/jpeg;base64,{data}")})
        });
        json!({
            "model": self.model, "instructions": system, "input": messages(turns, picture, "input_text"),
            "store": false, "stream": true, "prompt_cache_key": "clank", "reasoning": {"effort": self.effort},
        })
    }

    fn ask_over(
        &self,
        line: Line,
        system: &str,
        turns: &[Turn],
        photo: Option<&[u8]>,
        hear: &mut dyn FnMut(&str),
    ) -> Result<String> {
        let (key, body) = (self.key.bearer(), self.body(system, turns, photo));
        let headers = [("Authorization", key.as_str())];
        read_aloud(web::events(web::ask(line, parcel(photo, self.to), self.url, &headers, &body)?), hear)
    }
}

fn whole(mut answer: web::Answer) -> Result<Value> {
    Ok(answer.body_mut().read_json()?)
}

fn joined(parts: &Value) -> String {
    let parts = parts.as_array().into_iter().flatten();
    parts.filter_map(|part| part["text"].as_str()).collect()
}

fn read_aloud(events: impl Iterator<Item = Result<Value>>, hear: &mut dyn FnMut(&str)) -> Result<String> {
    let mut said = String::new();
    for event in events {
        let event = event?;
        match event["type"].as_str().unwrap_or_default() {
            "response.output_item.added" if event["item"]["type"] == "message" => said.clear(),
            "response.output_text.delta" => {
                said += event["delta"].as_str().unwrap_or_default();
                hear(&said);
            }
            "response.completed" | "response.incomplete" => return Ok(said),
            "response.failed" | "error" => anyhow::bail!("the AI gave up in the middle of its answer"),
            _ => {}
        }
    }
    anyhow::bail!("the AI's answer was cut short")
}

impl Ai for Responses {
    fn model(&self) -> &str {
        &self.model
    }

    fn ask(&self, system: &str, turns: &[Turn], photo: Option<&[u8]>) -> Result<String> {
        self.ask_aloud(system, turns, photo, &mut |_| {})
    }

    fn ask_aloud(
        &self,
        system: &str,
        turns: &[Turn],
        photo: Option<&[u8]>,
        hear: &mut dyn FnMut(&str),
    ) -> Result<String> {
        self.ask_over(Line::Kept, system, turns, photo, hear)
    }

    fn ask_afresh(
        &self,
        system: &str,
        turns: &[Turn],
        photo: Option<&[u8]>,
        hear: &mut dyn FnMut(&str),
    ) -> Result<String> {
        self.ask_over(Line::Fresh, system, turns, photo, hear)
    }

    fn patience(&self, with_photo: bool) -> Duration {
        if with_photo || self.effort != "none" { PATIENCE_WITH_A_THINKER } else { USUAL_PATIENCE }
    }

    fn get_ready(&self) {
        web::get_ready(self.to, self.site);
    }
}

struct Claude {
    key: Key,
    model: String,
}

impl Ai for Claude {
    fn model(&self) -> &str {
        &self.model
    }

    fn ask(&self, system: &str, turns: &[Turn], photo: Option<&[u8]>) -> Result<String> {
        self.ask_over(Line::Kept, system, turns, photo)
    }

    fn ask_afresh(
        &self,
        system: &str,
        turns: &[Turn],
        photo: Option<&[u8]>,
        _: &mut dyn FnMut(&str),
    ) -> Result<String> {
        self.ask_over(Line::Fresh, system, turns, photo)
    }

    fn patience(&self, _: bool) -> Duration {
        PATIENCE_WITH_A_THINKER
    }
}

impl Claude {
    fn ask_over(&self, line: Line, system: &str, turns: &[Turn], photo: Option<&[u8]>) -> Result<String> {
        let picture = photo.map(|photo| {
            let source = json!({"type": "base64", "media_type": "image/jpeg", "data": BASE64_STANDARD.encode(photo)});
            json!({"type": "image", "source": source})
        });
        let messages = messages(turns, picture, "text");
        let body = json!({"model": self.model, "max_tokens": 1024, "system": system, "messages": messages});
        let headers = [("x-api-key", self.key.reveal()), ("anthropic-version", "2023-06-01")];
        let url = "https://api.anthropic.com/v1/messages";
        let answer = web::ask(line, parcel(photo, To::Claude), url, &headers, &body)?;
        Ok(joined(&whole(answer)?["content"]))
    }
}

struct Demo;

impl Ai for Demo {
    fn model(&self) -> &str {
        "a demo with no AI connected"
    }

    fn ask(&self, _: &str, turns: &[Turn], photo: Option<&[u8]>) -> Result<String> {
        let said = turns.last().map_or("", |turn| turn.content.as_str());
        let wants_eyes =
            ["look", "what is this", "what's this"].iter().any(|words| said.to_lowercase().contains(words));
        Ok(match (photo, wants_eyes) {
            (Some(_), _) => "[surprised] I took a photo, but I need an AI key to tell you what it shows.".into(),
            (None, true) => "[look]".into(),
            (None, false) => format!("[happy] I heard you say: \"{said}\". Add an AI key and I can really answer."),
        })
    }
}

struct OwnServer {
    url: String,
    key: Option<Key>,
    model: String,
}

impl Ai for OwnServer {
    fn model(&self) -> &str {
        &self.model
    }

    fn takes_one_at_a_time(&self) -> bool {
        true
    }

    fn ask(&self, system: &str, turns: &[Turn], photo: Option<&[u8]>) -> Result<String> {
        let picture = photo.map(|photo| {
            let data = BASE64_STANDARD.encode(photo);
            json!({"type": "image_url", "image_url": {"url": format!("data:image/jpeg;base64,{data}")}})
        });
        let mut all = vec![json!({"role": "system", "content": system})];
        all.extend(messages(turns, picture, "text"));
        let key = self.key.as_ref().map(Key::bearer);
        let headers: Vec<_> = key.iter().map(|key| ("Authorization", key.as_str())).collect();
        let url = format!("{}/chat/completions", self.url.trim_end_matches('/'));
        let body = json!({"model": self.model, "messages": all});
        let answer = whole(web::ask(Line::Kept, parcel(photo, To::OwnAi), &url, &headers, &body)?)?;
        Ok(without_thoughts(answer["choices"][0]["message"]["content"].as_str().unwrap_or_default()).into())
    }
}

fn connect(config: &Config, provider: &Provider) -> Option<Arc<dyn Ai>> {
    let chosen = config.model.clone().filter(|_| *provider == config.provider);
    let model = |usual: &str| chosen.clone().unwrap_or_else(|| usual.into());
    Some(match provider {
        Provider::Grok => Arc::new(Responses {
            to: To::Grok,
            site: "https://api.x.ai",
            url: "https://api.x.ai/v1/responses",
            key: config.grok_key.clone()?,
            model: model("grok-4.3"),
            effort: if chosen.is_some() { "low" } else { "none" },
        }),
        Provider::OpenAi => Arc::new(Responses {
            to: To::OpenAi,
            site: "https://api.openai.com",
            url: "https://api.openai.com/v1/responses",
            key: config.openai_key.clone()?,
            model: model("gpt-6-luna"),
            effort: "low",
        }),
        Provider::Claude => Arc::new(Claude { key: config.claude_key.clone()?, model: model("claude-haiku-5-5") }),
        Provider::Own => {
            let own = config.own.clone()?;
            Arc::new(OwnServer { url: own.url, key: own.key, model: model(&own.model) })
        }
        Provider::Demo => Arc::new(Demo),
    })
}

pub struct Choice {
    pub name: String,
    pub ai: Arc<dyn Ai>,
}

#[derive(Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    chosen: String,
    instead_of: String,
}

pub struct Ais {
    all: Vec<Choice>,
    usual: String,
    saved: Saved,
    path: PathBuf,
}

fn usual_name(wanted: &str) -> &str {
    match wanted {
        "openai" | "gpt" => "chatgpt",
        "anthropic" => "claude",
        "xai" => "grok",
        other => other,
    }
}

fn is_ready(ai: &Arc<dyn Ai>, errand: &Errand) -> Result<String> {
    let turns = vec![Turn::new(Role::User, "Ready?")];
    Asked::start(ai.clone(), "Answer with one word.".into(), turns, None).finish(errand, &mut |_| {})
}

fn without_thoughts(answer: &str) -> &str {
    match answer.rsplit_once("</think>") {
        Some((_, said)) => said.trim_start(),
        None if answer.trim_start().starts_with("<think>") => "",
        None => answer,
    }
}

impl Ais {
    pub fn open(all: Vec<Choice>, path: PathBuf) -> Result<Self> {
        let usual = all.first().map(|choice| choice.name.clone()).unwrap_or_default();
        Ok(Self { all, usual, saved: store::load(&path)?, path })
    }

    pub fn from_config(config: &Config) -> Result<Self> {
        let others = [Provider::Grok, Provider::OpenAi, Provider::Claude, Provider::Own];
        let others = others.into_iter().filter(|provider| *provider != config.provider);
        let all = std::iter::once(config.provider).chain(others);
        let connected = all.filter_map(|one| Some(Choice { name: config.ai_name(one), ai: connect(config, &one)? }));
        Self::open(connected.collect(), config.data("ai.json"))
    }

    pub fn now(&self) -> Result<&Choice> {
        let chosen = self.all.iter().find(|one| self.saved.instead_of == self.usual && one.name == self.saved.chosen);
        chosen.or(self.all.first()).ok_or_else(|| Plain::error("I have no AI yet. Add a key to my settings."))
    }

    pub fn first_answer(&self, errand: &Errand, mut ask: impl FnMut(&Choice) -> Result<String>) -> Result<String> {
        let now = self.now()?;
        let mut answer = ask(now);
        for other in self.all.iter().filter(|other| other.name != now.name) {
            let Err(problem) = &answer else { break };
            errand.check()?;
            eprintln!("{}: {} can't answer ({problem}), so {} is asked.", Step::Thinking, now.name, other.name);
            answer = ask(other).or(answer);
            errand.check()?;
        }
        answer
    }

    pub fn find(&self, name: &str) -> Option<&Choice> {
        let wanted = speech::bare(name);
        let named =
            |wanted: &str| self.all.iter().find(|choice| !wanted.is_empty() && speech::bare(&choice.name) == wanted);
        named(&wanted).or_else(|| named(usual_name(&wanted)))
    }

    pub fn names(&self) -> String {
        self.all.iter().map(|choice| choice.name.as_str()).collect::<Vec<_>>().join(", ")
    }

    pub fn switch(&mut self, errand: &Errand, name: &str) -> Result<()> {
        let choice = self.known(name)?;
        let (chosen, ai) = (choice.name.clone(), choice.ai.clone());
        if let Err(problem) = is_ready(&ai, errand) {
            return Err(Plain::error(format!("But {chosen} doesn't work right now, so I'm not switching. {problem}")));
        }
        let saved = Saved { chosen, instead_of: self.usual.clone() };
        errand.act(|| store::update(&self.path, &mut self.saved, |now| *now = saved))
    }

    fn known(&self, name: &str) -> Result<&Choice> {
        self.find(name).ok_or_else(|| Plain::error(format!("I can't reach {name}. I can use: {}.", self.names())))
    }

    pub fn guest(&self, errand: &Errand, name: &str, talk: &[Turn]) -> Result<String> {
        let choice = self.known(name)?;
        let (ai, talk) = (choice.ai.clone(), talk.to_vec());
        let words = speech::plain(&Asked::start(ai, GUEST_RULES.into(), talk, None).finish(errand, &mut |_| {})?);
        if words.is_empty() { Err(Plain::error(format!("{} had nothing to say.", choice.name))) } else { Ok(words) }
    }

    pub fn try_all(&self) -> Vec<(String, Result<String>)> {
        let ask = |choice: &Choice| {
            (
                choice.name.clone(),
                is_ready(&choice.ai, &Errand::default()).map(|_| format!("{} answered", choice.ai.model())),
            )
        };
        self.all.iter().map(ask).collect()
    }
}

#[cfg(test)]
mod stall_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_and_answers_have_the_right_shape() {
        let grok = Responses { to: To::Grok, site: "", url: "", key: Key::new("k"), model: "m".into(), effort: "none" };
        let body = grok.body("s", &[Turn::new(Role::User, "what?")], Some(&[1]));
        assert_eq!(body["store"], false);
        assert_eq!(body["input"][0]["role"], "user");
        assert_eq!(body["input"][0]["content"][0]["type"], "input_image");
        assert_eq!(body["input"][0]["content"][1]["text"], "what?");
    }

    #[test]
    fn he_waits_longest_where_an_answer_needs_it() {
        let with =
            |effort| Responses { to: To::Grok, site: "", url: "", key: Key::new("k"), model: "m".into(), effort };
        let (usual, photo) = (with("none").patience(false), with("none").patience(true));
        let own = OwnServer { url: String::new(), key: None, model: String::new() }.patience(false);
        let claude = Claude { key: Key::new("k"), model: String::new() }.patience(false);
        assert!(usual >= Duration::from_secs(8) && usual <= Duration::from_secs(12));
        assert!([photo, with("low").patience(false), claude].iter().all(|longer| *longer >= usual * 2));
        assert!(own > photo);
    }

    #[test]
    fn an_answer_is_heard_as_it_is_written_and_never_taken_for_whole_when_it_is_cut() {
        let word = |words: &str| Ok(json!({"type": "response.output_text.delta", "delta": words}));
        let message = || Ok(json!({"type": "response.output_item.added", "item": {"type": "message"}}));
        let kind = |kind: &str| Ok(json!({"type": kind}));
        let read = |events: Vec<Result<Value>>| {
            let mut heard = Vec::new();
            let said = read_aloud(events.into_iter(), &mut |so_far| heard.push(so_far.to_owned()));
            (said.ok(), heard)
        };
        let done = || kind("response.completed");
        let (said, heard) = read(vec![message(), word("Draft."), message(), word("Fi"), word("nal."), done()]);
        assert_eq!((said.as_deref(), heard), (Some("Final."), ["Draft.", "Fi", "Final."].map(String::from).into()));
        assert_eq!(read(vec![word("Half an"), kind("response.failed")]).0, None);
        assert_eq!(read(vec![word("Half an")]).0, None);
    }

    #[test]
    fn your_own_server_is_asked_in_the_usual_way() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1/", listener.local_addr().unwrap());
        let served = std::thread::spawn(move || {
            use std::io::{Read, Write};
            let (mut stream, _) = listener.accept().unwrap();
            let mut asked = String::new();
            let whole = |asked: &str| {
                let count = |sign: char| asked.matches(sign).count();
                count('{') > 0 && count('{') == count('}')
            };
            while !whole(&asked) {
                let mut some = [0; 2048];
                let read = stream.read(&mut some).unwrap();
                asked += std::str::from_utf8(&some[..read]).unwrap();
            }
            let answer = r#"{"choices":[{"message":{"content":"<think>No [off] here.</think>[happy] Hi."}}]}"#;
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{answer}", answer.len()).unwrap();
            asked
        });
        let own = OwnServer { url, key: None, model: "llama".into() };
        assert!(own.takes_one_at_a_time());
        assert_eq!(own.ask("s", &[Turn::new(Role::User, "hi")], None).unwrap(), "[happy] Hi.");
        let asked = served.join().unwrap();
        assert!(asked.starts_with("POST /v1/chat/completions ") && !asked.to_lowercase().contains("authorization"));
        let body: Value = serde_json::from_str(&asked[asked.find('{').unwrap()..]).unwrap();
        let messages = json!([{"role": "system", "content": "s"}, {"role": "user", "content": "hi"}]);
        assert_eq!(body, json!({"model": "llama", "messages": messages}));
    }
}
