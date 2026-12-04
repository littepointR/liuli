//! Host-side fixture compiler shared by board build scripts.

use liuli_core::geometry::Size;
use liuli_core::input::{InputProfile, RawInput};
use liuli_core::trace::{self, CoreTraceOp, TraceMeta};
use std::{fmt::Write, path::Path};

pub struct Panel {
    pub size: Size,
    pub max_pointer_id: u8,
    pub max_steps: usize,
}

pub fn write_steps(file: &Path, output: &Path, panel: &Panel) {
    println!("cargo:rerun-if-changed={}", file.display());
    let source =
        std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let data = compile(&source, panel).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    std::fs::write(output, data).unwrap();
}

pub fn compile(source: &str, panel: &Panel) -> Result<String, String> {
    let size = panel.size;
    let mut lines = source.lines();
    if lines.next() != Some(trace::TRACE_HEADER) {
        return Err("expected liuli-trace 1 header".into());
    }
    let mut meta = TraceMeta::default();
    let mut last = 0;
    let mut count = 0;
    let mut result = format!(
        "{{ const {{ assert!(WIDTH == {} && HEIGHT == {}); }} &[\n",
        size.width, size.height
    );
    for (index, line) in lines.enumerate() {
        let line = line.trim();
        let number = index + 2;
        if line.is_empty()
            || trace::parse_meta_comment(line, &mut meta)
                .map_err(|e| format!("line {number}: {e}"))?
        {
            continue;
        }
        let (time, op) = trace::parse_trace_record(line).map_err(|e| {
            let stamp = line.split_ascii_whitespace().next().unwrap_or("");
            format!("line {number}, {stamp} ms: {e}")
        })?;
        let ms = u32::try_from(time.0).map_err(|_| format!("line {number}: time exceeds u32"))?;
        if ms < last {
            return Err(format!("line {number}, {ms} ms: time went backwards"));
        }
        last = ms;
        count += 1;
        match op {
            CoreTraceOp::Tick | CoreTraceOp::Shot(_) => writeln!(result, "({ms},None),").unwrap(),
            CoreTraceOp::Input(input) => {
                let expr = rust_input(input, panel.max_pointer_id)
                    .map_err(|e| format!("line {number}, {ms} ms: {e}"))?;
                writeln!(result, "({ms},Some(RawInput::{expr})),").unwrap();
            }
            CoreTraceOp::CompositionPress { .. } | CoreTraceOp::TextHex { .. } => {
                return Err(format!(
                    "line {number}, {ms} ms: panel replay does not support IME text or composition presses"
                ));
            }
            _ => {
                return Err(format!(
                    "line {number}, {ms} ms: unsupported panel replay event"
                ));
            }
        }
    }
    if meta.size.is_some_and(|sz| sz != size) {
        return Err(format!(
            "trace viewport must match the {}x{} panel",
            size.width, size.height
        ));
    }
    if meta.profile.is_some_and(|p| p != InputProfile::HYBRID) {
        return Err("trace profile must match the hybrid panel replay profile".into());
    }
    if count == 0 || count > panel.max_steps {
        return Err("empty fixture or too many steps for this panel".into());
    }
    result.push_str("] }");
    Ok(result)
}

fn rust_input(input: RawInput, max_pointer_id: u8) -> Result<String, &'static str> {
    use RawInput::*;
    let pointer =
        |kind, id: liuli_core::input::PointerId, pos: Option<liuli_core::geometry::Point>| {
            if id.0 > max_pointer_id {
                return Err("touch ID exceeds the panel limit");
            }
            let id = id.0;
            Ok(match pos {
                Some(p) => format!(
                    "{kind}{{id:PointerId({id}),pos:Point::new({},{})}}",
                    p.x, p.y
                ),
                None => format!("{kind}{{id:PointerId({id})}}"),
            })
        };
    Ok(match input {
        Nav(dir) => format!("Nav(NavDir::{dir:?})"),
        Activate => "Activate".into(),
        Back => "Back".into(),
        CancelAll => "CancelAll".into(),
        Adjust(d) => format!("Adjust({d})"),
        KeyDown(k) => format!("KeyDown(HoldKey::{k:?})"),
        KeyUp(k) => format!("KeyUp(HoldKey::{k:?})"),
        KeyCancel(k) => format!("KeyCancel(HoldKey::{k:?})"),
        PointerDown { id, pos } => return pointer("PointerDown", id, Some(pos)),
        PointerMove { id, pos } => return pointer("PointerMove", id, Some(pos)),
        PointerUp { id, pos } => return pointer("PointerUp", id, Some(pos)),
        PointerHover { id, pos } => return pointer("PointerHover", id, Some(pos)),
        PointerCancel { id } => return pointer("PointerCancel", id, None),
        PointerWheel { pos, delta } => format!(
            "PointerWheel{{pos:Point::new({},{}),delta:Point::new({},{})}}",
            pos.x, pos.y, delta.x, delta.y
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUNDED_PANEL: Panel = Panel {
        size: Size::new(640, 360),
        max_pointer_id: 15,
        max_steps: 4096,
    };
    const UNBOUNDED_PANEL: Panel = Panel {
        size: Size::new(320, 480),
        max_pointer_id: u8::MAX,
        max_steps: usize::MAX,
    };

    #[test]
    fn recorded_panel_profiles_and_geometry_match_the_cold_start() {
        for panel in [&BOUNDED_PANEL, &UNBOUNDED_PANEL] {
            let Size { width, height } = panel.size;
            for profile in [
                "hybrid".to_string(),
                trace::pack_input_profile(InputProfile::HYBRID).to_string(),
            ] {
                let source = format!(
                    "liuli-trace 1\n# ordinary comment\n# meta size={width}x{height} profile={profile}\n12 kind=key_down&key=adjust_prev\n13 kind=key_cancel&key=adjust_prev\n14 kind=cancel_all\n14 shot after-cancel\n15 tick\n"
                );
                let result = compile(&source, panel).unwrap();
                assert!(result.contains("(12,Some(RawInput::KeyDown(HoldKey::AdjustPrev)))"));
                assert!(result.contains("(13,Some(RawInput::KeyCancel(HoldKey::AdjustPrev)))"));
                assert!(result.contains("(14,Some(RawInput::CancelAll))"));
                assert!(result.contains("(14,None),\n(15,None)"));
            }
            for meta in [
                "size=240x160",
                "profile=encoder",
                "profile=0",
                "profile=35:2:17:3",
                "size=0x100",
                "invalid=1",
            ] {
                let source = format!("liuli-trace 1\n# meta {meta}\n1 tick\n");
                assert!(compile(&source, panel).is_err(), "{meta}");
            }
        }
    }

    #[test]
    fn invalid_or_unrepresentable_records_report_their_timestamp() {
        for panel in [&BOUNDED_PANEL, &UNBOUNDED_PANEL] {
            for event in [
                "kind=focused_pressed&v=1",
                "kind=profile&v=0",
                "kind=resize&x=240&y=160",
                "text commit 61",
                "kind=activte",
                "kind=adjust&v=99999",
            ] {
                let error = compile(&format!("liuli-trace 1\n42 {event}\n"), panel).unwrap_err();
                assert!(error.contains("42 ms"), "{event}: {error}");
            }
            for event in [
                "composition cancel-first 0 5 6",
                "composition press-first 1 5 6",
            ] {
                let error = compile(&format!("liuli-trace 1\n42 {event}\n"), panel).unwrap_err();
                assert!(
                    error.contains("line 2, 42 ms") && error.contains("does not support IME"),
                    "{error}"
                );
            }
            for body in [
                "",
                "# ordinary comment",
                "5 tick\n4 tick",
                "4294967296 tick",
            ] {
                assert!(
                    compile(&format!("liuli-trace 1\n{body}"), panel).is_err(),
                    "{body}"
                );
            }
        }
        let source = "liuli-trace 1\n2 kind=down&v=16&x=1&y=5\n";
        assert!(compile(source, &BOUNDED_PANEL).is_err());
        assert!(compile(source, &UNBOUNDED_PANEL).is_ok());

        let small_step_limit = Panel {
            size: Size::new(100, 100),
            max_pointer_id: 0,
            max_steps: 1,
        };
        assert!(compile("liuli-trace 1\n1 tick\n", &small_step_limit).is_ok());
        assert!(compile("liuli-trace 1\n1 tick\n2 tick\n", &small_step_limit).is_err());
    }
}
