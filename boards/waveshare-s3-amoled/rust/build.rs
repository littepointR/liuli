use std::{env, path::PathBuf};
fn main() {
    if env::var_os("CARGO_FEATURE_MENU_REPLAY").is_some() {
        use std::fmt::Write;
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        println!("cargo:rerun-if-env-changed=LIULI_REPLAY_TRACE");
        let file = env::var_os("LIULI_REPLAY_TRACE")
            .map(PathBuf::from)
            .or_else(|| {
                ["apps/widget-demo", "liuli-widget-demo"]
                    .iter()
                    .map(|dir| root.join(dir).join("tests/fixtures/portrait-menu.trace"))
                    .find(|p| p.is_file())
            })
            .expect("packaged portrait menu fixture");
        println!("cargo:rerun-if-changed={}", file.display());
        let trace = std::fs::read_to_string(file).unwrap();
        let mut lines = trace.lines();
        assert_eq!(lines.next(), Some("liuli-trace 1"));
        let mut output = String::from("&[");
        for line in lines {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let (ms, event) = trimmed.split_once(' ').unwrap();
            let ms: u32 = ms.parse().unwrap();
            let input: String = match event {
                "tick" => "None".into(),
                "kind=next" => "Some(RawInput::Nav(NavDir::Next))".into(),
                "kind=prev" => "Some(RawInput::Nav(NavDir::Prev))".into(),
                "kind=nav_up" => "Some(RawInput::Nav(NavDir::Up))".into(),
                "kind=nav_down" => "Some(RawInput::Nav(NavDir::Down))".into(),
                "kind=nav_left" => "Some(RawInput::Nav(NavDir::Left))".into(),
                "kind=nav_right" => "Some(RawInput::Nav(NavDir::Right))".into(),
                "kind=activate" => "Some(RawInput::Activate)".into(),
                "kind=back" => "Some(RawInput::Back)".into(),
                s if s.starts_with("text ")
                    || s.starts_with("shot ")
                    || s.starts_with("kind=focused_pressed")
                    || s.starts_with("kind=resize")
                    || s.starts_with("kind=profile") =>
                {
                    "None".into()
                }
                _ => {
                    let fields: std::collections::BTreeMap<_, _> = event
                        .split('&')
                        .filter_map(|kv| kv.split_once('='))
                        .collect();
                    match fields["kind"] {
                        "adjust" => {
                            let v: i16 = fields["v"].parse().unwrap();
                            format!("Some(RawInput::Adjust({v}))")
                        }
                        "key_down" | "key_up" | "key_cancel" => {
                            let var = match fields["kind"] {
                                "key_down" => "KeyDown",
                                "key_up" => "KeyUp",
                                _ => "KeyCancel",
                            };
                            let hk = match fields.get("key").copied().unwrap_or("activate") {
                                "activate" => "HoldKey::Activate",
                                "adjust_prev" => "HoldKey::AdjustPrev",
                                "adjust_next" => "HoldKey::AdjustNext",
                                other => panic!("unsupported hold key {other}"),
                            };
                            format!("Some(RawInput::{var}({hk}))")
                        }
                        "cancel" => {
                            let id: u8 = fields["v"].parse().expect("touch point ID");
                            format!("Some(RawInput::PointerCancel{{id:PointerId({id})}})")
                        }
                        "wheel" => {
                            let x: i32 = fields["x"].parse().unwrap();
                            let y: i32 = fields["y"].parse().unwrap();
                            let dx: i32 = fields.get("dx").copied().unwrap_or("0").parse().unwrap();
                            let dy: i32 = fields.get("dy").copied().unwrap_or("0").parse().unwrap();
                            format!(
                                "Some(RawInput::PointerWheel{{pos:Point::new({x},{y}),delta:Point::new({dx},{dy})}})"
                            )
                        }
                        other => {
                            let id: u8 = fields["v"].parse().expect("touch point ID");
                            let kind = match other {
                                "down" => "PointerDown",
                                "up" => "PointerUp",
                                "move" => "PointerMove",
                                "hover" => "PointerHover",
                                kind => panic!("unsupported touch trace event {kind}"),
                            };
                            let x: i32 = fields["x"].parse().unwrap();
                            let y: i32 = fields["y"].parse().unwrap();
                            format!(
                                "Some(RawInput::{kind}{{id:PointerId({id}),pos:Point::new({x},{y})}})"
                            )
                        }
                    }
                }
            };
            writeln!(output, "({ms},{input}),").unwrap();
        }
        output.push(']');
        std::fs::write(
            PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("menu_steps.rs"),
            output,
        )
        .unwrap();
    }
    if env::var_os("CARGO_FEATURE_BENCHMARK").is_none() {
        return;
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let fixtures = root.join("crates/enhanced/tests/fonts");
    let fixtures = if fixtures.is_dir() {
        fixtures
    } else {
        root.join("boards/waveshare-s3-amoled/bench-fonts")
    };
    for (name, file) in [("ARABIC", "Arabic.ttf"), ("INDIC", "Devanagari.ttf")] {
        let path = fixtures
            .join(file)
            .canonicalize()
            .expect("shaping fonts for board benchmark");
        println!("cargo:rerun-if-changed={}", path.display());
        println!("cargo:rustc-env=LIULI_{name}={}", path.display());
    }
}
