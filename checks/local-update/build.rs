use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=trace.csv");
    let csv = fs::read_to_string("trace.csv").unwrap();
    let mut trace = String::from("&[");
    for line in csv.lines().skip(1) {
        let (_, events) = line.split_once(',').unwrap();
        trace.push_str("&[");
        for e in events.split_whitespace() {
            trace.push_str(&format!(
                "(b'{}',{}),",
                &e[..1],
                e[1..].parse::<i16>().unwrap()
            ));
        }
        trace.push_str("],");
    }
    fs::write(out.join("trace.rs"), trace + "]").unwrap();
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "none" {
        return;
    }
    let u = env::var("TARGET").unwrap().starts_with("thumbv8");
    let board = PathBuf::from(if u {
        "../../boards/nucleo-u545re-q"
    } else {
        "../../boards/fk743m2-iit6"
    });
    println!("cargo:rerun-if-changed={}/st", board.display());
    assert!(
        Command::new("python3")
            .arg(board.join("st/compile.py"))
            .arg(&out)
            .status()
            .unwrap()
            .success()
    );
    println!(
        "cargo:rustc-link-search={}",
        board.canonicalize().unwrap().display()
    );
    if u {
        fs::write(out.join("memory.x"),"MEMORY { FLASH : ORIGIN = 0x08000000, LENGTH = 512K\n RAM : ORIGIN = 0x20000000, LENGTH = 128K }").unwrap();
        println!("cargo:rustc-link-search={}", out.display());
        println!("cargo:rustc-link-arg=-Tlink.x");
        println!("cargo:rustc-link-arg={}/board.o", out.display());
    } else {
        println!(
            "cargo:rustc-link-arg=--defsym=LIULI_REPORT_BYTES={}",
            if env::var_os("CARGO_FEATURE_DIAGNOSTICS").is_some() {
                64
            } else {
                0
            }
        );
        println!("cargo:rustc-link-arg=-Tboard.x");
    }
}
