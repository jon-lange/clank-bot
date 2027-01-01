use crate::report::ROOM;
use crate::update::Listener;
use core::fmt::{Display, Write};
use embassy_rp::rom_data::reset_to_usb_boot;
use embassy_time::Timer;
use embassy_usb::class::cdc_acm::device::{Receiver, Sender};
use embassy_usb::driver::Driver;
use heapless::String;

pub async fn obey<'d, D: Driver<'d>>(mut port: Receiver<'d, D>) {
    let (mut listener, mut packet) = (Listener::default(), [0; 64]);
    loop {
        port.wait_connection().await;
        while let Ok(count) = port.read_packet(&mut packet).await {
            if listener.hears_update(&packet[..count]) {
                reset_to_usb_boot(0, 0);
            }
        }
    }
}

pub async fn reader<'d, D: Driver<'d>>(port: &mut Sender<'d, D>) {
    port.wait_connection().await;
    while !port.dtr() {
        Timer::after_millis(50).await;
    }
}

pub async fn say<'d, D: Driver<'d>>(port: &mut Sender<'d, D>, words: impl Display) {
    let mut line = String::<ROOM>::new();
    let _ = write!(line, "{words}");
    let _ = port.write_transfer(line.as_bytes()).await;
}
