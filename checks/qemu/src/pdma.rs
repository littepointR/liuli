//! SiFive U channel 0. QEMU implements the 64-bit transfer registers as word pairs.
use core::arch::asm;
use core::ptr::{read_volatile, write_volatile};
use core::sync::atomic::{AtomicU32, Ordering};

static TRANSFERS: AtomicU32 = AtomicU32::new(0);
static PIXELS: AtomicU32 = AtomicU32::new(0);

pub fn take_counts() -> [u32; 2] {
    [
        TRANSFERS.swap(0, Ordering::Relaxed),
        PIXELS.swap(0, Ordering::Relaxed),
    ]
}

pub fn copy_row(dst: &mut [u16], src: &[u16]) -> Result<(), ()> {
    if src.is_empty() || dst.len() != src.len() {
        return Err(());
    }
    let base: usize = include!(concat!(env!("OUT_DIR"), "/dma-base.rs"));
    let write = |off, value| unsafe { write_volatile((base + off) as *mut u32, value) };
    let read = |off| unsafe { read_volatile((base + off) as *const u32) };
    write(0, 1); // claim; clear prior done/error
    write(4, (1 << 28) | (1 << 24)); // half-word source and destination
    for (off, value) in [
        (8, core::mem::size_of_val(src)),
        (16, dst.as_mut_ptr() as usize),
        (24, src.as_ptr() as usize),
    ] {
        write(off, value as u32);
        write(off + 4, ((value as u64) >> 32) as u32);
    }
    unsafe {
        asm!("fence iorw, iorw", options(nostack));
    }
    write(0, 3);
    loop {
        let status = read(0);
        if status & (1 << 31) != 0 {
            return Err(());
        }
        if status & (1 << 30) != 0 {
            break;
        }
    }
    unsafe {
        asm!("fence iorw, iorw", options(nostack));
    }
    if read(0x108) != 0 || read(0x10c) != 0 {
        return Err(());
    }
    TRANSFERS.fetch_add(1, Ordering::Relaxed);
    PIXELS.fetch_add(src.len() as u32, Ordering::Relaxed);
    Ok(())
}
