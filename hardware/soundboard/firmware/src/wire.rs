use crate::ring::{RING, Wire};
use crate::wiring::Changes;
use embassy_rp::Peri;
use embassy_rp::pac::dma::vals::{DataSize, TreqSel};
use embassy_rp::pac::io::vals::Oeover;
use embassy_rp::peripherals::{DMA_CH0, DMA_CH1, DMA_CH2, DMA_CH3, PIN_18, PIN_19, PIN_20, PIN_21, PIO0};
use embassy_rp::pio::{Config, Direction, Pio, ShiftConfig, ShiftDirection};
use embassy_rp::{dma, pac};
use embassy_time::Instant;

const BIT_CLOCK: usize = 18;
const WORD_CLOCK: usize = 19;
const MICROPHONE: usize = 20;
const SPEAKER: usize = 21;
const SAMPLES: usize = 20_000;

#[repr(C, align(2048))]
pub struct Ring(pub [u32; RING]);

pub type Channels = (Peri<'static, DMA_CH0>, Peri<'static, DMA_CH1>, Peri<'static, DMA_CH2>, Peri<'static, DMA_CH3>);
pub type Pins = (Peri<'static, PIN_18>, Peri<'static, PIN_19>, Peri<'static, PIN_20>, Peri<'static, PIN_21>);

#[derive(Clone, Copy)]
pub struct Loop {
    channels: [usize; 2],
    ring: *mut u32,
    fills: bool,
}

impl Loop {
    fn start(ring: &'static mut Ring, port: *mut u32, treq: TreqSel, channels: [usize; 2], fills: bool) -> Self {
        let ring = ring.0.as_mut_ptr();
        let (from, to) = if fills { (port, ring) } else { (ring, port) };
        for (index, channel) in channels.into_iter().enumerate().rev() {
            let registers = pac::DMA.ch(channel);
            registers.read_addr().write_value(from as u32);
            registers.write_addr().write_value(to as u32);
            registers.trans_count().write(|count| count.set_count(RING as u32));
            let control = if index == 0 { registers.ctrl_trig() } else { registers.al1_ctrl() };
            control.write(|control| {
                control.set_treq_sel(treq);
                control.set_data_size(DataSize::SizeWord);
                control.set_incr_read(!fills);
                control.set_incr_write(fills);
                control.set_ring_sel(fills);
                control.set_ring_size(11);
                control.set_chain_to(channels[1 - index] as u8);
                control.set_en(true);
            });
        }
        Self { channels, ring, fills }
    }
}

impl Wire for Loop {
    fn at(&self) -> usize {
        let second = pac::DMA.ch(self.channels[1]);
        let busy = if second.ctrl_trig().read().busy() { second } else { pac::DMA.ch(self.channels[0]) };
        let address = if self.fills { busy.write_addr().read() } else { busy.read_addr().read() };
        (address as usize - self.ring as usize) / 4 % RING
    }

    fn get(&self, index: usize) -> u32 {
        unsafe { self.ring.add(index % RING).read_volatile() }
    }

    fn put(&self, index: usize, frame: u32) {
        unsafe { self.ring.add(index % RING).write_volatile(frame) }
    }
}

pub fn drive_speaker(on: bool) {
    let control = pac::IO_BANK0.gpio(SPEAKER).ctrl();
    control.modify(|control| control.set_oeover(if on { Oeover::Normal } else { Oeover::Disable }));
}

pub fn changes() -> Changes {
    let began = Instant::now();
    let mut counts = [0; 4];
    let mut before = pac::SIO.gpio_in(0).read();
    for _ in 0..SAMPLES {
        let now = pac::SIO.gpio_in(0).read();
        let changed = (now ^ before) >> BIT_CLOCK;
        before = now;
        counts[0] += changed & 1;
        counts[1] += changed >> 1 & 1;
        counts[2] += changed >> 2 & 1;
        counts[3] += changed >> 3 & 1;
    }
    let [bit_clock, word_clock, microphone, speaker] = counts;
    let micros = began.elapsed().as_micros() as u32;
    Changes { micros, bit_clock, word_clock, microphone, speaker }
}

pub fn connect(
    Pio { mut common, sm0: mut machine, .. }: Pio<'static, PIO0>,
    pins: Pins,
    channels: Channels,
    heard: &'static mut Ring,
    said: &'static mut Ring,
) -> (Loop, Loop) {
    let program = pio::pio_asm!(
        "wait 1 gpio 19",
        "wait 0 gpio 19",
        "wait 1 gpio 18",
        ".wrap_target",
        "set x, 30",
        "bits:",
        "wait 0 gpio 18",
        "out pins, 1",
        "wait 1 gpio 18",
        "in pins, 1",
        "jmp x-- bits",
        "wait 1 gpio 19",
        "wait 0 gpio 19",
        "out pins, 1",
        "wait 1 gpio 18",
        "in pins, 1",
        ".wrap"
    );
    let bit_clock = common.make_pio_pin(pins.0);
    let word_clock = common.make_pio_pin(pins.1);
    let microphone = common.make_pio_pin(pins.2);
    let speaker = common.make_pio_pin(pins.3);
    drive_speaker(false);
    for pin in [BIT_CLOCK, WORD_CLOCK, MICROPHONE, SPEAKER] {
        pac::PADS_BANK0.gpio(pin).modify(|pad| pad.set_pde(true));
    }
    let mut config = Config::default();
    config.use_program(&common.load_program(&program.program), &[]);
    config.set_in_pins(&[&microphone]);
    config.set_out_pins(&[&speaker]);
    let shift = ShiftConfig { threshold: 32, direction: ShiftDirection::Left, auto_fill: true };
    (config.shift_in, config.shift_out) = (shift, shift);
    machine.set_config(&config);
    machine.set_pin_dirs(Direction::In, &[&bit_clock, &word_clock, &microphone]);
    machine.set_pin_dirs(Direction::Out, &[&speaker]);
    let channels = (
        dma::Channel::new_no_interrupt(channels.0).number().into(),
        dma::Channel::new_no_interrupt(channels.1).number().into(),
        dma::Channel::new_no_interrupt(channels.2).number().into(),
        dma::Channel::new_no_interrupt(channels.3).number().into(),
    );
    let (receive, send) = machine.rx_tx();
    let microphone = Loop::start(heard, receive.fifo_address(), receive.dreq(), [channels.0, channels.1], true);
    let speaker = Loop::start(said, send.fifo_address(), send.dreq(), [channels.2, channels.3], false);
    machine.set_enable(true);
    core::mem::forget((common, machine));
    (microphone, speaker)
}
