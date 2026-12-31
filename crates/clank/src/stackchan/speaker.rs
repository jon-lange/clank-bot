use crate::audio::sound::{Loudspeaker, Meter, Playing, Stretch, loudness};
use crate::stackchan::line::{Line, Speech};
use anyhow::Result;
use botstack_audio::{DOWNLINK_RATE, Downlink, FRAME_MS, VoiceShape};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const PACKET: Duration = Duration::from_millis(FRAME_MS as u64);
const AHEAD: Duration = Duration::from_millis(32 * FRAME_MS as u64);
const TO_FINISH: Duration = Duration::from_secs(10);

pub struct FarSpeaker(pub Arc<Line>);

struct FarPlaying {
    line: Arc<Line>,
    seat: u64,
    shaped: Downlink,
    stretch: Stretch,
    volume: f32,
    meter: Arc<Meter>,
    plays_until: Instant,
    ended: bool,
}

impl Loudspeaker for FarSpeaker {
    fn open(&self, rate: u32, volume: f32, meter: Arc<Meter>) -> Result<Box<dyn Playing>> {
        let shaped = Downlink::new(&VoiceShape::default())?;
        let seat = self.0.begin_speech()?;
        Ok(Box::new(FarPlaying {
            line: self.0.clone(),
            seat,
            shaped,
            stretch: Stretch::new(rate, DOWNLINK_RATE),
            volume,
            meter,
            plays_until: Instant::now() + PACKET,
            ended: false,
        }))
    }

    fn is_there(&self) -> bool {
        self.0.is_ready()
    }
}

impl FarPlaying {
    fn send(&mut self, packet: Vec<u8>, stop: &AtomicBool) -> Result<()> {
        let due = self.plays_until.checked_sub(AHEAD).unwrap_or(self.plays_until);
        self.line.wait(self.seat, due, stop, |_| false)?;
        if !stop.load(Ordering::Relaxed) {
            self.line.say(self.seat, packet);
            self.plays_until = self.plays_until.max(Instant::now()) + PACKET;
        }
        Ok(())
    }

    fn end(&mut self, how: Speech) {
        self.ended = true;
        self.line.end_speech(self.seat, how);
    }
}

impl Playing for FarPlaying {
    fn feed(&mut self, sound: &[f32], stop: &AtomicBool) -> Result<()> {
        self.meter.set(loudness(sound) * 6.0, false);
        let sound = self.stretch.feed(sound);
        for block in sound.chunks(DOWNLINK_RATE as usize / 25) {
            let loud = |sample: &f32| (sample * self.volume * 32767.0) as i16;
            for packet in self.shaped.push(&block.iter().map(loud).collect::<Vec<_>>())? {
                self.send(packet, stop)?;
            }
            if stop.load(Ordering::Relaxed) {
                break;
            }
        }
        Ok(())
    }

    fn finish(mut self: Box<Self>, stop: &AtomicBool) -> Result<()> {
        if let Some(last) = self.shaped.flush()? {
            self.send(last, stop)?;
        }
        if !stop.load(Ordering::Relaxed) {
            self.end(Speech::End);
            let latest = self.plays_until.max(Instant::now()) + TO_FINISH;
            self.line.wait(self.seat, latest, stop, |played| played)?;
        }
        if stop.load(Ordering::Relaxed) {
            self.end(Speech::Cancel);
            return Ok(());
        }
        self.line.was_played(self.seat)
    }
}

impl Drop for FarPlaying {
    fn drop(&mut self) {
        if !self.ended {
            self.end(Speech::Cancel);
        }
    }
}
