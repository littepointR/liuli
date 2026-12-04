use panel::{Runtime, field};

pub fn apply(ui: &mut Runtime, event: &str) {
    let (tag, raw) = event.split_at(1);
    let n: i16 = raw.parse().unwrap();
    let (id, value) = match tag {
        "T" => (field::TEMP, n),
        "U" => (field::UNIT, n),
        "B" => (field::BRIGHTNESS, ((n + 2) / 5 * 5).clamp(0, 100)),
        "W" => (field::WRAP, n),
        "P" => (field::SETTINGS, n),
        "M" => (field::MODAL, n),
        "I" => (field::SELECTED, n),
        "H" => (field::THRESHOLD, n),
        "R" => (field::ROW_VALUE, n),
        "N" => (field::HISTORY_LEN, n),
        _ => panic!("unknown event {event}"),
    };
    ui.set(id, value);
}
