#[cfg(oled)]
use crate::panel::{Pages, Panel};
#[cfg(not(oled))]
use crate::{display::Display, hardware as hw};
use core::ptr::{read_volatile, write_volatile};
use liuli::prelude::*;
use local_update::{Binding, TRACE, mount};
const W: usize = if cfg!(oled) { 128 } else { 800 };
const H: usize = if cfg!(oled) { 64 } else { 480 };
const N: usize = TRACE.len();
static mut STORE: Storage = Storage::ZERO;
static mut BAND: [u16; W * 8] = [0; W * 8];
#[cfg(oled)]
static mut PAGES: Pages = Pages::new();
#[cfg(oled)]
static mut FRONT: [u8; 1024] = [0; 1024];
#[cfg(all(oled, feature = "diagnostics"))]
static mut CAPTURE: [u8; N * 1024] = [0; N * 1024];
#[cfg(feature = "diagnostics")]
#[cfg_attr(not(oled), unsafe(link_section = ".report"))]
#[unsafe(no_mangle)]
static mut ABC_REPORT: [u32; 16] = [0; 16];
const FIELDS: usize = 30;
#[cfg(feature = "diagnostics")]
static mut ROWS: [[u32; FIELDS]; N] = [[0; FIELDS]; N];
#[inline]
fn report(i: usize, v: u32) {
    #[cfg(feature = "diagnostics")]
    unsafe {
        write_volatile((&raw mut ABC_REPORT).cast::<u32>().add(i), v)
    }
}
#[cfg(feature = "diagnostics")]
fn request(i: usize) -> u32 {
    unsafe { read_volatile((&raw const ABC_REPORT).cast::<u32>().add(i)) }
}
#[inline]
fn cycles() -> u32 {
    unsafe { read_volatile(0xe0001004 as *const u32) }
}
#[inline]
fn elapsed(start: u32) -> u32 {
    cycles().wrapping_sub(start)
}
#[cfg(oled)]
unsafe extern "C" {
    fn board_init();
    fn oled_connect() -> u8;
    fn oled_submit(a: u8, page: u8, col: u8, p: *const u8, n: u32);
    fn oled_poll() -> i32;
}
#[cfg(all(oled, feature = "diagnostics"))]
unsafe extern "C" {
    static abc_stops: u32;
    static abc_payload: u32;
    static abc_stop_cycle: u32;
}
#[cfg(oled)]
#[cortex_m_rt::exception]
fn SysTick() {}
#[cfg(oled)]
#[cortex_m_rt::entry]
fn main() -> ! {
    unsafe {
        board_init();
        let demcr = 0xe000edfc as *mut u32;
        write_volatile(demcr, read_volatile(demcr) | (1 << 24));
        let ctrl = 0xe0001000 as *mut u32;
        write_volatile(ctrl, read_volatile(ctrl) | 1);
    }
    let address = unsafe { oled_connect() };
    report(8, address as u32);
    run(address)
}
#[cfg(not(oled))]
core::arch::global_asm!(include_str!("../../../boards/fk743m2-iit6/src/boot.s"),diagnostics=const 1,touch_irq=const 0);
#[cfg(not(oled))]
#[unsafe(no_mangle)]
extern "C" fn TIM7() {}
#[cfg(not(oled))]
#[unsafe(no_mangle)]
extern "C" fn firmware_main() -> ! {
    hw::clocks().unwrap();
    hw::sdram().unwrap();
    let display = Display::new().unwrap();
    run(display)
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    report(0, 0xbad00002);
    loop {
        core::hint::spin_loop()
    }
}
#[cfg(oled)]
type Device = u8;
#[cfg(not(oled))]
type Device = Display;
fn run(mut device: Device) -> ! {
    let storage = unsafe { &mut *(&raw mut STORE) };
    let band = unsafe { &mut *(&raw mut BAND) };
    #[cfg(feature = "diagnostics")]
    {
        report(4, (&raw const ROWS) as u32);
        report(5, (N * FIELDS * 4) as u32);
        #[cfg(oled)]
        report(6, (&raw const CAPTURE) as u32);
        #[cfg(not(oled))]
        report(6, 0xc0400000);
    }
    let mut seq = 0;
    report(0, 0x41424331);
    loop {
        #[cfg(feature = "diagnostics")]
        {
            while request(1) == seq {
                core::hint::spin_loop();
            }
            seq = request(1);
        }
        #[cfg(not(feature = "diagnostics"))]
        {
            seq += 1;
        }
        #[cfg(feature = "diagnostics")]
        let scale = request(2) as u8;
        #[cfg(not(feature = "diagnostics"))]
        let scale = (seq % 3) as u8;
        #[cfg(feature = "diagnostics")]
        let capture = request(3) != 0;
        let mut binding = Binding::new();
        let mut ui = mount(storage, W as u32, H as u32, scale);
        let mut offset = 0usize;
        for index in 0..N {
            #[cfg(abc_counts)]
            for c in liuli::core::ABC_COUNTS
                .iter()
                .chain(&liuli::core::ABC_PEAKS)
            {
                c.store(0, core::sync::atomic::Ordering::Relaxed);
            }
            #[cfg(all(not(oled), feature = "frame-profile"))]
            {
                device.sample = Default::default();
            }
            #[cfg(all(oled, feature = "diagnostics"))]
            let bus_before = unsafe {
                (
                    read_volatile(&raw const abc_stops),
                    read_volatile(&raw const abc_payload),
                )
            };
            #[cfg(feature = "diagnostics")]
            let t0 = cycles();
            binding
                .frame(&mut ui, index, InstantMs(index as u64 * 16))
                .unwrap();
            #[cfg(feature = "diagnostics")]
            let build = elapsed(t0);
            #[cfg(oled)]
            let status = {
                let mut panel = Panel {
                    pages: unsafe { &mut *(&raw mut PAGES) },
                    write_page: |_, _: &[u8; 128]| Ok(()),
                };
                ui.present(&mut panel, band).unwrap()
            };
            #[cfg(not(oled))]
            let status = ui.present(&mut device, band).unwrap();
            let mut stop_irq = 0;
            let mut wait = 0;
            let mut bytes = 0;
            let mut stops = 0;
            let mut dma = 0;
            let mut swap = 0;
            let mut repair = 0;
            #[cfg(oled)]
            if status == PresentStatus::Presented {
                let next = unsafe { (&*(&raw const PAGES)).bytes() };
                let front = unsafe { &mut *(&raw mut FRONT) };
                for page in 0..8 {
                    let i = page * 128;
                    let span = if index == 0 {
                        Some(0..128)
                    } else {
                        liuli::render::mono::changed_columns::<128>(
                            front[i..i + 128].try_into().unwrap(),
                            next[i..i + 128].try_into().unwrap(),
                        )
                    };
                    if let Some(s) = span {
                        if device != 0 {
                            let ts = cycles();
                            unsafe {
                                oled_submit(
                                    device,
                                    page as u8,
                                    s.start as u8,
                                    next.as_ptr().add(i + s.start),
                                    s.len() as u32,
                                );
                            }
                            loop {
                                match unsafe { oled_poll() } {
                                    1 => break,
                                    0 if elapsed(ts) < 16000000 => (),
                                    _ => panic!("i2c"),
                                }
                            }
                            #[cfg(feature = "diagnostics")]
                            {
                                wait += elapsed(ts);
                                stop_irq += unsafe { read_volatile(&raw const abc_stop_cycle) }
                                    .wrapping_sub(ts);
                            }
                        }
                    }
                }
                front.copy_from_slice(next);
            }
            #[cfg(feature = "diagnostics")]
            let total = elapsed(t0);
            #[cfg(all(not(oled), feature = "frame-profile"))]
            {
                wait = device.sample.wait;
                swap = device.sample.swap;
                dma = device.sample.dma_uploads;
                repair = device.sample.repair_pixels;
            }
            #[cfg(feature = "diagnostics")]
            {
                #[cfg(oled)]
                unsafe {
                    stops = read_volatile(&raw const abc_stops).wrapping_sub(bus_before.0);
                    bytes = read_volatile(&raw const abc_payload).wrapping_sub(bus_before.1);
                }
                let mut image_len = 0;
                #[cfg(not(oled))]
                {
                    assert_eq!(
                        unsafe { read_volatile(0x500010ac as *const u32) },
                        device.front() as u32
                    );
                    assert_eq!(hw::status() & 6, 0);
                }
                if capture {
                    #[cfg(oled)]
                    unsafe {
                        core::ptr::copy_nonoverlapping(
                            (&raw const FRONT).cast::<u8>(),
                            (&raw mut CAPTURE).cast::<u8>().add(offset),
                            1024,
                        );
                        image_len = 1024;
                    }
                    #[cfg(not(oled))]
                    {
                        image_len = device.snapshot() as usize;
                        assert!(image_len < 512 * 1024 && offset + image_len < 8 * 1024 * 1024);
                        unsafe {
                            core::ptr::copy_nonoverlapping(
                                0xc0180000 as *const u8,
                                (0xc0400000 + offset) as *mut u8,
                                image_len,
                            );
                        }
                    }
                }
                let m = if status == PresentStatus::Presented {
                    ui.last_metrics()
                } else {
                    FrameMetrics::ZERO
                };
                let t = ui.active_tree();
                let cmds = ui.active_commands().count;
                let mut row = [0; FIELDS];
                row[..19].copy_from_slice(&[
                    index as u32,
                    build,
                    total,
                    wait,
                    swap,
                    dma,
                    repair,
                    bytes,
                    stops,
                    m.pixels_sent,
                    m.commands_replayed,
                    m.measured_nodes,
                    t.active_count as u32,
                    t.text_len as u32,
                    cmds as u32,
                    offset as u32,
                    image_len as u32,
                    (status == PresentStatus::Presented) as u32,
                    TRACE[index].len() as u32,
                ]);
                #[cfg(abc_counts)]
                for (dst, c) in row[19..25].iter_mut().zip(&liuli::core::ABC_COUNTS) {
                    *dst = c.load(core::sync::atomic::Ordering::Relaxed);
                }
                row[25] = t
                    .nodes
                    .iter()
                    .filter(|n| {
                        n.occupied
                            && matches!(n.kind, NodeKind::Label | NodeKind::Button | NodeKind::Tab)
                    })
                    .count() as u32;
                row[27] = stop_irq;
                #[cfg(abc_counts)]
                {
                    row[28] = row[14]
                        .max(liuli::core::ABC_PEAKS[0].load(core::sync::atomic::Ordering::Relaxed));
                    row[29] = row[13]
                        .max(liuli::core::ABC_PEAKS[1].load(core::sync::atomic::Ordering::Relaxed));
                }
                row[26] = ui.active_tree().sparklines.slice(0).len() as u32;
                unsafe {
                    (&raw mut ROWS)
                        .cast::<[u32; FIELDS]>()
                        .add(index)
                        .write(row);
                }
                offset += image_len;
            }
        }
        #[cfg(feature = "diagnostics")]
        {
            #[cfg(not(oled))]
            {
                hw::clean_cache((&raw const ROWS) as usize, N * FIELDS * 4);
                if offset > 0 {
                    hw::clean_cache(0xc0400000, offset);
                }
            }
            report(7, offset as u32);
            report(9, seq);
        }
    }
}
