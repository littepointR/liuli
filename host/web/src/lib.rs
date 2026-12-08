//! Browser host for an application built as a `wasm32-unknown-unknown` cdylib.
#![cfg_attr(not(any(target_arch = "wasm32", test)), no_std)]
pub use liuli;

/// The matching ES module, also supplied as `canvas.mjs` in the Cargo archive.
pub const CANVAS_MODULE: &str = include_str!("../canvas.mjs");

#[cfg(any(target_arch = "wasm32", test))]
#[doc(hidden)]
pub mod runtime;

/// Export a Canvas application. The factory receives exclusive storage and the
/// logical viewport, and returns a freshly constructed engine starting at 0 ms.
/// One WebAssembly instance serves one mount. Its model and storage are isolated.
#[macro_export]
macro_rules! export_app {
    ($factory:expr) => {
        #[cfg(target_arch = "wasm32")]
        #[unsafe(no_mangle)]
        pub extern "C" fn liuli_web_mount_v1(width: u32, height: u32) -> i32 {
            $crate::runtime::mount(width, height, $factory)
        }
    };
}

/// Physical display properties for a packed two-ink panel mirrored in Canvas.
#[cfg(feature = "mono")]
pub struct Panel {
    pub size: liuli::prelude::Size,
    pub page_ram: usize,
    pub background: u16,
    pub foreground: u16,
}
