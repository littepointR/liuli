use std::{env, fmt::Write, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(liuli_wide_slots)");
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
    let planned = setting("LIULI_PLANNED").as_deref() == Ok("1");
    if planned {
        for name in [
            "LIULI_MAX_NODES",
            "LIULI_MAX_DEPTH",
            "LIULI_TEXT_SLOTS_LIMIT",
        ] {
            assert!(
                setting(name).is_ok(),
                "incomplete application plan: missing {name}"
            );
        }
    }
    println!("cargo:rerun-if-env-changed=LIULI_FIXED_RANGES");
    println!("cargo::rustc-check-cfg=cfg(liuli_fixed_ranges)");
    let fixed_ranges = match setting("LIULI_FIXED_RANGES").as_deref() {
        Ok("1") => true,
        Ok("0") | Err(_) => false,
        _ => panic!("LIULI_FIXED_RANGES must be 0 or 1"),
    };
    println!("cargo:rerun-if-env-changed=LIULI_RANGE_COUNT");
    let range_count: u8 = setting("LIULI_RANGE_COUNT").map_or(0, |n| {
        n.parse().expect("LIULI_RANGE_COUNT must be in 0..=255")
    });
    println!("cargo:rerun-if-env-changed=LIULI_DIRECT_RANGES");
    let direct_ranges = fixed_ranges
        && match setting("LIULI_DIRECT_RANGES").as_deref() {
            Ok("1") => true,
            Ok("0") | Err(_) => false,
            _ => panic!("LIULI_DIRECT_RANGES must be 0 or 1"),
        };
    let mut ranges = Vec::new();
    if fixed_ranges {
        println!("cargo::rustc-cfg=liuli_fixed_ranges");
        for i in 0..range_count {
            let field = |name| {
                let key = format!("LIULI_RANGE_{i}_{name}");
                println!("cargo:rerun-if-env-changed={key}");
                setting(&key)
                    .ok()
                    .and_then(|v| v.parse::<i16>().ok())
                    .unwrap_or_else(|| panic!("missing or invalid {key} for fixed numeric range"))
            };
            let range = (field("MIN"), field("MAX"), field("STEP"));
            assert!(
                range.0 <= range.1 && range.2 > 0,
                "invalid fixed numeric range"
            );
            ranges.push(range);
        }
        ranges.sort_unstable();
        ranges.dedup();
    }
    assert!(
        !direct_ranges || ranges.is_empty(),
        "a page-local range plan has no global dictionary"
    );
    let indexed_ranges = !ranges.is_empty();
    for (cfg, active) in [
        ("liuli_indexed_ranges", indexed_ranges),
        ("liuli_direct_ranges", direct_ranges),
        ("liuli_page_ranges", direct_ranges || indexed_ranges),
    ] {
        println!("cargo::rustc-check-cfg=cfg({cfg})");
        if active {
            println!("cargo::rustc-cfg={cfg}");
        }
    }
    let overlays_enabled = env::var_os("CARGO_FEATURE_OVERLAYS").is_some();
    let max_modals_default = if overlays_enabled { 4 } else { 2 };
    let interactions_or_layout_plus = env::var_os("CARGO_FEATURE_INTERACTIONS").is_some()
        || env::var_os("CARGO_FEATURE_LAYOUT_PLUS").is_some();
    let max_layout_extras_default = if interactions_or_layout_plus { 20 } else { 12 };
    let host_tools = env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("none")
        && (env::var_os("CARGO_FEATURE_HOST_TESTING").is_some()
            || env::var_os("CARGO_FEATURE_SCENE_PLANNER").is_some());
    let default_bindings = if host_tools { 32 } else { 4 };
    let mut output = String::new();
    writeln!(output, "pub const FIXED_RANGES: bool = {fixed_ranges};").unwrap();
    writeln!(
        output,
        "pub static FIXED_NUMERIC_RANGES: [crate::view::NumericRange; {}] = [",
        ranges.len()
    )
    .unwrap();
    for (min, max, step) in ranges {
        writeln!(
            output,
            "crate::view::NumericRange {{min: {min}, max: {max}, step: {step}}},"
        )
        .unwrap();
    }
    writeln!(output, "];").unwrap();
    let mut bindings = 0;
    let mut sources = 0;
    let mut animations = 0;
    for (name, default, min, max) in [
        ("MAX_NODES", 64, 1, 4096),
        ("TEXT_SLOTS_LIMIT", 250, 0, 4096),
        ("MAX_DEPTH", 12, 1, 250),
        ("MAX_MODALS", max_modals_default, 0, 16),
        ("MAX_TEXT_BYTES", 1024, 0, 65535),
        ("MAX_COMMANDS", 256, 1, 65534),
        ("MAX_DAMAGE", 12, 1, 255),
        ("MAX_ANIMATIONS", 8, 0, 31),
        ("MAX_PROPERTY_BINDINGS", default_bindings, 0, 254),
        ("MAX_OUTPUT_SOURCES", if host_tools { 32 } else { 4 }, 0, 32),
        ("MAX_SPARKLINES", 2, 0, 254),
        ("MAX_SPARKLINE_SAMPLES", 32, 1, 255),
        ("MAX_THEME_OVERRIDES", 13, 0, 13),
        ("MAX_PART_STATES", 6, 0, 54),
        ("MAX_PART_STYLES", 12, 0, 254),
        ("MAX_LAYOUT_EXTRAS", max_layout_extras_default, 0, 254),
        ("MAX_EFFECTS", 8, 0, 254),
        ("MAX_CUSTOM_CHILDREN", 16, 1, 250),
        ("MAX_CLIP_DEPTH", 4, 1, 250),
        ("FOCUS_HISTORY", 8, 1, 250),
        ("DRAG_THRESHOLD_PX", 6, 1, 32767),
        ("REPEAT_DELAY_MS", 400, 1, 65535),
        ("REPEAT_PERIOD_MS", 80, 1, 65535),
        ("SAMPLE_INTERVAL_MS", 16, 1, 65535),
        ("FRICTION_NUM", 235, 1, 255),
        ("FONT_SLOTS", 4, 1, 256),
        ("KERN_CACHE_SLOTS", 32, 0, 65535),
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
        match name {
            "MAX_PROPERTY_BINDINGS" => bindings = value,
            "MAX_OUTPUT_SOURCES" => sources = value,
            "MAX_ANIMATIONS" => animations = value,
            _ => {}
        }
        if name == "MAX_NODES" && value > 250 {
            println!("cargo::rustc-cfg=liuli_wide_slots");
        }
        writeln!(output, "pub const {name}: usize = {value};").unwrap();
    }
    let routes =
        env::var_os("CARGO_FEATURE_OUTPUT_ROUTING").is_some() && bindings > 0 && sources > 0;
    println!("cargo:rerun-if-env-changed=LIULI_OUTPUT_PALETTE");
    let palette = match setting("LIULI_OUTPUT_PALETTE").as_deref() {
        Ok("0") => false,
        Ok("1") | Err(_) => routes,
        _ => panic!("LIULI_OUTPUT_PALETTE must be 0 or 1"),
    };
    println!("cargo:rerun-if-env-changed=LIULI_PLANNED");
    writeln!(output, "pub const PLANNED: bool = {};", planned).unwrap();
    for name in [
        "MASKS",
        "SHADOWS",
        "ICONS",
        "TAB_INDICATOR",
        "SCROLL",
        "POINTER",
        "REPEAT",
        "METRICS",
        "DMA",
        "PATHS",
        "BITMAPS",
        "VECTORS",
    ] {
        let key = format!("LIULI_{name}");
        println!("cargo:rerun-if-env-changed={key}");
        let enabled = match setting(&key).as_deref() {
            Ok("0") => false,
            Ok("1") | Err(_) => true,
            _ => panic!("{key} must be 0 or 1"),
        };
        println!("cargo::metadata={name}={}", u8::from(enabled));
        writeln!(output, "pub const {name}: bool = {enabled};").unwrap();
    }
    println!("cargo:rerun-if-env-changed=LIULI_OUTPUT_SELECTORS");
    let selectors = match setting("LIULI_OUTPUT_SELECTORS").as_deref() {
        Ok("1") => true,
        Ok("0") => false,
        Err(_) => !planned,
        _ => panic!("LIULI_OUTPUT_SELECTORS must be 0 or 1"),
    };
    println!("cargo:rerun-if-env-changed=LIULI_OUTPUT_ANIMATION_TAIL");
    let animation_tail = match setting("LIULI_OUTPUT_ANIMATION_TAIL").as_deref() {
        Ok("1") => true,
        Ok("0") => false,
        Err(_) => !planned,
        _ => panic!("LIULI_OUTPUT_ANIMATION_TAIL must be 0 or 1"),
    };
    let mut output_kinds = 0;
    let mut palette_kinds = 0;
    let mut behavior_kinds = 0;
    let mut widget_kinds = 0;
    for name in [
        "USED_NODE_KINDS",
        "USED_CONTENT_ICON_KINDS",
        "USED_OUTPUT_KINDS",
        "USED_PALETTE_KINDS",
        "USED_BEHAVIOR_KINDS",
        "USED_WIDGET_KINDS",
        "USED_OUTPUT_SOURCES",
    ] {
        let key = format!("LIULI_{name}");
        println!("cargo:rerun-if-env-changed={key}");
        // Older plans provided a single mask for both value and palette bindings.
        let default = if name == "USED_PALETTE_KINDS" {
            output_kinds
        } else if matches!(name, "USED_BEHAVIOR_KINDS" | "USED_WIDGET_KINDS") && planned {
            0
        } else {
            u32::MAX
        };
        let mask = setting(&key).map_or(default, |raw| {
            raw.strip_prefix("0x")
                .or_else(|| raw.strip_prefix("0X"))
                .map_or_else(|| raw.parse::<u32>(), |hex| u32::from_str_radix(hex, 16))
                .unwrap_or_else(|_| panic!("{key} must be a u32"))
        });
        if name == "USED_OUTPUT_KINDS" {
            output_kinds = mask;
        } else if name == "USED_PALETTE_KINDS" {
            palette_kinds = mask;
        } else if name == "USED_BEHAVIOR_KINDS" {
            behavior_kinds = mask;
        } else if name == "USED_WIDGET_KINDS" {
            widget_kinds = mask;
        }
        writeln!(output, "pub const {name}: u32 = {mask};").unwrap();
    }
    // Public NodeKind discriminants in the plan protocol, checked in generated capacity.rs.
    const KIND_LABEL: u32 = 0;
    const KIND_BUTTON: u32 = 6;
    const KIND_TOGGLE: u32 = 7;
    const KIND_SLIDER: u32 = 8;
    const KIND_PROGRESS_BAR: u32 = 10;
    const KIND_SPARKLINE: u32 = 11;
    const KIND_CUSTOM: u32 = 12;
    const KIND_TAB: u32 = 18;
    writeln!(
        output,
        "const _: () = {{\n\
            assert!(crate::view::NodeKind::Label as u32 == {KIND_LABEL});\n\
            assert!(crate::view::NodeKind::Button as u32 == {KIND_BUTTON});\n\
            assert!(crate::view::NodeKind::Toggle as u32 == {KIND_TOGGLE});\n\
            assert!(crate::view::NodeKind::Slider as u32 == {KIND_SLIDER});\n\
            assert!(crate::view::NodeKind::ProgressBar as u32 == {KIND_PROGRESS_BAR});\n\
            assert!(crate::view::NodeKind::Sparkline as u32 == {KIND_SPARKLINE});\n\
            assert!(crate::view::NodeKind::Custom as u32 == {KIND_CUSTOM});\n\
            assert!(crate::view::NodeKind::Tab as u32 == {KIND_TAB});\n\
        }};"
    )
    .unwrap();
    println!("cargo:rerun-if-env-changed=LIULI_OUTPUT_ROUTE_MODES");
    let route_modes: u8 = setting("LIULI_OUTPUT_ROUTE_MODES").map_or(3, |v| {
        v.parse().expect("LIULI_OUTPUT_ROUTE_MODES must be 0..=3")
    });
    assert!(route_modes <= 3, "LIULI_OUTPUT_ROUTE_MODES must be 0..=3");
    let toggle = output_kinds & (1 << KIND_TOGGLE) != 0;
    let slider = output_kinds & (1 << KIND_SLIDER) != 0;
    let progress = output_kinds & (1 << KIND_PROGRESS_BAR) != 0;
    let palette = palette
        && palette_kinds & ((1 << KIND_LABEL) | (1 << KIND_BUTTON) | (1 << KIND_SLIDER)) != 0;
    let value_painter =
        routes && behavior_kinds != 0 && env::var_os("CARGO_FEATURE_WIDGET_BEHAVIORS").is_some();
    let behavior = routes && widget_kinds != 0 || value_painter;
    let text = output_kinds & ((1 << KIND_LABEL) | (1 << KIND_BUTTON) | (1 << KIND_TAB)) != 0;
    let control = progress || toggle;
    let samples = output_kinds & ((1 << KIND_SPARKLINE) | (1 << KIND_CUSTOM)) != 0;
    for (name, enabled) in [
        (
            "OUTPUT_ROUTES",
            routes && (text || slider || control || palette || behavior || samples),
        ),
        ("FIXED_ROUTES", route_modes & 1 != 0),
        ("DYNAMIC_ROUTES", route_modes & 2 != 0),
        ("OUTPUT_PALETTE", palette),
        ("OUTPUT_BEHAVIOR", behavior),
        ("OUTPUT_VALUE", value_painter),
        ("OUTPUT_WIDGET", routes && widget_kinds != 0),
        ("OUTPUT_SLIDER", bindings > 0 && slider),
        ("OUTPUT_SELECTORS", selectors && (routes || host_tools)),
        (
            "OUTPUT_ANIMATION_TAIL",
            routes && widget_kinds != 0 && animation_tail && animations != 0,
        ),
        ("OUTPUT_SAMPLES", routes && samples),
        ("OUTPUT_CONTROL", routes && control),
        (
            "OUTPUT_TOGGLE_MOTION",
            routes
                && (output_kinds | widget_kinds | behavior_kinds) & (1 << KIND_TOGGLE) != 0
                && animations != 0,
        ),
    ] {
        let cfg = format!("liuli_{}", name.to_ascii_lowercase());
        println!("cargo::rustc-check-cfg=cfg({cfg})");
        if enabled {
            println!("cargo::rustc-cfg={cfg}");
        }
        println!("cargo::metadata={name}={}", u8::from(enabled));
    }
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("capacity.rs"),
        output,
    )
    .unwrap();
}
