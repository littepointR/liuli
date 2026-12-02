//! Board-paced input, render timings and scanout for the optional SWD fixture.
use super::*;
use core::sync::atomic::{AtomicU32, Ordering};

const STEPS: &[(u32, Option<RawInput>)] = include!(concat!(env!("OUT_DIR"), "/frame_steps.rs"));
static ORIGIN: AtomicU32 = AtomicU32::new(0);
fn frame_us() -> u64 {
    u64::from(hw::cycles().wrapping_sub(ORIGIN.load(Ordering::Relaxed)) / hw::CPU_MHZ)
}
static START: AtomicU32 = AtomicU32::new(0);
static COUNT: AtomicU32 = AtomicU32::new(0);
static NEXT: AtomicU32 = AtomicU32::new(0);
static CAPTURED: [AtomicU32; STEPS.len()] = [const { AtomicU32::new(0) }; STEPS.len()];

/// TIM7 produces the same timestamped FIFO records as a physical GT911 sample.
/// Fixture time is the acquisition time; scheduling jitter is bounded by the timer period.
pub fn sample_due(raw_ms: u32) {
    let start = START.load(Ordering::Relaxed);
    let count = COUNT.load(Ordering::Acquire) as usize;
    let mut i = NEXT.load(Ordering::Relaxed) as usize;
    while i < count && STEPS[i].0 <= raw_ms.wrapping_sub(start) {
        let (ms, event) = STEPS[i];
        CAPTURED[i].store(raw_ms.wrapping_sub(start), Ordering::Relaxed);
        sampling::push(
            start.wrapping_add(ms),
            event.map_or(sampling::Event::Tick, sampling::Event::Input),
        );
        i += 1;
    }
    NEXT.store(i as u32, Ordering::Relaxed);
    if i == count {
        sampling::replay_timer(false);
    }
}
pub fn run(
    ui: &mut Ui<'_>,
    screen: &mut Display,
    band: &mut [u16],
    frames: &mut u32,
) -> Result<(), u32> {
    let mut rows = [[0u32; 23]; STEPS.len()];
    while read_report(10) == 0 {
        cortex_m::asm::wfi();
    }
    let count = read_report(12) as usize;
    if !(1..=STEPS.len()).contains(&count) {
        return Err(23);
    }
    let batch = read_report(11) == 1;
    let start = sampling::millis();
    let elapsed = || sampling::millis().wrapping_sub(start);
    let mut contacts = sampling::Contacts::default();
    if batch {
        START.store(start, Ordering::Relaxed);
        COUNT.store(count as u32, Ordering::Release);
        sampling::replay_timer(true);
    }
    let mut i = 0;
    while i < count {
        if !contacts.active() {
            screen.repair_idle(|| !sampling::pending() && elapsed() + 2 < STEPS[i].0);
        }
        let first = i;
        let cutoff;
        if batch {
            while !sampling::pending() {
                cortex_m::asm::wfi();
            }
            let raw = sampling::millis();
            cutoff = raw.wrapping_sub(start);
            while let Some((captured, event)) = sampling::pop_due(raw) {
                let ms = captured.wrapping_sub(start);
                if ms != STEPS[i].0 || matches!(event, sampling::Event::CancelContacts) {
                    return Err(24);
                }
                contacts.dispatch(ui, event, InstantMs(u64::from(ms)))?;
                i += 1;
            }
        } else {
            let (ms, event) = STEPS[i];
            while elapsed() < ms {
                cortex_m::asm::wfi();
            }
            cutoff = elapsed();
            CAPTURED[i].store(cutoff, Ordering::Relaxed);
            contacts.dispatch(
                ui,
                event.map_or(sampling::Event::Tick, sampling::Event::Input),
                InstantMs(u64::from(ms)),
            )?;
            i += 1;
        }
        screen.sample = Default::default();
        ORIGIN.store(hw::cycles(), Ordering::Relaxed);
        ui.active_commands().profile.begin(frame_us);
        present(ui, screen, band, frames)?;
        let duration = frame_us() as u32;
        let done = elapsed();
        let raster = ui.active_commands().profile.finish();
        for j in first..i {
            let row = &mut rows[j];
            row[..4].copy_from_slice(&[STEPS[j].0, cutoff, done, *frames]);
            row[4] = duration;
            for (dst, us) in row[5..11].iter_mut().zip(raster.microseconds) {
                *dst = us as u32;
            }
            let s = &screen.sample;
            row[11..15]
                .copy_from_slice(&[s.wait, s.cache, s.write, s.swap].map(|v| v / hw::CPU_MHZ));
            row[15] = s.repair_pixels;
            row[16] = CAPTURED[j].load(Ordering::Relaxed);
            row[17] = s.cpu_uploads;
            row[18] = s.dma_uploads;
            #[cfg(feature = "layer-budget")]
            if let Some(m) = ui.active_commands().configured_memory_stats() {
                row[19..23].copy_from_slice(
                    &[
                        m.payload_bytes,
                        m.occupied_bytes,
                        m.peak_occupied_bytes,
                        m.pool_metadata_bytes,
                    ]
                    .map(|v| v as u32),
                );
            }
        }
    }
    if read_report(11) == 2 {
        // Disjoint markers go to one spare. A subsequent single-pixel frame swaps
        // the old front back into scanout and exposes any missing repairs.
        screen.sample = Default::default();
        screen.flush_rect(Rect::new(8, 8, 16, 16), &[0x1234; 256])?;
        screen.flush_rect(Rect::new(770, 452, 16, 16), &[0xabcd; 256])?;
        screen.submit()?;
        screen.sample = Default::default();
        screen.flush_rect(Rect::new(400, 32, 1, 1), &[0x4321])?;
        screen.submit()?;
        report(7, screen.sample.repair_pixels);
        report(3, screen.front() as u32);
    }
    report(11, 23);
    report(12, rows.as_ptr() as u32);
    report(14, screen.snapshot());
    cortex_m::asm::dsb();
    report(13, read_report(10));
    loop {
        core::hint::black_box(&rows);
        cortex_m::asm::wfi();
    }
}
