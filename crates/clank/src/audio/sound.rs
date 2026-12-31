use crate::Plain;
use crate::faults::Step;
use anyhow::Result;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, FromSample, SampleFormat, SizedSample, Stream, StreamConfig, SupportedBufferSize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError, TrySendError, sync_channel};
use std::time::Duration;

const NO_MICROPHONE: &str = "I can't hear anything. Check the microphone and its permission.";
const NO_SPEAKER: &str = "I can't find a working speaker.";
const TAIL_SECONDS: f32 = 0.2;
const ROOMY: u32 = 4096;

#[derive(Default)]
pub struct Meter {
    level: AtomicU32,
    voice: AtomicBool,
    heard_all: AtomicBool,
    talked: AtomicBool,
}

impl Meter {
    pub fn set(&self, level: f32, voice: bool) {
        self.level.store(level.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        self.voice.store(voice, Ordering::Relaxed);
        self.talked.fetch_or(voice, Ordering::Relaxed);
    }

    pub fn listen(&self) {
        self.talked.store(false, Ordering::Relaxed);
        self.heard_all.store(false, Ordering::Relaxed);
    }

    pub fn has_heard_all(&self) -> bool {
        self.heard_all.load(Ordering::Relaxed)
    }

    pub fn heard_all(&self) {
        self.set(0.0, false);
        self.heard_all.store(true, Ordering::Relaxed);
    }

    pub fn has_heard_a_voice(&self) -> bool {
        self.talked.load(Ordering::Relaxed)
    }

    pub fn hears_a_voice(&self) -> bool {
        self.voice.load(Ordering::Relaxed)
    }

    pub fn get(&self) -> f32 {
        f32::from_bits(self.level.load(Ordering::Relaxed))
    }
}

pub fn loudness(sound: &[f32]) -> f32 {
    (sound.iter().map(|sample| sample * sample).sum::<f32>() / sound.len().max(1) as f32).sqrt()
}

pub fn shrink(sound: &[f32], from: u32, to: u32) -> Vec<f32> {
    let step = f64::from(from) / f64::from(to);
    let count = (sound.len() as f64 / step) as usize;
    let average = |index: usize| {
        let start = (index as f64 * step) as usize;
        let end = (((index + 1) as f64 * step) as usize).clamp(start + 1, sound.len());
        sound[start..end].iter().sum::<f32>() / (end - start) as f32
    };
    (0..count).map(average).collect()
}

pub struct Stretch {
    step: f64,
    at: f64,
    last: f32,
}

impl Stretch {
    pub fn new(from: u32, to: u32) -> Self {
        Self { step: f64::from(from) / f64::from(to), at: 0.0, last: 0.0 }
    }

    pub fn feed(&mut self, sound: &[f32]) -> Vec<f32> {
        let mut stretched = Vec::with_capacity((sound.len() as f64 / self.step) as usize + 1);
        while self.at < sound.len() as f64 {
            let index = self.at as usize;
            let before = if index == 0 { self.last } else { sound[index - 1] };
            stretched.push(before + (sound[index] - before) * self.at.fract() as f32);
            self.at += self.step;
        }
        self.at -= sound.len() as f64;
        self.last = sound.last().copied().unwrap_or(self.last);
        stretched
    }
}

fn blame(step: Step, problem: &anyhow::Error, part: &str) -> anyhow::Error {
    eprintln!("{step}: {problem:#}");
    Plain::error(part)
}

fn once_each<T: std::fmt::Display>(mut tell: impl FnMut(&str)) -> impl FnMut(T) {
    let mut before = String::new();
    move |problem| {
        let problem = problem.to_string();
        if problem != before {
            tell(&problem);
            before = problem;
        }
    }
}

pub struct Microphone {
    _open: Option<Box<dyn Send>>,
    blocks: Receiver<Vec<f32>>,
    pub rate: u32,
    gone: Option<&'static str>,
}

pub trait Room: Send {
    fn open(&self) -> Result<Microphone>;
    fn may_listen(&self) -> bool {
        true
    }
    fn talk_begins(&self) {}
    fn talk_ends(&self) {}
}

pub struct ThisRoom;

impl Room for ThisRoom {
    fn open(&self) -> Result<Microphone> {
        Microphone::open()
    }
}

impl Microphone {
    fn open() -> Result<Self> {
        Self::start().map_err(|problem| blame(Step::Hearing, &problem, NO_MICROPHONE))
    }

    fn start() -> Result<Self> {
        let device = cpal::default_host().default_input_device().ok_or_else(|| Plain::error(NO_MICROPHONE))?;
        let usual = device.default_input_config()?;
        let (sender, blocks) = sync_channel(256);
        let mut config = usual.config();
        config.buffer_size = roomy(usual.buffer_size());
        let stream = match usual.sample_format() {
            SampleFormat::F32 => listen::<f32>(&device, config, sender),
            SampleFormat::I16 => listen::<i16>(&device, config, sender),
            SampleFormat::I32 => listen::<i32>(&device, config, sender),
            _ => Err(Plain::error(NO_MICROPHONE)),
        }?;
        stream.play()?;
        Ok(Self { _open: Some(Box::new(stream)), blocks, rate: usual.sample_rate(), gone: None })
    }

    pub fn pretend(blocks: Receiver<Vec<f32>>, rate: u32) -> Self {
        Self { _open: None, blocks, rate, gone: None }
    }

    pub fn far(blocks: Receiver<Vec<f32>>, rate: u32, open: Box<dyn Send>, gone: &'static str) -> Self {
        Self { _open: Some(open), blocks, rate, gone: Some(gone) }
    }

    pub fn next(&self) -> Result<Vec<f32>> {
        let heard = self.blocks.recv_timeout(Duration::from_secs(3));
        heard.map_err(|_| self.gone.map_or_else(|| Plain::error(NO_MICROPHONE), Plain::refusal))
    }

    pub fn waiting(&self) -> Vec<f32> {
        self.blocks.try_iter().flatten().collect()
    }
}

fn roomy(offered: &SupportedBufferSize) -> BufferSize {
    match offered {
        SupportedBufferSize::Range { min, max } if *max > 0 => BufferSize::Fixed(ROOMY.clamp(*min, *max)),
        _ => BufferSize::Default,
    }
}

fn listen<T: SizedSample>(device: &cpal::Device, config: StreamConfig, to: SyncSender<Vec<f32>>) -> Result<Stream>
where
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels);
    let hear = move |data: &[T], _: &cpal::InputCallbackInfo| {
        let mono = |frame: &[T]| frame.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / channels as f32;
        drop(to.try_send(data.chunks_exact(channels).map(mono).collect()));
    };
    Ok(device.build_input_stream(config, hear, once_each(|problem| eprintln!("{}: {problem}", Step::Hearing)), None)?)
}

pub trait Playing {
    fn feed(&mut self, sound: &[f32], stop: &AtomicBool) -> Result<()>;
    fn finish(self: Box<Self>, stop: &AtomicBool) -> Result<()>;
}

pub trait Loudspeaker: Send {
    fn open(&self, rate: u32, volume: f32, meter: Arc<Meter>) -> Result<Box<dyn Playing>>;
    fn is_there(&self) -> bool {
        true
    }
}

pub struct ThisSpeaker;

impl Loudspeaker for ThisSpeaker {
    fn open(&self, rate: u32, volume: f32, meter: Arc<Meter>) -> Result<Box<dyn Playing>> {
        Ok(Box::new(Playback::open(rate, volume, meter)?))
    }
}

pub struct Playback {
    stream: Stream,
    blocks: Option<SyncSender<Vec<f32>>>,
    finished: Receiver<()>,
    stretch: Stretch,
    block: usize,
    pending: Vec<f32>,
}

struct Mouth {
    queue: Receiver<Vec<f32>>,
    playing: std::vec::IntoIter<f32>,
    quiet_left: usize,
    done: SyncSender<()>,
    volume: f32,
    meter: Arc<Meter>,
}

impl Mouth {
    fn sample(&mut self) -> f32 {
        if let Some(sample) = self.playing.next() {
            return sample;
        }
        match self.queue.try_recv() {
            Ok(block) => {
                self.meter.set(loudness(&block) * 6.0, false);
                self.playing = block.into_iter();
                self.playing.next().unwrap_or(0.0)
            }
            Err(TryRecvError::Empty) => 0.0,
            Err(TryRecvError::Disconnected) => {
                self.meter.set(0.0, false);
                self.quiet_left = self.quiet_left.saturating_sub(1);
                if self.quiet_left == 0 {
                    let _ = self.done.try_send(());
                }
                0.0
            }
        }
    }
}

fn talk<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: StreamConfig,
    mut mouth: Mouth,
) -> Result<Stream> {
    let channels = usize::from(config.channels);
    let speak = move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
        for frame in data.chunks_mut(channels) {
            frame.fill(T::from_sample(mouth.sample() * mouth.volume));
        }
    };
    Ok(device.build_output_stream(
        config,
        speak,
        once_each(|problem| eprintln!("{}: {problem}", Step::Speaking)),
        None,
    )?)
}

impl Playback {
    pub fn open(rate: u32, volume: f32, meter: Arc<Meter>) -> Result<Self> {
        Self::start(rate, volume, meter).map_err(|problem| blame(Step::Speaking, &problem, NO_SPEAKER))
    }

    fn start(rate: u32, volume: f32, meter: Arc<Meter>) -> Result<Self> {
        let device = cpal::default_host().default_output_device().ok_or_else(|| Plain::error(NO_SPEAKER))?;
        let usual = device.default_output_config()?;
        let (blocks, queue) = sync_channel(6);
        let (done, finished) = sync_channel(1);
        let config = usual.config();
        let quiet_left = (usual.sample_rate() as f32 * TAIL_SECONDS) as usize;
        let mouth = Mouth { queue, playing: Vec::new().into_iter(), quiet_left, done, volume, meter };
        let stream = match usual.sample_format() {
            SampleFormat::F32 => talk::<f32>(&device, config, mouth),
            SampleFormat::I16 => talk::<i16>(&device, config, mouth),
            SampleFormat::I32 => talk::<i32>(&device, config, mouth),
            _ => Err(Plain::error(NO_SPEAKER)),
        }?;
        stream.play()?;
        let block = usual.sample_rate() as usize / 25;
        let stretch = Stretch::new(rate, usual.sample_rate());
        Ok(Self { stream, blocks: Some(blocks), finished, stretch, block, pending: Vec::new() })
    }

    fn push(&self, mut block: Vec<f32>, stop: &AtomicBool) -> Result<()> {
        let Some(blocks) = &self.blocks else { return Ok(()) };
        for _ in 0..150 {
            if stop.load(Ordering::Relaxed) {
                return Ok(());
            }
            match blocks.try_send(block) {
                Ok(()) => return Ok(()),
                Err(TrySendError::Full(back)) => block = back,
                Err(TrySendError::Disconnected(_)) => return Err(Plain::error(NO_SPEAKER)),
            }
            let _ = self.finished.recv_timeout(Duration::from_millis(20));
        }
        Err(Plain::error(NO_SPEAKER))
    }
}

impl Playing for Playback {
    fn feed(&mut self, sound: &[f32], stop: &AtomicBool) -> Result<()> {
        self.pending.extend(self.stretch.feed(sound));
        while self.pending.len() >= self.block {
            let rest = self.pending.split_off(self.block);
            let block = std::mem::replace(&mut self.pending, rest);
            self.push(block, stop)?;
        }
        Ok(())
    }

    fn finish(mut self: Box<Self>, stop: &AtomicBool) -> Result<()> {
        let rest = std::mem::take(&mut self.pending);
        self.push(rest, stop)?;
        self.blocks = None;
        for _ in 0..150 {
            let ended = self.finished.recv_timeout(Duration::from_millis(20)) != Err(RecvTimeoutError::Timeout);
            if ended || stop.load(Ordering::Relaxed) {
                break;
            }
        }
        Ok(self.stream.pause()?)
    }
}

pub fn chime(rising: bool, volume: f32) -> Result<()> {
    const RATE: u32 = 24000;
    let notes = if rising { [520.0, 780.0] } else { [780.0, 520.0] };
    let length = RATE as usize * 9 / 100;
    let tone = |note: f32| {
        (0..length).map(move |index| {
            let fade = (std::f32::consts::PI * index as f32 / length as f32).sin().powi(2);
            (std::f32::consts::TAU * note * index as f32 / RATE as f32).sin() * fade * 0.15
        })
    };
    let sound: Vec<f32> = notes.into_iter().flat_map(tone).collect();
    let stop = AtomicBool::new(false);
    let mut playback = ThisSpeaker.open(RATE, volume, Arc::default())?;
    playback.feed(&sound, &stop)?;
    playback.finish(&stop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_problem_that_goes_on_is_told_once() {
        let mut told = Vec::new();
        let mut tell = once_each(|problem| told.push(problem.to_owned()));
        ["busy", "busy", "busy", "gone", "busy"].into_iter().for_each(&mut tell);
        drop(tell);
        assert_eq!(told, ["busy", "gone", "busy"]);
    }

    #[test]
    fn stretching_in_pieces_matches_stretching_at_once() {
        let sound: Vec<f32> = (0..999).map(|n| (n as f32 * 0.05).sin()).collect();
        let whole = Stretch::new(24000, 44100).feed(&sound);
        let mut stretch = Stretch::new(24000, 44100);
        let pieces: Vec<f32> = sound.chunks(37).flat_map(|piece| stretch.feed(piece)).collect();
        assert!((whole.len() as i32 - pieces.len() as i32).abs() <= 1 && (1830..1840).contains(&whole.len()));
        assert!(whole.iter().zip(&pieces).all(|(a, b)| (a - b).abs() < 0.001));
    }

    #[test]
    fn shrinking_keeps_the_length_and_level() {
        let level = shrink(&vec![0.5; 48000], 48000, 16000);
        assert_eq!(level.len(), 16000);
        assert!((loudness(&level) - 0.5).abs() < 0.001);
        assert!(shrink(&[], 48000, 16000).is_empty());
    }
}
