#![no_std]
#![no_main]
use core::ptr::{read_volatile, write_volatile};
use panel::Runtime;

core::arch::global_asm!(
    r#"
.section .text.entry,"ax"
.thumb
.global entry
.type entry,%function
.thumb_func
entry:
    cpsid i
    ldr r0, =__bss_start
    ldr r1, =__bss_end
    movs r2, #0
1:  cmp r0, r1
    bhs 2f
    str r2, [r0], #4
    b 1b
2:  b run
"#
);
static mut STATE: Runtime = Runtime::empty();
// Host-provided records for this link probe. Fields are (sequence, source, value, ack).
static mut INPUT: [u32; 4] = [0; 4];
#[unsafe(no_mangle)]
extern "C" fn run() -> ! {
    unsafe {
        let ui = &mut *(&raw mut STATE);
        ui.mount();
        let input = (&raw mut INPUT).cast::<u32>();
        let mut last = 0;
        loop {
            let seq = read_volatile(input);
            if seq != last {
                ui.set(
                    read_volatile(input.add(1)) as usize,
                    read_volatile(input.add(2)) as i16,
                );
                ui.flush();
                core::hint::black_box(&ui.slots);
                write_volatile(input.add(3), seq);
                last = seq;
            }
        }
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
