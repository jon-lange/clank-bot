use crate::codec::{ADDRESS, OLD_BOARD, PAGE, PROOF, RESET, SETUP, speaker};
use crate::wire;
use crate::wiring::{self, Fault};
use embassy_rp::Peri;
use embassy_rp::i2c::{Config, I2c, InterruptHandler};
use embassy_rp::interrupt::typelevel::{Binding, I2C1_IRQ};
use embassy_rp::mode::Async;
use embassy_rp::pac::io::vals::Inover;
use embassy_rp::pac::{IO_BANK0, PADS_BANK0};
use embassy_rp::peripherals::{I2C1, PIN_2, PIN_3};
use embassy_time::{Duration, Timer};

const DATA: usize = 2;
const CLOCK: usize = 3;
const PATIENCE: Duration = Duration::from_millis(20);
const TRIES: usize = 3;
const BETWEEN_TRIES: Duration = Duration::from_millis(3);
const POWER_UP: Duration = Duration::from_millis(300);

pub struct Board {
    bus: I2c<'static, Async>,
}

impl Board {
    pub async fn new(
        bus: Peri<'static, I2C1>,
        clock: Peri<'static, PIN_3>,
        data: Peri<'static, PIN_2>,
        interrupt: impl Binding<I2C1_IRQ, InterruptHandler<I2C1>>,
    ) -> Self {
        let mut config = Config::default();
        config.timeout = PATIENCE;
        let bus = I2c::new(bus, clock, data, interrupt, config);
        Timer::after(POWER_UP).await;
        Self { bus }
    }

    pub async fn start(&mut self) -> Result<(), Fault> {
        wire::drive_speaker(false);
        self.control_wires().await?;
        self.configure().await?;
        wire::changes().check()?;
        wire::drive_speaker(true);
        Ok(())
    }

    pub async fn control_wires(&self) -> Result<(), Fault> {
        let set = |down: bool, listens: bool| {
            for pin in [DATA, CLOCK] {
                PADS_BANK0.gpio(pin).modify(|pad| {
                    pad.set_ie(listens);
                    pad.set_pde(down);
                    pad.set_pue(!down);
                });
            }
        };
        let hide = |from: Inover| {
            for pin in [DATA, CLOCK] {
                IO_BANK0.gpio(pin).ctrl().modify(|control| control.set_inover(from));
            }
        };
        let high = |pin: usize| IO_BANK0.gpio(pin).status().read().infrompad();
        hide(Inover::High);
        set(true, false);
        Timer::after_micros(100).await;
        set(true, true);
        cortex_m::asm::delay(30);
        let (data, clock) = (high(DATA), high(CLOCK));
        set(false, true);
        Timer::after_micros(100).await;
        hide(Inover::Normal);
        wiring::control(data, clock)
    }

    pub async fn configure(&mut self) -> Result<(), Fault> {
        if self.write(PAGE).await.is_err() {
            let old = self.bus.write(OLD_BOARD, &[0]).await.is_ok();
            return Err(if old { Fault::OldBoard } else { Fault::NoAnswer });
        }
        self.write(RESET).await?;
        Timer::after_millis(10).await;
        for setting in SETUP {
            self.write(setting).await?;
        }
        Timer::after_millis(50).await;
        if self.answers().await { Ok(()) } else { Err(Fault::NoAnswer) }
    }

    pub async fn answers(&mut self) -> bool {
        for _ in 0..TRIES {
            if self.read(PROOF[0]).await == Some(PROOF[1]) {
                return true;
            }
            Timer::after(BETWEEN_TRIES).await;
        }
        false
    }

    pub async fn read(&mut self, register: u8) -> Option<u8> {
        let mut value = [0];
        self.bus.write_read(ADDRESS, &[register], &mut value).await.ok().map(|()| value[0])
    }

    pub async fn unmute(&mut self, on: bool) -> Result<(), Fault> {
        self.write(speaker(on)).await
    }

    async fn write(&mut self, setting: [u8; 2]) -> Result<(), Fault> {
        for _ in 0..TRIES {
            if self.bus.write(ADDRESS, &setting).await.is_ok() {
                return Ok(());
            }
            Timer::after(BETWEEN_TRIES).await;
        }
        Err(Fault::NoAnswer)
    }
}
