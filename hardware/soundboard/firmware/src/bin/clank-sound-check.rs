#![no_std]
#![no_main]

use clank_sound::board::Board;
use clank_sound::codec::{POWER, POWERED};
use clank_sound::level::{Level, Loudness, beep, measure};
use clank_sound::ring::{LEAD, Microphone, PACKET, RING, Speaker};
use clank_sound::wire::{self, Loop, Ring};
use clank_sound::wiring::Fault;
use clank_sound::{text, usb};
use embassy_executor::Spawner;
use embassy_futures::join::join3;
use embassy_rp::peripherals::{I2C1, PIO0, USB};
use embassy_rp::{bind_interrupts, i2c, pio};
use embassy_time::{Duration, Instant, Ticker, Timer};
use embassy_usb::class::cdc_acm::device::Sender;
use embassy_usb::driver::Driver;
use panic_reset as _;
use static_cell::StaticCell;

bind_interrupts!(struct Interrupts {
    USBCTRL_IRQ => embassy_rp::usb::InterruptHandler<USB>;
    PIO0_IRQ_0 => pio::InterruptHandler<PIO0>;
    I2C1_IRQ => i2c::InterruptHandler<I2C1>;
});

static HEARD: StaticCell<Ring> = StaticCell::new();
static SAID: StaticCell<Ring> = StaticCell::new();
static ROOM: StaticCell<usb::Room> = StaticCell::new();

struct Heard {
    frames: usize,
    took: Duration,
    sides: [Loudness; 2],
}

struct Tester {
    board: Board,
    speaker: Speaker<Loop>,
    microphone: Microphone<Loop>,
}

impl Tester {
    async fn listen(&self, sound: impl Fn(usize) -> u32) -> Heard {
        let mut tick = Ticker::every(Duration::from_millis(1));
        let (mut levels, mut packet) = ([Level::default(); 2], [0; PACKET]);
        let (mut said, mut frames) = (0, 0);
        self.speaker.wipe();
        self.speaker.begin();
        self.microphone.open();
        let began = Instant::now();
        for _ in 0..1000 {
            tick.next().await;
            frames += self.speaker.wipe();
            for _ in self.speaker.lead()..LEAD {
                self.speaker.push(sound(said));
                said += 1;
            }
            let count = self.microphone.take(&mut packet);
            measure(&packet[..count], &mut levels);
        }
        Heard { frames, took: began.elapsed(), sides: levels.map(|level| level.loudness()) }
    }

    async fn run<'d, D: Driver<'d>>(&mut self, port: &mut Sender<'d, D>) -> Result<(), Fault> {
        wire::drive_speaker(false);
        self.board.control_wires().await?;
        text::say(port, "1 of 5  Power, ground, GP2 and GP3: ok\r\n").await;
        self.board.configure().await?;
        text::say(port, "2 of 5  The sound chip answers: ok\r\n").await;
        let changes = wire::changes();
        changes.check()?;
        wire::drive_speaker(true);
        Timer::after_millis(300).await;
        let quiet = self.listen(|_| 0).await;
        let rate = quiet.frames as u64 * 1_000_000 / quiet.took.as_micros().max(1);
        text::say(port, format_args!("3 of 5  Clocks on GP18 and GP19: ok, {rate} a second (48000 is right)\r\n"))
            .await;
        self.microphones(port, &quiet, changes.microphones_arrive()).await;
        self.beep(port, &quiet).await
    }

    async fn microphones<'d, D: Driver<'d>>(&self, port: &mut Sender<'d, D>, quiet: &Heard, arrives: bool) {
        let [left, right] = quiet.sides;
        let verdict = match (left.0, right.0) {
            _ if !arrives => "NOTHING ARRIVES. Check GP20 (Pico pin 26 to HAT pin 38)",
            (0, _) => "the left one is silent",
            (_, 0) => "the right one is silent",
            _ => "ok",
        };
        text::say(port, format_args!("4 of 5  Microphones: {verdict}. Left {left}, right {right}\r\n")).await;
    }

    async fn beep<'d, D: Driver<'d>>(&mut self, port: &mut Sender<'d, D>, quiet: &Heard) -> Result<(), Fault> {
        let powered = self.board.read(POWER).await.is_some_and(|state| state & POWERED == POWERED);
        if !powered {
            text::say(port, format_args!("Note: {}\r\n", Fault::NoOutput)).await;
        }
        text::say(port, "5 of 5  Listen: one soft beep now\r\n").await;
        self.board.unmute(true).await?;
        let loud = self.listen(beep).await;
        self.board.unmute(false).await?;
        let noticed = loud.sides.iter().zip(quiet.sides).any(|(loud, quiet)| loud.0 > 2 * quiet.0 + 5);
        let verdict = if noticed {
            "the microphones heard it"
        } else {
            "the microphones did not hear it. If you did not either, check the speaker plug and GP21 (Pico pin 27 to HAT pin 40)"
        };
        text::say(port, format_args!("        Left {}, right {}: {verdict}\r\n", loud.sides[0], loud.sides[1])).await;
        Ok(())
    }
}

#[embassy_executor::main(executor = "embassy_rp::executor::Executor", entry = "cortex_m_rt::entry")]
async fn main(_spawner: Spawner) {
    let chip = embassy_rp::init(embassy_rp::config::Config::default());
    let (heard, said) = wire::connect(
        pio::Pio::new(chip.PIO0, Interrupts),
        (chip.PIN_18, chip.PIN_19, chip.PIN_20, chip.PIN_21),
        (chip.DMA_CH0, chip.DMA_CH1, chip.DMA_CH2, chip.DMA_CH3),
        HEARD.init(Ring([0; RING])),
        SAID.init(Ring([0; RING])),
    );
    let driver = embassy_rp::usb::Driver::new(chip.USB, Interrupts);
    let usb::Card { mut device, text: port, .. } = usb::card(driver, ROOM.init(usb::Room::new()), false);
    let (mut sender, receiver) = port.split();
    let test = async {
        let board = Board::new(chip.I2C1, chip.PIN_3, chip.PIN_2, Interrupts).await;
        let mut tester = Tester { board, speaker: Speaker::new(said), microphone: Microphone::new(heard) };
        loop {
            text::reader(&mut sender).await;
            text::say(&mut sender, "\r\nClank sound wiring test\r\n").await;
            match tester.run(&mut sender).await {
                Ok(()) => text::say(&mut sender, "Test finished. Again in 5 seconds.\r\n").await,
                Err(fault) => {
                    wire::drive_speaker(false);
                    text::say(&mut sender, format_args!("STOP. {fault}\r\nUnplug USB before you move a wire.\r\n"))
                        .await;
                }
            }
            Timer::after_secs(5).await;
        }
    };
    join3(device.run(), test, text::obey(receiver)).await;
}
