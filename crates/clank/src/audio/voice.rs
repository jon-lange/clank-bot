use crate::Plain;
use crate::audio::live::{Live, Opening};
use crate::audio::sound::{Loudspeaker, Meter, ThisSpeaker};
use crate::config::{Config, Key};
use crate::faults::Step;
use crate::sent::{Kind, To};
use crate::speech::plain;
use crate::web;
use anyhow::Result;
use serde_json::{Value, json};
use std::io::Read;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, channel, sync_channel};
use std::time::Instant;

const RATE: u32 = 24000;
const PARTS_AHEAD: usize = 2;

pub type Parts<'a> = &'a mut (dyn Iterator<Item = String> + Send);

pub trait Voice: Send {
    fn say(&mut self, spoken: &str, volume: f32, stop: &AtomicBool, meter: &Arc<Meter>) -> Result<()>;

    fn say_parts(&mut self, parts: Parts, volume: f32, stop: &AtomicBool, meter: &Arc<Meter>) -> Result<()> {
        for part in parts {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            self.say(&part, volume, stop, meter)?;
        }
        Ok(())
    }

    fn get_ready(&mut self) {}

    fn is_there(&self) -> bool {
        true
    }
}

type Pieces = Box<dyn Iterator<Item = Result<Vec<f32>>> + Send>;

struct Samples<R> {
    source: R,
    odd: Option<u8>,
}

impl<R: Read> Iterator for Samples<R> {
    type Item = Result<Vec<f32>>;

    fn next(&mut self) -> Option<Self::Item> {
        let mut bytes = [0u8; 4096];
        let start = usize::from(self.odd.is_some());
        bytes[0] = self.odd.unwrap_or(0);
        match self.source.read(&mut bytes[start..]) {
            Ok(0) => None,
            Ok(read) => {
                let (pairs, rest) = bytes[..start + read].as_chunks::<2>();
                self.odd = rest.first().copied();
                Some(Ok(pairs.iter().map(|pair| f32::from(i16::from_le_bytes(*pair)) / 32768.0).collect()))
            }
            Err(problem) => Some(Err(problem.into())),
        }
    }
}

fn louder(sound: &[f32]) -> Vec<f32> {
    sound.iter().map(|sample| (sample * 1.9).tanh()).collect()
}

enum Online {
    Grok { key: Key, name: String },
    OpenAi { key: Key },
}

impl Online {
    fn request(&self, text: &str) -> (To, &'static str, &Key, Value) {
        match self {
            Self::Grok { key, name } => {
                let body = json!({
                    "text": text, "voice_id": name, "language": "en", "text_normalization": true,
                    "optimize_streaming_latency": 1, "output_format": {"codec": "pcm", "sample_rate": RATE},
                });
                (To::Xai, "https://api.x.ai/v1/tts", key, body)
            }
            Self::OpenAi { key } => {
                let body = json!({
                    "model": "gpt-4o-mini-tts", "voice": "ash", "input": plain(text), "response_format": "pcm",
                    "instructions": "A small desk robot: warm, dry, quick and a little too sure of himself.",
                });
                (To::OpenAi, "https://api.openai.com/v1/audio/speech", key, body)
            }
        }
    }

    fn pieces(&self, text: &str) -> Result<Pieces> {
        let (to, url, key, body) = self.request(text);
        let answer = web::post(Kind::Speech.to(to), url, &[("Authorization", &key.bearer())], &body)?;
        anyhow::ensure!(answer.status().is_success(), "it answered with status {}", answer.status());
        let samples = Samples { source: answer.into_body().into_reader(), odd: None };
        Ok(Box::new(samples.map(|piece| piece.map(|sound| louder(&sound)))))
    }
}

const NO_VOICE: &str = if cfg!(windows) {
    "This computer has no voice, because PowerShell is missing."
} else {
    "This computer has no voice yet. Install espeak-ng."
};

fn voiceless(problem: std::io::Error) -> anyhow::Error {
    match problem.kind() {
        std::io::ErrorKind::NotFound => Plain::error(NO_VOICE),
        _ => problem.into(),
    }
}

#[cfg(windows)]
fn reading_aloud(file: &Path, text: &str) -> Command {
    const READ: &str = "$ErrorActionPreference = 'Stop'; Add-Type -AssemblyName System.Speech; \
$voice = New-Object System.Speech.Synthesis.SpeechSynthesizer; $voice.SetOutputToWaveFile($env:SPEECH_FILE); \
$voice.Speak($env:SPEECH_WORDS); $voice.Dispose()";
    let mut powershell = Command::new("powershell");
    powershell.args(["-NoProfile", "-NonInteractive", "-Command", READ]);
    powershell.env("SPEECH_FILE", file).env("SPEECH_WORDS", text).env_remove("PSModulePath");
    powershell
}

#[cfg(not(windows))]
fn reading_aloud(file: &Path, text: &str) -> Command {
    let mut command = if cfg!(target_os = "macos") {
        let mut say = Command::new("say");
        say.args(["--file-format=WAVE", "--data-format=LEI16@24000", "-o"]);
        say
    } else {
        let mut espeak = Command::new("espeak-ng");
        espeak.arg("-w");
        espeak
    };
    command.arg(file).arg("--").arg(text);
    command
}

struct Computer;

impl Computer {
    fn pieces(text: &str) -> Result<(Pieces, u32)> {
        let folder = std::env::temp_dir().join(format!("clank-{}", crate::store::random_hex(8)?));
        std::fs::create_dir(&folder)?;
        let file = folder.join("speech.wav");
        let read = reading_aloud(&file, text).status().map_err(voiceless).and_then(|status| {
            anyhow::ensure!(status.success(), "the computer's own voice failed");
            let mut wav = hound::WavReader::open(&file)?;
            let samples = wav.samples::<i16>().map(|sample| sample.map(|sample| f32::from(sample) / 32768.0));
            let samples = samples.collect::<Result<Vec<_>, _>>()?;
            Ok((samples, wav.spec().sample_rate))
        });
        std::fs::remove_dir_all(&folder)?;
        let (samples, rate) = read?;
        Ok((Box::new(std::iter::once(Ok(samples))), rate))
    }
}

pub struct Speaker {
    online: Vec<Online>,
    opening: Option<Opening>,
    out: Box<dyn Loudspeaker>,
}

impl Speaker {
    pub fn new(config: &Config, voice: &str) -> Self {
        if voice == "local" {
            return Self { online: Vec::new(), opening: None, out: Box::new(ThisSpeaker) };
        }
        let grok = config.grok_key.clone().map(|key| Online::Grok { key, name: voice.into() });
        let openai = config.openai_key.clone().map(|key| Online::OpenAi { key });
        Self { online: grok.into_iter().chain(openai).collect(), opening: None, out: Box::new(ThisSpeaker) }
    }

    pub fn through(self, out: Box<dyn Loudspeaker>) -> Self {
        Self { out, ..self }
    }
}

type Sound = Result<(Pieces, u32)>;

fn live_address(voice: &str) -> String {
    let form = "language=en&codec=pcm&text_normalization=false&optimize_streaming_latency=1";
    format!("wss://api.x.ai/v1/tts?voice={voice}&sample_rate={RATE}&{form}")
}

fn begin(live: &mut Live, part: &str) -> Result<Vec<f32>> {
    live.say(part)?;
    live.hear()?.ok_or_else(|| anyhow::anyhow!("no sound came back"))
}

fn pour(live: &mut Live, first: Vec<f32>, ready: &SyncSender<Sound>) -> Result<()> {
    let (tell, rest) = channel();
    let pieces = std::iter::once(Ok(first)).chain(rest);
    let pieces: Pieces = Box::new(pieces.map(|piece| piece.map(|sound| louder(&sound))));
    ready.send(Ok((pieces, RATE))).map_err(|_| anyhow::anyhow!("nobody is listening any more"))?;
    while let Some(piece) = live.hear().transpose() {
        let lost = piece.is_err();
        tell.send(piece)?;
        anyhow::ensure!(!lost, "the live voice stopped early");
    }
    Ok(())
}

fn fetch(online: &[Online], opening: Option<Opening>, parts: Parts, stop: &AtomicBool, ready: &SyncSender<Sound>) {
    let opened = opening.filter(Opening::is_finished).and_then(|opened| opened.join().ok());
    let mut live = opened
        .and_then(|live| live.inspect_err(|problem| eprintln!("{}: no live voice: {problem}", Step::Speaking)).ok());
    for part in parts {
        let asked = Instant::now();
        let begun = live.take().and_then(|mut live| {
            let first = begin(&mut live, &part);
            Some((
                first.inspect_err(|problem| eprintln!("{}: the live voice failed: {problem}", Step::Speaking)).ok()?,
                live,
            ))
        });
        if let Some((first, mut open)) = begun {
            println!("live voice ready in {:.2}s", asked.elapsed().as_secs_f32());
            live = pour(&mut open, first, ready).is_ok().then_some(open);
        } else {
            let preferred = online.iter().map(|voice| voice.pieces(&part));
            let sound = best(preferred, || Computer::pieces(&plain(&part)));
            println!("voice ready in {:.2}s", asked.elapsed().as_secs_f32());
            if ready.send(sound).is_err() {
                break;
            }
        }
        if stop.load(Ordering::Relaxed) {
            break;
        }
    }
}

fn started(mut pieces: Pieces) -> Result<Pieces> {
    let first = pieces.next().ok_or_else(|| anyhow::anyhow!("no sound came back"))??;
    Ok(Box::new(std::iter::once(Ok(first)).chain(pieces)))
}

pub fn best(
    preferred: impl IntoIterator<Item = Result<Pieces>>,
    backup: impl FnOnce() -> Result<(Pieces, u32)>,
) -> Result<(Pieces, u32)> {
    for pieces in preferred {
        match pieces.and_then(started) {
            Ok(pieces) => return Ok((pieces, RATE)),
            Err(problem) => {
                eprintln!("{}: an online voice isn't available, trying the next one: {problem}", Step::Speaking);
            }
        }
    }
    backup()
}

impl Voice for Speaker {
    fn say(&mut self, spoken: &str, volume: f32, stop: &AtomicBool, meter: &Arc<Meter>) -> Result<()> {
        self.say_parts(&mut std::iter::once(spoken.to_owned()), volume, stop, meter)
    }

    fn say_parts(&mut self, parts: Parts, volume: f32, stop: &AtomicBool, meter: &Arc<Meter>) -> Result<()> {
        let (online, opening, out) = (&self.online, self.opening.take(), &self.out);
        let said = std::thread::scope(|scope| {
            let (ready, sounds) = sync_channel(PARTS_AHEAD);
            scope.spawn(move || fetch(online, opening, parts, stop, &ready));
            let mut open_rate = RATE;
            let mut playback = out.open(open_rate, volume, meter.clone())?;
            for sound in sounds {
                let (pieces, rate) = sound?;
                if rate != open_rate {
                    playback.finish(stop)?;
                    (playback, open_rate) = (out.open(rate, volume, meter.clone())?, rate);
                }
                for piece in pieces {
                    playback.feed(&piece?, stop)?;
                    if stop.load(Ordering::Relaxed) {
                        return playback.finish(stop);
                    }
                }
            }
            playback.finish(stop)
        });
        meter.set(0.0, false);
        said
    }

    fn get_ready(&mut self) {
        if let Some(Online::Grok { key, name }) = self.online.first() {
            self.opening = Some(Live::open(live_address(name), key.clone()));
        }
    }

    fn is_there(&self) -> bool {
        self.out.is_there()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dribble(Vec<u8>);

    impl Read for Dribble {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            let count = self.0.len().min(into.len()).min(3);
            into[..count].copy_from_slice(&self.0.drain(..count).collect::<Vec<_>>());
            Ok(count)
        }
    }

    #[test]
    fn sound_split_at_odd_bytes_is_rejoined() {
        let sound: Vec<i16> = (-500..501).collect();
        let source = Dribble(sound.iter().flat_map(|sample| sample.to_le_bytes()).collect());
        let heard: Vec<f32> = Samples { source, odd: None }.flat_map(Result::unwrap).collect();
        assert!(heard.iter().map(|sample| (sample * 32768.0) as i16).eq(sound));
    }

    #[test]
    fn the_next_voice_speaks_only_when_the_better_one_cannot() {
        let sound = |level: f32| -> Pieces { Box::new(std::iter::once(Ok(vec![level]))) };
        let backup = || Ok((sound(0.2), 22050));
        let level = |(pieces, _): (Pieces, u32)| pieces.map(Result::unwrap).collect::<Vec<_>>().concat()[0];
        assert_eq!(level(best(Some(Ok(sound(0.1))), backup).unwrap()), 0.1);
        assert_eq!(level(best(Some(Err(anyhow::anyhow!("offline"))), backup).unwrap()), 0.2);
        let silence: Pieces = Box::new(std::iter::empty());
        assert_eq!(level(best(Some(Ok(silence)), backup).unwrap()), 0.2);
        assert_eq!(level(best(None, backup).unwrap()), 0.2);
        let failing = Err(anyhow::anyhow!("no money left"));
        assert_eq!(level(best([failing, Ok(sound(0.3))], backup).unwrap()), 0.3);
    }

    #[cfg(windows)]
    #[test]
    fn windows_reads_with_its_own_modules_and_never_runs_the_words() {
        let words = "'; Remove-Item *; $(calc)";
        let reading = reading_aloud(Path::new("speech.wav"), words);
        assert!(reading.get_args().all(|arg| !arg.to_string_lossy().contains("Remove-Item")));
        let settings: Vec<_> = reading.get_envs().collect();
        assert!(settings.contains(&("SPEECH_WORDS".as_ref(), Some(words.as_ref()))));
        assert!(settings.contains(&("PSModulePath".as_ref(), None)), "PowerShell 7 hands on modules it cannot load");
    }

    #[test]
    fn a_computer_without_a_voice_says_what_to_install() {
        let missing = voiceless(std::io::ErrorKind::NotFound.into());
        assert_eq!(missing.to_string(), NO_VOICE);
    }

    #[test]
    fn louder_never_clips() {
        let sound = louder(&[0.1, 1.0, -1.0]);
        assert!(sound[0] > 0.17 && sound.iter().all(|sample| sample.abs() < 1.0));
    }

    #[test]
    #[ignore = "uses the owner's Grok and OpenAI keys"]
    fn every_real_voice_and_the_speaker_work() {
        let config = Config::load(crate::config::HOME.as_ref()).unwrap();
        let mut sound = Vec::new();
        for voice in Speaker::new(&config, "cosmo").online {
            let asked = Instant::now();
            let pieces = started(voice.pieces("[sigh] A HomePod. <whisper>How sad.</whisper>").unwrap()).unwrap();
            println!("first sound after {:.2}s", asked.elapsed().as_secs_f32());
            sound = pieces.flat_map(Result::unwrap).collect::<Vec<f32>>();
            let seconds = sound.len() as f32 / RATE as f32;
            assert!((1.0..12.0).contains(&seconds) && crate::audio::sound::loudness(&sound) > 0.02);
        }
        let seconds = sound.len() as f32 / RATE as f32;
        let (stop, playing) = (AtomicBool::new(false), Instant::now());
        let mut playback = ThisSpeaker.open(RATE, 0.0, Arc::default()).unwrap();
        playback.feed(&vec![0.0; sound.len()], &stop).unwrap();
        playback.finish(&stop).unwrap();
        let took = playing.elapsed().as_secs_f32();
        println!("{seconds:.1}s of silence played in {took:.1}s");
        assert!((took - seconds).abs() < 1.0);
        let (pieces, rate) = Computer::pieces("Backup voice.").unwrap();
        assert!(pieces.flat_map(Result::unwrap).count() > rate as usize / 2);
    }
}
