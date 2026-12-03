use std::{env, path::PathBuf};
#[cfg(feature = "frame-replay")]
#[path = "../../panel_trace.rs"]
mod panel_trace;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(native_widgets)");
    if cfg!(feature = "lvgl-widgets") && !cfg!(any(feature = "benchmark", feature = "widget-demo"))
    {
        println!("cargo:rustc-cfg=native_widgets");
    }
    println!("cargo:rerun-if-env-changed=LIULI_S3_BAND_HEIGHT");
    let band = env::var("LIULI_S3_BAND_HEIGHT").unwrap_or_else(|_| {
        (if cfg!(feature = "enhanced") {
            "32"
        } else {
            "8"
        })
        .into()
    });
    let height: u32 = band.parse().expect("band height must be an integer");
    assert!((1..=32).contains(&height), "band height must be 1..32");
    std::fs::write(
        std::path::Path::new(&env::var("OUT_DIR").unwrap()).join("band_height.rs"),
        height.to_string(),
    )
    .unwrap();
    #[cfg(feature = "frame-replay")]
    {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        println!("cargo:rerun-if-env-changed=LIULI_REPLAY_TRACE");
        let file = env::var_os("LIULI_REPLAY_TRACE")
            .map(PathBuf::from)
            .or_else(|| {
                if !cfg!(feature = "widget-demo") {
                    return None;
                }
                ["apps/widget-demo", "liuli-widget-demo"]
                    .iter()
                    .map(|dir| root.join(dir).join("tests/fixtures/portrait-menu.trace"))
                    .find(|p| p.is_file())
            })
            .expect("LIULI_REPLAY_TRACE or packaged portrait menu fixture");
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
