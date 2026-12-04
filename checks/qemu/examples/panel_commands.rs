#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

// Reuse the same output transport as the application replay firmware.
#[allow(dead_code)]
#[path = "../src/io.rs"]
mod io;
#[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
#[path = "../src/riscv.rs"]
mod riscv;
use liuli::core::dither::DitherMode;
use liuli::prelude::{DisplaySink, Rect, Rotation};
use liuli::render::{
    ByteWindowBus, ByteWindowSink, DisplayCmdBus, EpdRefreshMode, Gc9a01, Ili9341, Ili9488,
    PanelConfig, Rm67162, Sh1106, Ssd1306, Ssd1680, St7565, St7789,
};

struct TraceBus<'a>(&'a mut io::Output);

impl TraceBus<'_> {
    fn record(&mut self, tag: u8, arg: u8, data: &[u8]) {
        self.0.write(&[tag, arg]);
        self.0
            .write(&u16::try_from(data.len()).unwrap().to_le_bytes());
        self.0.write(data);
    }
}

impl DisplayCmdBus for TraceBus<'_> {
    type Error = ();
    fn write_command(&mut self, cmd: u8, data: &[u8]) -> Result<(), ()> {
        self.record(b'C', cmd, data);
        Ok(())
    }
    fn write_pixels(&mut self, bytes: &[u8]) -> Result<(), ()> {
        self.record(b'P', 0, bytes);
        Ok(())
    }
    fn delay_ms(&mut self, ms: u32) {
        self.record(b'D', 0, &ms.to_le_bytes());
    }
}

fn patch<B: ByteWindowBus<Error = ()>>(
    driver: B,
    bounds: Rect,
    format: liuli::core::color::PixelFormat,
) {
    let mut chunk = [0; 9];
    let mut sink =
        ByteWindowSink::with_format(driver, bounds, format, DitherMode::None, &mut chunk).unwrap();
    let rect = Rect::new(bounds.w as i32 - 3, bounds.h as i32 - 2, 3, 2);
    sink.flush_rect(rect, &[0xf800, 0x07e0, 0x001f, 0xffff, 0, 0x7bef])
        .unwrap();
    sink.finish_frame().unwrap();
}

fn run() {
    let mut out = io::Output::new();
    macro_rules! panel {
        ($driver:ident, $config:expr) => {{
            let mut bus = TraceBus(&mut out);
            bus.record(b'B', 0, stringify!($driver).as_bytes());
            let mut driver = $driver::new(bus, $config);
            driver.init().unwrap();
            let bounds = driver.bounds();
            let format = driver.pixel_format();
            patch(driver, bounds, format);
        }};
    }
    panel!(
        St7789,
        PanelConfig::new(135, 240)
            .with_offset(52, 40)
            .with_rotation(Rotation::Deg90)
    );
    panel!(Ili9341, PanelConfig::new(240, 320).with_bgr(true));
    panel!(Ili9488, PanelConfig::new(320, 480));
    panel!(Gc9a01, PanelConfig::new(240, 240).with_invert(true));
    panel!(Rm67162, PanelConfig::new(240, 536));

    let old = [[0u8; 128]; 8];
    let mut next = old;
    next[7][126..].copy_from_slice(&[0xa5, 0x81]);
    macro_rules! paged {
        ($driver:ident) => {{
            let mut bus = TraceBus(&mut out);
            bus.record(b'B', 0, stringify!($driver).as_bytes());
            let mut driver = $driver::new(bus, 128, 64);
            driver.init().unwrap();
            assert_eq!(driver.flush_pages_diff(&old, &next).unwrap(), 2);
            assert_eq!(driver.flush_pages_diff(&next, &next).unwrap(), 0);
        }};
    }
    paged!(Ssd1306);
    paged!(Sh1106);
    paged!(St7565);
    let mut bus = TraceBus(&mut out);
    bus.record(b'B', 0, b"Ssd1680");
    let mut epd = Ssd1680::new(bus, 296, 128);
    epd.init().unwrap();
    for mode in [
        EpdRefreshMode::Full,
        EpdRefreshMode::Partial,
        EpdRefreshMode::Fast,
    ] {
        epd.flush_bw_rect(Rect::new(280, 126, 16, 2), &[0x80, 0x01, 0x55, 0xaa], mode)
            .unwrap();
    }
}

#[cfg(not(target_os = "none"))]
fn main() {
    run()
}

#[cfg(all(target_os = "none", target_arch = "arm"))]
#[cortex_m_rt::entry]
fn main() -> ! {
    run();
    io::exit(0)
}
