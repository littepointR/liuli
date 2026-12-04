#![no_std]

pub mod display;
pub mod hardware;

pub use display::{Display, HEIGHT, WIDTH};

pub const DIAGNOSTICS: u8 = cfg!(feature = "diagnostics") as u8;
pub const TOUCH_IRQ: u8 = cfg!(feature = "touch-irq") as u8;

include!(concat!(env!("OUT_DIR"), "/boot_asm.rs"));
