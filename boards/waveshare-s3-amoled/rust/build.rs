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
            let (ms, event) = line.split_once(' ').unwrap();
            let ms: u32 = ms.parse().unwrap();
            let input = match event {
                "tick" => "None".into(),
                "kind=back" => "Some(RawInput::Back)".into(),
                _ => {
                    let fields: std::collections::BTreeMap<_, _> = event
                        .split('&')
                        .map(|kv| kv.split_once('=').unwrap())
                        .collect();
                    let id: u8 = fields["v"].parse().expect("touch point ID");
                    if fields["kind"] == "cancel" {
                        format!("Some(RawInput::PointerCancel{{id:PointerId({id})}})")
                    } else {
                        let kind = match fields["kind"] {
                            "down" => "PointerDown",
                            "up" => "PointerUp",
                            "move" => "PointerMove",
                            kind => panic!("unsupported touch trace event {kind}"),
                        };
                        let x: i32 = fields["x"].parse().unwrap();
                        let y: i32 = fields["y"].parse().unwrap();
                        format!(
                            "Some(RawInput::{kind}{{id:PointerId({id}),pos:Point::new({x},{y})}})"
                        )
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
