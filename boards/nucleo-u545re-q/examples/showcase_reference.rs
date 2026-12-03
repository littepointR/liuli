use std::{env, fs, path::PathBuf};

use liuli::{Engine, Storage, prelude::*};
use liuli_mono_demo::{MonoDemoApp, MonoDemoModel, MonoPage, mono_fonts};
use liuli_nucleo_u545::{
    Button, HEIGHT, SCREEN, WIDTH,
    panel::{Pages, Panel},
};

fn build_engine(
    storage: &mut Storage,
) -> Engine<'_, 'static, MonoDemoApp, liuli::text::FontSet<'static>> {
    let mut engine = Engine::<MonoDemoApp, _>::new_in_place_with_profile(
        storage,
        MonoDemoModel::for_size(Size::new(WIDTH as u32, HEIGHT as u32)),
        mono_fonts().unwrap(),
        SCREEN,
        InstantMs(0),
        InputProfile::ENCODER,
    )
    .unwrap();
    engine.set_band_height(8);
    engine
}

fn noop_page(_: u8, _: &[u8; WIDTH]) -> Result<(), ()> {
    Ok(())
}

fn step_and_present(
    engine: &mut Engine<'_, 'static, MonoDemoApp, liuli::text::FontSet<'static>>,
    button: &mut Button,
    pages: &mut Pages,
    scratch: &mut [u16; WIDTH * 8],
    now: InstantMs,
    pressed: bool,
    force: bool,
    render: bool,
) -> bool {
    let prev_held = button.pressed();
    let ev = button.sample(pressed, now);
    let now_held = button.pressed();
    let changed = prev_held != now_held || ev.is_some();

    if render || changed || force {
        let _ = engine.try_advance(now, false);
        if now_held != prev_held {
            engine.set_focused_pressed(now_held, now);
        }
        if let Some(raw) = ev {
            let _ = engine.try_dispatch(raw, now, false);
        }
        let mut panel = Panel {
            pages,
            write_page: noop_page,
        };
        let _ = engine.present(&mut panel, scratch).unwrap();
        true
    } else {
        false
    }
}

fn run_b1_sequence(dest: &PathBuf) {
    let mut storage = Storage::ZERO;
    let mut engine = build_engine(&mut storage);
    let mut button = Button::default();
    let mut pages = Pages::new();
    let mut scratch = [0u16; WIDTH * 8];

    let mut now = 0u64;
    let mut next_frame = 0u64;
    step_and_present(
        &mut engine,
        &mut button,
        &mut pages,
        &mut scratch,
        InstantMs(0),
        false,
        true,
        true,
    );

    let mut manifest = String::new();
    let checkpoints: &[(u32, &str, Option<MonoPage>)] = &[
        (0, "00-boot.bin", Some(MonoPage::Ctl)),
        (120, "01-focus-out.bin", Some(MonoPage::Ctl)),
        (900, "02-activate-out.bin", Some(MonoPage::Ctl)),
        (2300, "03-back-tab.bin", Some(MonoPage::Ctl)),
        (2300, "04-page-sel.bin", Some(MonoPage::Sel)),
        (2300, "05-page-num.bin", Some(MonoPage::Num)),
        (2300, "06-page-clk.bin", Some(MonoPage::Clk)),
        (120, "clk-focus-mode.bin", Some(MonoPage::Clk)),
        (900, "clk-month.bin", Some(MonoPage::Clk)),
        (120, "clk-focus-field.bin", Some(MonoPage::Clk)),
        (120, "clk-calendar.bin", Some(MonoPage::Clk)),
        (900, "clk-edit.bin", Some(MonoPage::Clk)),
        (120, "clk-next-day.bin", Some(MonoPage::Clk)),
        (2300, "clk-edit-exit.bin", Some(MonoPage::Clk)),
        (2300, "clk-tab.bin", Some(MonoPage::Clk)),
        (2300, "07-page-txt.bin", Some(MonoPage::Txt)),
        (2300, "08-page-vis.bin", Some(MonoPage::Vis)),
        (2300, "09-page-nav.bin", Some(MonoPage::Nav)),
    ];

    for &(duration, name, expected_page) in checkpoints {
        if duration > 0 {
            let press_end = now + u64::from(duration);
            let settle_end = press_end + 700;
            while now < settle_end {
                now += 1;
                let pressed = now <= press_end;
                let due = now >= next_frame && engine.wakeup(InstantMs(now)) != NextWakeup::OnEvent;
                if step_and_present(
                    &mut engine,
                    &mut button,
                    &mut pages,
                    &mut scratch,
                    InstantMs(now),
                    pressed,
                    false,
                    due,
                ) && due
                {
                    next_frame = now + 16;
                }
            }
        } else {
            now += 100;
            step_and_present(
                &mut engine,
                &mut button,
                &mut pages,
                &mut scratch,
                InstantMs(now),
                false,
                true,
                true,
            );
        }
        assert_eq!(
            engine.wakeup(InstantMs(now)),
            NextWakeup::OnEvent,
            "unsettled at {name}"
        );
        if let Some(p) = expected_page {
            assert_eq!(engine.model().page, p, "unexpected page at {name}");
        }
        match name {
            "clk-calendar.bin" | "clk-edit.bin" | "clk-next-day.bin" | "clk-edit-exit.bin" => {
                assert_eq!(
                    engine.focus().focused_key(),
                    Some(liuli_mono_demo::KEY_CLK_CAL)
                );
                assert_eq!(
                    engine.focus().editing,
                    matches!(name, "clk-edit.bin" | "clk-next-day.bin")
                );
                let date = engine.model().cal.selected;
                assert_eq!(
                    (date.month, date.day),
                    if matches!(name, "clk-calendar.bin" | "clk-edit.bin") {
                        (11, 30)
                    } else {
                        (12, 1)
                    }
                );
            }
            _ => {}
        }
        fs::write(dest.join(name), pages.bytes()).unwrap();
        manifest.push_str(&format!("{duration} {name}\n"));
    }
    fs::write(dest.join("b1-showcase.txt"), manifest).unwrap();
}

fn run_motion_sequence(dest: &PathBuf) {
    let mut storage = Storage::ZERO;
    let mut engine = build_engine(&mut storage);
    let mut button = Button::default();
    let mut pages = Pages::new();
    let mut scratch = [0u16; WIDTH * 8];

    step_and_present(
        &mut engine,
        &mut button,
        &mut pages,
        &mut scratch,
        InstantMs(0),
        false,
        true,
        true,
    );

    // Start virtual timestamps cleanly past board post-reset startup wall time.
    let steps: &[(u64, u8, &str)] = &[
        (5000, 0, "m00-idle.bin"),
        (5015, 1, "m01-b1-debounce.bin"),
        (5050, 1, "m02-b1-squeeze-edge.bin"),
        (5090, 1, "m03-b1-squeeze-mid.bin"),
        (5170, 0, "m04-b1-rel-wait.bin"),
        (5205, 0, "m05-focus-out.bin"),
        (7500, 1, "m06-long-start.bin"),
        (7540, 1, "m07-long-squeeze-edge.bin"),
        (7580, 1, "m08-long-squeeze-mid.bin"),
        (9850, 0, "m09-long-release.bin"),
        (9885, 0, "m10-back-tab.bin"),
        (10100, 1, "m11-tab-down.bin"),
        (10140, 1, "m12-tab-squeeze-edge.bin"),
        (10280, 1, "m13-tab-squeeze-mid.bin"),
        (12450, 0, "m14-tab-release.bin"),
        (12485, 0, "m15-tab-slide-start.bin"),
        (12545, 0, "m16-tab-slide-mid.bin"),
        (12850, 0, "m17-tab-sel-settled.bin"),
    ];

    let mut manifest = String::new();
    for &(time_ms, pressed, name) in steps {
        step_and_present(
            &mut engine,
            &mut button,
            &mut pages,
            &mut scratch,
            InstantMs(time_ms),
            pressed != 0,
            false,
            true,
        );
        fs::write(dest.join(name), pages.bytes()).unwrap();
        manifest.push_str(&format!("{time_ms} {pressed} {name}\n"));
    }
    fs::write(dest.join("motion-showcase.txt"), manifest).unwrap();
}

fn main() {
    let dest = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("target/u545-showcase-reference"));
    fs::create_dir_all(&dest).unwrap();
    run_b1_sequence(&dest);
    run_motion_sequence(&dest);
    println!("generated showcase references in {}", dest.display());
}
