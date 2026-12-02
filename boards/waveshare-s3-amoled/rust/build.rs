use std::{env, path::PathBuf};
#[cfg(feature = "menu-replay")]
#[path = "../../panel_trace.rs"]
mod panel_trace;

fn main() {
    #[cfg(feature = "menu-replay")]
    {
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
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("menu_steps.rs");
        panel_trace::write_steps(
            &file,
            &out,
            &panel_trace::Panel {
                size: liuli_core::geometry::Size::new(240, 536),
                max_pointer_id: 255,
                max_steps: usize::MAX,
            },
        );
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
