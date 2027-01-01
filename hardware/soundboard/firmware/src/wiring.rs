use crate::codec::RATE;
use core::fmt::{self, Display, Formatter};

const WORD_EDGES: u32 = 2 * RATE;
const BIT_EDGES: u32 = 32 * WORD_EDGES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    NoPower,
    NoControlData,
    NoControlClock,
    NoAnswer,
    OldBoard,
    NoOutput,
    NoClocks,
    NoBitClock,
    NoWordClock,
    ClocksSwapped,
    SoundSwapped,
    Stopped,
}

impl Fault {
    pub const ALL: [Self; 12] = [
        Self::NoPower,
        Self::NoControlData,
        Self::NoControlClock,
        Self::NoAnswer,
        Self::OldBoard,
        Self::NoOutput,
        Self::NoClocks,
        Self::NoBitClock,
        Self::NoWordClock,
        Self::ClocksSwapped,
        Self::SoundSwapped,
        Self::Stopped,
    ];
}

impl Display for Fault {
    fn fmt(&self, text: &mut Formatter<'_>) -> fmt::Result {
        text.write_str(match self {
            Self::NoPower => {
                "GP2 and GP3 are both low. Check 3.3 V (Pico pin 36 to HAT pin 1) and ground (Pico pin 38 to HAT pin 6), then 5 V (Pico pin 40 to HAT pin 2)."
            }
            Self::NoControlData => "GP2 is low. Check the wire from Pico pin 4 to HAT pin 3.",
            Self::NoControlClock => "GP3 is low. Check the wire from Pico pin 5 to HAT pin 5.",
            Self::NoAnswer => {
                "The sound chip does not answer. Check 5 V (Pico pin 40 to HAT pin 2), then see if GP2 (Pico pin 4 to HAT pin 3) and GP3 (Pico pin 5 to HAT pin 5) are swapped."
            }
            Self::OldBoard => "This is the older V1 board with another sound chip. This program needs V2.0.",
            Self::NoOutput => {
                "The sound chip answers but its output does not start. Check 5 V (Pico pin 40 to HAT pin 2)."
            }
            Self::NoClocks => {
                "No clock arrives. Check GP18 (Pico pin 24 to HAT pin 12) and GP19 (Pico pin 25 to HAT pin 35)."
            }
            Self::NoBitClock => "GP18 is still. Check the wire from Pico pin 24 to HAT pin 12.",
            Self::NoWordClock => "GP19 is still. Check the wire from Pico pin 25 to HAT pin 35.",
            Self::ClocksSwapped => {
                "GP18 and GP19 are swapped. Pico pin 24 goes to HAT pin 12, Pico pin 25 goes to HAT pin 35."
            }
            Self::SoundSwapped => {
                "GP20 and GP21 are swapped. Pico pin 26 goes to HAT pin 38, Pico pin 27 goes to HAT pin 40."
            }
            Self::Stopped => "The sound board stopped answering. A wire may be loose.",
        })
    }
}

pub fn control(data_high: bool, clock_high: bool) -> Result<(), Fault> {
    match (data_high, clock_high) {
        (true, true) => Ok(()),
        (false, false) => Err(Fault::NoPower),
        (false, true) => Err(Fault::NoControlData),
        (true, false) => Err(Fault::NoControlClock),
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Changes {
    pub micros: u32,
    pub bit_clock: u32,
    pub word_clock: u32,
    pub microphone: u32,
    pub speaker: u32,
}

impl Changes {
    fn near(self, count: u32, edges_a_second: u32) -> bool {
        let expected = u64::from(self.micros) * u64::from(edges_a_second) / 1_000_000;
        (expected / 2 + 1..=expected * 2).contains(&count.into())
    }

    fn busy(self, count: u32) -> bool {
        u64::from(count) > u64::from(self.micros) * u64::from(WORD_EDGES) / 2_000_000
    }

    pub fn microphones_arrive(self) -> bool {
        self.busy(self.microphone)
    }

    pub fn check(self) -> Result<(), Fault> {
        let Self { bit_clock, word_clock, microphone, speaker, .. } = self;
        if self.near(bit_clock, WORD_EDGES) && self.near(word_clock, BIT_EDGES) {
            return Err(Fault::ClocksSwapped);
        }
        match (self.near(bit_clock, BIT_EDGES), self.near(word_clock, WORD_EDGES)) {
            (false, false) => Err(Fault::NoClocks),
            (false, true) => Err(Fault::NoBitClock),
            (true, false) => Err(Fault::NoWordClock),
            (true, true) if self.busy(speaker) && speaker > microphone => Err(Fault::SoundSwapped),
            (true, true) => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::ToString;

    const RIGHT: Changes = Changes { micros: 3950, bit_clock: 12_134, word_clock: 380, microphone: 3000, speaker: 0 };

    #[test]
    fn control_wires_are_told_apart() {
        assert_eq!(control(true, true), Ok(()));
        assert_eq!(control(false, false), Err(Fault::NoPower));
        assert_eq!(control(false, true), Err(Fault::NoControlData));
        assert_eq!(control(true, false), Err(Fault::NoControlClock));
        assert!(Fault::NoPower.to_string().contains("Pico pin 40 to HAT pin 2"));
    }

    #[test]
    fn sound_wires_are_told_apart() {
        assert_eq!(RIGHT.check(), Ok(()));
        assert_eq!(Changes::default().check(), Err(Fault::NoClocks));
        assert_eq!(Changes { bit_clock: 0, ..RIGHT }.check(), Err(Fault::NoBitClock));
        assert_eq!(Changes { word_clock: 0, ..RIGHT }.check(), Err(Fault::NoWordClock));
        let swapped = Changes { bit_clock: RIGHT.word_clock, word_clock: RIGHT.bit_clock, ..RIGHT };
        assert_eq!(swapped.check(), Err(Fault::ClocksSwapped));
        let swapped = Changes { microphone: 0, speaker: RIGHT.microphone, ..RIGHT };
        assert_eq!(swapped.check(), Err(Fault::SoundSwapped));
    }

    #[test]
    fn stray_edges_on_a_loose_wire_do_not_hide_it() {
        for stray in [1, 40, 150] {
            assert_eq!(Changes { bit_clock: stray, word_clock: stray, ..RIGHT }.check(), Err(Fault::NoClocks));
            assert_eq!(Changes { bit_clock: stray, ..RIGHT }.check(), Err(Fault::NoBitClock));
            assert_eq!(Changes { word_clock: stray, ..RIGHT }.check(), Err(Fault::NoWordClock));
            let swapped = Changes { microphone: stray, speaker: RIGHT.microphone, ..RIGHT };
            assert_eq!(swapped.check(), Err(Fault::SoundSwapped));
            assert_eq!(Changes { speaker: stray, ..RIGHT }.check(), Ok(()));
            assert_eq!(Changes { microphone: 0, speaker: stray, ..RIGHT }.check(), Ok(()));
        }
    }

    #[test]
    fn a_loose_clock_that_copies_its_neighbour_is_found() {
        assert_eq!(Changes { bit_clock: RIGHT.word_clock + 1, ..RIGHT }.check(), Err(Fault::NoBitClock));
        assert_eq!(Changes { word_clock: RIGHT.bit_clock - 1, ..RIGHT }.check(), Err(Fault::NoWordClock));
    }

    #[test]
    fn a_loose_microphone_wire_is_told_from_a_quiet_room() {
        assert!(RIGHT.microphones_arrive());
        assert!(!Changes { microphone: 40, ..RIGHT }.microphones_arrive());
    }

    #[test]
    fn a_silent_microphone_does_not_stop_the_speaker() {
        assert_eq!(Changes { microphone: 0, ..RIGHT }.check(), Ok(()));
    }

    #[test]
    fn every_fault_names_the_pins_to_look_at() {
        let pins = [
            (Fault::NoPower, ["Pico pin 36 to HAT pin 1", "Pico pin 38 to HAT pin 6"]),
            (Fault::NoControlData, ["Pico pin 4 to HAT pin 3", "GP2"]),
            (Fault::NoControlClock, ["Pico pin 5 to HAT pin 5", "GP3"]),
            (Fault::NoAnswer, ["Pico pin 40 to HAT pin 2", "swapped"]),
            (Fault::OldBoard, ["V1", "V2.0"]),
            (Fault::NoOutput, ["Pico pin 40 to HAT pin 2", "5 V"]),
            (Fault::NoClocks, ["Pico pin 24 to HAT pin 12", "Pico pin 25 to HAT pin 35"]),
            (Fault::NoBitClock, ["Pico pin 24 to HAT pin 12", "GP18"]),
            (Fault::NoWordClock, ["Pico pin 25 to HAT pin 35", "GP19"]),
            (Fault::ClocksSwapped, ["GP18", "GP19"]),
            (Fault::SoundSwapped, ["GP20", "GP21"]),
            (Fault::Stopped, ["loose", "wire"]),
        ];
        for (fault, words) in pins {
            for word in words {
                assert!(fault.to_string().contains(word), "{fault:?} does not say {word}");
            }
        }
    }
}
