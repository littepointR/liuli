use core::hint::black_box;
use panel::{Runtime, field, slot};

pub const REPEATS: usize = 64;
pub const CASES: [&str; 4] = [
    "visible_brightness",
    "hidden_rows",
    "two_sources",
    "net_zero",
];

pub fn initialize(ui: &mut Runtime, case: usize) {
    ui.set(field::BRIGHTNESS, 65);
    ui.set(field::SETTINGS, 1);
    ui.set(field::MODAL, i16::from(case == 2));
    ui.mount();
}

#[inline(never)]
pub fn workload(ui: &mut Runtime, case: usize) {
    for i in 0..REPEATS {
        let v = black_box((i & 1) as i16);
        match case {
            0 => ui.set(field::BRIGHTNESS, 65 + (1 - v) * 5),
            1 => ui.set(field::ROW_VALUE, 1 - v),
            2 => {
                ui.set(field::SELECTED, 1 - v);
                ui.set(field::THRESHOLD, 70 + (1 - v) * 5);
            }
            3 => {
                ui.set(field::BRIGHTNESS, 70 + v);
                ui.set(field::BRIGHTNESS, 65);
            }
            _ => unreachable!(),
        }
        ui.flush();
        // Expose every committed frame to the optimizer, including hidden slots.
        black_box(&ui.slots);
    }
    black_box(ui.slots[slot::PERCENT]);
}
