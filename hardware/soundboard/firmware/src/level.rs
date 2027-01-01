use core::fmt::{self, Display, Formatter};

pub const BEEP: usize = 48_000;
const WAVE: usize = 48;
const SOFT: i32 = 3277;
const FADE: usize = 2400;

pub fn beep(frame: usize) -> u32 {
    if frame >= BEEP {
        return 0;
    }
    let half = WAVE as i32 / 2;
    let step = (frame % WAVE) as i32;
    let (along, sign) = if step < half { (step, 1) } else { (step - half, -1) };
    let bow = SOFT * 4 * along * (half - along) / (half * half);
    let fade = frame.min(BEEP - 1 - frame).min(FADE) as i32;
    let sample = (sign * bow * fade / FADE as i32) as i16;
    u32::from(sample.cast_unsigned()) * 0x1_0001
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Loudness(pub u32);

impl Display for Loudness {
    fn fmt(&self, text: &mut Formatter<'_>) -> fmt::Result {
        write!(text, "{}.{:04}", self.0 / 10_000, self.0 % 10_000)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Level {
    squares: u64,
    count: u32,
}

impl Level {
    pub fn add(&mut self, sample: i16) {
        self.squares += u64::from(sample.unsigned_abs()).pow(2);
        self.count += 1;
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn loudness(&self) -> Loudness {
        let average = self.squares * 10_000 / u64::from(self.count.max(1));
        Loudness((average.isqrt() * 100 / 32_768) as u32)
    }
}

pub fn measure(packet: &[u8], levels: &mut [Level; 2]) {
    for [left_low, left_high, right_low, right_high] in packet.as_chunks::<4>().0 {
        levels[0].add(i16::from_le_bytes([*left_low, *left_high]));
        levels[1].add(i16::from_le_bytes([*right_low, *right_high]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::ToString;
    use std::vec::Vec;

    fn wave() -> Vec<i16> {
        (0..BEEP).map(|frame| (beep(frame) >> 16) as i16).collect()
    }

    #[test]
    fn the_beep_is_soft_and_starts_and_ends_in_silence() {
        let wave = wave();
        let loudest = wave.iter().map(|sample| sample.unsigned_abs()).max().unwrap();
        assert!((3000..=3400).contains(&loudest), "{loudest}");
        assert!(wave[0].abs() < 5 && wave[BEEP - 1].abs() < 5);
        assert!(wave[..200].iter().all(|sample| sample.abs() < 700));
        assert!(wave.windows(2).all(|pair| (pair[1] - pair[0]).abs() < 600));
        assert_eq!(beep(BEEP), 0);
        assert_eq!(beep(1234) >> 16, beep(1234) & 0xffff);
    }

    #[test]
    fn the_beep_is_one_thousand_waves_a_second() {
        let rises = wave().windows(2).filter(|pair| pair[0] < 0 && pair[1] >= 0).count();
        assert!((990..=1000).contains(&rises), "{rises}");
    }

    #[test]
    fn loudness_is_a_share_of_the_loudest_possible() {
        let mut level = Level::default();
        assert_eq!(level.loudness().to_string(), "0.0000");
        for sample in [16_384, -16_384, 16_384, -16_384] {
            level.add(sample);
        }
        assert_eq!(level.loudness().to_string(), "0.5000");
        let mut quiet = Level::default();
        quiet.add(66);
        assert_eq!(quiet.loudness().to_string(), "0.0020");
        let mut loud = Level::default();
        loud.add(i16::MIN);
        assert_eq!(loud.loudness().to_string(), "1.0000");
    }

    #[test]
    fn each_side_is_measured_by_itself() {
        let mut levels = [Level::default(); 2];
        measure(&[0x00, 0x40, 0, 0, 0x00, 0xc0, 0, 0], &mut levels);
        assert_eq!(levels.map(|level| level.loudness().to_string()), ["0.5000", "0.0000"]);
    }
}
