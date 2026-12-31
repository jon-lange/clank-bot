use clank::audio::ears::{Ears, Listener};
use clank::audio::sound::{Meter, Microphone, shrink};
use clank::config::{Config, HOME};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{channel, sync_channel};
use std::time::{Duration, Instant};

const PATIENCE: f32 = 6.0;
const BLOCKS_A_SECOND: usize = 50;

fn played(mut sound: Vec<f32>, rate: u32) -> Microphone {
    let (blocks, microphone) = sync_channel(256);
    std::thread::spawn(move || {
        let (_never, wait) = channel::<()>();
        let (began, block) = (Instant::now(), rate as usize / BLOCKS_A_SECOND);
        sound.extend(vec![0.0; rate as usize * 7]);
        for (index, piece) in sound.chunks(block).enumerate() {
            let due = Duration::from_secs(index as u64 + 1) / BLOCKS_A_SECOND as u32;
            let _ = wait.recv_timeout(due.saturating_sub(began.elapsed()));
            if blocks.send(piece.to_vec()).is_err() {
                break;
            }
        }
    });
    Microphone::pretend(microphone, rate)
}

fn main() -> anyhow::Result<()> {
    let config = Config::load(HOME.as_ref())?;
    let file = std::env::args().nth(1).ok_or_else(|| anyhow::anyhow!("give a WAV file with one channel"))?;
    let mut wav = hound::WavReader::open(file)?;
    let rate = wav.spec().sample_rate;
    let sound = wav.samples::<i16>().map(|sample| sample.map(|sample| f32::from(sample) / 32768.0));
    let sound = sound.collect::<Result<Vec<_>, _>>()?;
    let (mut ears, started) = (Listener::new(&config, "Clank"), Instant::now());
    ears.load()?;
    println!("ready in {:.1}s", started.elapsed().as_secs_f32());
    let started = Instant::now();
    let words = ears.transcribe(&shrink(&sound, rate, 16000))?;
    println!("heard in {:.2}s: {words}", started.elapsed().as_secs_f32());
    let length = sound.len() as f32 / rate as f32;
    ears.listen_to(played(sound, rate));
    let started = Instant::now();
    let heard = ears.record(PATIENCE, &AtomicBool::new(false), &Meter::default())?;
    let words = ears.transcribe(&heard)?;
    println!("as a microphone, {length:.1}s of sound took {:.1}s: {words}", started.elapsed().as_secs_f32());
    Ok(())
}
