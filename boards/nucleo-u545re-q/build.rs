use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "none" {
        return;
    }
    println!("cargo:rerun-if-changed=st");
    println!("cargo:rerun-if-changed=oled-memory.x");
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
    if env::var_os("CARGO_FEATURE_SHOWCASE").is_some() {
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
