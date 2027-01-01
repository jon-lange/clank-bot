use crate::level::Loudness;
use crate::usb::NAME;
use crate::wiring::Fault;
use core::fmt::{self, Display, Formatter};

pub const ROOM: usize = 320;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Waiting,
    Found,
    NotFound(Fault),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Report {
    pub state: State,
    pub playing: bool,
    pub listening: bool,
    pub clock: u32,
    pub lead: usize,
    pub gaps: u32,
    pub skips: u32,
    pub heard: [Loudness; 2],
}

impl Display for Report {
    fn fmt(&self, text: &mut Formatter<'_>) -> fmt::Result {
        write!(text, "{NAME}: ")?;
        match self.state {
            State::Waiting => return text.write_str("waiting for the sound board\r\n"),
            State::NotFound(fault) => return write!(text, "codec not found. {fault}\r\n"),
            State::Found if self.playing || self.listening => text.write_str("streaming")?,
            State::Found => text.write_str("codec found, ready")?,
        }
        if self.playing {
            write!(text, ", speaker lead {}", self.lead)?;
        }
        if self.listening {
            write!(text, ", microphones {} and {}", self.heard[0], self.heard[1])?;
        }
        write!(text, ". Clock {}, gaps {}, skips {}", self.clock, self.gaps, self.skips)?;
        if self.listening && self.heard == [Loudness(0); 2] {
            write!(text, ". The microphones send nothing. Check GP20 (Pico pin 26 to HAT pin 38)")?;
        }
        text.write_str("\r\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::ToString;

    const FOUND: Report = Report {
        state: State::Found,
        playing: false,
        listening: false,
        clock: 48_001,
        lead: 131,
        gaps: 2,
        skips: 3,
        heard: [Loudness(21), Loudness(0)],
    };

    #[test]
    fn each_state_reads_as_plain_words() {
        assert_eq!(Report::default().to_string(), "clank-sound: waiting for the sound board\r\n");
        assert_eq!(FOUND.to_string(), "clank-sound: codec found, ready. Clock 48001, gaps 2, skips 3\r\n");
        let streaming = Report { playing: true, listening: true, ..FOUND };
        assert_eq!(
            streaming.to_string(),
            "clank-sound: streaming, speaker lead 131, microphones 0.0021 and 0.0000. Clock 48001, gaps 2, skips 3\r\n"
        );
        let playing = Report { playing: true, ..FOUND };
        assert_eq!(playing.to_string(), "clank-sound: streaming, speaker lead 131. Clock 48001, gaps 2, skips 3\r\n");
    }

    #[test]
    fn a_fault_says_what_to_check() {
        let report = Report { state: State::NotFound(Fault::NoPower), playing: true, ..FOUND };
        let words = report.to_string();
        assert!(words.starts_with("clank-sound: codec not found. "), "{words}");
        assert!(words.contains("Pico pin 36 to HAT pin 1"), "{words}");
    }

    #[test]
    fn microphones_that_send_nothing_at_all_are_reported() {
        let report = Report { listening: true, heard: [Loudness(0); 2], ..FOUND };
        assert!(report.to_string().contains("Pico pin 26 to HAT pin 38"));
    }

    #[test]
    fn the_longest_report_fits_its_room() {
        let numbers = Report { clock: u32::MAX, lead: 511, gaps: u32::MAX, skips: u32::MAX, ..FOUND };
        let silent = Report { playing: true, listening: true, heard: [Loudness(0); 2], ..numbers };
        assert!(silent.to_string().len() <= ROOM && !silent.to_string().is_empty());
        for fault in Fault::ALL {
            assert!(Report { state: State::NotFound(fault), ..numbers }.to_string().len() <= ROOM, "{fault:?}");
        }
    }
}
