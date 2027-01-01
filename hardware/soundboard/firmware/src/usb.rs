use crate::codec::RATE;
use embassy_usb::class::cdc_acm::device::{self as cdc_acm, CdcAcmClass};
use embassy_usb::class::uac::device::SampleWidth;
use embassy_usb::class::uac::device::uac2::io_box::{self, Channels, IoBox};
use embassy_usb::driver::Driver;
use embassy_usb::{Builder, Config, UsbDevice};

pub const NAME: &str = "clank-sound";
const CHECK_NAME: &str = "clank-sound-check";
const ID: (u16, u16) = (0x1209, 0x0001);
const MILLIAMPS: u16 = 500;

pub struct Room<'d> {
    configuration: [u8; 512],
    capabilities: [u8; 64],
    control: [u8; 64],
    sound: io_box::State<'d, 0>,
    text: cdc_acm::State<'d>,
}

impl Room<'_> {
    pub fn new() -> Self {
        Self {
            configuration: [0; 512],
            capabilities: [0; 64],
            control: [0; 64],
            sound: io_box::State::new(),
            text: cdc_acm::State::new(),
        }
    }
}

impl Default for Room<'_> {
    fn default() -> Self {
        Self::new()
    }
}

pub struct Card<'d, D: Driver<'d>> {
    pub device: UsbDevice<'d, D>,
    pub text: CdcAcmClass<'d, D>,
    pub sound: Option<IoBox<'d, D, 0>>,
}

const fn serial(with_sound: bool) -> &'static str {
    if with_sound { NAME } else { CHECK_NAME }
}

pub fn card<'d, D: Driver<'d>>(driver: D, room: &'d mut Room<'d>, with_sound: bool) -> Card<'d, D> {
    let mut config = Config::new(ID.0, ID.1);
    config.manufacturer = Some("Clank");
    config.product = Some(if with_sound { "Clank sound" } else { "Clank sound wiring test" });
    config.serial_number = Some(serial(with_sound));
    config.max_power = MILLIAMPS;
    let Room { configuration, capabilities, control, sound, text } = room;
    let mut builder = Builder::new(driver, config, configuration, capabilities, &mut [], control);
    let stereo = Channels::Numbered(2);
    let format = io_box::Config::new(&[RATE], SampleWidth::Width2Byte, stereo, stereo);
    let sound = with_sound.then(|| IoBox::new(&mut builder, sound, format));
    let text = CdcAcmClass::new(&mut builder, text, cdc_acm::Config::new());
    Card { device: builder.build(), text, sound }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embassy_usb::device::test_utils::TestDriver;
    use std::boxed::Box;
    use std::vec::Vec;

    const INTERFACE: u8 = 4;
    const ENDPOINT: u8 = 5;
    const ASSOCIATION: u8 = 11;

    fn descriptors(with_sound: bool) -> Vec<Vec<u8>> {
        let room: &'static mut Room<'static> = Box::leak(Box::default());
        let start = room.configuration.as_ptr();
        drop(card(TestDriver::default(), room, with_sound));
        let bytes = unsafe { std::slice::from_raw_parts(start, 512) }.to_vec();
        let total = usize::from(u16::from_le_bytes([bytes[2], bytes[3]]));
        let (mut parts, mut at) = (Vec::new(), 0);
        while at < total {
            let length = usize::from(bytes[at]);
            parts.push(bytes[at..at + length].to_vec());
            at += length;
        }
        assert_eq!(at, total);
        parts
    }

    #[test]
    fn a_computer_can_tell_the_two_programs_apart() {
        assert_ne!(serial(true), serial(false));
    }

    fn streaming(parts: &[Vec<u8>], interface: u8) -> Vec<Vec<u8>> {
        let start = parts.iter().position(|part| part[1] == INTERFACE && part[2] == interface && part[3] == 1).unwrap();
        parts[start + 1..].iter().take_while(|part| part[1] != INTERFACE && part[1] != ASSOCIATION).cloned().collect()
    }

    fn audio_streams(parts: &[Vec<u8>]) -> Vec<u8> {
        parts
            .iter()
            .filter(|part| part[1] == INTERFACE && part[3] == 1 && part[5..8] == [1, 2, 0x20])
            .map(|part| part[2])
            .collect()
    }

    #[test]
    fn the_card_is_an_audio_class_two_device_with_a_text_port() {
        let parts = descriptors(true);
        assert_eq!(parts[0][4], 5, "interfaces");
        assert_eq!(parts[0][8], 250, "asks for 500 mA");
        let functions: Vec<_> = parts.iter().filter(|part| part[1] == ASSOCIATION).map(|part| part[4]).collect();
        assert_eq!(functions, [1, 2]);
        assert_eq!(audio_streams(&parts).len(), 2);
    }

    #[test]
    fn the_speaker_takes_stereo_and_asks_for_its_own_rate() {
        let parts = descriptors(true);
        let stream = streaming(&parts, audio_streams(&parts)[0]);
        let format = stream.iter().find(|part| part[1] == 0x24 && part[2] == 2).unwrap();
        assert_eq!(format[3..], [1, 2, 16]);
        let endpoints: Vec<_> = stream.iter().filter(|part| part[1] == ENDPOINT).collect();
        assert_eq!(endpoints.len(), 2);
        assert_eq!((endpoints[0][2] & 0x80, endpoints[0][3], endpoints[0][4]), (0, 0b0101, 196));
        assert_eq!((endpoints[1][2] & 0x80, endpoints[1][3], endpoints[1][4]), (0x80, 0b01_0001, 3));
    }

    #[test]
    fn the_microphone_sends_stereo_at_the_boards_rate() {
        let parts = descriptors(true);
        let stream = streaming(&parts, audio_streams(&parts)[1]);
        let endpoints: Vec<_> = stream.iter().filter(|part| part[1] == ENDPOINT).collect();
        assert_eq!(endpoints.len(), 1);
        assert_eq!((endpoints[0][2] & 0x80, endpoints[0][3], endpoints[0][4]), (0x80, 0b0101, 196));
    }

    #[test]
    fn no_two_endpoints_share_an_address() {
        let parts = descriptors(true);
        let mut addresses: Vec<_> = parts.iter().filter(|part| part[1] == ENDPOINT).map(|part| part[2]).collect();
        assert_eq!(addresses.len(), 6);
        addresses.sort_unstable();
        addresses.dedup();
        assert_eq!(addresses.len(), 6);
    }

    #[test]
    fn the_wiring_test_is_only_a_text_port() {
        let parts = descriptors(false);
        assert_eq!(parts[0][4], 2);
        assert_eq!(parts[0][8], 250);
    }
}
