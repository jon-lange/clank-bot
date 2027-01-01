#![cfg_attr(not(test), no_std)]

#[cfg(target_os = "none")]
pub mod board;
pub mod codec;
pub mod level;
pub mod report;
pub mod ring;
#[cfg(target_os = "none")]
pub mod text;
pub mod update;
pub mod usb;
#[cfg(target_os = "none")]
pub mod wire;
pub mod wiring;
