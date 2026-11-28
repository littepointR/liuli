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
    Button, OledDemo, SCREEN, WIDTH, fonts,
    panel::{Pages, Panel},
};
use std::{fmt::Write, fs, path::PathBuf};

fn main() {
    let dir = PathBuf::from(std::env::args_os().nth(1).expect("output directory"));
    fs::create_dir_all(&dir).unwrap();
    let mut storage = Storage::new();
    let mut ui = Engine::<OledDemo>::new_in_place_with_focus(
        &mut storage,
        Default::default(),
        fonts(),
        SCREEN,
        InstantMs(0),
        InitialFocusRing::Visible,
    )
    .unwrap();
    ui.set_band_height(8);
    let mut pages = Pages::new();
    let mut bands = [0; WIDTH * 8];
    let mut button = Button::default();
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
        if ms > 0 {
            for elapsed in (0..=ms + 50).step_by(10) {
                now += 10;
                if let Some(event) = button.sample(elapsed < ms, InstantMs(now)) {
                    ui.handle_input(event, InstantMs(now)).unwrap();
                }
                if ui.wakeup(InstantMs(now)) == NextWakeup::Now {
                    ui.tick(InstantMs(now)).unwrap();
                }
            }
        }
        assert_eq!(
            (
                ui.model().menu.depth(),
                ui.model().level,
                ui.model().inverted
            ),
            (depth, level, inverse),
            "step {i}"
        );
        let key = liuli_nucleo_u545::item_key(item);
        assert_eq!(ui.focus().focused_key(), Some(key), "focus at step {i}");
        assert!(
            !ui.active_tree()
                .node_by_key(key)
                .unwrap()
                .visible_rect
                .is_empty()
        );
        assert_eq!(
            ui.present(
                &mut Panel {
                    pages: &mut pages,
                    write_page: |_: u8, _: &[u8; WIDTH]| Ok(())
                },
                &mut bands
            )
            .unwrap(),
            PresentStatus::Presented
        );
        check_text(&pages, level, inverse);
        let name = format!("menu-{i:02}.pages");
        fs::write(dir.join(&name), pages.bytes()).unwrap();
        writeln!(manifest, "{ms} {name}").unwrap();
    }
    fs::write(dir.join("b1-replay.txt"), manifest).unwrap();
    println!(
        "{} button/menu checkpoints including per-pixel X11 title and footer comparisons",
        steps.len()
    );
}

fn check_text(pages: &Pages, level: u8, inverse: bool) {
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
                let on = pages.bytes()[y / 8 * WIDTH + x] & (1 << (y % 8)) != 0;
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
