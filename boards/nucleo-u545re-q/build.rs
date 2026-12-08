use std::{env, fs, path::PathBuf, process::Command};

fn write_button_config(out: &std::path::Path) {
    let manifest: toml::Table = include_str!("Cargo.toml").parse().unwrap();
    let button = &manifest["package"]["metadata"]["b1"];
    let duration = |name: &str| u16::try_from(button[name].as_integer().unwrap()).unwrap();
    let input = |name: &str| match button[name].as_str().unwrap() {
        "next" => "RawInput::Nav(NavDir::Next)",
        "previous" => "RawInput::Nav(NavDir::Prev)",
        "activate" => "RawInput::Activate",
        "back" => "RawInput::Back",
        other => panic!("unsupported B1 input {other}"),
    };
    let config = format!(
        "SingleButtonConfig {{ debounce_ms: {}, short_max_ms: {}, mid_max_ms: {},
            short_input: {}, mid_input: {}, long_input: {} }}",
        duration("debounce_ms"),
        duration("short_max_ms"),
        duration("mid_max_ms"),
        input("short_input"),
        input("mid_input"),
        input("long_input"),
    );
    fs::write(out.join("b1.rs"), config).unwrap();
}

fn main() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    write_button_config(std::path::Path::new(&env::var_os("OUT_DIR").unwrap()));
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "none" {
        return;
    }
    println!("cargo:rerun-if-changed=st");
    println!("cargo:rerun-if-changed=oled-memory.x");
    println!("cargo:rerun-if-env-changed=LIULI_OLED_REPLAY_MEMORY");
    let replay = env::var_os("LIULI_OLED_REPLAY_MEMORY");
    if let Some(map) = &replay {
        println!("cargo:rerun-if-changed={}", std::path::Path::new(map).display());
        println!("cargo:rerun-if-changed=tests/qemu/board.c");
    }
    println!("cargo:rerun-if-changed=device.x");
    println!("cargo:rerun-if-env-changed=CLANG");
    println!("cargo:rerun-if-env-changed=PYTHON");
    println!("cargo:rerun-if-env-changed=CARGO_FEATURE_SHOWCASE");
    let out = env::var("OUT_DIR").unwrap();
    let python = env::var_os("PYTHON")
        .unwrap_or_else(|| if cfg!(windows) { "python" } else { "python3" }.into());
    assert!(
        Command::new(python)
            .args(["st/compile.py", &out])
            .status()
            .unwrap()
            .success()
    );
    let mem_dst = PathBuf::from(&out).join("memory.x");
    if let Some(map) = replay {
        fs::copy(map, &mem_dst).unwrap();
    } else if env::var_os("CARGO_FEATURE_SHOWCASE").is_some() {
        fs::write(
            &mem_dst,
            "MEMORY\n{\n  FLASH : ORIGIN = 0x08000000, LENGTH = 512K\n  RAM   : ORIGIN = 0x20000000, LENGTH = 128K /* includes main and interrupt stack */\n}\n",
        )
        .unwrap();
    } else {
        fs::copy("oled-memory.x", &mem_dst).unwrap();
    }
    println!("cargo:rustc-link-search={out}");
    println!(
        "cargo:rustc-link-search={}",
        env::var("CARGO_MANIFEST_DIR").unwrap()
    );
    println!("cargo:rustc-link-arg-bin=oled=-Tlink.x");
    println!("cargo:rustc-link-arg-bin=oled={out}/board.o");
    if env::var_os("CARGO_FEATURE_SHOWCASE").is_some() {
        println!("cargo:rustc-link-arg-bin=mono-showcase=-Tlink.x");
        println!("cargo:rustc-link-arg-bin=mono-showcase={out}/board.o");
    }
}
