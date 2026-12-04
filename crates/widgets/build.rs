use std::{env, fmt::Write, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=LIULI_HOST_PLAN");
    let host_plan = (env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("none")
        && env::var_os("CARGO_FEATURE_SCENE_PLANNER").is_some())
    .then(|| env::var("LIULI_HOST_PLAN").unwrap_or_default())
    .unwrap_or_default();
    let setting = |name: &str| {
        host_plan
            .split_ascii_whitespace()
            .filter_map(|item| item.split_once('='))
            .find_map(|(key, value)| (key == name).then(|| value.to_owned()))
            .map_or_else(|| env::var(name), Ok)
    };
    let mut output = String::new();
    for (name, default, min, max) in [
        ("IME_DISPLAY_BYTES", 512usize, 4usize, 65535usize),
        ("IME_PREEDIT_BYTES", 32, 0, 255),
        ("IME_CANDIDATES", 4, 1, 255),
    ] {
        let key = format!("LIULI_{name}");
        println!("cargo:rerun-if-env-changed={key}");
        let value = match setting(&key) {
            Ok(raw) => raw
                .parse()
                .unwrap_or_else(|_| panic!("{key} must be an integer")),
            Err(env::VarError::NotPresent) => default,
            Err(_) => panic!("{key} must be an integer"),
        };
        assert!(
            (min..=max).contains(&value),
            "{key} must be in {min}..={max}"
        );
        writeln!(output, "pub const {name}: usize = {value};").unwrap();
    }
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("ime_capacity.rs"),
        output,
    )
    .unwrap();
}
