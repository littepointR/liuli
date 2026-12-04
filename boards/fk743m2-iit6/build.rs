use std::{env, path::Path};

#[cfg(feature = "frame-replay")]
use liuli_panel_trace as panel_trace;

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("none") {
        return;
    }
    println!("cargo:rerun-if-env-changed=FK743_BAND_HEIGHT");
    let band = env::var("FK743_BAND_HEIGHT").unwrap_or_else(|_| "32".into());
    let height: u32 = band.parse().expect("band height must be an integer");
    assert!((1..=32).contains(&height), "band height must be 1..32");
    std::fs::write(
        std::path::Path::new(&env::var("OUT_DIR").unwrap()).join("band_height.rs"),
        height.to_string(),
    )
    .unwrap();
    #[cfg(feature = "frame-replay")]
    {
        println!("cargo:rerun-if-env-changed=FK743_REPLAY_TRACE");
        let trace =
            env::var_os("FK743_REPLAY_TRACE").expect("FK743_REPLAY_TRACE needs a trace file");
        let out = std::path::PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("frame_steps.rs");
        panel_trace::write_steps(
            Path::new(&trace),
            &out,
            &panel_trace::Panel {
                size: liuli_core::geometry::Size::new(800, 480),
                max_pointer_id: 15,
                max_steps: 4096,
            },
        );
    }
    println!("cargo:rerun-if-env-changed=FK743_TOUCH_POLL_MS");
    let poll: u16 = env::var("FK743_TOUCH_POLL_MS")
        .unwrap_or_else(|_| "4".into())
        .parse()
        .unwrap();
    assert!((1..=1000).contains(&poll));
    std::fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("poll.rs"),
        poll.to_string(),
    )
    .unwrap();
    let diagnostics = env::var_os("CARGO_FEATURE_DIAGNOSTICS").is_some();
    println!(
        "cargo:rustc-link-arg=--defsym=LIULI_REPORT_BYTES={}",
        if diagnostics { 64 } else { 0 }
    );
    let link_script =
        env::var("DEP_FK743_HAL_LINK_SCRIPT").expect("liuli-fk743-hal must export link-script");
    println!("cargo:rustc-link-arg={link_script}");
}
