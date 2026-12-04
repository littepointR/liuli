//! Zero-allocation `#![no_std]` canonical `liuli-trace 1` wire codec.

use core::fmt;

use crate::geometry::{Point, Size};
use crate::input::{HoldKey, InputProfile, NavDir, PointerId, RawInput};
use crate::time::InstantMs;

pub const TRACE_HEADER: &str = "liuli-trace 1";

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum CoreTraceOp<'a> {
    Tick,
    Input(RawInput),
    FocusedPressed(bool),
    Resize {
        width: u32,
        height: u32,
    },
    Profile(InputProfile),
    Shot(&'a str),
    TextHex {
        kind: &'a str,
        hex: &'a str,
    },
    /// Pointer down and IME cancellation delivered after a single timer sample.
    CompositionPress {
        id: PointerId,
        pos: Point,
        cancel_first: bool,
    },
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct TraceMeta {
    pub size: Option<Size>,
    pub profile: Option<InputProfile>,
}

const BIT_POINTER: u8 = 1 << 0;
const BIT_FOCUS_NAV: u8 = 1 << 1;
const BIT_INITIAL_RING: u8 = 1 << 2;
const BIT_KEEP_RING_ON_PTR: u8 = 1 << 3;
const BIT_DIRECT_ADJUST: u8 = 1 << 4;
const BIT_AUTO_REPEAT: u8 = 1 << 5;
const BIT_WRAP_RANGED: u8 = 1 << 6;

#[inline]
pub const fn pack_input_profile(p: InputProfile) -> u8 {
    (if p.pointer { BIT_POINTER } else { 0 })
        | (if p.focus_nav { BIT_FOCUS_NAV } else { 0 })
        | (if p.initial_focus_ring {
            BIT_INITIAL_RING
        } else {
            0
        })
        | (if p.keep_focus_ring_on_pointer {
            BIT_KEEP_RING_ON_PTR
        } else {
            0
        })
        | (if p.direct_adjust_single_editable {
            BIT_DIRECT_ADJUST
        } else {
            0
        })
        | (if p.auto_repeat_editable {
            BIT_AUTO_REPEAT
        } else {
            0
        })
        | (if p.wrap_ranged_at_bounds {
            BIT_WRAP_RANGED
        } else {
            0
        })
}

#[inline]
pub const fn unpack_input_profile(bits: u8) -> InputProfile {
    InputProfile {
        pointer: (bits & BIT_POINTER) != 0,
        focus_nav: (bits & BIT_FOCUS_NAV) != 0,
        initial_focus_ring: (bits & BIT_INITIAL_RING) != 0,
        keep_focus_ring_on_pointer: (bits & BIT_KEEP_RING_ON_PTR) != 0,
        direct_adjust_single_editable: (bits & BIT_DIRECT_ADJUST) != 0,
        auto_repeat_editable: (bits & BIT_AUTO_REPEAT) != 0,
        wrap_ranged_at_bounds: (bits & BIT_WRAP_RANGED) != 0,
        ..InputProfile::HYBRID
    }
}

/// Name of a built-in profile, or `"custom"` when its complete configuration differs.
pub fn profile_name(p: InputProfile) -> &'static str {
    if p == InputProfile::TOUCH_ONLY {
        "touch"
    } else if p == InputProfile::ENCODER {
        "encoder"
    } else if p == InputProfile::SINGLE_BUTTON {
        "single_button"
    } else if p == InputProfile::TOUCH_ENCODER {
        "touch_encoder"
    } else if p == InputProfile::KEYPAD {
        "keypad"
    } else if p == InputProfile::DESKTOP {
        "desktop"
    } else if p == InputProfile::HYBRID {
        "hybrid"
    } else {
        "custom"
    }
}

/// Write the numeric profile token, preserving custom drag and repeat thresholds.
pub fn format_profile_value(profile: InputProfile, out: &mut dyn fmt::Write) -> fmt::Result {
    let bits = pack_input_profile(profile);
    write!(out, "{bits}")?;
    if unpack_input_profile(bits) != profile {
        write!(
            out,
            ":{}:{}:{}",
            profile.drag_threshold_px, profile.repeat_delay_ms, profile.repeat_period_ms
        )?;
        if profile.pinch_slop_px != 0 {
            write!(out, ":p{}", profile.pinch_slop_px)?;
        }
    }
    Ok(())
}

pub fn parse_profile_token(tok: &str) -> Result<InputProfile, &'static str> {
    match tok {
        "hybrid" => Ok(InputProfile::HYBRID),
        "touch" | "touch_only" => Ok(InputProfile::TOUCH_ONLY),
        "encoder" => Ok(InputProfile::ENCODER),
        "single_button" => Ok(InputProfile::SINGLE_BUTTON),
        "touch_encoder" => Ok(InputProfile::TOUCH_ENCODER),
        "keypad" => Ok(InputProfile::KEYPAD),
        "desktop" => Ok(InputProfile::DESKTOP),
        _ => {
            let (mask, timing) = tok
                .split_once(':')
                .map_or((tok, None), |(m, t)| (m, Some(t)));
            let mut profile =
                unpack_input_profile(mask.parse().map_err(|_| "invalid input profile token")?);
            if let Some(timing) = timing {
                let mut parts = timing.split(':');
                let mut next_u16 = || {
                    parts
                        .next()
                        .and_then(|p| p.parse::<u16>().ok())
                        .ok_or("invalid profile timing")
                };
                profile.drag_threshold_px = next_u16()?;
                profile.repeat_delay_ms = next_u16()?;
                profile.repeat_period_ms = next_u16()?;
                if let Some(extra) = parts.next() {
                    let pinch = extra
                        .strip_prefix('p')
                        .ok_or("extra profile timing field")?;
                    profile.pinch_slop_px =
                        pinch.parse::<u16>().map_err(|_| "invalid profile timing")?;
                    if parts.next().is_some() {
                        return Err("extra profile timing field");
                    }
                }
            }
            Ok(profile)
        }
    }
}

/// Parse `# meta size=WxH profile=<name_or_bits>` comment lines.
/// Returns `Ok(true)` if the line is a `#` comment line (consumed), `Ok(false)` otherwise.
pub fn parse_meta_comment(line: &str, meta: &mut TraceMeta) -> Result<bool, &'static str> {
    let trimmed = line.trim();
    let Some(rest) = trimmed.strip_prefix('#') else {
        return Ok(false);
    };
    let Some(fields) = rest.trim_start().strip_prefix("meta ") else {
        return Ok(true);
    };
    for tok in fields.split_ascii_whitespace() {
        let Some((k, v)) = tok.split_once('=') else {
            return Err("malformed meta token");
        };
        match k {
            "size" => {
                let (ws, hs) = v.split_once('x').ok_or("malformed size token")?;
                let w: u32 = ws.parse().map_err(|_| "invalid meta width")?;
                let h: u32 = hs.parse().map_err(|_| "invalid meta height")?;
                if w == 0 || h == 0 {
                    return Err("zero viewport dimension in meta");
                }
                meta.size = Some(Size::new(w, h));
            }
            "profile" => {
                meta.profile = Some(parse_profile_token(v)?);
            }
            _ => return Err("unknown meta field"),
        }
    }
    Ok(true)
}

pub fn format_raw_input(input: RawInput, out: &mut dyn fmt::Write) -> fmt::Result {
    match input {
        RawInput::Nav(NavDir::Next) => out.write_str("kind=next"),
        RawInput::Nav(NavDir::Prev) => out.write_str("kind=prev"),
        RawInput::Nav(NavDir::Up) => out.write_str("kind=nav_up"),
        RawInput::Nav(NavDir::Down) => out.write_str("kind=nav_down"),
        RawInput::Nav(NavDir::Left) => out.write_str("kind=nav_left"),
        RawInput::Nav(NavDir::Right) => out.write_str("kind=nav_right"),
        RawInput::Activate => out.write_str("kind=activate"),
        RawInput::Back => out.write_str("kind=back"),
        RawInput::Adjust(n) => write!(out, "kind=adjust&v={n}"),
        RawInput::KeyDown(k) => write!(out, "kind=key_down&key={}", hold_key_name(k)),
        RawInput::KeyUp(k) => write!(out, "kind=key_up&key={}", hold_key_name(k)),
        RawInput::CancelAll => write!(out, "kind=cancel_all"),
        RawInput::KeyCancel(k) => write!(out, "kind=key_cancel&key={}", hold_key_name(k)),
        RawInput::PointerDown { id, pos } => {
            write!(out, "kind=down&v={}&x={}&y={}", id.0, pos.x, pos.y)
        }
        RawInput::PointerMove { id, pos } => {
            write!(out, "kind=move&v={}&x={}&y={}", id.0, pos.x, pos.y)
        }
        RawInput::PointerHover { id, pos } => {
            write!(out, "kind=hover&v={}&x={}&y={}", id.0, pos.x, pos.y)
        }
        RawInput::PointerUp { id, pos } => {
            write!(out, "kind=up&v={}&x={}&y={}", id.0, pos.x, pos.y)
        }
        RawInput::PointerCancel { id } => write!(out, "kind=cancel&v={}", id.0),
        RawInput::PointerWheel { pos, delta } => {
            write!(
                out,
                "kind=wheel&x={}&y={}&dx={}&dy={}",
                pos.x, pos.y, delta.x, delta.y
            )
        }
    }
}

/// Write the two delivered phases of a composing pointer press, without its timestamp.
pub fn format_composition_press(
    id: PointerId,
    pos: Point,
    cancel_first: bool,
    out: &mut dyn fmt::Write,
) -> fmt::Result {
    let order = if cancel_first {
        "cancel-first"
    } else {
        "press-first"
    };
    write!(out, "composition {order} {} {} {}", id.0, pos.x, pos.y)
}

#[inline]
const fn hold_key_name(k: HoldKey) -> &'static str {
    match k {
        HoldKey::Activate => "activate",
        HoldKey::AdjustPrev => "adjust_prev",
        HoldKey::AdjustNext => "adjust_next",
    }
}

pub fn parse_form_op(body: &str) -> Result<CoreTraceOp<'_>, &'static str> {
    let mut kind: Option<&str> = None;
    let mut key_name: Option<&str> = None;
    let mut value = None;
    let mut x: Option<i32> = None;
    let mut y: Option<i32> = None;
    let mut dx: Option<i32> = None;
    let mut dy: Option<i32> = None;

    for pair in body.trim().split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, val) = pair
            .split_once('=')
            .ok_or("malformed form pair in /input body")?;
        match k {
            "kind" => kind = Some(val),
            "key" => key_name = Some(val),
            "v" => value = Some(val),
            "x" => x = Some(val.parse::<i32>().map_err(|_| "invalid numeric field x")?),
            "y" => y = Some(val.parse::<i32>().map_err(|_| "invalid numeric field y")?),
            "dx" => dx = Some(val.parse::<i32>().map_err(|_| "invalid numeric field dx")?),
            "dy" => dy = Some(val.parse::<i32>().map_err(|_| "invalid numeric field dy")?),
            _ => return Err("unknown /input field"),
        }
    }

    let k = kind.ok_or("missing 'kind' field in /input body")?;
    if k == "profile" {
        return Ok(CoreTraceOp::Profile(parse_profile_token(
            value.ok_or("missing 'v' for profile")?,
        )?));
    }
    let v = value
        .map(str::parse::<i64>)
        .transpose()
        .map_err(|_| "invalid numeric field v")?;
    let parse_pointer_id = |val: Option<i64>| -> Result<PointerId, &'static str> {
        let raw = val.ok_or("missing pointer id 'v'")?;
        u8::try_from(raw)
            .map(PointerId)
            .map_err(|_| "pointer id out of u8 range")
    };
    let parse_hold_key = |name: Option<&str>| -> Result<HoldKey, &'static str> {
        match name.unwrap_or("activate") {
            "activate" => Ok(HoldKey::Activate),
            "adjust_prev" => Ok(HoldKey::AdjustPrev),
            "adjust_next" => Ok(HoldKey::AdjustNext),
            _ => Err("unknown hold key"),
        }
    };

    match k {
        "next" => Ok(CoreTraceOp::Input(RawInput::Nav(NavDir::Next))),
        "prev" => Ok(CoreTraceOp::Input(RawInput::Nav(NavDir::Prev))),
        "nav_up" => Ok(CoreTraceOp::Input(RawInput::Nav(NavDir::Up))),
        "nav_down" => Ok(CoreTraceOp::Input(RawInput::Nav(NavDir::Down))),
        "nav_left" => Ok(CoreTraceOp::Input(RawInput::Nav(NavDir::Left))),
        "nav_right" => Ok(CoreTraceOp::Input(RawInput::Nav(NavDir::Right))),
        "activate" => Ok(CoreTraceOp::Input(RawInput::Activate)),
        "back" => Ok(CoreTraceOp::Input(RawInput::Back)),
        "adjust" => {
            let raw = v.ok_or("missing 'v' for adjust")?;
            let adj = i16::try_from(raw).map_err(|_| "adjust value out of i16 range")?;
            Ok(CoreTraceOp::Input(RawInput::Adjust(adj)))
        }
        "key_down" => Ok(CoreTraceOp::Input(RawInput::KeyDown(parse_hold_key(
            key_name,
        )?))),
        "key_up" => Ok(CoreTraceOp::Input(RawInput::KeyUp(parse_hold_key(
            key_name,
        )?))),
        "cancel_all" => Ok(CoreTraceOp::Input(RawInput::CancelAll)),
        "key_cancel" => Ok(CoreTraceOp::Input(RawInput::KeyCancel(parse_hold_key(
            key_name,
        )?))),
        "down" => Ok(CoreTraceOp::Input(RawInput::PointerDown {
            id: parse_pointer_id(v)?,
            pos: Point::new(
                x.ok_or("missing 'x' coordinate")?,
                y.ok_or("missing 'y' coordinate")?,
            ),
        })),
        "move" => Ok(CoreTraceOp::Input(RawInput::PointerMove {
            id: parse_pointer_id(v)?,
            pos: Point::new(
                x.ok_or("missing 'x' coordinate")?,
                y.ok_or("missing 'y' coordinate")?,
            ),
        })),
        "hover" => Ok(CoreTraceOp::Input(RawInput::PointerHover {
            id: parse_pointer_id(v)?,
            pos: Point::new(
                x.ok_or("missing 'x' coordinate")?,
                y.ok_or("missing 'y' coordinate")?,
            ),
        })),
        "up" => Ok(CoreTraceOp::Input(RawInput::PointerUp {
            id: parse_pointer_id(v)?,
            pos: Point::new(
                x.ok_or("missing 'x' coordinate")?,
                y.ok_or("missing 'y' coordinate")?,
            ),
        })),
        "cancel" => Ok(CoreTraceOp::Input(RawInput::PointerCancel {
            id: parse_pointer_id(v)?,
        })),
        "wheel" => Ok(CoreTraceOp::Input(RawInput::PointerWheel {
            pos: Point::new(
                x.ok_or("missing 'x' coordinate")?,
                y.ok_or("missing 'y' coordinate")?,
            ),
            delta: Point::new(dx.unwrap_or(0), dy.unwrap_or(0)),
        })),
        "focused_pressed" => {
            let raw = v.ok_or("missing 'v' for focused_pressed")?;
            match raw {
                0 => Ok(CoreTraceOp::FocusedPressed(false)),
                1 => Ok(CoreTraceOp::FocusedPressed(true)),
                _ => Err("invalid focused_pressed value"),
            }
        }
        "resize" => {
            let w = u32::try_from(x.ok_or("missing 'x' width")?)
                .ok()
                .filter(|&w| w > 0)
                .ok_or("invalid resize width")?;
            let h = u32::try_from(y.ok_or("missing 'y' height")?)
                .ok()
                .filter(|&h| h > 0)
                .ok_or("invalid resize height")?;
            Ok(CoreTraceOp::Resize {
                width: w,
                height: h,
            })
        }
        _ => Err("unknown /input kind"),
    }
}

pub fn parse_trace_record(line: &str) -> Result<(InstantMs, CoreTraceOp<'_>), &'static str> {
    let (time_str, op_str) = line.split_once(' ').ok_or("missing event")?;
    let time = InstantMs(time_str.parse().map_err(|_| "invalid time")?);
    let op = if op_str == "tick" {
        CoreTraceOp::Tick
    } else if let Some(name) = op_str.strip_prefix("shot ") {
        CoreTraceOp::Shot(name)
    } else if let Some(event) = op_str.strip_prefix("composition ") {
        let mut fields = event.split_ascii_whitespace();
        let cancel_first = match fields.next() {
            Some("cancel-first") => true,
            Some("press-first") => false,
            _ => return Err("invalid composition press order"),
        };
        let id = fields
            .next()
            .and_then(|s| s.parse::<u8>().ok())
            .ok_or("invalid composition pointer id")?;
        let mut coordinate = || {
            fields
                .next()
                .and_then(|s| s.parse::<i32>().ok())
                .ok_or("invalid composition pointer coordinate")
        };
        let pos = Point::new(coordinate()?, coordinate()?);
        if fields.next().is_some() {
            return Err("unexpected composition press argument");
        }
        CoreTraceOp::CompositionPress {
            id: PointerId(id),
            pos,
            cancel_first,
        }
    } else if let Some(event) = op_str.strip_prefix("text ") {
        let (kind, hex) = event.split_once(' ').unwrap_or((event, ""));
        CoreTraceOp::TextHex { kind, hex }
    } else {
        parse_form_op(op_str)?
    };
    Ok((time, op))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Buf([u8; 96], usize);
    impl Buf {
        fn as_str(&self) -> &str {
            core::str::from_utf8(&self.0[..self.1]).unwrap()
        }
    }
    impl fmt::Write for Buf {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            let rem = self.0.len().saturating_sub(self.1);
            if s.len() > rem {
                return Err(fmt::Error);
            }
            self.0[self.1..self.1 + s.len()].copy_from_slice(s.as_bytes());
            self.1 += s.len();
            Ok(())
        }
    }

    #[test]
    fn composition_press_roundtrips_both_orders_and_rejects_invalid_arguments() {
        for cancel_first in [false, true] {
            let id = PointerId(u8::MAX);
            let pos = Point::new(i32::MIN, i32::MAX);
            let mut encoded = Buf([0; 96], 0);
            core::fmt::Write::write_str(&mut encoded, "42 ").unwrap();
            format_composition_press(id, pos, cancel_first, &mut encoded).unwrap();
            assert_eq!(
                parse_trace_record(encoded.as_str()),
                Ok((
                    InstantMs(42),
                    CoreTraceOp::CompositionPress {
                        id,
                        pos,
                        cancel_first
                    }
                ))
            );
        }
        for invalid in [
            "42 composition invalid 1 2 3",
            "42 composition cancel-first -1 2 3",
            "42 composition cancel-first 256 2 3",
            "42 composition press-first 0 -2147483649 3",
            "42 composition press-first 0 2 2147483648",
            "42 composition press-first 0 2",
            "42 composition cancel-first 0 2 3 end",
        ] {
            assert!(parse_trace_record(invalid).is_err(), "{invalid}");
        }
        assert_eq!(
            parse_trace_record("42 text cancel"),
            Ok((
                InstantMs(42),
                CoreTraceOp::TextHex {
                    kind: "cancel",
                    hex: ""
                }
            ))
        );
        assert_eq!(
            parse_trace_record("42 kind=down&v=0&x=2&y=3"),
            Ok((
                InstantMs(42),
                CoreTraceOp::Input(RawInput::PointerDown {
                    id: PointerId(0),
                    pos: Point::new(2, 3)
                })
            ))
        );
    }

    #[test]
    fn no_std_codec_roundtrips_all_inputs_meta_resize_and_profiles() {
        let inputs = [
            RawInput::Nav(NavDir::Next),
            RawInput::Nav(NavDir::Prev),
            RawInput::Nav(NavDir::Up),
            RawInput::Nav(NavDir::Down),
            RawInput::Nav(NavDir::Left),
            RawInput::Nav(NavDir::Right),
            RawInput::Activate,
            RawInput::Back,
            RawInput::Adjust(-3),
            RawInput::KeyDown(HoldKey::Activate),
            RawInput::KeyUp(HoldKey::AdjustNext),
            RawInput::KeyCancel(HoldKey::Activate),
            RawInput::CancelAll,
            RawInput::PointerDown {
                id: PointerId(2),
                pos: Point::new(10, 20),
            },
            RawInput::PointerMove {
                id: PointerId(2),
                pos: Point::new(-5, 30),
            },
            RawInput::PointerHover {
                id: PointerId(0),
                pos: Point::new(40, 50),
            },
            RawInput::PointerUp {
                id: PointerId(2),
                pos: Point::new(60, 70),
            },
            RawInput::PointerCancel { id: PointerId(2) },
            RawInput::PointerWheel {
                pos: Point::new(15, 25),
                delta: Point::new(-12, 36),
            },
        ];
        for inp in inputs {
            let mut b = Buf([0u8; 96], 0);
            format_raw_input(inp, &mut b).unwrap();
            assert_eq!(parse_form_op(b.as_str()).unwrap(), CoreTraceOp::Input(inp));
        }

        let mut meta = TraceMeta::default();
        assert!(
            parse_meta_comment("# meta size=800x480 profile=touch_encoder", &mut meta).unwrap()
        );
        assert_eq!(meta.size, Some(Size::new(800, 480)));
        assert_eq!(meta.profile, Some(InputProfile::TOUCH_ENCODER));
        assert_eq!(
            parse_trace_record("100 kind=resize&x=240&y=536").unwrap(),
            (
                InstantMs(100),
                CoreTraceOp::Resize {
                    width: 240,
                    height: 536
                }
            )
        );
        let bits = pack_input_profile(InputProfile::KEYPAD);
        assert_eq!(
            unpack_input_profile(bits).pointer,
            InputProfile::KEYPAD.pointer
        );
        assert_eq!(
            unpack_input_profile(bits).initial_focus_ring,
            InputProfile::KEYPAD.initial_focus_ring
        );
        assert_eq!(unpack_input_profile(bits).pinch_slop_px, 0);

        let custom = InputProfile {
            drag_threshold_px: 12,
            pinch_slop_px: 10,
            ..InputProfile::HYBRID
        };
        let mut b = Buf([0u8; 96], 0);
        format_profile_value(custom, &mut b).unwrap();
        assert_eq!(parse_profile_token(b.as_str()).unwrap(), custom);

        // Legacy 3-field custom profile strings decode with pinch_slop_px == 0.
        let legacy = parse_profile_token("127:12:300:50").unwrap();
        assert_eq!(legacy.drag_threshold_px, 12);
        assert_eq!(legacy.pinch_slop_px, 0);
    }
}
