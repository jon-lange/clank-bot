pub const ADDRESS: u8 = 0x18;
pub const OLD_BOARD: u8 = 0x1a;
pub const PAGE: [u8; 2] = [0, 0];
pub const RESET: [u8; 2] = [1, 0x80];
pub const POWER: u8 = 94;
pub const POWERED: u8 = 0x98;
pub const PROOF: [u8; 2] = [8, 0xd0];

const CRYSTAL_HZ: u32 = 24_576_000;
pub const RATE: u32 = CRYSTAL_HZ / (128 * 4);

const MUTED: u8 = 0x80;
const LOUDEST: u8 = 12;

pub const SETUP: [[u8; 2]; 17] = [
    [3, 0x20],
    [101, 0x01],
    [102, 0x02],
    [7, 0x08],
    PROOF,
    [9, 0x00],
    [12, 0x50],
    [25, 0x80],
    [15, 0x40],
    [16, 0x40],
    [19, 0x04],
    [22, 0x04],
    [43, MUTED | LOUDEST],
    [82, 0x80],
    [37, 0x80],
    [86, 0x09],
    [93, 0x09],
];

pub fn speaker(on: bool) -> [u8; 2] {
    [43, if on { LOUDEST } else { MUTED | LOUDEST }]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after_setup() -> [u8; 128] {
        let mut registers = [0; 128];
        for [register, value] in SETUP {
            registers[usize::from(register)] = value;
        }
        registers
    }

    #[test]
    fn the_speaker_stays_muted_until_it_is_asked_for() {
        assert_eq!(after_setup()[43] & 0x80, 0x80);
        assert!(SETUP.iter().filter(|[register, _]| *register == 43).all(|[_, value]| value & 0x80 != 0));
        assert_eq!(speaker(false), [43, 0x80 | LOUDEST]);
        let mute = SETUP.iter().position(|[register, _]| *register == 43).unwrap();
        let output = SETUP.iter().position(|[register, _]| *register == 86).unwrap();
        assert!(mute < output);
    }

    #[test]
    fn the_loudest_setting_stays_six_decibels_under_full() {
        let [register, value] = speaker(true);
        assert_eq!(register, 43);
        assert_eq!(value & 0x80, 0);
        assert!((12..127).contains(&value), "{value} half decibels below full");
    }

    #[test]
    fn only_one_side_feeds_the_adding_amplifier() {
        let registers = after_setup();
        assert_eq!(registers[7] & 0b0001_1110, 0b0000_1000);
        assert_eq!(registers[82], 0x80);
        assert_eq!(registers[92], 0);
        assert_eq!(registers[37] & 0xc0, 0x80);
    }

    #[test]
    fn the_board_makes_both_clocks_from_its_own_crystal() {
        let registers = after_setup();
        assert_eq!(registers[8] & 0xc0, 0xc0);
        assert_eq!(registers[3] & 0x80, 0);
        assert_eq!(u32::from(registers[3] >> 3), 4);
        assert_eq!(registers[101], 1);
        assert_eq!(registers[102], 2);
        assert_eq!(registers[9], 0);
        assert_eq!(RATE, 48_000);
    }

    #[test]
    fn both_microphones_are_powered_and_open() {
        let registers = after_setup();
        assert_eq!(registers[25] >> 6, 2);
        for register in [15, 16] {
            assert_eq!(registers[register] & 0x80, 0);
        }
        for register in [19, 22] {
            assert_eq!(registers[register], 0x04);
        }
    }

    #[test]
    fn registers_the_chip_does_not_have_are_left_alone() {
        const LINE2: [u8; 10] = [17, 18, 20, 23, 45, 48, 52, 55, 80, 83];
        assert!(SETUP.iter().all(|[register, _]| !LINE2.contains(register) && *register > 1));
        assert!(!SETUP.is_empty());
    }
}
