//! Bounded measurement windows. Only the performance build reads guest counters.
#[cfg(target_arch = "arm")]
pub fn start() -> u32 {
    use core::ptr::{read_volatile, write_volatile};
    unsafe {
        // Free-running SysTick on the processor clock, no interrupt. Each window
        // gets a fresh period. COUNTFLAG below rejects measurements spanning it.
        write_volatile(0xe000_e010 as *mut u32, 0);
        write_volatile(0xe000_e014 as *mut u32, 0xff_ffff);
        write_volatile(0xe000_e018 as *mut u32, 0);
        write_volatile(0xe000_e010 as *mut u32, 5);
        let mut value = 0;
        while value == 0 {
            value = read_volatile(0xe000_e018 as *const u32);
        }
        value
    }
}

#[cfg(target_arch = "arm")]
pub fn stop(before: u32) -> u32 {
    unsafe {
        let after = core::ptr::read_volatile(0xe000_e018 as *const u32);
        let ctrl = core::ptr::read_volatile(0xe000_e010 as *const u32);
        assert!(
            ctrl & (1 << 16) == 0 && before >= after,
            "SysTick sample overflow"
        );
        before - after
    }
}

#[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
pub fn start() -> u32 {
    let count: usize;
    unsafe {
        core::arch::asm!("csrr {}, minstret", out(reg) count, options(nostack));
    }
    count as u32
}

#[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
pub fn stop(before: u32) -> u32 {
    start().wrapping_sub(before)
}
