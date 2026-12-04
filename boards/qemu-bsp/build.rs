use std::{env, fs, io::Write, path::Path, process::Command};

fn integer(table: &toml::Value, key: &str) -> u32 {
    table[key]
        .as_integer()
        .and_then(|n| n.try_into().ok())
        .unwrap_or_else(|| panic!("invalid board setting: {key}"))
}

fn write_ar_archive(path: &Path, name: &str, data: &[u8]) {
    let mut out = Vec::with_capacity(8 + 60 + data.len() + 1);
    out.extend_from_slice(b"!<arch>\n");
    let entry = format!("{name}/");
    writeln!(
        out,
        "{entry:<16}0           0     0     100644  {:<10}`",
        data.len()
    )
    .unwrap();
    out.extend_from_slice(data);
    if data.len() % 2 != 0 {
        out.push(b'\n');
    }
    fs::write(path, out).unwrap();
}

fn parse_size(value: &str) -> (u32, u32) {
    let (w, h) = value
        .split_once('x')
        .unwrap_or_else(|| panic!("invalid screen mode size: {value}"));
    (
        w.parse().expect("screen width"),
        h.parse().expect("screen height"),
    )
}

fn write_screen_modes(out: &Path, config: &toml::Table) {
    let screen = &config["screen"];
    let mut modes = Vec::new();
    if let Some(table) = screen.get("modes").and_then(|v| v.as_table()) {
        for (name, val) in table {
            let text = val.as_str().expect("screen mode size string");
            let (w, h) = parse_size(text);
            modes.push((name.clone(), w, h));
        }
    } else if let Some(size) = screen.get("size").and_then(|v| v.as_array()) {
        let w = u32::try_from(size[0].as_integer().unwrap()).unwrap();
        let h = u32::try_from(size[1].as_integer().unwrap()).unwrap();
        modes.push(("settings".to_owned(), w, h));
        modes.push(("terminal".to_owned(), w, h));
    }

    let max_pixels = modes
        .iter()
        .map(|(_, w, h)| (*w as usize) * (*h as usize))
        .max()
        .unwrap_or(1)
        .max(1);

    let mut code = String::new();
    code.push_str(&format!("pub const MAX_PIXELS: usize = {max_pixels};\n"));
    for (name, w, h) in &modes {
        let upper = name.to_ascii_uppercase().replace('-', "_");
        code.push_str(&format!("pub const {upper}_WIDTH: u32 = {w};\n"));
        code.push_str(&format!("pub const {upper}_HEIGHT: u32 = {h};\n"));
    }
    code.push_str("pub const fn size(name: &str) -> Option<(u32, u32)> {\n");
    code.push_str("    match name.as_bytes() {\n");
    for (name, w, h) in &modes {
        code.push_str(&format!("        b{name:?} => Some(({w}, {h})),\n"));
    }
    code.push_str("        _ => None,\n    }\n}\n");
    fs::write(out.join("screen_modes.rs"), code).unwrap();
}

fn main() {
    println!("cargo:rerun-if-changed=riscv.x");
    println!("cargo:rerun-if-env-changed=LIULI_QEMU_BOARD");
    for flag in ["qemu_pl081", "qemu_pdma", "qemu_helium"] {
        println!("cargo:rustc-check-cfg=cfg({flag})");
    }

    let out = Path::new(&env::var_os("OUT_DIR").unwrap()).to_path_buf();
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let target = env::var("TARGET").unwrap();
    let board = env::var("LIULI_QEMU_BOARD").unwrap_or_else(|_| {
        if target_os != "none" {
            "mps2-an386".to_owned()
        } else {
            match target.as_str() {
                "thumbv7m-none-eabi" => "mps2-an385",
                "thumbv8m.main-none-eabi" => "mps2-an505",
                "riscv32imac-unknown-none-elf" => "virt-rv32",
                "riscv64imac-unknown-none-elf" => "virt-rv64",
                _ => "mps2-an386",
            }
            .to_owned()
        }
    });

    let path = Path::new("..").join(&board).join("board.toml");
    println!("cargo:rerun-if-changed={}", path.display());
    let config: toml::Table = fs::read_to_string(&path)
        .expect("read board.toml")
        .parse()
        .expect("parse board.toml");

    write_screen_modes(&out, &config);

    if target_os != "none" {
        return;
    }

    let riscv = target.starts_with("riscv");
    let chip = &config["chip"];
    assert_eq!(
        chip["target"].as_str(),
        Some(target.as_str()),
        "wrong target for {board}"
    );
    let per = &config["peripherals"];
    if let Some(dma) = per.get("dma") {
        let flag = match dma.as_str() {
            Some("PL081") => "qemu_pl081",
            Some("PDMA") => "qemu_pdma",
            _ => panic!("unsupported DMA for {board}"),
        };
        println!("cargo:rustc-cfg={flag}");
        fs::write(
            out.join("dma-base.rs"),
            integer(per, "dma_base").to_string(),
        )
        .unwrap();
    }
    if env::var_os("CARGO_FEATURE_HELIUM").is_some() {
        assert_eq!(
            per.get("helium").and_then(|v| v.as_bool()),
            Some(true),
            "Helium is unavailable on {board}"
        );
        println!("cargo:rerun-if-changed=src/helium-fill.S");
        let object = out.join("helium-fill.o");
        let status = Command::new("arm-none-eabi-as")
            .args(["-march=armv8.1-m.main+mve", "src/helium-fill.S", "-o"])
            .arg(&object)
            .status()
            .expect("assemble Cortex-M55 vector fill");
        assert!(status.success());
        let obj_bytes = fs::read(&object).unwrap();
        write_ar_archive(&out.join("libqemu_helium.a"), "helium-fill.o", &obj_bytes);
        println!("cargo:rustc-link-search=native={}", out.display());
        println!("cargo:rustc-link-lib=static:+whole-archive,-bundle=qemu_helium");
        println!("cargo:rustc-cfg=qemu_helium");
    }
    if riscv {
        fs::write(out.join("hart.rs"), integer(chip, "hart").to_string()).unwrap();
    }
    if env::var_os("CARGO_FEATURE_RAMFB").is_some() {
        fs::write(
            out.join("fw-cfg-base.rs"),
            integer(per, "fw_cfg_base").to_string(),
        )
        .unwrap();
    }
    if env::var_os("CARGO_FEATURE_SHIELD").is_some() {
        let sensor = integer(per, "sensor_address");
        let eeprom = integer(per, "eeprom_address");
        let ports: Vec<u32> = per["i2c_ports"]
            .as_array()
            .unwrap()
            .iter()
            .map(|port| port.as_integer().unwrap().try_into().unwrap())
            .collect();
        assert!(sensor < 128 && eeprom < 128 && sensor != eeprom && !ports.is_empty());
        fs::write(
            out.join("i2c.rs"),
            format!(
                "const THERMOMETER: u8 = {sensor};\nconst EEPROM: u8 = {eeprom};\nconst I2C_PORTS: [usize; {}] = {ports:?};",
                ports.len()
            ),
        )
        .unwrap();
    }
    if env::var_os("CARGO_FEATURE_SPI_FLASH").is_some() {
        let address = integer(per, "settings_offset");
        assert!(address < 1 << 24);
        let id = per["jedec_id"].as_str().unwrap();
        assert_eq!(id.len(), 6);
        let id = u32::from_str_radix(id, 16)
            .expect("SPI NOR JEDEC ID")
            .to_be_bytes();
        fs::write(out.join("jedec.rs"), format!("{:?}", &id[1..])).unwrap();
        fs::write(
            out.join("spi-base.rs"),
            integer(per, "spi_base").to_string(),
        )
        .unwrap();
        fs::write(out.join("nor-address.rs"), address.to_string()).unwrap();
    }
    let memory = &config["memory"];
    let mut layout = format!(
        "MEMORY {{ FLASH : ORIGIN = {:#x}, LENGTH = {}\n RAM : ORIGIN = {:#x}, LENGTH = {} }}",
        integer(memory, "code"),
        integer(memory, "code_bytes"),
        integer(memory, "ram"),
        integer(memory, "ram_bytes")
    );
    if memory.get("boot_vector_bytes").is_some() {
        layout.push_str(&format!(
            "\nMEMORY {{ BOOT : ORIGIN = 0, LENGTH = {} }}\nSECTIONS {{ .boot : {{ LONG(_stack_start); LONG(Reset); }} > BOOT }}",
            integer(memory, "boot_vector_bytes")
        ));
    }
    fs::write(out.join("memory.x"), layout).unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    if riscv {
        fs::write(out.join("riscv.x"), include_str!("riscv.x")).unwrap();
        println!("cargo:link-script=-Triscv.x");
    } else {
        println!("cargo:link-script=-Tlink.x");
    }
}
