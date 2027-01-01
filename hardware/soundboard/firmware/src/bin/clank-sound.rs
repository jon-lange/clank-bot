#![no_std]
#![no_main]

use clank_sound::board::Board;
use clank_sound::level::{Level, measure};
use clank_sound::report::{Report, State};
use clank_sound::ring::{Microphone, PACKET, RING, Speaker};
use clank_sound::wire::{self, Loop, Ring};
use clank_sound::wiring::Fault;
use clank_sound::{text, usb};
use core::cell::Cell;
use embassy_executor::Spawner;
use embassy_futures::join::{join, join4};
use embassy_rp::peripherals::{I2C1, PIO0, USB};
use embassy_rp::watchdog::Watchdog;
use embassy_rp::{bind_interrupts, i2c, pio};
use embassy_time::{Duration, Ticker, Timer};
use embassy_usb::class::cdc_acm::device::Sender;
use embassy_usb::class::uac::device::Feedback;
use embassy_usb::class::uac::device::uac2::io_box::{ControlMonitor, IoBox};
use embassy_usb::driver::{Driver, EndpointIn, EndpointOut};
use panic_reset as _;
use static_cell::StaticCell;

bind_interrupts!(struct Interrupts {
    USBCTRL_IRQ => embassy_rp::usb::InterruptHandler<USB>;
    PIO0_IRQ_0 => pio::InterruptHandler<PIO0>;
    I2C1_IRQ => i2c::InterruptHandler<I2C1>;
});

const STUCK: Duration = Duration::from_secs(1);
const CHECKS_PER_SECOND: u32 = 200;

static HEARD: StaticCell<Ring> = StaticCell::new();
static SAID: StaticCell<Ring> = StaticCell::new();
static ROOM: StaticCell<usb::Room> = StaticCell::new();

#[derive(Default)]
struct Status {
    state: Cell<State>,
    playing: Cell<bool>,
    listening: Cell<bool>,
    frames: Cell<u32>,
    clock: Cell<u32>,
    levels: Cell<[Level; 2]>,
}

async fn play(mut line: impl EndpointOut, speaker: &Speaker<Loop>, status: &Status) {
    let mut packet = [0; PACKET];
    loop {
        line.wait_enabled().await;
        while let Ok(count) = line.read_transfer(&mut packet).await {
            if !status.playing.replace(true) {
                speaker.begin();
            }
            speaker.play(&packet[..count]);
        }
        status.playing.set(false);
    }
}

async fn steer<'d, D: Driver<'d>>(mut feedback: Feedback<'d, D>, speaker: &Speaker<Loop>) {
    loop {
        feedback.wait_enabled().await;
        while feedback.write(speaker.wanted()).await.is_ok() {}
    }
}

async fn hear(mut line: impl EndpointIn, microphone: &Microphone<Loop>, status: &Status) {
    let mut packet = [0; PACKET];
    loop {
        line.wait_enabled().await;
        microphone.open();
        status.listening.set(true);
        loop {
            let count = microphone.take(&mut packet);
            let mut levels = status.levels.get();
            measure(&packet[..count], &mut levels);
            status.levels.set(levels);
            if line.write_transfer(&packet[..count], false).await.is_err() {
                break;
            }
        }
        status.listening.set(false);
    }
}

async fn watch(mut watchdog: Watchdog<'_>, speaker: &Speaker<Loop>, status: &Status) {
    let mut tick = Ticker::every(Duration::from_millis(1));
    watchdog.start(STUCK);
    loop {
        let before = status.frames.get();
        for _ in 0..1000 {
            tick.next().await;
            watchdog.feed(STUCK);
            status.frames.set(status.frames.get().wrapping_add(speaker.wipe() as u32));
        }
        status.clock.set(status.frames.get().wrapping_sub(before));
    }
}

async fn serve(board: &mut Board, status: &Status) -> Result<(), Fault> {
    let mut tick = Ticker::every(Duration::from_hz(CHECKS_PER_SECOND.into()));
    let mut loud = false;
    loop {
        let before = status.frames.get();
        for _ in 0..CHECKS_PER_SECOND {
            tick.next().await;
            if status.playing.get() != loud {
                loud = !loud;
                board.unmute(loud).await?;
            }
        }
        if status.frames.get() == before || !board.answers().await {
            return Err(Fault::Stopped);
        }
    }
}

async fn keep(mut board: Board, status: &Status, monitor: ControlMonitor<'_, 0>) {
    loop {
        let started = board.start().await;
        if started.is_ok() {
            status.state.set(State::Found);
            monitor.set_clock_valid(true);
        }
        let ended = match started {
            Ok(()) => serve(&mut board, status).await,
            Err(fault) => Err(fault),
        };
        wire::drive_speaker(false);
        monitor.set_clock_valid(false);
        if let Err(fault) = ended {
            status.state.set(State::NotFound(fault));
        }
        Timer::after_secs(1).await;
    }
}

async fn tell<'d, D: Driver<'d>>(
    mut port: Sender<'d, D>,
    speaker: &Speaker<Loop>,
    microphone: &Microphone<Loop>,
    status: &Status,
) {
    loop {
        text::reader(&mut port).await;
        let levels = status.levels.take();
        let report = Report {
            state: status.state.get(),
            playing: status.playing.get(),
            listening: status.listening.get() && !levels[0].is_empty(),
            clock: status.clock.get(),
            lead: speaker.lead(),
            gaps: speaker.gaps.get(),
            skips: microphone.skips.get(),
            heard: levels.map(|level| level.loudness()),
        };
        text::say(&mut port, report).await;
        Timer::after_secs(1).await;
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
    let (speaker, microphone, status) = (Speaker::new(said), Microphone::new(heard), Status::default());
    let driver = embassy_rp::usb::Driver::new(chip.USB, Interrupts);
    let usb::Card { mut device, text: port, sound } = usb::card(driver, ROOM.init(usb::Room::new()), true);
    let Some(IoBox { line_out, line_in, feedback, control_monitor, .. }) = sound else { return };
    control_monitor.set_clock_valid(false);
    let (sender, receiver) = port.split();
    let sound = async {
        let board = Board::new(chip.I2C1, chip.PIN_3, chip.PIN_2, Interrupts).await;
        keep(board, &status, control_monitor).await;
    };
    join(
        join4(device.run(), sound, tell(sender, &speaker, &microphone, &status), text::obey(receiver)),
        join4(
            play(line_out, &speaker, &status),
            steer(feedback, &speaker),
            hear(line_in, &microphone, &status),
            watch(Watchdog::new(chip.WATCHDOG), &speaker, &status),
        ),
    )
    .await;
}
