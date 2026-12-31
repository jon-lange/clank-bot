use clank::audio::sound::shrink;
use pretend_body::{Pairing, PretendBody};
use std::time::Duration;

#[path = "../tests/pretend_body/mod.rs"]
mod pretend_body;

const USAGE: &str = "Say: pretend_body ADDRESS PAIRING-FILE ANSWER-FILE QUESTION.wav...";
const A_WHOLE_TALK: Duration = Duration::from_secs(120);
const QUIET: i16 = 300;

fn question(file: &str) -> anyhow::Result<Vec<i16>> {
    let mut wav = hound::WavReader::open(file)?;
    let rate = wav.spec().sample_rate;
    let sound: Vec<i16> = wav.samples::<i16>().collect::<Result<_, _>>()?;
    let end = sound.iter().rposition(|sample| sample.saturating_abs() > QUIET).unwrap_or_default();
    let sound: Vec<_> = sound[..end].iter().map(|sample| f32::from(*sample) / 32768.0).collect();
    Ok(shrink(&sound, rate, 16000).into_iter().map(|sample| (sample * 32767.0) as i16).collect())
}

fn main() -> anyhow::Result<()> {
    let words: Vec<_> = std::env::args().skip(1).collect();
    let [address, pairing, answer, questions @ ..] = words.as_slice() else { anyhow::bail!(USAGE) };
    let mut body = PretendBody::come_in(address, &Pairing::read(&std::fs::read_to_string(pairing)?)?)?;
    println!("The link is encrypted and Clank is at the other end.");
    body.questions = questions.iter().map(|file| question(file)).collect::<Result<_, _>>()?;
    body.touch()?;
    body.within(A_WHOLE_TALK, "end of the talk", |body| {
        body.news.iter().any(|(_, news)| news["mic"] == true) && body.is_idle()
    })?;
    body.stay(Duration::from_secs(1))?;
    anyhow::ensure!(!body.microphone, "the microphone stayed open after the talk");
    let began = body.news[0].0;
    for (when, news) in &body.news {
        println!("{:6.2}s {news}", (*when - began).as_secs_f32());
    }
    for (asked, answered) in body.asked_at.iter().zip(&body.answered_at) {
        println!("From the end of the question to his first sound: {:.2}s", (*answered - *asked).as_secs_f32());
    }
    println!(
        "He spoke for {:.1}s. {answer} holds it: 24000 Hz, 16 bit, one channel.",
        body.voice.len() as f32 / 24000.0
    );
    Ok(std::fs::write(answer, body.voice.iter().flat_map(|sample| sample.to_le_bytes()).collect::<Vec<_>>())?)
}
