#![no_std]
#![no_main]
mod workload;
use core::ptr::{read_volatile, write_volatile};
use panel::Runtime;
use workload::{initialize, workload};

core::arch::global_asm!(
    r#"
.section .text.entry,"ax"
.thumb
.global entry
.type entry,%function
.thumb_func
entry:
    cpsid i
    ldr r0, =__stack_bottom
    ldr r1, =__stack_top
    ldr r2, =0xa5a5a5a5
1:  str r2, [r0], #4
    cmp r0, r1
    blo 1b
    mov sp, r1
    ldr r0, =__bss_start
    ldr r1, =__bss_end
    movs r2, #0
2:  cmp r0, r1
    bhs 3f
    str r2, [r0], #4
    b 2b
3:
    b run
"#
);

#[unsafe(no_mangle)]
static mut UI_STATE: Runtime = Runtime::empty();
const SAMPLES: usize = 31;
const HEADER: usize = 3;
#[unsafe(no_mangle)]
#[unsafe(link_section = ".report")]
static mut REPORT: [u32; HEADER + 4 * SAMPLES] = [0; HEADER + 4 * SAMPLES];
unsafe extern "C" {
    static __stack_bottom: u32;
    static __stack_top: u32;
}

#[unsafe(no_mangle)]
extern "C" fn run() -> ! {
    unsafe {
        let report = (&raw mut REPORT).cast::<u32>();
        write_volatile(report, 0);
        let demcr = 0xe000edfc as *mut u32;
        write_volatile(demcr, read_volatile(demcr) | (1 << 24));
        #[cfg(h743)]
        write_volatile(0xe0001fb0 as *mut u32, 0xc5acce55);
        let ctrl = 0xe0001000 as *mut u32;
        let cycle = 0xe0001004 as *mut u32;
        write_volatile(ctrl, read_volatile(ctrl) | 1);
        let ui = &mut *(&raw mut UI_STATE);
        for case in 0..4 {
            ui.reset_sources();
            initialize(ui, case);
            for sample in 0..SAMPLES + 2 {
                let a = read_volatile(cycle);
                workload(ui, case);
                let elapsed = read_volatile(cycle).wrapping_sub(a);
                if sample >= 2 {
                    write_volatile(report.add(HEADER + case * SAMPLES + sample - 2), elapsed);
                }
            }
        }
        let mut p = &raw const __stack_bottom;
        let top = &raw const __stack_top;
        while p < top && read_volatile(p) == 0xa5a5a5a5 {
            p = p.add(1);
        }
        write_volatile(report.add(1), (top as usize - p as usize) as u32);
        write_volatile(report.add(2), core::mem::size_of::<Runtime>() as u32);
        write_volatile(report, 0x52545549);
    }
    loop {
        core::hint::spin_loop();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe {
        write_volatile((&raw mut REPORT).cast::<u32>(), 0xbad00001);
    }
    loop {
        core::hint::spin_loop();
    }
}
