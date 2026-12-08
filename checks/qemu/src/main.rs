#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(all(target_os = "none", feature = "performance"))]
mod performance;

use bsp::accel::{self, BoardAccel};
use bsp::{dma, io, modes};
use liuli::core::trace::{self, CoreTraceOp, TraceMeta};
use liuli::prelude::*;
use liuli_qemu_bsp as bsp;

#[cfg(feature = "mono")]
use liuli_u545_panel as oled_panel;

const fn mode_size(name: &str) -> Option<Size> {
    match modes::size(name) {
        Some((w, h)) => Some(Size::new(w, h)),
        None => None,
    }
}
const fn size_or_zero(opt: Option<Size>) -> Size {
    match opt {
        Some(s) => s,
        None => Size::new(0, 0),
    }
}
const LANDSCAPE: Option<Size> = mode_size("widget");
const COMPACT: Option<Size> = mode_size("settings");
const PORTRAIT: Option<Size> = mode_size("alarms");
const LVGL_DEFAULT: Option<Size> = mode_size("lvgl");
const LVGL_SCREEN: Size = if cfg!(feature = "lvgl-square") {
    Size::new(480, 480)
} else if cfg!(feature = "lvgl-wide") {
    Size::new(1024, 600)
} else if cfg!(feature = "lvgl-landscape") {
    size_or_zero(LANDSCAPE)
} else if cfg!(feature = "lvgl-portrait") {
    size_or_zero(PORTRAIT)
} else {
    size_or_zero(LVGL_DEFAULT)
};

const fn panel_capacity() -> (usize, usize) {
    let screens = [
        #[cfg(feature = "mono")]
        (Some(oled_panel::SCREEN.size()), true),
        (LANDSCAPE, cfg!(feature = "widget")),
        (mode_size("studio"), cfg!(feature = "widget")),
        (COMPACT, cfg!(feature = "settings")),
        (mode_size("terminal"), cfg!(feature = "settings")),
        (Some(LVGL_SCREEN), cfg!(feature = "lvgl")),
        (PORTRAIT, cfg!(feature = "alarms")),
    ];
    let (mut width, mut pixels) = (0, 0);
    let mut i = 0;
    while i < screens.len() {
        let (size, enabled) = screens[i];
        if enabled && let Some(size) = size {
            if size.width > width {
                width = size.width;
            }
            let count = size.width * size.height;
            if count > pixels {
                pixels = count;
            }
        }
        i += 1;
    }
    (width as usize, pixels as usize)
}
const MAX_WIDTH: usize = panel_capacity().0;
const MAX_PIXELS: usize = panel_capacity().1;
const BAND_HEIGHT: usize = 8;
static mut STORAGE: Storage = Storage::ZERO;
static mut PIXELS: [u16; MAX_PIXELS] = [0; MAX_PIXELS];
const INPUT_CAPACITY: usize = if cfg!(feature = "small-input") {
    4096
} else {
    65536
};
static mut INPUT: [u8; INPUT_CAPACITY] = [0; INPUT_CAPACITY];

enum Panel<'a> {
    Color(Rect, &'a mut [u16]),
    #[cfg(feature = "mono")]
    Oled(oled_panel::Pages),
}

impl Panel<'_> {
    fn bytes(&self) -> &[u8] {
        match self {
            Self::Color(_, pixels) => {
                // All supported host and target processors write little-endian RGB565.
                const {
                    assert!(cfg!(target_endian = "little"));
                }
                unsafe {
                    core::slice::from_raw_parts(
                        pixels.as_ptr().cast(),
                        core::mem::size_of_val(&**pixels),
                    )
                }
            }
            #[cfg(feature = "mono")]
            Self::Oled(pages) => pages.bytes(),
        }
    }
}

impl DisplaySink for Panel<'_> {
    type Error = ();

    fn flush_rect(&mut self, rect: Rect, src: &[u16]) -> Result<(), ()> {
        match self {
            Self::Color(screen, pixels) => {
                if rect.is_empty() {
                    return Ok(());
                }
                if rect != rect.intersect(*screen) || src.len() < (rect.w * rect.h) as usize {
                    return Err(());
                }
                for (row, span) in src
                    .chunks_exact(rect.w as usize)
                    .take(rect.h as usize)
                    .enumerate()
                {
                    let pos = (rect.y as usize + row) * screen.w as usize + rect.x as usize;
                    #[cfg(all(
                        feature = "ramfb",
                        any(target_arch = "riscv32", target_arch = "riscv64")
                    ))]
                    bsp::ramfb::write_row(pos, span);
                    let dst = &mut pixels[pos..pos + span.len()];
                    if dma::ENABLED {
                        dma::copy_row(dst, span)?;
                    } else {
                        dst.copy_from_slice(span);
                    }
                }
                Ok(())
            }
            #[cfg(feature = "mono")]
            Self::Oled(pages) => oled_panel::Panel {
                pages,
                write_page: |_, _: &[u8; oled_panel::WIDTH]| Ok(()),
            }
            .flush_rect(rect, src),
        }
    }

    fn finish_frame(&mut self) -> Result<(), ()> {
        #[cfg(feature = "mono")]
        if let Self::Oled(pages) = self {
            oled_panel::Panel {
                pages,
                write_page: |_, _: &[u8; oled_panel::WIDTH]| Ok(()),
            }
            .finish_frame()?;
        }
        Ok(())
    }
}

fn dispatch<A: App>(
    engine: &mut Engine<'_, '_, A, FontSet<'static>>,
    now: InstantMs,
    op: CoreTraceOp<'_>,
) {
    let original_editor = engine.text_owner();
    // A cancellation at a deadline must revoke the capture before timers can fire.
    let cancel_before_tick = matches!(op, CoreTraceOp::Input(input) if input.is_cancel());
    if let CoreTraceOp::Input(input) = op
        && cancel_before_tick
    {
        engine.try_dispatch(input, now, false).expect("cancel");
    } else if let CoreTraceOp::Profile(profile) = op {
        engine.try_set_input_profile(profile, now).expect("profile");
    }
    engine.try_advance(now, false).expect("advance");
    if engine.view_pending() {
        engine.commit_view(now).expect("recover view");
    }
    match op {
        CoreTraceOp::Tick | CoreTraceOp::Shot(_) | CoreTraceOp::Profile(_) => {}
        CoreTraceOp::Input(_) if cancel_before_tick => {}
        CoreTraceOp::Input(input) => {
            engine.try_dispatch(input, now, false).expect("dispatch");
        }
        CoreTraceOp::FocusedPressed(value) => {
            engine
                .try_set_focused_pressed(value, now)
                .expect("focused press");
        }
        CoreTraceOp::TextHex { .. } if engine.text_owner() != original_editor => {}
        CoreTraceOp::TextHex { kind, hex } => {
            let mut bytes = [0u8; 1024];
            assert!(
                hex.len() % 2 == 0 && hex.len() / 2 <= bytes.len(),
                "invalid text payload"
            );
            let len = hex.len() / 2;
            for (dst, pair) in bytes.iter_mut().zip(hex.as_bytes().chunks_exact(2)) {
                *dst = u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16)
                    .expect("invalid hex");
            }
            let text = core::str::from_utf8(&bytes[..len]).unwrap();
            let event = match kind {
                "compose" => TextInput::Compose(text),
                "commit" => TextInput::Commit(text),
                "cancel" if len == 0 => TextInput::Cancel,
                "backspace" if len == 0 => TextInput::Backspace,
                "left" if len == 0 => TextInput::Left,
                "right" if len == 0 => TextInput::Right,
                _ => panic!("unknown text operation"),
            };
            engine.try_text(event, now).expect("text");
        }
        CoreTraceOp::Extension {
            name: "composition",
            args,
        } => {
            let mut fields = args.split_ascii_whitespace();
            let cancel_first = match fields.next() {
                Some("cancel-first") => true,
                Some("press-first") => false,
                _ => panic!("invalid composition press order"),
            };
            let id = PointerId(
                fields
                    .next()
                    .and_then(|s| s.parse::<u8>().ok())
                    .expect("invalid composition pointer id"),
            );
            let pos = Point::new(
                fields
                    .next()
                    .and_then(|s| s.parse::<i32>().ok())
                    .expect("invalid composition pointer x"),
                fields
                    .next()
                    .and_then(|s| s.parse::<i32>().ok())
                    .expect("invalid composition pointer y"),
            );
            assert!(
                fields.next().is_none(),
                "unexpected composition press argument"
            );
            if cancel_first && original_editor.is_some() && engine.text_owner() == original_editor {
                engine
                    .try_text(TextInput::Cancel, now)
                    .expect("preedit cancel");
            }
            engine
                .try_dispatch(RawInput::PointerDown { id, pos }, now, false)
                .expect("pointer");
            if !cancel_first && original_editor.is_some() && engine.text_owner() == original_editor
            {
                engine
                    .try_text(TextInput::Cancel, now)
                    .expect("preedit cancel");
            }
        }
        CoreTraceOp::Extension { name, .. } => {
            panic!("unsupported trace extension '{name}' at {} ms", now.0)
        }
        CoreTraceOp::Resize { .. } => panic!("fixed-size panel at {} ms", now.0),
    }
}

#[cfg(target_os = "none")]
fn live<A: App>(
    engine: &mut Engine<'_, '_, A, FontSet<'static>>,
    panel: &mut Panel<'_>,
    scratch: &mut [u16],
    mono: bool,
) -> ! {
    let mut output = io::Output::new();
    let mut now = InstantMs(0);
    let mut accel = BoardAccel::default();
    let mut changed = true;
    let mut line = [0u8; 2112];
    let mut previous_owner = None;
    let mut owner_version = 0u64;
    loop {
        if changed {
            output.rewind();
            output.write(b"LQL1");
            output.write(&engine.screen().w.to_le_bytes());
            output.write(&engine.screen().h.to_le_bytes());
            output.write(&[u8::from(mono)]);
            output.write(panel.bytes());
        }
        let delay = match engine.wakeup(now) {
            NextWakeup::OnEvent => u32::MAX,
            NextWakeup::Now => 16,
            NextWakeup::At(due) => due.0.saturating_sub(now.0).min(u64::from(u32::MAX - 1)) as u32,
        };
        let owner = engine.text_owner();
        if owner != previous_owner {
            owner_version = owner_version.checked_add(1).expect("editor version");
            previous_owner = owner;
        }
        let tree = engine.active_tree();
        let node = owner.and_then(|o| tree.node_by_key(o.key));
        let rect = node.map_or(Rect::new(0, 0, 0, 0), |n| n.visible_rect);
        // The inspector sees only the text published by the control (masked for passwords).
        let display = node.map_or("", |n| tree.text_str(n.props.text()));
        let fingerprint = display.bytes().fold(2166136261u32, |h, b| {
            (h ^ u32::from(b)).wrapping_mul(16777619)
        });
        io::acknowledge(format_args!(
            "FRAME {} {delay} {} {} {} {owner_version} {} {} {} {} {} {fingerprint}",
            u8::from(changed),
            A::page_id(engine.model()),
            engine.focus().focused_key().map_or(u32::MAX, |k| k.0),
            owner.map_or(u32::MAX, |o| o.key.0),
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            display.len()
        ));
        let command = io::read_line(&mut line);
        if command == "quit" {
            io::exit(0);
        }
        let (time, op) = trace::parse_trace_record(command).expect("invalid live event");
        assert!(time >= now);
        now = time;
        dispatch(engine, now, op);
        changed = engine
            .present_with_accel(panel, scratch, &mut accel)
            .expect("live frame")
            == PresentStatus::Presented;
    }
}

fn replay<A: App>(
    trace_text: &str,
    size: Size,
    model: A::Model,
    fonts: FontSet<'static>,
    mono: bool,
) {
    let mut lines = trace_text.lines();
    let header = lines.next().expect("missing trace header");
    assert!(header == trace::TRACE_HEADER || header == "liuli-live 1");
    let mut meta = TraceMeta::default();
    for line in lines.clone().map(str::trim).filter(|l| l.starts_with('#')) {
        trace::parse_meta_comment(line, &mut meta).unwrap();
    }
    assert!(meta.size.is_none_or(|s| s == size), "wrong trace size");
    let screen = Rect::new(0, 0, size.width, size.height);
    let count = (screen.w * screen.h) as usize;
    assert!(screen.w as usize <= MAX_WIDTH && count <= MAX_PIXELS);
    // A fresh process renders exactly one application. Reset initialized both regions.
    let storage = unsafe { &mut *(&raw mut STORAGE) };
    let pixels = &mut unsafe { &mut *(&raw mut PIXELS) }[..count];
    let mut panel = Panel::Color(screen, pixels);
    #[cfg(feature = "mono")]
    if mono {
        assert_eq!(screen, oled_panel::SCREEN);
        let mut pages = oled_panel::Pages::new();
        pages.invalidate();
        panel = Panel::Oled(pages);
    }
    let mut engine = Engine::<A, _>::new_in_place_with_profile(
        storage,
        model,
        fonts,
        screen,
        InstantMs(0),
        meta.profile.unwrap_or(InputProfile::HYBRID),
    )
    .expect("initial scene");
    #[cfg(not(target_os = "none"))]
    engine.set_full_rebuilds(true);
    #[cfg(all(target_os = "none", feature = "performance"))]
    engine.set_full_rebuilds(trace_text.lines().any(|line| line == "# qemu full-rebuild"));
    engine.set_band_height(BAND_HEIGHT as u32);
    let mut accel = BoardAccel::default();
    let mut vector_log = io::Output::vectors();
    let mut scratch = [0; MAX_WIDTH * BAND_HEIGHT];
    #[cfg(all(
        feature = "ramfb",
        any(target_arch = "riscv32", target_arch = "riscv64")
    ))]
    bsp::ramfb::configure(size.width, size.height);
    #[cfg(all(target_os = "none", feature = "performance"))]
    let (mut perf_log, start) = (io::Output::perf(), performance::start());
    engine
        .present_with_accel(&mut panel, &mut scratch, &mut accel)
        .expect("first frame");
    #[cfg(all(target_os = "none", feature = "performance"))]
    {
        let ticks = performance::stop(start);
        perf_log.write(&0u32.to_le_bytes());
        perf_log.write(&ticks.to_le_bytes());
    }
    #[cfg(target_os = "none")]
    if header == "liuli-live 1" {
        live(&mut engine, &mut panel, &mut scratch, mono);
    }
    let mut output = io::Output::new();
    output.write(b"LQF3");
    output.write(&screen.w.to_le_bytes());
    output.write(&screen.h.to_le_bytes());
    output.write(&[u8::from(mono)]);
    let mut last = InstantMs(0);
    let mut shots = 0;
    let mut dma_log = io::dma_log();
    for line in lines
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let (now, op) = trace::parse_trace_record(line).expect("invalid trace");
        assert!(now >= last, "clock moved backwards");
        last = now;
        #[cfg(all(target_os = "none", feature = "performance"))]
        let start = performance::start();
        dispatch(&mut engine, now, op);
        #[cfg(all(target_os = "none", feature = "performance"))]
        let dispatch_ticks = performance::stop(start);
        // Repaint the desktop reference in full; the M4 keeps only the dirty rectangles.
        #[cfg(not(target_os = "none"))]
        if matches!(op, CoreTraceOp::Shot(_)) {
            engine.commit_view(now).expect("rebuild reference");
            engine.invalidate_screen().unwrap();
        }
        #[cfg(all(target_os = "none", feature = "performance"))]
        let start = performance::start();
        engine
            .present_with_accel(&mut panel, &mut scratch, &mut accel)
            .expect("present");
        #[cfg(all(target_os = "none", feature = "performance"))]
        {
            let present_ticks = performance::stop(start);
            perf_log.write(&dispatch_ticks.to_le_bytes());
            perf_log.write(&present_ticks.to_le_bytes());
        }
        if let CoreTraceOp::Shot(name) = op {
            let name_len = u8::try_from(name.len()).expect("shot name");
            assert!(name_len > 0);
            output.write(&[name_len]);
            output.write(name.as_bytes());
            output.write(&now.0.to_le_bytes());
            let tree = engine.active_tree();
            let visible = tree.nodes.iter().enumerate().filter(|(slot, n)| {
                n.occupied
                    && !n.visible_rect.is_empty()
                    && tree.is_slot_and_ancestors_visible(*slot)
            });
            let visible_count = u16::try_from(visible.clone().count()).unwrap();
            output.write(&visible_count.to_le_bytes());
            for (_, node) in visible {
                output.write(&node.key.0.to_le_bytes());
            }
            let focus = engine.focus().focused_key();
            output.write(&[A::page_id(engine.model()), u8::from(focus.is_some())]);
            if let Some(key) = focus {
                output.write(&key.0.to_le_bytes());
            }
            output.write(&u16::try_from(tree.scroll_slots().count()).unwrap().to_le_bytes());
            for (_, node) in tree.scroll_slots() {
                output.write(&node.key.0.to_le_bytes());
                output.write(&node.scroll_y.to_le_bytes());
            }
            output.write(panel.bytes());
            if let Some(log) = dma_log.as_mut() {
                for counter in dma::take_counts() {
                    log.write(&counter.to_le_bytes());
                }
            }
            if let (Some(log), Some(blocks)) = (vector_log.as_mut(), accel::take_blocks(&mut accel))
            {
                log.write(&blocks.to_le_bytes());
            }
            shots += 1;
        }
    }
    assert!(shots > 0, "trace must contain a shot");
}

fn run() {
    let input = io::input(unsafe { &mut *(&raw mut INPUT) });
    let (demo, trace) = input.split_once('\n').expect("missing demo");
    match demo {
        #[cfg(feature = "lvgl")]
        "lvgl" => {
            use liuli_lvgl_widgets::{Model, WidgetsApp, fonts};
            let size = LVGL_SCREEN;
            replay::<WidgetsApp>(trace, size, Model::new(size), fonts(), false);
        }
        #[cfg(feature = "mono")]
        "mono" => {
            use liuli_mono_demo::{MONO_FONTS, MonoDemoApp, MonoDemoModel};
            let strip = cfg!(feature = "mono-strip");
            let size = if strip {
                Size::new(96, 16)
            } else {
                oled_panel::SCREEN.size()
            };
            replay::<MonoDemoApp>(
                trace,
                size,
                MonoDemoModel::for_size(size),
                MONO_FONTS,
                !strip,
            );
        }
        #[cfg(feature = "widget")]
        "widget" | "menu" => {
            use liuli_widget_demo::showcase::{ShowcaseApp, ShowcaseModel, showcase_fonts};
            let size = LANDSCAPE.expect("missing widget mode");
            replay::<ShowcaseApp>(
                trace,
                size,
                ShowcaseModel::for_size(size),
                showcase_fonts().unwrap(),
                false,
            );
        }
        #[cfg(feature = "widget")]
        "studio" => {
            use liuli_widget_demo::{Catalog, FONT, Model, studio_fonts};
            let size = size_or_zero(mode_size("studio").or(LANDSCAPE));
            replay::<Catalog>(
                trace,
                size,
                Model::new(size),
                studio_fonts(Lf4Font::from_bytes(FONT).unwrap()).unwrap(),
                false,
            );
        }
        #[cfg(any(feature = "shield", feature = "spi-flash"))]
        "terminal-io" => {
            use liuli_settings::{TerminalApp, TerminalModel, app_fonts};
            #[cfg(all(target_os = "none", feature = "shield"))]
            let (temperature, brightness) = bsp::shield::settings();
            #[cfg(all(target_os = "none", feature = "spi-flash"))]
            let (temperature, brightness) = bsp::flash::settings();
            #[cfg(not(target_os = "none"))]
            let (temperature, brightness) = {
                let expected = std::fs::read_to_string("sensor-reference.txt").unwrap();
                let (t, b) = expected.trim().split_once(' ').unwrap();
                (t.parse().unwrap(), b.parse().unwrap())
            };
            let mut model = TerminalModel::new(InstantMs(0));
            model.settings.temp_deci_c = temperature;
            model.settings.brightness = brightness;
            let size = size_or_zero(mode_size("terminal").or(COMPACT));
            replay::<TerminalApp>(trace, size, model, app_fonts(), false);
        }
        #[cfg(feature = "settings")]
        "terminal" => {
            use liuli_settings::{TerminalApp, TerminalModel, app_fonts};
            let size = size_or_zero(mode_size("terminal").or(COMPACT));
            replay::<TerminalApp>(
                trace,
                size,
                TerminalModel::new(InstantMs(0)),
                app_fonts(),
                false,
            );
        }
        #[cfg(feature = "settings")]
        "settings" => {
            use liuli_settings::{SettingsApp, SettingsModel, app_fonts};
            let size = COMPACT.expect("missing settings mode");
            replay::<SettingsApp>(trace, size, SettingsModel::default(), app_fonts(), false);
        }
        #[cfg(feature = "alarms")]
        "alarms" => {
            use liuli_alarms::{AlarmApp, BODY_FONT, Model};
            let size = PORTRAIT.expect("missing alarms mode");
            let fonts = FontSet::single(BODY_FONT);
            replay::<AlarmApp<{ liuli_alarms::viewport_for(size_or_zero(PORTRAIT).height as u16) }>>(
                trace,
                size,
                Model::new(size.height as u16),
                fonts,
                false,
            );
        }
        _ => panic!("firmware does not contain this demo"),
    }
    #[cfg(all(
        feature = "ramfb",
        any(target_arch = "riscv32", target_arch = "riscv64")
    ))]
    {
        io::Output::scanout_ready();
        loop {
            unsafe {
                core::arch::asm!("wfi", options(nostack));
            }
        }
    }
}

#[cfg(not(target_os = "none"))]
fn main() {
    run();
}

#[cfg(all(target_os = "none", target_arch = "arm"))]
#[cortex_m_rt::entry]
fn main() -> ! {
    let cpuid = unsafe { core::ptr::read_volatile(0xe000_ed00 as *const u32) };
    io::record_cpuid(cpuid);
    accel::enable();
    run();
    io::exit(0);
}

#[cfg(all(
    target_os = "none",
    any(target_arch = "riscv32", target_arch = "riscv64")
))]
#[unsafe(no_mangle)]
extern "C" fn liuli_qemu_main() {
    run();
}
