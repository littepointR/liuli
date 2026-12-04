fn main() {
    for key in [
        "DMA",
        "METRICS",
        "SCROLL",
        "POINTER",
        "REPEAT",
        "OUTPUT_ROUTES",
        "FIXED_ROUTES",
        "DYNAMIC_ROUTES",
        "OUTPUT_PALETTE",
        "OUTPUT_BEHAVIOR",
        "OUTPUT_WIDGET",
        "OUTPUT_VALUE",
        "OUTPUT_SLIDER",
        "OUTPUT_CONTROL",
        "OUTPUT_TOGGLE_MOTION",
        "OUTPUT_SAMPLES",
        "OUTPUT_SELECTORS",
        "OUTPUT_ANIMATION_TAIL",
    ] {
        let cfg = format!("liuli_{}", key.to_ascii_lowercase());
        println!("cargo::rustc-check-cfg=cfg({cfg})");
        if std::env::var(format!("DEP_LIULI_PROFILE_{key}")).unwrap() == "1" {
            println!("cargo::rustc-cfg={cfg}");
        }
    }
}
