use std::fs;
use std::path::PathBuf;

use liuli::prelude::*;
use liuli_settings::{
    PREVIEW_BAND_PIXELS, PREVIEW_SIZE, SettingsApp, SettingsModel, settings_font,
};
use liuli_sim::screen::MemoryScreen;

fn main() {
    let font = settings_font();
    let screen_rect = Rect::from_point_size(Point::zero(), PREVIEW_SIZE);
    let mut storage = Box::new(Storage::new());
    let mut scratch = [0u16; PREVIEW_BAND_PIXELS];
    let mut screen = MemoryScreen::new(PREVIEW_SIZE.width, PREVIEW_SIZE.height);

    let mut engine = Engine::<SettingsApp>::new_in_place(
        &mut storage,
        SettingsModel::new(InstantMs(0)),
        font,
        screen_rect,
        InstantMs(0),
    )
    .expect("init settings app");
    engine.set_focus_ring_visible(true);
    engine
        .present_sync(&mut screen, &mut scratch)
        .expect("present");

    let out_dir = PathBuf::from("target/liuli-demo");
    fs::create_dir_all(&out_dir).expect("create target/liuli-demo");
    let ppm_path = out_dir.join("initial.ppm");
    fs::write(&ppm_path, screen.to_ppm()).expect("write initial.ppm");
    println!(
        "Wrote {} ({}x{}, {} bands, {} px)",
        ppm_path.display(),
        screen.width(),
        screen.height(),
        engine.last_metrics().bands,
        engine.last_metrics().pixels_sent
    );
}
