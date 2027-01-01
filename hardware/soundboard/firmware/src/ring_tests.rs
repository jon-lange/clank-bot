use super::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::vec::Vec;

#[derive(Clone)]
struct Fake {
    frames: Rc<RefCell<Vec<u32>>>,
    time: Rc<Cell<f64>>,
    played: Rc<RefCell<Vec<u32>>>,
}

impl Fake {
    fn new() -> Self {
        Self { frames: Rc::new(RefCell::new(vec![0; RING])), time: Rc::default(), played: Rc::default() }
    }

    fn run(&self, frames: f64) {
        let before = self.time.get();
        self.time.set(before + frames);
        for index in before as usize..self.time.get() as usize {
            self.played.borrow_mut().push(self.frames.borrow()[index % RING]);
        }
    }

    fn hear(&self, frames: usize) {
        for _ in 0..frames {
            let index = self.time.get() as usize;
            self.frames.borrow_mut()[index % RING] = index as u32;
            self.time.set(self.time.get() + 1.0);
        }
    }
}

impl Wire for Fake {
    fn at(&self) -> usize {
        self.time.get() as usize % RING
    }

    fn get(&self, index: usize) -> u32 {
        self.frames.borrow()[index % RING]
    }

    fn put(&self, index: usize, frame: u32) {
        self.frames.borrow_mut()[index % RING] = frame;
    }
}

fn ramp(value: u32) -> u32 {
    (value % 0x7fff + 1) * 0x1_0001
}

fn packet(from: u32, frames: usize) -> Vec<u8> {
    (from..).take(frames).flat_map(|value| ramp(value).to_le_bytes()).collect()
}

fn stream(parts_per_million: f64, seconds: usize) -> (Fake, Speaker<Fake>, usize, usize) {
    let wire = Fake::new();
    let speaker = Speaker::new(wire.clone());
    let (mut next, mut owed) = (0, 0.0);
    let mut asked = std::collections::VecDeque::from([48 << 16; 12]);
    let (mut least, mut most) = (RING, 0);
    speaker.begin();
    for _ in 0..seconds * 1000 {
        asked.push_back(speaker.wanted());
        owed += f64::from(asked.pop_front().unwrap()) / 65536.0;
        let frames = owed as usize;
        owed -= frames as f64;
        speaker.play(&packet(next, frames));
        next += frames as u32;
        (least, most) = (least.min(speaker.lead()), most.max(speaker.lead()));
        wire.run(48.0 * (1.0 + parts_per_million / 1e6));
        speaker.wipe();
    }
    (wire, speaker, least, most)
}

#[test]
fn no_frame_is_lost_while_the_two_clocks_drift() {
    for parts_per_million in [-500.0, -100.0, 0.0, 100.0, 500.0] {
        let (wire, speaker, least, most) = stream(parts_per_million, 60);
        assert_eq!(speaker.gaps.get(), 0, "at {parts_per_million}");
        assert!(least >= 60 && most <= 2 * LEAD, "lead {least} to {most} at {parts_per_million}");
        let played = wire.played.borrow();
        let heard: Vec<_> = played.iter().copied().skip_while(|frame| *frame == 0).collect();
        assert!(heard.len() > 59 * 48_000);
        assert!(heard.iter().zip(0..).all(|(frame, value)| *frame == ramp(value)), "a jump at {parts_per_million}");
    }
}

#[test]
fn a_stream_that_stops_fades_into_silence_and_never_repeats() {
    let (wire, speaker, ..) = stream(0.0, 1);
    let last = wire.played.borrow().len() + speaker.lead();
    for _ in 0..100 {
        wire.run(48.0);
        speaker.wipe();
    }
    assert!(wire.played.borrow()[last..].iter().all(|frame| *frame == 0));
    assert!(wire.played.borrow()[last - 1] != 0);
}

#[test]
fn a_late_packet_counts_one_gap_and_restores_the_lead() {
    let (wire, speaker, ..) = stream(0.0, 1);
    for _ in 0..5 {
        wire.run(48.0);
        speaker.wipe();
    }
    speaker.play(&packet(1, 48));
    speaker.play(&packet(49, 48));
    assert_eq!(speaker.gaps.get(), 1);
    assert_eq!(speaker.lead(), LEAD + 96);
}

#[test]
fn a_buffer_that_is_too_full_is_still_corrected() {
    let wire = Fake::new();
    let speaker = Speaker::new(wire.clone());
    for lead in LEAD + 1..=2 * LEAD + PACKET / 4 {
        wire.time.set((RING - lead) as f64);
        assert!(speaker.wanted() < 48 << 16, "asks for no less at a lead of {lead}");
    }
}

#[test]
fn a_pause_of_any_length_restarts_at_the_right_lead() {
    for pause in 180..2000 {
        let (wire, speaker, ..) = stream(0.0, 1);
        for _ in 0..pause / 48 {
            wire.run(48.0);
            speaker.wipe();
        }
        wire.run(f64::from(pause % 48));
        speaker.play(&packet(1, 48));
        assert_eq!((speaker.lead(), speaker.gaps.get()), (LEAD + 48, 1), "after a pause of {pause} frames");
    }
}

#[test]
fn the_requested_rate_stays_within_what_linux_accepts() {
    let wire = Fake::new();
    let speaker = Speaker::new(wire.clone());
    for start in 0..RING {
        wire.time.set(start as f64);
        let wanted = speaker.wanted();
        assert!((47 << 16..=49 << 16).contains(&wanted), "{wanted} at {start}");
    }
}

#[test]
fn the_one_speaker_plays_the_average_of_both_sides() {
    let wire = Fake::new();
    let speaker = Speaker::new(wire.clone());
    speaker.begin();
    let sides = [(1000_i16, 3000_i16), (i16::MAX, i16::MAX), (i16::MIN, i16::MIN), (-2000, 0)];
    for (left, right) in sides {
        let ([a, b], [c, d]) = (left.to_le_bytes(), right.to_le_bytes());
        speaker.play(&[a, b, c, d]);
    }
    for (place, average) in [2000, i16::MAX, i16::MIN, -1000].into_iter().enumerate() {
        assert_eq!(wire.get(LEAD + place), u32::from(average.cast_unsigned()) * 0x1_0001);
    }
}

#[test]
fn the_microphones_keep_their_sides() {
    let wire = Fake::new();
    wire.put(0, 0x1234_5678);
    let microphone = Microphone::new(wire.clone());
    microphone.open();
    wire.time.set(1.0);
    let mut bytes = [0; PACKET];
    assert_eq!(microphone.take(&mut bytes), 4);
    assert_eq!(bytes[..4], [0x34, 0x12, 0x78, 0x56]);
}

#[test]
fn the_microphone_starts_fresh_and_delivers_every_frame_once() {
    let wire = Fake::new();
    let microphone = Microphone::new(wire.clone());
    wire.hear(1000);
    microphone.open();
    let mut bytes = [0; PACKET];
    let mut next = 1000;
    for step in 0..10_000 {
        wire.hear(if step % 7 == 0 { 49 } else { 48 });
        let count = microphone.take(&mut bytes);
        for frame in bytes[..count].chunks(4) {
            assert_eq!(u32::from_be_bytes([frame[1], frame[0], frame[3], frame[2]]), next);
            next += 1;
        }
    }
    assert!(next > 480_000);
    assert_eq!(microphone.skips.get(), 0);
}

#[test]
fn a_computer_that_paused_gets_recent_sound_and_one_skip() {
    let wire = Fake::new();
    let microphone = Microphone::new(wire.clone());
    microphone.open();
    wire.hear(300);
    let mut bytes = [0; PACKET];
    assert_eq!(microphone.take(&mut bytes), 48 * 4);
    assert_eq!(u32::from_be_bytes([bytes[1], bytes[0], bytes[3], bytes[2]]), 252);
    assert_eq!(microphone.skips.get(), 1);
}

#[test]
fn without_clocks_there_is_no_sound_and_no_crash() {
    let wire = Fake::new();
    let (speaker, microphone) = (Speaker::new(wire.clone()), Microphone::new(wire));
    speaker.begin();
    microphone.open();
    let mut bytes = [0; PACKET];
    for _ in 0..1000 {
        speaker.play(&packet(1, 48));
        assert_eq!(speaker.wipe(), 0);
        assert_eq!(microphone.take(&mut bytes), 0);
    }
}
