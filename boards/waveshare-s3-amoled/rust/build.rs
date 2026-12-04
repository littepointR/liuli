#[cfg(feature = "frame-replay")]
use liuli_panel_trace as panel_trace;
use std::env;
#[cfg(feature = "frame-replay")]
use std::path::{Path, PathBuf};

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
        println!("cargo:rerun-if-env-changed=LIULI_REPLAY_TRACE");
        let file = env::var_os("LIULI_REPLAY_TRACE")
            .map(PathBuf::from)
            .or_else(|| {
                if !cfg!(feature = "widget-demo") {
                    return None;
                }
                let pkg_dir = panel_trace::resolve_package_dir(
                    Path::new(env!("CARGO_MANIFEST_DIR")),
                    "liuli-widget-demo",
                    &["widget-demo"],
                );
                Some(pkg_dir.join("replays/portrait-menu.trace"))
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
}
