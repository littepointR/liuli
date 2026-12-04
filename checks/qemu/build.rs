fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("none") {
        return;
    }
    let link_script =
        std::env::var("DEP_QEMU_BSP_LINK_SCRIPT").expect("liuli-qemu-bsp must export link-script");
    println!("cargo:rustc-link-arg={link_script}");
}
