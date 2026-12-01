use std::fmt::Write as _;

use liuli::core::layout::TextMeasurer;
use liuli::prelude::*;
use liuli::text::FontProvider;

use crate::session::AppSession;

pub const MAX_TRACE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_TEXT_BYTES: usize = 4096;

#[derive(Clone, Eq, PartialEq, Debug)]
pub enum OwnedTextOp {
    Compose(String),
    Commit(String),
    Cancel,
    Backspace,
    Left,
    Right,
}

impl OwnedTextOp {
    pub fn from_input(input: TextInput<'_>) -> Self {
        match input {
            TextInput::Compose(s) => Self::Compose(s.to_owned()),
            TextInput::Commit(s) => Self::Commit(s.to_owned()),
            TextInput::Cancel => Self::Cancel,
            TextInput::Backspace => Self::Backspace,
            TextInput::Left => Self::Left,
            TextInput::Right => Self::Right,
        }
    }

    pub fn as_text_input(&self) -> TextInput<'_> {
        match self {
            Self::Compose(s) => TextInput::Compose(s.as_str()),
            Self::Commit(s) => TextInput::Commit(s.as_str()),
            Self::Cancel => TextInput::Cancel,
            Self::Backspace => TextInput::Backspace,
            Self::Left => TextInput::Left,
            Self::Right => TextInput::Right,
        }
    }
}

#[derive(Clone, Eq, PartialEq, Debug)]
pub enum TraceOp {
    Tick,
    Input(RawInput),
    Text(OwnedTextOp),
    FocusedPressed(bool),
    Shot(String),
}

/// Lossless trace recorder preserving `liuli-trace 1` format across preview, window, and tests.
#[derive(Clone, Debug)]
pub struct Trace {
    data: String,
    overflow: bool,
}

impl Default for Trace {
    fn default() -> Self {
        Self::new()
    }
}

impl Trace {
    pub fn new() -> Self {
        Self {
            data: String::from("liuli-trace 1\n"),
            overflow: false,
        }
    }

    pub fn as_str(&self) -> &str {
        &self.data
    }

    pub fn as_bytes(&self) -> &[u8] {
        self.data.as_bytes()
    }

    pub fn is_overflowed(&self) -> bool {
        self.overflow
    }

    pub fn append_entry(&mut self, now: InstantMs, entry: &str) {
        if self.data.len() + entry.len() + 32 > MAX_TRACE_BYTES {
            self.overflow = true;
        }
        if !self.overflow {
            writeln!(self.data, "{} {entry}", now.0).expect("String write");
        }
    }

    pub fn record_tick(&mut self, now: InstantMs) {
        self.append_entry(now, "tick");
    }

    pub fn record_raw(&mut self, now: InstantMs, input: RawInput) {
        self.append_entry(now, &format_raw_input(input));
    }

    pub fn record_text(&mut self, now: InstantMs, input: TextInput<'_>) {
        match input {
            TextInput::Compose(s) => {
                if s.is_empty() {
                    self.append_entry(now, "text compose");
                } else {
                    let hex = encode_hex(s);
                    self.append_entry(now, &format!("text compose {hex}"));
                }
            }
            TextInput::Commit(s) => {
                let hex = encode_hex(s);
                self.append_entry(now, &format!("text commit {hex}"));
            }
            TextInput::Cancel => self.append_entry(now, "text cancel"),
            TextInput::Backspace => self.append_entry(now, "text backspace"),
            TextInput::Left => self.append_entry(now, "text left"),
            TextInput::Right => self.append_entry(now, "text right"),
        }
    }

    pub fn record_focused_pressed(&mut self, now: InstantMs, pressed: bool) {
        let v = u8::from(pressed);
        self.append_entry(now, &format!("kind=focused_pressed&v={v}"));
    }

    pub fn record_shot(&mut self, now: InstantMs, name: &str) {
        self.append_entry(now, &format!("shot {name}"));
    }

    pub fn record_op(&mut self, now: InstantMs, op: &TraceOp) {
        match op {
            TraceOp::Tick => self.record_tick(now),
            TraceOp::Input(input) => self.record_raw(now, *input),
            TraceOp::Text(text) => self.record_text(now, text.as_text_input()),
            TraceOp::FocusedPressed(pressed) => self.record_focused_pressed(now, *pressed),
            TraceOp::Shot(name) => self.record_shot(now, name),
        }
    }
}

fn encode_hex(s: &str) -> String {
    let mut hex = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

pub fn format_raw_input(input: RawInput) -> String {
    match input {
        RawInput::Nav(NavDir::Next) => String::from("kind=next"),
        RawInput::Nav(NavDir::Prev) => String::from("kind=prev"),
        RawInput::Nav(NavDir::Up) => String::from("kind=nav_up"),
        RawInput::Nav(NavDir::Down) => String::from("kind=nav_down"),
        RawInput::Nav(NavDir::Left) => String::from("kind=nav_left"),
        RawInput::Nav(NavDir::Right) => String::from("kind=nav_right"),
        RawInput::Activate => String::from("kind=activate"),
        RawInput::Back => String::from("kind=back"),
        RawInput::Adjust(v) => format!("kind=adjust&v={v}"),
        RawInput::KeyDown(HoldKey::Activate) => String::from("kind=key_down&key=activate"),
        RawInput::KeyDown(HoldKey::AdjustPrev) => String::from("kind=key_down&key=adjust_prev"),
        RawInput::KeyDown(HoldKey::AdjustNext) => String::from("kind=key_down&key=adjust_next"),
        RawInput::KeyUp(HoldKey::Activate) => String::from("kind=key_up&key=activate"),
        RawInput::KeyUp(HoldKey::AdjustPrev) => String::from("kind=key_up&key=adjust_prev"),
        RawInput::KeyUp(HoldKey::AdjustNext) => String::from("kind=key_up&key=adjust_next"),
        RawInput::PointerDown { id, pos } => {
            format!("kind=down&v={}&x={}&y={}", id.0, pos.x, pos.y)
        }
        RawInput::PointerMove { id, pos } => {
            format!("kind=move&v={}&x={}&y={}", id.0, pos.x, pos.y)
        }
        RawInput::PointerHover { id, pos } => {
            format!("kind=hover&v={}&x={}&y={}", id.0, pos.x, pos.y)
        }
        RawInput::PointerUp { id, pos } => {
            format!("kind=up&v={}&x={}&y={}", id.0, pos.x, pos.y)
        }
        RawInput::PointerCancel { id } => format!("kind=cancel&v={}", id.0),
        RawInput::PointerWheel { pos, delta } => {
            format!(
                "kind=wheel&x={}&y={}&dx={}&dy={}",
                pos.x, pos.y, delta.x, delta.y
            )
        }
    }
}

pub fn parse_text<'a>(op: &str, body: &'a str) -> Result<TextInput<'a>, String> {
    match op {
        "compose" => Ok(TextInput::Compose(body)),
        "commit" => Ok(TextInput::Commit(body)),
        "cancel" if body.is_empty() => Ok(TextInput::Cancel),
        "backspace" if body.is_empty() => Ok(TextInput::Backspace),
        "left" if body.is_empty() => Ok(TextInput::Left),
        "right" if body.is_empty() => Ok(TextInput::Right),
        _ => Err("invalid text operation or unexpected body".into()),
    }
}

pub fn parse_input_strict(body: &str) -> Result<RawInput, String> {
    match parse_form_op(body)? {
        TraceOp::Input(input) => Ok(input),
        TraceOp::FocusedPressed(_) => Err("unknown /input kind 'focused_pressed'".into()),
        _ => unreachable!(),
    }
}

fn parse_form_op(body: &str) -> Result<TraceOp, String> {
    if body.trim().bytes().any(|b| b.is_ascii_control()) {
        return Err("control character in input".into());
    }
    let mut kind: Option<&str> = None;
    let mut key_name: Option<&str> = None;
    let mut v: Option<i64> = None;
    let mut x: Option<i32> = None;
    let mut y: Option<i32> = None;
    let mut dx: Option<i32> = None;
    let mut dy: Option<i32> = None;

    for pair in body.trim().split('&') {
        if pair.is_empty() {
            continue;
        }
        let Some((k, val)) = pair.split_once('=') else {
            return Err("malformed form pair in /input body".into());
        };
        match k {
            "kind" => kind = Some(val),
            "key" => key_name = Some(val),
            "v" => {
                v = Some(
                    val.parse::<i64>()
                        .map_err(|_| format!("invalid numeric field v='{val}'"))?,
                );
            }
            "x" => {
                x = Some(
                    val.parse::<i32>()
                        .map_err(|_| format!("invalid numeric field x='{val}'"))?,
                );
            }
            "y" => {
                y = Some(
                    val.parse::<i32>()
                        .map_err(|_| format!("invalid numeric field y='{val}'"))?,
                );
            }
            "dx" => {
                dx = Some(
                    val.parse::<i32>()
                        .map_err(|_| format!("invalid numeric field dx='{val}'"))?,
                );
            }
            "dy" => {
                dy = Some(
                    val.parse::<i32>()
                        .map_err(|_| format!("invalid numeric field dy='{val}'"))?,
                );
            }
            other => return Err(format!("unknown /input field '{other}'")),
        }
    }

    let Some(k) = kind else {
        return Err("missing 'kind' field in /input body".into());
    };

    let parse_pointer_id = |val: Option<i64>| -> Result<PointerId, String> {
        let raw = val.ok_or_else(|| "missing pointer id 'v'".to_string())?;
        if !(0..=i64::from(u8::MAX)).contains(&raw) {
            return Err(format!("pointer id {raw} out of u8 range"));
        }
        Ok(PointerId(raw as u8))
    };

    let parse_hold_key = |name: Option<&str>| -> Result<HoldKey, String> {
        match name.unwrap_or("activate") {
            "activate" => Ok(HoldKey::Activate),
            "adjust_prev" => Ok(HoldKey::AdjustPrev),
            "adjust_next" => Ok(HoldKey::AdjustNext),
            other => Err(format!("unknown hold key '{other}'")),
        }
    };

    let input = match k {
        "next" => RawInput::Nav(NavDir::Next),
        "prev" => RawInput::Nav(NavDir::Prev),
        "nav_up" => RawInput::Nav(NavDir::Up),
        "nav_down" => RawInput::Nav(NavDir::Down),
        "nav_left" => RawInput::Nav(NavDir::Left),
        "nav_right" => RawInput::Nav(NavDir::Right),
        "activate" => RawInput::Activate,
        "back" => RawInput::Back,
        "adjust" => {
            let raw = v.ok_or_else(|| "missing 'v' for adjust".to_string())?;
            if !(i64::from(i16::MIN)..=i64::from(i16::MAX)).contains(&raw) {
                return Err(format!("adjust value {raw} out of i16 range"));
            }
            RawInput::Adjust(raw as i16)
        }
        "key_down" => RawInput::KeyDown(parse_hold_key(key_name)?),
        "key_up" => RawInput::KeyUp(parse_hold_key(key_name)?),
        "down" => RawInput::PointerDown {
            id: parse_pointer_id(v)?,
            pos: Point::new(
                x.ok_or_else(|| "missing 'x' coordinate".to_string())?,
                y.ok_or_else(|| "missing 'y' coordinate".to_string())?,
            ),
        },
        "move" => RawInput::PointerMove {
            id: parse_pointer_id(v)?,
            pos: Point::new(
                x.ok_or_else(|| "missing 'x' coordinate".to_string())?,
                y.ok_or_else(|| "missing 'y' coordinate".to_string())?,
            ),
        },
        "hover" => RawInput::PointerHover {
            id: parse_pointer_id(v)?,
            pos: Point::new(
                x.ok_or_else(|| "missing 'x' coordinate".to_string())?,
                y.ok_or_else(|| "missing 'y' coordinate".to_string())?,
            ),
        },
        "up" => RawInput::PointerUp {
            id: parse_pointer_id(v)?,
            pos: Point::new(
                x.ok_or_else(|| "missing 'x' coordinate".to_string())?,
                y.ok_or_else(|| "missing 'y' coordinate".to_string())?,
            ),
        },
        "cancel" => RawInput::PointerCancel {
            id: parse_pointer_id(v)?,
        },
        "wheel" => RawInput::PointerWheel {
            pos: Point::new(
                x.ok_or_else(|| "missing 'x' coordinate".to_string())?,
                y.ok_or_else(|| "missing 'y' coordinate".to_string())?,
            ),
            delta: Point::new(dx.unwrap_or(0), dy.unwrap_or(0)),
        },
        "focused_pressed" => {
            let raw = v.ok_or_else(|| "missing 'v' for focused_pressed".to_string())?;
            return match raw {
                0 => Ok(TraceOp::FocusedPressed(false)),
                1 => Ok(TraceOp::FocusedPressed(true)),
                _ => Err(format!("invalid focused_pressed value '{raw}'")),
            };
        }
        other => return Err(format!("unknown /input kind '{other}'")),
    };
    Ok(TraceOp::Input(input))
}

pub fn parse_trace(trace: &str) -> Result<Vec<(InstantMs, TraceOp)>, String> {
    let mut lines = trace.lines();
    if lines.next() != Some("liuli-trace 1") {
        return Err("unsupported trace header".into());
    }
    let mut ops = Vec::new();
    for (i, line) in lines.enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parsed = parse_trace_line(trimmed).map_err(|e| format!("trace line {}: {e}", i + 2))?;
        ops.push(parsed);
    }
    Ok(ops)
}

fn parse_trace_line(line: &str) -> Result<(InstantMs, TraceOp), String> {
    let (time_str, op_str) = line.split_once(' ').ok_or("missing event")?;
    let time = InstantMs(time_str.parse().map_err(|_| "invalid time")?);
    let op = if op_str == "tick" {
        TraceOp::Tick
    } else if let Some(name) = op_str.strip_prefix("shot ") {
        TraceOp::Shot(name.to_owned())
    } else if let Some(event) = op_str.strip_prefix("text ") {
        let (kind, hex) = event.split_once(' ').unwrap_or((event, ""));
        if hex.len() > MAX_TEXT_BYTES * 2
            || hex.len() % 2 != 0
            || !hex.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err("invalid text bytes".into());
        }
        let mut bytes = Vec::with_capacity(hex.len() / 2);
        for idx in (0..hex.len()).step_by(2) {
            bytes.push(u8::from_str_radix(&hex[idx..idx + 2], 16).map_err(|_| "invalid hex")?);
        }
        let body = std::str::from_utf8(&bytes).map_err(|_| "invalid UTF-8")?;
        TraceOp::Text(OwnedTextOp::from_input(parse_text(kind, body)?))
    } else {
        parse_form_op(op_str)?
    };
    Ok((time, op))
}

/// Replay a preview trace on a freshly initialized instance of the same application.
/// Each rendered frame is compared with a full redraw.
pub fn replay_trace<A: App, F: FontProvider + TextMeasurer>(
    session: &mut AppSession<'_, '_, A, F>,
    trace: &str,
) -> Result<(), String> {
    let mut lines = trace.lines();
    if lines.next() != Some("liuli-trace 1") {
        return Err("unsupported trace header".into());
    }
    for (i, line) in lines.enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (time, op) =
            parse_trace_line(trimmed).map_err(|e| format!("trace line {}: {e}", i + 2))?;
        let res = match op {
            TraceOp::Tick | TraceOp::Shot(_) => session.step(time, None, true),
            TraceOp::Input(input) => session.step(time, Some(input), true),
            TraceOp::Text(text) => session.text(time, text.as_text_input(), true),
            TraceOp::FocusedPressed(pressed) => session.set_focused_pressed(time, pressed, true),
        };
        res.map_err(|e| format!("trace line {}: {e}", i + 2))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trace_roundtrip_handles_all_ops_and_bare_compose() {
        let mut trace = Trace::new();
        trace.record_tick(InstantMs(10));
        trace.record_raw(InstantMs(20), RawInput::Nav(NavDir::Next));
        trace.record_raw(
            InstantMs(30),
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(12, 34),
            },
        );
        trace.record_focused_pressed(InstantMs(40), true);
        trace.record_text(InstantMs(50), TextInput::Compose("告警"));
        trace.record_text(InstantMs(60), TextInput::Compose(""));
        trace.record_text(InstantMs(70), TextInput::Commit("ok"));
        trace.record_text(InstantMs(80), TextInput::Cancel);
        trace.record_text(InstantMs(90), TextInput::Backspace);
        trace.record_text(InstantMs(100), TextInput::Left);
        trace.record_text(InstantMs(110), TextInput::Right);
        trace.record_shot(InstantMs(120), "final");

        let with_trailing_space = format!("{}130 text compose \n", trace.as_str());
        let parsed = parse_trace(&with_trailing_space).unwrap();
        assert_eq!(
            parsed,
            vec![
                (InstantMs(10), TraceOp::Tick),
                (InstantMs(20), TraceOp::Input(RawInput::Nav(NavDir::Next))),
                (
                    InstantMs(30),
                    TraceOp::Input(RawInput::PointerDown {
                        id: PointerId(1),
                        pos: Point::new(12, 34),
                    }),
                ),
                (InstantMs(40), TraceOp::FocusedPressed(true)),
                (
                    InstantMs(50),
                    TraceOp::Text(OwnedTextOp::Compose("告警".into())),
                ),
                (
                    InstantMs(60),
                    TraceOp::Text(OwnedTextOp::Compose(String::new())),
                ),
                (
                    InstantMs(70),
                    TraceOp::Text(OwnedTextOp::Commit("ok".into())),
                ),
                (InstantMs(80), TraceOp::Text(OwnedTextOp::Cancel)),
                (InstantMs(90), TraceOp::Text(OwnedTextOp::Backspace)),
                (InstantMs(100), TraceOp::Text(OwnedTextOp::Left)),
                (InstantMs(110), TraceOp::Text(OwnedTextOp::Right)),
                (InstantMs(120), TraceOp::Shot("final".into())),
                (
                    InstantMs(130),
                    TraceOp::Text(OwnedTextOp::Compose(String::new())),
                ),
            ]
        );
        assert!(parse_input_strict("kind=focused_pressed&v=1").is_err());
    }
}
