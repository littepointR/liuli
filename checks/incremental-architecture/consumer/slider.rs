use crate::Value;

// A concrete control output. Encode the paint spans of a 100-pixel track,
// its optional indicator and its thumb. Zero removes the indicator.
pub fn slider(_: usize, value: i16) -> Value {
    let x = value.clamp(0, 100) as u8;
    let mut out = Value::empty();
    out.push(&[0, 100]);
    if x > 0 {
        out.push(&[0, x]);
    }
    out.push(&[x.saturating_sub(2), (x + 2).min(100)]);
    out
}
