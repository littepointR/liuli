use std::{env, process::Command};

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "none" {
        return;
    }
    println!("cargo:rerun-if-changed=st");
    println!("cargo:rerun-if-changed=memory.x");
    println!("cargo:rerun-if-changed=device.x");
    println!("cargo:rerun-if-env-changed=CLANG");
    println!("cargo:rerun-if-env-changed=PYTHON");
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
    println!(
        "cargo:rustc-link-search={}",
        env::var("CARGO_MANIFEST_DIR").unwrap()
    );
    println!("cargo:rustc-link-arg-bin=oled=-Tlink.x");
    println!("cargo:rustc-link-arg-bin=oled={out}/board.o");
}
