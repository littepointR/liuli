//! Exercise B1 through the same GPIO sample adapter as the board and export SSD1306 pages.
use embedded_graphics::{
    framebuffer::Framebuffer,
    image::GetPixel,
    mono_font::{
        MonoTextStyle,
        ascii::{FONT_6X10, FONT_8X13_BOLD},
    },
    pixelcolor::{BinaryColor, raw::LittleEndian},
    prelude::Drawable,
    text::{Baseline, Text},
};
use liuli::prelude::*;
use liuli_nucleo_u545::{
    WIDTH,
    animated::{AnimatedDemo, Frame},
};
use std::{fmt::Write, fs, path::PathBuf};

fn main() {
    let dir = PathBuf::from(std::env::args_os().nth(1).expect("output directory"));
    fs::create_dir_all(&dir).unwrap();
    let mut ui = AnimatedDemo::default();
    let mut pages = Frame::new();
    let mut now = 0;
    let mut manifest = String::new();
    // Pulse width, open branches, focused item ID, level, inverse display.
    // IDs are the application's stable IDs. Navigation and actions use only the B1 pulses.
    let steps = [
        (0, 0, 1, 25, false),
        (750, 1, 3, 25, false),
        (750, 2, 35, 25, false),
        (100, 2, 60, 25, false),
        (750, 2, 60, 50, false),
        (2100, 1, 3, 50, false),
        (2100, 0, 1, 50, false),
        (100, 0, 2, 50, false),
        (750, 1, 5, 50, false),
        (100, 1, 6, 50, false),
        (750, 1, 6, 50, true),
        (2100, 0, 2, 50, true),
    ];
    for (i, (ms, depth, item, level, inverse)) in steps.into_iter().enumerate() {
        for elapsed in (0..=ms + 1200).step_by(4) {
            now += 4;
            ui.sample(elapsed < ms, InstantMs(now));
            if now % 16 == 0 {
                ui.frame(&mut pages, InstantMs(now));
            }
        }
        assert_eq!(
            (
                ui.menu_state().depth(),
                ui.menu_state().selected(),
                ui.values.level,
                ui.values.inverted
            ),
            (depth, Some(item), level, inverse),
            "step {i}"
        );
        check_text(&pages, level, inverse);
        let name = format!("menu-{i:02}.pages");
        fs::write(dir.join(&name), pages.0.as_flattened()).unwrap();
        writeln!(manifest, "{ms} {name}").unwrap();
    }
    export_interrupted_motion(&dir);
    fs::write(dir.join("b1-replay.txt"), manifest).unwrap();
    println!(
        "{} button/menu checkpoints including per-pixel X11 title and footer comparisons",
        steps.len()
    );
}

/// Exact input and sample timestamps for the SWD virtual clock, including two taps
/// that reverse the cursor while it is moving and one partly completed page entrance.
fn export_interrupted_motion(dir: &std::path::Path) {
    let mut demo = AnimatedDemo::default();
    let mut frame = Frame::new();
    let mut manifest = String::new();
    let times = [
        (1, false),
        (10, true),
        (41, true),
        (65, true),
        (71, false),
        (102, false),
        (134, false),
        (170, true),
        (201, true),
        (209, false),
        (240, false),
        (320, false),
        (520, false),
        (1000, true),
        (1031, true),
        (1700, false),
        (1731, false),
        (1779, false),
        (1843, false),
        (2800, false),
    ];
    let mut prev = Vec::new();
    for (i, (ms, pressed)) in times.into_iter().enumerate() {
        demo.sample(pressed, InstantMs(ms));
        let drew = demo.frame(&mut frame, InstantMs(ms));
        #[cfg(not(feature = "motion"))]
        {
            assert!(
                !demo.needs_frame(),
                "static backend scheduled a clock frame"
            );
            if [6, 7, 11, 17, 18].contains(&i) {
                assert!(!drew, "idle backend drew a frame at {ms}");
            }
        }
        #[cfg(feature = "motion")]
        let _ = drew;
        let name = format!("motion-{i:02}.pages");
        let pixels = frame.0.as_flattened();
        if [6, 7, 11, 17, 18].contains(&i) {
            if cfg!(feature = "motion") {
                assert_ne!(prev, pixels, "frozen motion at {ms} ms");
            } else {
                assert_eq!(prev, pixels, "unexpected intermediate frame at {ms} ms");
            }
        }
        prev = pixels.to_vec();
        fs::write(dir.join(&name), pixels).unwrap();
        writeln!(manifest, "{ms} {} {name}", u8::from(pressed)).unwrap();
    }
    assert_eq!(
        (demo.menu_state().depth(), demo.menu_state().selected()),
        (1, Some(3))
    );
    fs::write(dir.join("motion-replay.txt"), manifest).unwrap();
}

fn check_text(pages: &Frame, level: u8, inverse: bool) {
    let mut expected = Framebuffer::<BinaryColor, _, LittleEndian, 128, 64, 1024>::new();
    let title = format!("U545 {level}%");
    for (label, x, y, font) in [
        (&title[..], 2, 0, &FONT_8X13_BOLD),
        ("Tap >  Hold OK  2s <", 2, 54, &FONT_6X10),
    ] {
        Text::with_baseline(
            label,
            Point::new(x, y),
            MonoTextStyle::new(font, BinaryColor::On),
            Baseline::Top,
        )
        .draw(&mut expected)
        .unwrap();
    }
    for (xs, ys) in [(0..2 + title.len() * 8, 0..14), (0..128, 54..64)] {
        for y in ys {
            for x in xs.clone() {
                let on = pages.0.as_flattened()[y / 8 * WIDTH + x] & (1 << (y % 8)) != 0;
                assert_eq!(
                    on,
                    inverse
                        ^ (expected.pixel(Point::new(x as i32, y as i32)) == Some(BinaryColor::On)),
                    "text ({x},{y}), level {level}"
                );
            }
        }
    }
}
