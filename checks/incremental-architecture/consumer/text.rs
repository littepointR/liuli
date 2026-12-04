use crate::Value;
use core::fmt::Write;

pub fn temperature(_: usize, temp: i16, unit: i16, wrap: i16) -> Value {
    let mut out = Value::empty();
    if (-9..0).contains(&temp) {
        out.push(b"-");
    }
    let suffix = if unit == 0 { "C" } else { "deg C" };
    let space = if wrap == 0 { " " } else { "\n" };
    write!(
        &mut out,
        "{}.{}{space}{suffix}",
        temp / 10,
        (temp % 10).abs()
    )
    .unwrap();
    out
}

pub fn percent(_: usize, value: i16) -> Value {
    let mut out = Value::empty();
    write!(&mut out, "{value:>3}%").unwrap();
    out
}

pub fn number(row: usize, value: i16) -> Value {
    let mut out = Value::empty();
    write!(&mut out, "{}", i32::from(value) + row as i32).unwrap();
    out
}

pub fn record(_: usize, id: i16, threshold: i16) -> Value {
    let mut out = Value::empty();
    write!(&mut out, "{id}/{threshold}").unwrap();
    out
}
