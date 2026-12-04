use std::fmt::Write as _;

use liuli::core::layout::TextMeasurer;
use liuli::prelude::*;
use liuli::text::FontProvider;

use crate::session::{AppSession, CompositionRoute};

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
    CompositionPress {
        id: PointerId,
        pos: Point,
        cancel_first: bool,
    },
    FocusedPressed(bool),
    Resize {
        width: u32,
        height: u32,
    },
    Profile(InputProfile),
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
            data: format!("{}\n", liuli::core::trace::TRACE_HEADER),
            overflow: false,
        }
    }

    pub fn with_metadata(size: Size, profile: InputProfile) -> Self {
        let mut t = Self::new();
        let name = liuli::core::trace::profile_name(profile);
        write!(
            t.data,
            "# meta size={}x{} profile=",
            size.width, size.height
        )
        .expect("String write");
        if name == "custom" {
            liuli::core::trace::format_profile_value(profile, &mut t.data).expect("String write");
        } else {
            t.data.push_str(name);
        }
        t.data.push('\n');
        t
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

    pub fn record_composition_press(
        &mut self,
        now: InstantMs,
        id: PointerId,
        pos: Point,
        cancel_first: bool,
    ) {
        let order = if cancel_first {
            "cancel-first"
        } else {
            "press-first"
        };
        self.append_entry(
            now,
            &format!("composition {order} {} {} {}", id.0, pos.x, pos.y),
        );
    }
    pub fn record_focused_pressed(&mut self, now: InstantMs, pressed: bool) {
        let v = u8::from(pressed);
        self.append_entry(now, &format!("kind=focused_pressed&v={v}"));
    }

    pub fn record_shot(&mut self, now: InstantMs, name: &str) {
        self.append_entry(now, &format!("shot {name}"));
    }

    pub fn record_resize(&mut self, now: InstantMs, width: u32, height: u32) {
        self.append_entry(now, &format!("kind=resize&x={width}&y={height}"));
    }

    pub fn record_profile(&mut self, now: InstantMs, profile: InputProfile) {
        let mut entry = String::from("kind=profile&v=");
        liuli::core::trace::format_profile_value(profile, &mut entry).expect("String write");
        self.append_entry(now, &entry);
    }

    pub fn record_op(&mut self, now: InstantMs, op: &TraceOp) {
        match op {
            TraceOp::CompositionPress {
                id,
                pos,
                cancel_first,
            } => self.record_composition_press(now, *id, *pos, *cancel_first),
            TraceOp::Tick => self.record_tick(now),
            TraceOp::Input(input) => self.record_raw(now, *input),
            TraceOp::Text(text) => self.record_text(now, text.as_text_input()),
            TraceOp::FocusedPressed(pressed) => self.record_focused_pressed(now, *pressed),
            TraceOp::Resize { width, height } => self.record_resize(now, *width, *height),
            TraceOp::Profile(profile) => self.record_profile(now, *profile),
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
    let mut out = String::new();
    let _ = liuli::core::trace::format_raw_input(input, &mut out);
    out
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
    if body.trim().bytes().any(|b| b.is_ascii_control()) {
        return Err("control character in input".into());
    }
    match liuli::core::trace::parse_form_op(body).map_err(str::to_owned)? {
        liuli::core::trace::CoreTraceOp::Input(input) => Ok(input),
        _ => Err("expected RawInput kind in /input body".into()),
    }
}

pub fn parse_trace_with_meta(
    trace: &str,
) -> Result<(liuli::core::trace::TraceMeta, Vec<(InstantMs, TraceOp)>), String> {
    let mut lines = trace.lines();
    if lines.next() != Some(liuli::core::trace::TRACE_HEADER) {
        return Err("unsupported trace header".into());
    }
    let mut meta = liuli::core::trace::TraceMeta::default();
    let mut ops = Vec::new();
    for (i, line) in lines.enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if liuli::core::trace::parse_meta_comment(trimmed, &mut meta)
            .map_err(|e| format!("trace line {}: {e}", i + 2))?
        {
            continue;
        }
        let parsed = parse_trace_line(trimmed).map_err(|e| format!("trace line {}: {e}", i + 2))?;
        ops.push(parsed);
    }
    Ok((meta, ops))
}

pub fn parse_trace(trace: &str) -> Result<Vec<(InstantMs, TraceOp)>, String> {
    parse_trace_with_meta(trace).map(|(_, ops)| ops)
}

fn parse_composition_press(args: &str) -> Result<TraceOp, String> {
    let mut fields = args.split_ascii_whitespace();
    let cancel_first = match fields.next() {
        Some("cancel-first") => true,
        Some("press-first") => false,
        _ => return Err("invalid composition press order".into()),
    };
    let id = fields
        .next()
        .and_then(|s| s.parse::<u8>().ok())
        .ok_or_else(|| "invalid composition pointer id".to_string())?;
    let mut coordinate = || {
        fields
            .next()
            .and_then(|s| s.parse::<i32>().ok())
            .ok_or_else(|| "invalid composition pointer coordinate".to_string())
    };
    let pos = Point::new(coordinate()?, coordinate()?);
    if fields.next().is_some() {
        return Err("unexpected composition press argument".into());
    }
    Ok(TraceOp::CompositionPress {
        id: PointerId(id),
        pos,
        cancel_first,
    })
}

fn parse_trace_line(line: &str) -> Result<(InstantMs, TraceOp), String> {
    let (time, op) = liuli::core::trace::parse_trace_record(line).map_err(str::to_owned)?;
    let converted = match op {
        liuli::core::trace::CoreTraceOp::Extension {
            name: "composition",
            args,
        } => parse_composition_press(args)?,
        liuli::core::trace::CoreTraceOp::Extension { name, .. } => {
            return Err(format!("unsupported trace extension '{name}'"));
        }
        liuli::core::trace::CoreTraceOp::Tick => TraceOp::Tick,
        liuli::core::trace::CoreTraceOp::Input(inp) => TraceOp::Input(inp),
        liuli::core::trace::CoreTraceOp::FocusedPressed(p) => TraceOp::FocusedPressed(p),
        liuli::core::trace::CoreTraceOp::Resize { width, height } => {
            TraceOp::Resize { width, height }
        }
        liuli::core::trace::CoreTraceOp::Profile(p) => TraceOp::Profile(p),
        liuli::core::trace::CoreTraceOp::Shot(name) => TraceOp::Shot(name.to_owned()),
        liuli::core::trace::CoreTraceOp::TextHex { kind, hex } => {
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
        }
    };
    Ok((time, converted))
}

/// Replay a preview trace on a freshly initialized instance of the same application.
/// Each rendered frame is compared with a full redraw.
pub fn replay_trace<A: App, F: FontProvider + TextMeasurer>(
    session: &mut AppSession<'_, '_, A, F>,
    trace: &str,
) -> Result<(), String> {
    let (meta, ops) = parse_trace_with_meta(trace)?;
    prepare_session(session, &meta)?;
    for (i, (time, op)) in ops.into_iter().enumerate() {
        apply_trace_op(session, time, op, true).map_err(|e| format!("trace op {}: {e}", i + 1))?;
    }
    Ok(())
}

/// Compare an incremental session with a separate session rebuilt from its model after
/// each recorded input. The result reports active-tree reuse for each input in order.
#[cfg(feature = "replay-reference")]
pub fn compare_rebuilt_trace<A: App, F: FontProvider + TextMeasurer>(
    live: &mut AppSession<'_, '_, A, F>,
    reference: &mut AppSession<'_, '_, A, F>,
    trace: &str,
) -> Result<Vec<bool>, String> {
    let previous = reference.engine_mut().set_full_rebuilds(true);
    let result = compare_frames(live, reference, trace);
    reference.engine_mut().set_full_rebuilds(previous);
    result
}

#[cfg(feature = "replay-reference")]
fn compare_frames<A: App, F: FontProvider + TextMeasurer>(
    live: &mut AppSession<'_, '_, A, F>,
    reference: &mut AppSession<'_, '_, A, F>,
    trace: &str,
) -> Result<Vec<bool>, String> {
    let (meta, ops) = parse_trace_with_meta(trace)?;
    prepare_session(live, &meta)?;
    prepare_session(reference, &meta)?;
    let mut reused = Vec::with_capacity(ops.len());
    for (i, (time, op)) in ops.into_iter().enumerate() {
        let before = core::ptr::from_ref(live.engine().active_tree());
        let at = |e: String| format!("trace op {} at {} ms: {e}", i + 1, time.0);
        apply_trace_op(live, time, op.clone(), true).map_err(at)?;
        apply_trace_op(reference, time, op, true).map_err(at)?;
        reference
            .engine_mut()
            .commit_view(time)
            .map_err(|e| at(format!("full view: {e:?}")))?;
        reference
            .engine_mut()
            .invalidate_screen()
            .map_err(|e| at(format!("invalidate: {e:?}")))?;
        reference.present_and_record(time, true).map_err(at)?;
        if (live.screen().width(), live.screen().height())
            != (reference.screen().width(), reference.screen().height())
        {
            return Err(at("screen dimensions differ".into()));
        }
        if let Some(offset) = live
            .screen()
            .words()
            .iter()
            .zip(reference.screen().words())
            .position(|(a, b)| a != b)
        {
            return Err(at(format!("full redraw differs at pixel {offset}")));
        }
        reused.push(core::ptr::eq(before, live.engine().active_tree()));
    }
    Ok(reused)
}

fn prepare_session<A: App, F: FontProvider + TextMeasurer>(
    session: &mut AppSession<'_, '_, A, F>,
    meta: &liuli::core::trace::TraceMeta,
) -> Result<(), String> {
    if let Some(profile) = meta.profile {
        session
            .engine_mut()
            .try_set_input_profile(profile, InstantMs(0))
            .map_err(|e| format!("initial input profile: {e:?}"))?;
    }
    if let Some(sz) = meta.size {
        if sz.width != session.screen().width() || sz.height != session.screen().height() {
            session.resize(InstantMs(0), sz.width, sz.height, true)?;
        }
    }
    Ok(())
}

/// Apply one decoded input, optionally comparing the result with a full redraw.
pub fn apply_trace_op<'a, A: App, F: FontProvider + TextMeasurer>(
    session: &'a mut AppSession<'_, '_, A, F>,
    time: InstantMs,
    op: TraceOp,
    verify: bool,
) -> Result<&'a crate::session::FrameSnapshot, String> {
    match op {
        TraceOp::CompositionPress {
            id,
            pos,
            cancel_first,
        } => session
            .composition_press(
                time,
                id,
                pos,
                CompositionRoute::Recorded { cancel_first },
                verify,
                None,
            )
            .map_err(|error| error.message),
        TraceOp::Tick | TraceOp::Shot(_) => session.step(time, None, verify),
        TraceOp::Input(input) => session.step(time, Some(input), verify),
        TraceOp::Text(text) => session.text(time, text.as_text_input(), verify),
        TraceOp::FocusedPressed(pressed) => session.set_focused_pressed(time, pressed, verify),
        TraceOp::Resize { width, height } => session.resize(time, width, height, verify),
        TraceOp::Profile(p) => {
            session
                .engine_mut()
                .try_set_input_profile(p, time)
                .map_err(|e| format!("input profile: {e:?}"))?;
            session.step(time, None, verify)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorded_profiles_restore_initial_and_runtime_timing() {
        let custom_bits = InputProfile {
            wrap_ranged_at_bounds: true,
            ..InputProfile::HYBRID
        };
        let tuned = InputProfile {
            repeat_delay_ms: 17,
            repeat_period_ms: 3,
            drag_threshold_px: 2,
            ..custom_bits
        };
        for initial in [InputProfile::HYBRID, custom_bits, tuned] {
            let mut trace = Trace::with_metadata(Size::new(240, 536), initial);
            trace.record_profile(InstantMs(42), tuned);
            let (meta, ops) = parse_trace_with_meta(trace.as_str()).unwrap();
            assert_eq!(meta.profile, Some(initial));
            assert!(
                matches!(ops.as_slice(), [(InstantMs(42), TraceOp::Profile(p))] if *p == tuned)
            );
        }
        for invalid in ["35:1:2", "35:x:10:20", "35:0:10:20:30"] {
            assert!(liuli::core::trace::parse_profile_token(invalid).is_err());
        }
    }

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

    #[test]
    fn composition_press_roundtrips_both_orders_and_rejects_invalid_arguments() {
        for cancel_first in [false, true] {
            let id = PointerId(u8::MAX);
            let pos = Point::new(i32::MIN, i32::MAX);
            let mut trace = Trace::new();
            trace.record_composition_press(InstantMs(42), id, pos, cancel_first);
            assert_eq!(
                parse_trace(trace.as_str()),
                Ok(vec![(
                    InstantMs(42),
                    TraceOp::CompositionPress {
                        id,
                        pos,
                        cancel_first
                    }
                )])
            );
        }
        for invalid in [
            "liuli-trace 1\n42 composition invalid 1 2 3\n",
            "liuli-trace 1\n42 composition cancel-first -1 2 3\n",
            "liuli-trace 1\n42 composition cancel-first 256 2 3\n",
            "liuli-trace 1\n42 composition press-first 0 -2147483649 3\n",
            "liuli-trace 1\n42 composition press-first 0 2 2147483648\n",
            "liuli-trace 1\n42 composition press-first 0 2\n",
            "liuli-trace 1\n42 composition cancel-first 0 2 3 end\n",
        ] {
            assert!(parse_trace(invalid).is_err(), "{invalid}");
        }
    }
}
