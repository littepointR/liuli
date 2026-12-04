//! Enter the replay once on the selected hart. QEMU's ELF loader initializes RAM.
use core::arch::{asm, global_asm};

const BOOT_HART: u32 = include!(concat!(env!("OUT_DIR"), "/hart.rs"));

global_asm!(
    ".section .text.init,\"ax\"", ".global _start", "_start:",
    "csrr a0, mhartid", "li t0, {hart}", "bne a0, t0, 1f",
    ".option push", ".option norelax", "la sp, _stack_top", ".option pop",
    "tail replay_entry", "1: wfi", "j 1b", hart = const BOOT_HART
);

unsafe extern "C" {
    fn liuli_qemu_main();
}

#[unsafe(no_mangle)]
extern "C" fn replay_entry(hart: usize) -> ! {
    let misa: usize;
    let vendor: usize;
    unsafe {
        asm!("csrr {}, misa", out(reg) misa, options(nostack));
        asm!("csrr {}, mvendorid", out(reg) vendor, options(nostack));
    }
    super::io::record_riscv(misa as u64, vendor as u32, hart as u32);
    unsafe { liuli_qemu_main() };
    super::io::exit(0)
}
