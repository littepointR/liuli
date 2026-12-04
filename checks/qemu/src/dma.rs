//! PL081 channel 0 at the MMIO address supplied by the board. A band can have an odd x/width.
use core::ptr::{read_volatile, write_volatile};
use core::sync::atomic::{AtomicU32, Ordering};

const DMA: usize = include!(concat!(env!("OUT_DIR"), "/dma-base.rs"));
static TRANSFERS: AtomicU32 = AtomicU32::new(0);
static PIXELS: AtomicU32 = AtomicU32::new(0);

pub fn take_counts() -> [u32; 2] {
    [
        TRANSFERS.swap(0, Ordering::Relaxed),
        PIXELS.swap(0, Ordering::Relaxed),
    ]
}

pub fn copy_row(dst: &mut [u16], src: &[u16]) -> Result<(), ()> {
    if dst.len() != src.len() || src.is_empty() || src.len() > 4095 {
        return Err(());
    }
    let write = |offset, value| unsafe { write_volatile((DMA + offset) as *mut u32, value) };
    let read = |offset| unsafe { read_volatile((DMA + offset) as *const u32) };
    write(0x30, 1); // Enable the controller and clear stale completion/error.
    write(0x08, 1);
    write(0x10, 1);
    write(0x100, src.as_ptr() as u32);
    write(0x104, dst.as_mut_ptr() as u32);
    write(0x108, 0);
    write(
        0x10c,
        src.len() as u32 | (1 << 18) | (1 << 21) | (3 << 26) | (1 << 31),
    );
    unsafe { core::arch::asm!("dmb sy", options(nostack, preserves_flags)) };
    write(0x110, 1);
    while read(0x14) & 1 == 0 {
        if read(0x18) & 1 != 0 {
            write(0x110, 0);
            return Err(());
        }
    }
    unsafe { core::arch::asm!("dmb sy", options(nostack, preserves_flags)) };
    TRANSFERS.fetch_add(1, Ordering::Relaxed);
    PIXELS.fetch_add(src.len() as u32, Ordering::Relaxed);
    Ok(())
}
