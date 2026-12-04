use panel::{Runtime, SLOT_COUNT, Work, field, slot};
use std::{env, fs};

mod inputs;
use inputs::apply;

fn frame(ui: &mut Runtime, case: &str, events: &str) {
    ui.work = Work::default();
    for event in events.split_whitespace() {
        apply(ui, event);
    }
    ui.flush();
    for slot in 0..SLOT_COUNT {
        assert_eq!(ui.slots[slot], ui.expected(slot), "{case}, slot {slot}");
    }
    let mut digest: u64 = 14695981039346656037;
    for value in &ui.slots {
        let bytes = value.as_ref().map(|v| v.as_slice()).unwrap_or_default();
        for byte in [bytes.len() as u8].iter().chain(bytes) {
            digest = (digest ^ u64::from(*byte)).wrapping_mul(1099511628211);
        }
    }
    println!(
        "{case},{events},{},{},{},{},{digest:016x}",
        ui.work.groups, ui.work.candidates, ui.work.evaluations, ui.work.writes
    );
}

fn main() {
    let mut ui = Runtime::empty();
    ui.set(field::BRIGHTNESS, 60);
    ui.set(field::TEMP, 230);
    ui.mount();
    println!("case,events,group_visits,slot_checks,evaluations,writes,output_fnv64");
    let original = fs::read_to_string(env::args().nth(1).unwrap()).unwrap();
    for line in original.lines().skip(1) {
        let (case, events) = line.split_once(',').unwrap();
        frame(&mut ui, case, events);
    }
    frame(&mut ui, "hidden_rows", "R7");
    frame(&mut ui, "open_and_edit", "M1 I12 H75 R8");
    assert_eq!(
        ui.slots[slot::SELECTED_RECORD].unwrap().as_slice(),
        b"12/75"
    );
    assert_eq!(ui.slots[slot::ROWS].unwrap().as_slice(), b"8");
    frame(&mut ui, "diamond", "I13 H70 H75");
    assert_eq!(
        ui.slots[slot::SELECTED_RECORD].unwrap().as_slice(),
        b"13/75"
    );
    frame(&mut ui, "close_and_edit", "H50 M0 R9");
    assert!(ui.slots[slot::SELECTED_RECORD].is_none());
    assert!(ui.slots[slot::ROWS].is_none());
    frame(&mut ui, "closed_rows_again", "R10");
    frame(&mut ui, "visible_count", "N32");
    frame(&mut ui, "net_zero", "N30 N32");
    assert_eq!((ui.work.evaluations, ui.work.writes), (0, 0));
    ui.set(field::SETTINGS, 0);
    ui.set(field::WRAP, 0);
    ui.set(field::UNIT, 0);
    ui.set(field::TEMP, -5);
    ui.flush();
    assert_eq!(ui.slots[slot::READOUT].unwrap().as_slice(), b"-0.5 C");
    // Seeded transactions occasionally change a condition and several of its
    // inputs in either order. Check every output after each transaction.
    let mut seed = 91257_u32;
    for _ in 0..2048 {
        for _ in 0..3 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let input = [
                field::SETTINGS,
                field::TEMP,
                field::UNIT,
                field::MODAL,
                field::SELECTED,
                field::THRESHOLD,
                field::ROW_VALUE,
                field::HISTORY_LEN,
                field::WRAP,
                field::BRIGHTNESS,
            ][(seed >> 24) as usize % 10];
            ui.set(input, ((seed >> 8) % 241) as i16);
        }
        ui.flush();
        for slot in 0..SLOT_COUNT {
            assert_eq!(ui.slots[slot], ui.expected(slot));
        }
    }
}
