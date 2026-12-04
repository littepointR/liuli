#![cfg_attr(target_os = "none", no_std)]

pub mod modes {
    include!(concat!(env!("OUT_DIR"), "/screen_modes.rs"));
}

pub mod io;

#[cfg(qemu_pl081)]
#[path = "dma.rs"]
mod dma_imp;
#[cfg(qemu_pdma)]
#[path = "pdma.rs"]
mod dma_imp;

pub mod dma {
    #[cfg(any(qemu_pl081, qemu_pdma))]
    pub const ENABLED: bool = true;
    #[cfg(not(any(qemu_pl081, qemu_pdma)))]
    pub const ENABLED: bool = false;

    #[cfg(any(qemu_pl081, qemu_pdma))]
    pub use super::dma_imp::{copy_row, take_counts};

    #[cfg(not(any(qemu_pl081, qemu_pdma)))]
    pub fn copy_row(dst: &mut [u16], src: &[u16]) -> Result<(), ()> {
        dst.copy_from_slice(src);
        Ok(())
    }

    #[cfg(not(any(qemu_pl081, qemu_pdma)))]
    pub fn take_counts() -> [u32; 2] {
        [0, 0]
    }
}

#[cfg(qemu_helium)]
mod helium;

pub mod accel {
    #[cfg(qemu_helium)]
    pub use super::helium::{Helium as BoardAccel, enable};

    #[cfg(qemu_helium)]
    pub fn take_blocks(accel: &mut BoardAccel) -> Option<u32> {
        Some(core::mem::take(&mut accel.blocks))
    }

    #[cfg(not(qemu_helium))]
    pub type BoardAccel = liuli::render::SoftAccel;

    #[cfg(not(qemu_helium))]
    pub fn enable() {}

    #[cfg(not(qemu_helium))]
    pub fn take_blocks(_: &mut BoardAccel) -> Option<u32> {
        None
    }
}

#[cfg(all(
    feature = "ramfb",
    any(target_arch = "riscv32", target_arch = "riscv64")
))]
pub mod ramfb;

#[cfg(all(
    target_os = "none",
    any(target_arch = "riscv32", target_arch = "riscv64")
))]
pub mod riscv;

#[cfg(all(target_os = "none", feature = "shield"))]
pub mod shield;

#[cfg(all(target_os = "none", feature = "spi-flash"))]
pub mod flash;
