use std::{env, path::Path, process::Command};

#[cfg(feature = "frame-replay")]
#[path = "../panel_trace.rs"]
mod panel_trace;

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
    let st = env::var_os("CARGO_FEATURE_ST_HAL").is_some();
    let embassy = env::var_os("CARGO_FEATURE_EMBASSY").is_some();
    assert!(
        st != embassy,
        "select exactly one board backend: st-hal or embassy"
    );
    let root = env::var("CARGO_MANIFEST_DIR").unwrap();
    let out = env::var("OUT_DIR").unwrap();
    println!("cargo:rerun-if-changed=st");
    println!("cargo:rerun-if-env-changed=FK743_CLANG");
    println!("cargo:rerun-if-env-changed=PYTHON");
    let python = env::var_os("PYTHON")
        .unwrap_or_else(|| if cfg!(windows) { "python" } else { "python3" }.into());
    let status = Command::new(python)
        .args(["st/compile.py", &out])
        .status()
        .expect("run ST driver compiler");
    assert!(status.success(), "compiling STM32Cube drivers");
    println!("cargo:rustc-link-search={root}");
    if embassy {
        std::fs::copy("embassy-memory.x", Path::new(&out).join("memory.x")).unwrap();
        println!("cargo:rustc-link-search={out}");
        println!("cargo:rerun-if-changed=embassy-memory.x");
        println!("cargo:rustc-link-arg=-Tlink.x");
    } else {
        println!("cargo:rustc-link-arg=-Tboard.x");
        println!("cargo:rerun-if-changed=board.x");
    }
}
