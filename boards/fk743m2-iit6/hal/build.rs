use std::{env, path::Path, process::Command};

fn main() {
    let out = env::var("OUT_DIR").unwrap();
    println!("cargo:rerun-if-changed=src/boot.s");
    let boot_s = std::fs::read_to_string("src/boot.s").expect("read src/boot.s");
    std::fs::write(
        Path::new(&out).join("boot_asm.rs"),
        format!(
            "#[cfg(feature = \"st-hal\")]\n#[macro_export]\nmacro_rules! boot_asm {{\n    () => {{\n        core::arch::global_asm!(\n            {boot_s:?},\n            diagnostics = const $crate::DIAGNOSTICS,\n            touch_irq = const $crate::TOUCH_IRQ,\n        );\n    }};\n}}\n"
        ),
    )
    .unwrap();

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("none") {
        return;
    }
    let st = env::var_os("CARGO_FEATURE_ST_HAL").is_some();
    let embassy = env::var_os("CARGO_FEATURE_EMBASSY").is_some();
    assert!(
        st != embassy,
        "select exactly one board backend: st-hal or embassy"
    );
    let root = env::var("CARGO_MANIFEST_DIR").unwrap();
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
    println!("cargo:rustc-link-search=native={out}");
    println!("cargo:rustc-link-lib=static:+whole-archive,-bundle=fk743_st");
    println!("cargo:rustc-link-search={root}");
    if embassy {
        std::fs::copy("embassy-memory.x", Path::new(&out).join("memory.x")).unwrap();
        println!("cargo:rustc-link-search={out}");
        println!("cargo:rerun-if-changed=embassy-memory.x");
        println!("cargo:link-script=-Tlink.x");
    } else {
        println!("cargo:rerun-if-changed=board.x");
        println!("cargo:link-script=-Tboard.x");
    }
}
