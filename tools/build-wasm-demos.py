#!/usr/bin/env python3
"""Compile real liuli scenes via host/web (`liuli-web`) to offline WASM for interactive docs."""
from __future__ import annotations

import base64
import os
import shutil
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT_JS = ROOT / "docs" / "assets" / "liuli-wasm.js"
SCRATCH_DEFAULT = ROOT / "target" / "wasm-demos-scratch"
WORK_DIR = Path(os.environ.get("LIULI_WASM_WORKDIR", SCRATCH_DEFAULT / "wasm-demos"))
TARGET_DIR = Path(os.environ.get("LIULI_WASM_TARGET", SCRATCH_DEFAULT / "wasm-target"))


def workspace_pkg_dirs(root: Path) -> dict[str, Path]:
    ws = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
    out: dict[str, Path] = {}
    for rel in ws.get("workspace", {}).get("members", []):
        p = (root / rel).resolve()
        manifest = p / "Cargo.toml"
        if manifest.is_file():
            pkg = tomllib.loads(manifest.read_text(encoding="utf-8")).get("package", {})
            if "name" in pkg:
                out[pkg["name"]] = p
    return out


CARGO_TOML_TMPL = """[package]
name = "liuli-wasm-demos"
version = "0.1.0"
edition = "2024"

[workspace]

[lib]
crate-type = ["cdylib"]

[dependencies]
embedded-graphics-core = {{ version = "=0.4.1", default-features = false }}
embedded-graphics = {{ version = "=0.8.2", default-features = false }}
liuli = {{ path = "{liuli}", features = ["design-system", "enhanced", "misc-fixed", "mono", "scroll-copy", "inspector"] }}
liuli-web = {{ path = "{liuli_web}" }}
liuli-widgets = {{ path = "{liuli_widgets}", features = ["design-system", "mono", "flow-motion", "flow-elevation"] }}
liuli-themes = {{ path = "{liuli_themes}", features = ["layers"] }}
liuli-menu-demo = {{ path = "{liuli_menu_demo}" }}
liuli-widget-demo = {{ path = "{liuli_widget_demo}", default-features = false, features = ["enhanced", "design-system", "part-painters"] }}

[profile.release]
opt-level = "s"
lto = true
codegen-units = 1
strip = true
"""

LIB_RS = r'''use core::num::NonZeroU16;
use std::sync::OnceLock;

use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::RgbColor;

use liuli::component::Component;
use liuli::enhanced::ShapingFont;
use liuli::enhanced::field::{FieldStyle, TextField};
use liuli::prelude::*;
use liuli::text::misc_fixed::{bold_8x13, medium_6x10};
use liuli_menu_demo::{MENU as MENU_KEY, PAGE as MENU_PAGE, Setting, Values as MenuValues, with_menu};
use liuli_themes::{ThemeVariant, fluent, ios, md1, md2, md3};
use liuli_widget_demo::showcase::{SHOWCASE_BODY_LF4, SHOWCASE_SMALL_LF4};
use liuli_widgets::*;

#[link(wasm_import_module = "liuli_doc")]
unsafe extern "C" {
    fn doc_scene() -> u32;
    fn doc_profile() -> u32;
    fn doc_has_cmd() -> i32;
    fn doc_cmd_id() -> u32;
    fn doc_cmd_arg() -> i32;
}

// ---------------------------------------------------------------------------
// Display Hardware Profiles (7 authentic liuli targets)
// ---------------------------------------------------------------------------
pub const PROF_IPS_RGB565: u32 = 0;
pub const PROF_AMOLED: u32 = 1;
pub const PROF_ROUND_GC9A01: u32 = 2;
pub const PROF_GRAY4: u32 = 3;
pub const PROF_OLED_1BPP: u32 = 4;
pub const PROF_ST7565: u32 = 5;
pub const PROF_EINK_SSD1680: u32 = 6;

const fn profile_dims(prof: u32) -> (u32, u32) {
    match prof {
        PROF_IPS_RGB565 | PROF_AMOLED => (320, 200),
        PROF_ROUND_GC9A01 => (240, 240),
        PROF_GRAY4 => (256, 144),
        PROF_OLED_1BPP | PROF_ST7565 => (128, 64),
        PROF_EINK_SSD1680 => (296, 152),
        _ => (320, 200),
    }
}

const fn is_1bpp_micro(prof: u32) -> bool {
    matches!(prof, PROF_OLED_1BPP | PROF_ST7565)
}

// Assets
static EXAMPLE_TTF: &[u8] = include_bytes!("{widget_demo_assets}/example.ttf");
static ARABIC_TTF: &[u8] = include_bytes!("{widget_demo_assets}/Arabic.ttf");
static DEVANAGARI_TTF: &[u8] = include_bytes!("{widget_demo_assets}/Devanagari.ttf");
static CASSETTE_RAW: &[u8] = include_bytes!("{widget_demo_assets}/cassette.l565");

static FONT_COLOR: OnceLock<FontSet<'static>> = OnceLock::new();
static FONT_MONO: OnceLock<FontSet<'static>> = OnceLock::new();

fn color_fonts() -> FontSet<'static> {
    *FONT_COLOR.get_or_init(|| {
        let body = Lf4Font::from_bytes(SHOWCASE_BODY_LF4).expect("showcase body");
        let small = Lf4Font::from_bytes(SHOWCASE_SMALL_LF4).expect("showcase small");
        FontSet::new(body, small)
    })
}

fn mono_fonts() -> FontSet<'static> {
    *FONT_MONO.get_or_init(|| FontSet::new(bold_8x13(), medium_6x10()))
}

// Unified Multi-Scene Demo Model rendered via official `liuli-web` Canvas host
// ---------------------------------------------------------------------------
const SCENE_HERO_U545: u32 = 0;
const SCENE_BUTTON: u32 = 1;
const SCENE_SWITCH_CHECK: u32 = 2;
const SCENE_SLIDER: u32 = 3;
const SCENE_ARC_KNOB: u32 = 4;
const SCENE_DROPDOWN_ROLLER: u32 = 5;
const SCENE_SPINBOX: u32 = 6;
const SCENE_SEGMENTED: u32 = 7;
const SCENE_DATETIME: u32 = 8;
const SCENE_CALENDAR: u32 = 9;
const SCENE_TEXTBOX_IME: u32 = 10;
const SCENE_RICHTEXT: u32 = 11;
const SCENE_GAUGE: u32 = 12;
const SCENE_CHART: u32 = 13;
const SCENE_WAVEFORM: u32 = 14;
const SCENE_TABLE_LIST: u32 = 15;
const SCENE_TABS_NAV: u32 = 16;
const SCENE_MENU: u32 = 17;
const SCENE_HMI: u32 = 18;
const SCENE_OVERLAYS: u32 = 19;
const SCENE_QRCODE: u32 = 20;
const SCENE_TRANSACTIONS: u32 = 21;
const SCENE_LAYOUT: u32 = 22;
const SCENE_SCROLLING: u32 = 23;
const SCENE_INDEV_FOCUS: u32 = 24;
const SCENE_THEMES: u32 = 25;
const SCENE_MONO_XRAY: u32 = 26;
const SCENE_ANIMATIONS: u32 = 27;
const SCENE_FONTS_I18N: u32 = 28;
const SCENE_IMAGES_LAYERS: u32 = 29;
const SCENE_DMA_BANDS: u32 = 30;

struct DocModel {
    scene: u32,
    profile: u32,
    w: u32,
    h: u32,
    now: InstantMs,
    dark: bool,
    disabled_btn: bool,
    btn_variant_idx: u8,
    btn_hits: u16,
    toggle_a: bool,
    toggle_b: bool,
    chk_a: bool,
    radio_idx: u8,
    slider_val: i16,
    tick_slider: i16,
    range: RangeSliderState,
    kelvin: i16,
    knob_gain: i16,
    knob_mix: i16,
    dropdown: DropdownState,
    roller: RollerState,
    spin: SpinBoxState,
    pin: PinInputState<4>,
    ipv4: Ipv4InputState,
    hex: HexInputState,
    date: DatePickerState,
    time: TimePickerState,
    dur: DurationPickerState,
    repeat: WeekdayRepeatState,
    cal: CalendarState,
    ime_ed: FixedTextEditor<64>,
    ime: ImeState,
    rich_narrow: bool,
    rich_clicks: u16,
    gauge_val: i16,
    chart_mode: u8,
    chart_cursor: usize,
    wave: WaveformBuffer<24>,
    wave_phase: i32,
    wave_running: bool,
    table_sel: Option<usize>,
    vlist_offset: i32,
    vlist_mode: bool,
    tabs_idx: u8,
    nav: Navigator<u8, 4>,
    menu: MenuState<3>,
    menu_level: u8,
    menu_inverse: bool,
    form_toggle: bool,
    accordion_open: bool,
    tree_expanded: bool,
    wizard_step: u8,
    overlay_mode: u8, // 0=none, 1=confirm, 2=sheet, 3=drawer
    sheet: BottomSheet<3>,
    drawer: NavigationDrawer,
    toast_until: Option<InstantMs>,
    qr_payload_idx: u8,
    qr_ecc: QrEcc,
    qr: QrCode,
    tx_val: i16,
    tx_rollback_err: u32,
    scroll_y: i32,
    scroll_pull: PullToRefresh,
    scroll_glow: OverscrollGlow,
    indev_val: i16,
    indev_chk: bool,
    theme_preset_idx: u8, // 0=Liuli,1=MD1,2=MD2,3=MD3,4=iOS,5=Fluent
    anim_kind_idx: usize,
    anim_page_num: u8,
    trans: PageTransition,
    font_script: u8, // 0=LF4 CJK+EN, 1=Arabic RTL, 2=Devanagari
    field: Option<TextField<'static>>,
    tilt_deg: u8,
    glass_alpha: u8,
    glass_on: bool,
    stamp_hits: u16,
    dma_highlight_band: i32,
}

impl DocModel {
    fn new(scene: u32, profile: u32) -> Self {
        let (w, h) = profile_dims(profile);
        let mut wave = WaveformBuffer::new();
        for i in 0..24i16 {
            wave.push(((i * 17) % 90) - 45);
        }
        let qr = QrCode::encode_bytes(b"https://liuli.dev/v1", QrEcc::Medium).unwrap();
        let dark = !matches!(profile, PROF_ST7565 | PROF_EINK_SSD1680);
        let ime = ImeState::new(InputMode::ZhPinyin);
        let mut m = Self {
            scene,
            profile,
            w,
            h,
            now: InstantMs(0),
            dark,
            disabled_btn: false,
            btn_variant_idx: 0,
            btn_hits: 0,
            toggle_a: true,
            toggle_b: false,
            chk_a: true,
            radio_idx: 1,
            slider_val: 62,
            tick_slider: 50,
            range: RangeSliderState::new(20, 75, 0, 100, 5),
            kelvin: 4400,
            knob_gain: 68,
            knob_mix: 35,
            dropdown: DropdownState::new(1),
            roller: RollerState::new(2, true),
            spin: SpinBoxState::new(2450, 0, 3600, 10).with_decimals(2).with_digit_cursor(1),
            pin: {
                let mut p = PinInputState::new(false);
                let _ = p.push_digit(4);
                let _ = p.push_digit(2);
                p
            },
            ipv4: Ipv4InputState::new([192, 168, 1, 10]),
            hex: HexInputState::new(0x1A2F, 4),
            date: DatePickerState::new(CalendarDate::new(2026, 11, 30)),
            time: TimePickerState::new(TimeOfDay::new(14, 30, 0), false, false),
            dur: DurationPickerState::new(900, 36000),
            repeat: WeekdayRepeatState::new(WeekdayRepeat::WEEKDAYS),
            cal: CalendarState::new(CalendarDate::new(2026, 11, 15))
                .with_bounds(Some(CalendarDate::new(2026, 11, 5)), Some(CalendarDate::new(2026, 11, 28))),
            ime_ed: FixedTextEditor::from_text("liuli"),
            ime,
            rich_narrow: false,
            rich_clicks: 0,
            gauge_val: 72,
            chart_mode: 0,
            chart_cursor: 4,
            wave,
            wave_phase: 0,
            wave_running: true,
            table_sel: Some(1),
            vlist_offset: 0,
            vlist_mode: scene == SCENE_TABLE_LIST,
            tabs_idx: 0,
            nav: Navigator::new(0),
            menu: MenuState::default(),
            menu_level: 25,
            menu_inverse: false,
            form_toggle: true,
            accordion_open: true,
            tree_expanded: true,
            wizard_step: 1,
            overlay_mode: 0,
            sheet: BottomSheet::new([0, 78, 128], OverlayPolicy::LightDismiss),
            drawer: NavigationDrawer::new(148, 480),
            toast_until: None,
            qr_payload_idx: 0,
            qr_ecc: QrEcc::Medium,
            qr,
            tx_val: 50,
            tx_rollback_err: 0,
            scroll_y: 0,
            scroll_pull: PullToRefresh::new(36, 68),
            scroll_glow: OverscrollGlow::new(),
            indev_val: 45,
            indev_chk: true,
            theme_preset_idx: 0,
            anim_kind_idx: 0,
            anim_page_num: 1,
            trans: PageTransition::new(),
            font_script: 0,
            field: None,
            tilt_deg: 28,
            glass_alpha: 10,
            glass_on: true,
            stamp_hits: 0,
            dma_highlight_band: -1,
        };
        if scene == SCENE_FONTS_I18N && !is_1bpp_micro(profile) {
            m.rebuild_field(0);
        }
        m
    }

    fn is_mono_1bpp(&self) -> bool {
        is_1bpp_micro(self.profile)
    }

    fn is_micro(&self) -> bool {
        is_1bpp_micro(self.profile)
    }

    fn is_round(&self) -> bool {
        self.profile == PROF_ROUND_GC9A01
    }

    fn txt(&self, ascii: &'static str, zh: &'static str) -> &'static str {
        if self.is_mono_1bpp() { ascii } else { zh }
    }

    fn active_theme(&self) -> Theme {
        match self.profile {
            PROF_OLED_1BPP => Theme::MONO_DARK,
            PROF_ST7565 | PROF_EINK_SSD1680 => Theme::MONO_LIGHT,
            PROF_GRAY4 => {
                let t = if self.dark { Theme::DARK } else { Theme::LIGHT };
                let mut c = t.colors;
                c.accent = rgb8(220, 220, 220);
                c.focus = rgb8(255, 255, 255);
                c.on_accent = rgb8(18, 18, 18);
                c.color_mode = ColorMode::Grayscale;
                t.with_colors(c)
            }
            PROF_AMOLED => {
                let mut t = Theme::DARK;
                t.colors.background = Rgb565::BLACK;
                t.background = Rgb565::BLACK;
                t
            }
            _ => {
                if self.scene == SCENE_THEMES {
                    let v = if self.dark { ThemeVariant::Dark } else { ThemeVariant::Light };
                    match self.theme_preset_idx {
                        1 => md1::theme(v, FontId::Body16),
                        2 => md2::theme(v, FontId::Body16),
                        3 => md3::theme(md3::SEED_PRESETS[0].1, v, FontId::Body16),
                        4 => ios::theme(v, FontId::Body16),
                        5 => fluent::theme(v, FontId::Body16),
                        _ => if self.dark { Theme::DARK } else { Theme::LIGHT },
                    }
                } else if self.dark {
                    Theme::DARK
                } else {
                    Theme::LIGHT
                }
            }
        }
    }

    fn rebuild_field(&mut self, script: u8) {
        self.font_script = script;
        let text = match script {
            1 => "مرحبا / liuli",
            2 => "नमस्ते / liuli",
            _ => "琉璃演示 / liuli",
        };
        let t = self.active_theme();
        let faces = [EXAMPLE_TTF, ARABIC_TTF, DEVANAGARI_TTF]
            .into_iter()
            .filter_map(|b| ShapingFont::from_bytes(b, 0))
            .collect();
        let fw = if self.is_round() { self.w.saturating_sub(76) } else { self.w.saturating_sub(24) } as u16;
        self.field = TextField::new(
            text.into(),
            faces,
            FieldStyle {
                width: fw,
                height: if self.is_micro() { 26 } else { 42 },
                px: if self.is_micro() { 14 } else { 18 },
                foreground: t.text,
                background: t.surface,
            },
            256,
        )
        .ok();
    }
}

const ANIM_KINDS: [TransitionKind; 6] = [
    TransitionKind::SlideLeft,
    TransitionKind::SlideUp,
    TransitionKind::ZoomIn,
    TransitionKind::Pop,
    TransitionKind::Bounce,
    TransitionKind::Flip,
];

static CASSETTE_STATIC: OnceLock<Bitmap> = OnceLock::new();

fn cassette_bmp() -> &'static Bitmap {
    CASSETTE_STATIC.get_or_init(|| Bitmap::from_asset(CASSETTE_RAW).expect("valid cassette l565"))
}

fn qr_payload(idx: u8) -> &'static [u8] {
    match idx % 3 {
        0 => b"https://liuli.dev/v1",
        1 => b"WIFI:S:Liuli;P:100;;",
        _ => b"SN:H743-0912-OK",
    }
}

enum DocMsg {
    Action(UiAction),
    Pointer(Key, PointerEvent),
    Scroll(Key, i32),
}

struct DocApp;

impl App for DocApp {
    type Model = DocModel;
    type Msg = DocMsg;

    const ADAPTIVE_LAYOUT: bool = true;
    const NESTED_SCROLL: bool = true;

    fn resolve_layout(m: &mut Self::Model, cx: &mut LayoutContext<'_>) -> bool {
        if matches!(m.scene, SCENE_MENU | SCENE_HERO_U545 | SCENE_MONO_XRAY) {
            let mut t = m.active_theme();
            if m.menu_inverse {
                t = if is_1bpp_micro(m.profile) { Theme::MONO_LIGHT } else { Theme::LIGHT };
            }
            return with_menu(false, m.menu_level, m.menu_inverse, |menu| {
                menu.resolve_layout(&mut m.menu, t, cx)
            });
        }
        false
    }

    fn layout_committed(m: &mut Self::Model) {
        m.menu.layout_committed();
    }

    fn accepts_text(m: &Self::Model, key: Key) -> bool {
        m.scene == SCENE_TEXTBOX_IME && key == Key(101)
    }

    fn update_text(
        m: &mut Self::Model,
        key: Key,
        input: TextInput<'_>,
        now: InstantMs,
    ) -> Option<Change> {
        if m.scene == SCENE_TEXTBOX_IME && key == Key(101) && m.ime_ed.apply(input) {
            m.now = now;
            return Some(Change::View);
        }
        None
    }

    fn next_deadline(m: &Self::Model, _now: InstantMs) -> Option<InstantMs> {
        let mut next: Option<InstantMs> = m.toast_until;
        if matches!(m.scene, SCENE_GAUGE | SCENE_WAVEFORM) && (m.scene != SCENE_WAVEFORM || m.wave_running) {
            let tick = m.now.saturating_add(48);
            next = Some(next.map_or(tick, |n| n.min(tick)));
        }
        next
    }

    fn animations(m: &mut Self::Model, f: &mut dyn FnMut(Key, &mut dyn Animation)) {
        if m.scene == SCENE_OVERLAYS {
            f(Key(940), &mut m.sheet);
            f(Key(950), &mut m.drawer);
        }
        if m.scene == SCENE_ANIMATIONS {
            f(Key(700), &mut m.trans);
        }
        if m.scene == SCENE_SCROLLING {
            f(Key(500), &mut m.scroll_pull);
            f(Key(500), &mut m.scroll_glow);
        }
    }

    fn on_timer(m: &mut Self::Model, now: InstantMs) -> Change {
        m.now = now;
        let mut changed = false;
        while unsafe { doc_has_cmd() } != 0 {
            let cmd = unsafe { doc_cmd_id() };
            let arg = unsafe { doc_cmd_arg() };
            changed = true;
            match m.scene {
                SCENE_BUTTON => if cmd == 1 { m.btn_variant_idx = (arg.clamp(0, 5)) as u8; } else if cmd == 2 { m.disabled_btn = arg != 0; }
                SCENE_THEMES => if cmd == 1 { m.theme_preset_idx = arg.clamp(0, 5) as u8; } else if cmd == 2 { m.dark = arg != 0; }
                SCENE_ANIMATIONS => if cmd == 1 { m.anim_kind_idx = arg.clamp(0, 5) as usize; } else if cmd == 2 { m.anim_page_num = (m.anim_page_num % 3) + 1; m.trans.start(ANIM_KINDS[m.anim_kind_idx], now, 420); }
                SCENE_IMAGES_LAYERS => if cmd == 1 { m.tilt_deg = arg.clamp(0, 75) as u8; } else if cmd == 2 { m.glass_on = arg != 0; }
                SCENE_FONTS_I18N => if cmd == 1 { m.rebuild_field(arg.clamp(0, 2) as u8); }
                SCENE_TRANSACTIONS => if cmd == 1 { m.tx_rollback_err += 1; } else if cmd == 2 { m.tx_val = (m.tx_val + arg as i16).clamp(0, 100); }
                SCENE_SLIDER => if cmd == 1 { m.slider_val = arg.clamp(0, 100) as i16; } else if cmd == 2 { m.kelvin = arg.clamp(2700, 6500) as i16; }
                SCENE_ARC_KNOB => if cmd == 1 { m.knob_gain = arg.clamp(0, 100) as i16; } else if cmd == 2 { m.knob_mix = arg.clamp(0, 100) as i16; }
                SCENE_SPINBOX => if cmd == 1 { m.spin.step_by(arg); } else if cmd == 2 { m.spin.cycle_digit_cursor(3); }
                SCENE_CHART => if cmd == 1 { m.chart_mode = arg.clamp(0, 2) as u8; } else if cmd == 2 { m.chart_cursor = arg.clamp(0, 7) as usize; }
                SCENE_WAVEFORM => if cmd == 1 { m.wave_running = arg != 0; }
                SCENE_QRCODE => if cmd == 1 { m.qr_payload_idx = arg.clamp(0, 2) as u8; if let Some(q) = QrCode::encode_bytes(qr_payload(m.qr_payload_idx), m.qr_ecc) { m.qr = q; } }
                    else if cmd == 2 { m.qr_ecc = if arg != 0 { QrEcc::Medium } else { QrEcc::Low }; if let Some(q) = QrCode::encode_bytes(qr_payload(m.qr_payload_idx), m.qr_ecc) { m.qr = q; } }
                SCENE_OVERLAYS => {
                    m.overlay_mode = arg.clamp(0, 3) as u8;
                    if m.overlay_mode == 2 { m.sheet.open_detent(1, now); } else { m.sheet.close(now); }
                    if m.overlay_mode == 3 { m.drawer.set_open(true, now); } else { m.drawer.set_open(false, now); }
                }
                SCENE_TABLE_LIST => if cmd == 1 { m.vlist_mode = arg != 0; } else if cmd == 2 { m.vlist_offset = arg.max(0); }
                SCENE_DMA_BANDS => if cmd == 1 { m.dma_highlight_band = arg; }
                SCENE_MENU | SCENE_HERO_U545 | SCENE_MONO_XRAY => {
                    if cmd == 1 { m.menu_inverse = arg != 0; }
                    else if cmd == 2 { m.menu_level = [25u8, 50, 75, 100][arg.clamp(0, 3) as usize]; }
                }
                _ => {}
            }
        }
        if let Some(until) = m.toast_until
            && now >= until
        {
            m.toast_until = None;
            changed = true;
        }
        if m.scene == SCENE_WAVEFORM && m.wave_running {
            m.wave_phase = (m.wave_phase + 1) % 16;
            let amp = match m.wave_phase {
                0..=3 => 25 + m.wave_phase * 20,
                4..=7 => 85 - (m.wave_phase - 4) * 35,
                8..=11 => -30 - (m.wave_phase - 8) * 18,
                _ => -80 + (m.wave_phase - 12) * 24,
            } as i16;
            m.wave.push(amp);
            changed = true;
        } else if m.scene == SCENE_GAUGE {
            m.gauge_val = ((m.gauge_val + 3) % 101).max(8);
            changed = true;
        }
        if changed { Change::View } else { Change::Unchanged }
    }

    fn on_scroll(_m: &Self::Model, key: Key, offset: i32) -> Option<Self::Msg> {
        Some(DocMsg::Scroll(key, offset))
    }

    fn on_overscroll(
        m: &mut Self::Model,
        key: Key,
        unconsumed_delta: i32,
        at_end: bool,
        phase: ScrollPhase,
        now: InstantMs,
    ) -> Change {
        if m.scene == SCENE_SCROLLING && key == Key(500) {
            let (_, cp) = m.scroll_pull.on_overscroll(unconsumed_delta, at_end, phase, now);
            let cg = m.scroll_glow.on_overscroll(unconsumed_delta, at_end, phase, now);
            if matches!(cp, Change::View) || matches!(cg, Change::View) {
                return Change::View;
            }
        }
        Change::Unchanged
    }

    fn on_pointer(m: &Self::Model, key: Key, ev: PointerEvent) -> Option<Self::Msg> {
        let k = key.0;
        let wants = match m.scene {
            SCENE_BUTTON => k == 109,
            SCENE_ARC_KNOB => k == 110 || k == 111,
            SCENE_SPINBOX => k == 100,
            SCENE_SEGMENTED => matches!(k, 101 | 102),
            SCENE_DATETIME => matches!(k, 101 | 102 | 104),
            SCENE_CALENDAR => k == 100,
            SCENE_TEXTBOX_IME => matches!(k, 101 | 102),
            SCENE_RICHTEXT => k == 101,
            SCENE_CHART => k == 101 && matches!(ev.phase, PointerPhase::Down | PointerPhase::Move),
            SCENE_OVERLAYS => m.overlay_mode == 2 && k == 942,
            _ => false,
        };
        wants.then_some(DocMsg::Pointer(key, ev))
    }

    fn on_action(_: &Self::Model, ev: UiAction) -> Option<Self::Msg> {
        Some(DocMsg::Action(ev))
    }

    fn update(m: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
        m.now = now;
        match msg {
            DocMsg::Scroll(key, offset) => {
                if m.scene == SCENE_TABLE_LIST && key == Key(720) {
                    m.vlist_offset = offset;
                    return Change::View;
                }
                if m.scene == SCENE_SCROLLING && key == Key(500) {
                    m.scroll_y = offset;
                    return Change::View;
                }
                if matches!(m.scene, SCENE_MENU | SCENE_HERO_U545 | SCENE_MONO_XRAY) && key.0 >= MENU_KEY.0 {
                    return with_menu(false, m.menu_level, m.menu_inverse, |menu| {
                        menu.scroll(&mut m.menu, key, offset)
                    });
                }
                Change::Unchanged
            }
            DocMsg::Pointer(key, ev) => match m.scene {
                SCENE_ARC_KNOB => {
                    if matches!(ev.phase, PointerPhase::Down | PointerPhase::Move) {
                        let v = arc_knob_from_pointer(ev, 0, 100, 1);
                        if key == Key(110) {
                            m.knob_gain = v;
                        } else {
                            m.knob_mix = v;
                        }
                        Change::View
                    } else {
                        Change::Unchanged
                    }
                }
                SCENE_SPINBOX => {
                    if m.spin.on_pointer(ev.size, ev, !m.is_micro()) { Change::View } else { Change::Unchanged }
                }
                SCENE_SEGMENTED => {
                    let ch = match key.0 {
                        101 => m.pin.on_pointer(ev.size, ev),
                        _ => m.ipv4.on_pointer(ev.size, ev),
                    };
                    if ch { Change::View } else { Change::Unchanged }
                }
                SCENE_DATETIME => {
                    let ch = match key.0 {
                        101 => m.date.on_pointer(ev.size, ev),
                        102 => m.time.on_pointer(ev.size, ev),
                        _ => m.repeat.on_pointer(ev.size, ev),
                    };
                    if ch { Change::View } else { Change::Unchanged }
                }
                SCENE_CALENDAR => {
                    if m.cal.on_pointer(ev.size, ev) { Change::View } else { Change::Unchanged }
                }
                SCENE_TEXTBOX_IME => {
                    if key == Key(102) {
                        let ime_ev = soft_keyboard_on_pointer(&mut m.ime, &DEFAULT_PINYIN_DICT, ev);
                        let _ = m.ime_ed.apply_ime(ime_ev);
                        return Change::View;
                    } else if ev.phase == PointerPhase::Down {
                        let font = if m.is_micro() { medium_6x10() } else { color_fonts().get(FontId::Body16).clone() };
                        if m.ime_ed.set_cursor_from_x(ev.local.x - 6, 0, Some(&font)) {
                            return Change::View;
                        }
                    }
                    Change::Unchanged
                }
                SCENE_RICHTEXT if ev.phase == PointerPhase::Up => {
                    m.rich_clicks += 1;
                    m.rich_narrow = !m.rich_narrow;
                    Change::View
                }
                SCENE_CHART => {
                    m.chart_cursor = chart_index_from_x(Rect::new(0, 0, ev.size.width, ev.size.height), 8, ev.local.x).unwrap_or(0);
                    Change::View
                }
                SCENE_OVERLAYS if key == Key(942) => m.sheet.handle_pointer(ev, now),
                _ => Change::Unchanged,
            },
            DocMsg::Action(ev) => match m.scene {
                SCENE_BUTTON => {
                    if ev.kind == ActionKind::Activate {
                        m.btn_hits += 1;
                        if (101..=106).contains(&ev.key.0) {
                            m.btn_variant_idx = (ev.key.0 - 101) as u8;
                        } else if ev.key == Key(107) {
                            m.disabled_btn = !m.disabled_btn;
                        }
                        return Change::View;
                    }
                    Change::Unchanged
                }
                SCENE_SWITCH_CHECK => {
                    match ev.key.0 {
                        101 if matches!(ev.kind, ActionKind::Toggle | ActionKind::Activate) => m.toggle_a = !m.toggle_a,
                        102 if matches!(ev.kind, ActionKind::Toggle | ActionKind::Activate) => m.toggle_b = !m.toggle_b,
                        103 if matches!(ev.kind, ActionKind::Toggle | ActionKind::Activate) => m.chk_a = !m.chk_a,
                        104..=106 if ev.kind == ActionKind::Activate => m.radio_idx = (ev.key.0 - 104) as u8,
                        _ => return Change::Unchanged,
                    }
                    Change::View
                }
                SCENE_SLIDER => {
                    match (ev.key.0, ev.kind) {
                        (101, ActionKind::SetValue(v)) => m.slider_val = v,
                        (101, ActionKind::Adjust(d)) => m.slider_val = (m.slider_val + d * 5).clamp(0, 100),
                        (102, ActionKind::SetValue(v)) => m.tick_slider = v,
                        (102, ActionKind::Adjust(d)) => m.tick_slider = (m.tick_slider + d * 10).clamp(0, 100),
                        (103, _) => { if !m.range.on_action(ev) { return Change::Unchanged; } }
                        (104, ActionKind::SetValue(v)) => m.kelvin = v,
                        (104, ActionKind::Adjust(d)) => m.kelvin = (m.kelvin + d * 200).clamp(2700, 6500),
                        _ => return Change::Unchanged,
                    }
                    Change::View
                }
                SCENE_ARC_KNOB => {
                    let delta = match ev.kind {
                        ActionKind::Adjust(d) => d * 4,
                        ActionKind::Activate => 10,
                        _ => return Change::Unchanged,
                    };
                    if ev.key == Key(111) {
                        m.knob_mix = (m.knob_mix + delta).rem_euclid(101);
                    } else {
                        m.knob_gain = (m.knob_gain + delta).rem_euclid(101);
                    }
                    Change::View
                }
                SCENE_DROPDOWN_ROLLER => {
                    if m.dropdown.handle_action(ev.key, Key(102), 110, 4) {
                        return Change::View;
                    }
                    if ev.key == Key(120) && m.roller.handle_action(ev.kind, 6) {
                        return Change::View;
                    }
                    if ev.key == Key(102) && let ActionKind::Adjust(d) = ev.kind {
                        m.dropdown.selected = (m.dropdown.selected as isize + d as isize).rem_euclid(4) as usize;
                        return Change::View;
                    }
                    Change::Unchanged
                }
                SCENE_SPINBOX => {
                    if m.spin.on_action(ev) { Change::View } else { Change::Unchanged }
                }
                SCENE_SEGMENTED => {
                    let ch = match ev.key.0 {
                        101 => m.pin.on_action(ev),
                        102 => m.ipv4.on_action(ev),
                        103 => m.hex.on_action(ev),
                        _ => false,
                    };
                    if ch { Change::View } else { Change::Unchanged }
                }
                SCENE_DATETIME => {
                    let ch = match ev.key.0 {
                        101 => m.date.on_action(ev),
                        102 => m.time.on_action(ev),
                        103 => m.dur.on_action(ev),
                        104 => m.repeat.on_action(ev),
                        _ => false,
                    };
                    if ch { Change::View } else { Change::Unchanged }
                }
                SCENE_CALENDAR => {
                    if m.cal.on_action(ev) { Change::View } else { Change::Unchanged }
                }
                SCENE_TEXTBOX_IME => {
                    if let ActionKind::Activate = ev.kind {
                        if ev.key == Key(103) {
                            let next = match m.ime.mode() {
                                InputMode::EnLower => InputMode::ZhPinyin,
                                InputMode::ZhPinyin => InputMode::ZhT9,
                                InputMode::ZhT9 => InputMode::Numeric,
                                _ => InputMode::EnLower,
                            };
                            m.ime.set_mode(next);
                            return Change::View;
                        } else if ev.key == Key(104) {
                            m.ime_ed.clear();
                            return Change::View;
                        }
                    }
                    Change::Unchanged
                }
                SCENE_CHART if ev.kind == ActionKind::Activate => {
                    m.chart_mode = (m.chart_mode + 1) % 3;
                    Change::View
                }
                SCENE_WAVEFORM if ev.kind == ActionKind::Activate => {
                    m.wave_running = !m.wave_running;
                    Change::View
                }
                SCENE_TABLE_LIST => {
                    if ev.kind == ActionKind::Activate {
                        if ev.key == Key(101) {
                            m.vlist_mode = !m.vlist_mode;
                            return Change::View;
                        }
                        if ev.key.0 >= 300 {
                            let ri = ((ev.key.0 - 300) / 16) as usize;
                            m.table_sel = Some(ri);
                            return Change::View;
                        }
                    }
                    Change::Unchanged
                }
                SCENE_TABS_NAV => {
                    if ev.kind == ActionKind::Activate {
                        match ev.key.0 {
                            110..=112 => { m.tabs_idx = (ev.key.0 - 110) as u8; return Change::View; }
                            120 => { let _ = m.nav.push(1); return Change::View; }
                            121 => { let _ = m.nav.pop(); return Change::View; }
                            _ => {}
                        }
                    } else if ev.kind == ActionKind::Dismiss && m.nav.pop().is_some() {
                        return Change::View;
                    }
                    Change::Unchanged
                }
                SCENE_MENU | SCENE_HERO_U545 | SCENE_MONO_XRAY => {
                    let t = m.active_theme();
                    match with_menu(false, m.menu_level, m.menu_inverse, |menu| {
                        menu.handle(&mut m.menu, ev, t, now)
                    }) {
                        MenuOutcome::Action(Setting::Level(v)) => { m.menu_level = v; Change::View }
                        MenuOutcome::Action(Setting::Invert(inv)) => { m.menu_inverse = inv; Change::View }
                        MenuOutcome::Navigated => Change::View,
                        _ => Change::Unchanged,
                    }
                }
                SCENE_HMI => {
                    if ev.kind == ActionKind::Activate {
                        match ev.key.0 {
                            200 => m.accordion_open = !m.accordion_open,
                            210 => m.tree_expanded = !m.tree_expanded,
                            220 => m.wizard_step = (m.wizard_step + 1) % 3,
                            250 => m.form_toggle = !m.form_toggle,
                            _ => return Change::Unchanged,
                        }
                        return Change::View;
                    } else if ev.kind == ActionKind::Toggle && ev.key == Key(250) {
                        m.form_toggle = !m.form_toggle;
                        return Change::View;
                    }
                    Change::Unchanged
                }
                SCENE_OVERLAYS => {
                    if m.overlay_mode == 2 {
                        let ch = m.sheet.handle_action(Key(940), Key(942), ev, now);
                        if matches!(ch, Change::View) {
                            if !m.sheet.open { m.overlay_mode = 0; }
                            return Change::View;
                        }
                    }
                    if ev.kind == ActionKind::Dismiss {
                        m.overlay_mode = 0;
                        m.sheet.close(now);
                        m.drawer.set_open(false, now);
                        return Change::View;
                    }
                    if ev.kind == ActionKind::Activate {
                        match ev.key.0 {
                            101 => { m.overlay_mode = 1; }
                            102 => { m.overlay_mode = 2; m.sheet.open_detent(1, now); }
                            103 => { m.overlay_mode = 3; m.drawer.set_open(true, now); }
                            104 => { m.toast_until = Some(now.saturating_add(1600)); }
                            931 | 932 | 955 | 956 => { m.overlay_mode = 0; m.drawer.set_open(false, now); m.toast_until = Some(now.saturating_add(1200)); }
                            _ => return Change::Unchanged,
                        }
                        return Change::View;
                    }
                    Change::Unchanged
                }
                SCENE_QRCODE if ev.kind == ActionKind::Activate => {
                    match ev.key.0 {
                        101 => m.qr_payload_idx = (m.qr_payload_idx + 1) % 3,
                        102 => m.qr_ecc = match m.qr_ecc { QrEcc::Low => QrEcc::Medium, QrEcc::Medium => QrEcc::Low },
                        _ => return Change::Unchanged,
                    }
                    if let Some(q) = QrCode::encode_bytes(qr_payload(m.qr_payload_idx), m.qr_ecc) {
                        m.qr = q;
                    }
                    Change::View
                }
                SCENE_TRANSACTIONS => {
                    match (ev.key.0, ev.kind) {
                        (101, ActionKind::Activate) => m.tx_val = (m.tx_val + 10).min(100),
                        (102, ActionKind::Activate) => m.tx_val = (m.tx_val - 5).max(0),
                        (_, ActionKind::Adjust(d)) => m.tx_val = (m.tx_val + d * 5).clamp(0, 100),
                        _ => return Change::Unchanged,
                    }
                    Change::View
                }
                SCENE_INDEV_FOCUS => {
                    match (ev.key.0, ev.kind) {
                        (101, ActionKind::Activate) => { m.indev_chk = !m.indev_chk; Change::View }
                        (102, ActionKind::SetValue(v)) => { m.indev_val = v; Change::View }
                        (102, ActionKind::Adjust(d)) => { m.indev_val = (m.indev_val + d * 5).clamp(0, 100); Change::View }
                        (103, ActionKind::Activate) => { m.indev_val = 45; m.indev_chk = true; Change::View }
                        _ => Change::Unchanged,
                    }
                }
                SCENE_THEMES if ev.kind == ActionKind::Activate => {
                    if (101..=106).contains(&ev.key.0) {
                        m.theme_preset_idx = (ev.key.0 - 101) as u8;
                        return Change::View;
                    }
                    if ev.key == Key(107) { m.dark = !m.dark; return Change::View; }
                    Change::Unchanged
                }
                SCENE_ANIMATIONS if ev.kind == ActionKind::Activate => {
                    match ev.key.0 {
                        101 => m.anim_kind_idx = (m.anim_kind_idx + 1) % ANIM_KINDS.len(),
                        102 => {
                            m.anim_page_num = if m.anim_page_num >= 3 { 1 } else { m.anim_page_num + 1 };
                            m.trans.start(ANIM_KINDS[m.anim_kind_idx], now, 420);
                        }
                        _ => return Change::Unchanged,
                    }
                    Change::View
                }
                SCENE_IMAGES_LAYERS if ev.kind == ActionKind::Activate => {
                    match ev.key.0 {
                        101 => { m.tilt_deg = (m.tilt_deg + 16) % 72; }
                        102 => { m.glass_on = !m.glass_on; }
                        103 => { m.stamp_hits += 1; }
                        _ => return Change::Unchanged,
                    }
                    Change::View
                }
                SCENE_FONTS_I18N if ev.kind == ActionKind::Activate => {
                    if (101..=103).contains(&ev.key.0) {
                        m.rebuild_field((ev.key.0 - 101) as u8);
                        return Change::View;
                    }
                    Change::Unchanged
                }
                _ => Change::Unchanged,
            },
        }
    }

    fn view(m: &Self::Model) -> impl Scene {
        let theme = m.active_theme();
        let micro = m.is_micro();
        let round = m.is_round();
        let pad = if round {
            ViewportClass::polar_safe_inset_x(m.w, 28, 36, 4)
        } else if micro {
            2
        } else {
            8
        };
        let scene_id = m.scene;
        layout(
            Key(1),
            NodeProps::new()
                .size(Length::Fill(1), Length::Fill(1))
                .padding(if round { EdgeInsets::symmetric(pad, 24) } else { EdgeInsets::all(pad) })
                .bg(theme.background),
            move |ui| {
                let mut ui = ThemedUi::new(ui, theme);
                match scene_id {
                    SCENE_BUTTON => view_buttons(m, &mut ui),
                    SCENE_SWITCH_CHECK => view_switch_check(m, &mut ui),
                    SCENE_SLIDER => view_slider(m, &mut ui),
                    SCENE_ARC_KNOB => view_arc_knob(m, &mut ui),
                    SCENE_DROPDOWN_ROLLER => view_dropdown_roller(m, &mut ui),
                    SCENE_SPINBOX => view_spinbox(m, &mut ui),
                    SCENE_SEGMENTED => view_segmented(m, &mut ui),
                    SCENE_DATETIME => view_datetime(m, &mut ui),
                    SCENE_CALENDAR => view_calendar(m, &mut ui),
                    SCENE_TEXTBOX_IME => view_textbox_ime(m, &mut ui),
                    SCENE_RICHTEXT => view_richtext(m, &mut ui),
                    SCENE_GAUGE => view_gauge(m, &mut ui),
                    SCENE_CHART => view_chart(m, &mut ui),
                    SCENE_WAVEFORM => view_waveform(m, &mut ui),
                    SCENE_TABLE_LIST => view_table_list(m, &mut ui),
                    SCENE_TABS_NAV => view_tabs_nav(m, &mut ui),
                    SCENE_MENU | SCENE_HERO_U545 | SCENE_MONO_XRAY => view_menu(m, &mut ui),
                    SCENE_HMI => view_hmi(m, &mut ui),
                    SCENE_OVERLAYS => view_overlays(m, &mut ui),
                    SCENE_QRCODE => view_qrcode(m, &mut ui),
                    SCENE_TRANSACTIONS => view_transactions(m, &mut ui),
                    SCENE_LAYOUT => view_layout(m, &mut ui),
                    SCENE_SCROLLING => view_scrolling(m, &mut ui),
                    SCENE_INDEV_FOCUS => view_indev(m, &mut ui),
                    SCENE_THEMES => view_themes(m, &mut ui),
                    SCENE_ANIMATIONS => view_animations(m, &mut ui),
                    SCENE_FONTS_I18N => view_fonts(m, &mut ui),
                    SCENE_IMAGES_LAYERS => view_layers(m, &mut ui),
                    _ => view_dma_sample(m, &mut ui),
                }
            },
        )
    }

    fn paint_model(
        m: &Self::Model,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let mono = m.active_theme().is_monochrome();
        let st = canvas.state;
        match (m.scene, key.0) {
            (SCENE_SWITCH_CHECK, 103) => paint_checkbox(props, st, canvas),
            (SCENE_SWITCH_CHECK, 104..=106) => paint_radio(props, st, canvas),
            (SCENE_SLIDER, 103) => paint_range_slider(m.range, props, st, canvas),
            (SCENE_SLIDER, 104) => paint_color_temp_slider(props, st, canvas),
            (SCENE_ARC_KNOB, 110..=111) => paint_arc_knob(props, st, canvas),
            (SCENE_DROPDOWN_ROLLER, 120) => paint_roller(&["48kHz", "96kHz", "192kHz", "PCM24", "DSD64", "FLAC"], m.roller, props, st, canvas),
            (SCENE_SPINBOX, 100) => paint_spin_box(m.spin, SpinBoxSpec::DEFAULT.with_suffix(" V").with_buttons(!m.is_micro()), props, st, canvas),
            (SCENE_SEGMENTED, 101) => paint_pin_input(&m.pin, props, st, canvas),
            (SCENE_SEGMENTED, 102) => paint_ipv4_input(m.ipv4, props, st, canvas),
            (SCENE_SEGMENTED, 103) => paint_hex_input(m.hex, props, st, canvas),
            (SCENE_DATETIME, 101) => paint_date_picker(m.date, props, st, canvas),
            (SCENE_DATETIME, 102) => paint_time_picker(m.time, props, st, canvas),
            (SCENE_DATETIME, 103) => paint_duration_picker(m.dur, props, st, canvas),
            (SCENE_DATETIME, 104) => paint_weekday_repeat(m.repeat, None, props, st, canvas),
            (SCENE_CALENDAR, 100) => paint_calendar(m.cal, props, st, canvas),
            (SCENE_TEXTBOX_IME, 101) => paint_text_box(&m.ime_ed, "input...", props, st, None, canvas),
            (SCENE_TEXTBOX_IME, 102) => paint_soft_keyboard(&m.ime, &DEFAULT_PINYIN_DICT, props, m.active_theme(), canvas),
            (SCENE_RICHTEXT, 101) => {
                let t = m.active_theme();
                let spans = [
                    TextSpan::badge("OK", t.on_accent, t.accent),
                    TextSpan::new(" Node ").with_icon(IconKind::Gauge).with_bold(true),
                    TextSpan::new("v1.0 ").with_strikethrough(true),
                    TextSpan::new("Inspect").with_underline(true).with_link(1),
                ];
                paint_rich_text_with(&spans, RichTextOptions::DEFAULT.with_mono(mono), props, canvas)
            }
            (SCENE_GAUGE, 101) => paint_gauge(GaugeSpec { min: 0, max: 100, value: m.gauge_val, ticks: 9, diameter: 76, label: TextRef::Static("RPM") }, props, canvas),
            (SCENE_GAUGE, 102) => paint_segmented_arc_gauge((m.gauge_val / 10).max(1) as u8, 10, 6, 8, mono, "LOAD", props, canvas),
            (SCENE_GAUGE, 103) => paint_meter(props, canvas),
            (SCENE_GAUGE, 104) => paint_spinner(m.now, props, canvas),
            (SCENE_CHART, 101) => {
                let s0 = ChartSeries { name: "CH1", color: props.accent, values: &[18, 42, 65, 55, 84, 72, 68, 78] };
                let s1 = ChartSeries { name: "CH2", color: rgb8(245, 158, 11), values: &[30, 28, 36, 48, 52, 60, 46, 54] };
                match m.chart_mode {
                    1 => paint_area_chart(s0, ChartAxisSpec::DEFAULT.with_mono(mono), props, canvas),
                    2 => paint_donut_chart(
                        &[DonutSlice { label: "DMA", value: 62, color: props.accent }, DonutSlice { label: "CPU", value: 38, color: rgb8(245, 158, 11) }],
                        55,
                        "62%",
                        mono,
                        props,
                        canvas,
                    ),
                    _ => paint_telemetry_chart(
                        &[s0, s1],
                        ChartAxisSpec::DEFAULT.with_auto_range(true).with_unit("%").with_mono(mono),
                        Some(ThresholdBand::new(rgb8(239, 68, 68)).with_upper(80).with_lower(20)),
                        ChartCursor { sample_index: Some(m.chart_cursor) },
                        props,
                        canvas,
                    ),
                }
            }
            (SCENE_WAVEFORM, 101) => paint_waveform(&m.wave, -100, 100, true, mono, props, canvas),
            (SCENE_WAVEFORM, 102) => paint_vu_meter(u16::from(m.wave.peak_hold.clamp(0, 100) as u8), 100, 88, 10, false, mono, props, canvas),
            (SCENE_WAVEFORM, 103) => paint_status_grid(2, 4, &[20, 65, 92, 40, 80, 15, 55, 70], 0, 100, rgb8(34, 197, 94), rgb8(239, 68, 68), mono, props, canvas),
            (SCENE_HMI, 210) => paint_tree_row(TreeNodeSpec::new(TextRef::Static("Sensor Bus"), 1).with_children(true, m.tree_expanded).with_selected(m.tree_expanded), props, st, canvas),
            (SCENE_HMI, 220) => paint_wizard_steps(&["Init", "Cal", "Run"], m.wizard_step, 0, props, canvas),
            (SCENE_QRCODE, 100) => paint_qr_code(&m.qr, if m.is_micro() { 1 } else { 2 }, props, canvas),
            (SCENE_TRANSACTIONS, 103) => paint_meter(props, canvas),
            (SCENE_IMAGES_LAYERS, 100) => {
                let sz = canvas.size();
                let bmp = cassette_bmp();
                let bw = sz.width.min(180);
                let bh = (bw * 136 / 240).min(sz.height);
                canvas.bitmap(Rect::new(((sz.width - bw) / 2) as i32, ((sz.height - bh) / 2) as i32, bw, bh), bmp, m.tilt_deg, 15)
            }
            (SCENE_DMA_BANDS, 101) => paint_gauge(GaugeSpec { min: 0, max: 100, value: 64, ticks: 8, diameter: 74, label: TextRef::Static("DMA") }, props, canvas),
            (SCENE_DMA_BANDS, 102) => paint_waveform(&m.wave, -100, 100, true, mono, props, canvas),
            (SCENE_FONTS_I18N, 110) => {
                if let Some(f) = &m.field {
                    f.paint(canvas)
                } else {
                    Ok(())
                }
            }
            _ => Ok(()),
        }
    }

    fn paint_override(
        m: &Self::Model,
        key: Key,
        _kind: NodeKind,
        props: &StoredProps,
        _state: PaintState,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<PaintOverride, BuildError> {
        if m.scene == SCENE_SLIDER && key == Key(102) {
            return paint_ticked_slider(props, canvas.state, 6, canvas);
        }
        Ok(PaintOverride::Default)
    }
}

// ---------------------------------------------------------------------------
// Scene Views (compact, responsive from 128x64 to 320x200 & 240x240 Round)
// ---------------------------------------------------------------------------
fn view_buttons(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    if m.is_micro() {
        return ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(3), |c| {
            let lbl = c.raw().text_fmt(format_args!("Hits: {}", m.btn_hits))?;
            c.label(Key(100), t.caption().text(lbl))?;
            c.row(Key(20), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(4), |r| {
                r.button(Key(101), "Apply", IconKind::Check, ButtonVariant::Primary)?;
                r.button(Key(105), "Stop", IconKind::Warning, ButtonVariant::Danger)
            })
        });
    }
    let vars = [
        (ButtonVariant::Primary, "Primary"),
        (ButtonVariant::Secondary, "Secondary"),
        (ButtonVariant::Outline, "Outline"),
        (ButtonVariant::Ghost, "Ghost"),
        (ButtonVariant::Danger, "Danger"),
        (ButtonVariant::Surface, "Surface"),
    ];
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(6), |c| {
        let status = c.raw().text_fmt(format_args!("{} #{} ({})", vars[m.btn_variant_idx as usize % 6].1, m.btn_hits, if m.disabled_btn { "OFF" } else { "ON" }))?;
        c.label(Key(100), t.caption().text(status))?;
        c.raw().wrap(Key(20), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(6), |w| {
            for (i, (v, name)) in vars.into_iter().enumerate() {
                w.button(Key(101 + i as u32), NodeProps { width: Length::Px(94), height: Length::Px(30), text: TextRef::Static(name), ..t.button(v) })?;
            }
            w.button(Key(107), NodeProps { width: Length::Px(94), height: Length::Px(30), text: TextRef::Static(if m.disabled_btn { "Enable" } else { "Disable" }), ..t.button(ButtonVariant::Outline) })
        })?;
        c.row(Key(30), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(8), |r| {
            badge_button(r.raw(), [Key(108), Key(109), Key(110)], TextRef::Static("Alarms"), TextRef::Static("12"), t.danger, t)
        })
    })
}

fn view_switch_check(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(if m.is_micro() { 2 } else { 6 }), |c| {
        if m.is_micro() {
            c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(6), |r| {
                r.toggle(Key(101), m.toggle_a)?;
                checkbox(r.raw(), Key(103), TextRef::Static("Lock"), m.chk_a, t)
            })?;
            return radio(c.raw(), Key(104), TextRef::Static("Mode A"), m.radio_idx == 0, t);
        }
        c.toggle_row(Key(11), Key(201), Key(101), TextRef::Static(m.txt("Auto Sync", "自动同步")), m.toggle_a)?;
        c.toggle_row(Key(12), Key(202), Key(102), TextRef::Static(m.txt("High Contrast", "高对比模式")), m.toggle_b)?;
        checkbox(c.raw(), Key(103), TextRef::Static(m.txt("Write Protect", "锁定关键参数")), m.chk_a, t)?;
        c.row(Key(13), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(6), |r| {
            for (i, lbl) in ["Slow", "Mid", "Fast"].into_iter().enumerate() {
                radio(r.raw(), Key(104 + i as u32), TextRef::Static(lbl), m.radio_idx as usize == i, t)?;
            }
            Ok(())
        })
    })
}

fn view_slider(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(if m.is_micro() { 3 } else { 8 }), |c| {
        let lbl = c.raw().text_fmt(format_args!("V={} R={}-{} {}K", m.slider_val, m.range.low, m.range.high, m.kelvin))?;
        c.label(Key(100), t.caption().text(lbl))?;
        number_editor(c.raw(), Key(101), 0..=100, m.slider_val, 5, t)?;
        if !m.is_micro() {
            number_editor(c.raw(), Key(102), 0..=100, m.tick_slider, 10, t)?;
        }
        range_slider(c.raw(), Key(103), m.range, Length::Fill(1), t)?;
        if !m.is_micro() {
            color_temp_slider(c.raw(), Key(104), m.kelvin, 2700, 6500, t)?;
        }
        Ok(())
    })
}

fn view_arc_knob(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let d: u16 = if m.is_micro() { 48 } else if m.is_round() { 84 } else { 96 };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(6).align_cross(Align::Center), |c| {
        let lbl = c.raw().text_fmt(format_args!("GAIN {}% / MIX {}%", m.knob_gain, m.knob_mix))?;
        c.label(Key(100), t.caption().text(lbl))?;
        c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Fill(1)).justify(Justify::SpaceAround).align_cross(Align::Center), |r| {
            arc_knob(r.raw(), Key(110), d, 0..=100, m.knob_gain, 5, TextRef::Static("GAIN"), t)?;
            arc_knob(r.raw(), Key(111), d, 0..=100, m.knob_mix, 5, TextRef::Static("MIX"), t)
        })
    })
}

fn view_dropdown_roller(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let opts = [TextRef::Static("9600 bps"), TextRef::Static("115200 bps"), TextRef::Static("921600 bps"), TextRef::Static("1.5 Mbps")];
    if m.is_micro() {
        return roller(ui.raw(), Key(120), Length::Fill(1), 54, &["48kHz", "96kHz", "192kHz", "PCM24", "DSD64", "FLAC"], m.roller, t);
    }
    ui.row(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(10).align_cross(Align::Center), |r| {
        r.column(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(6), |left| {
            left.label(Key(101), t.caption().text(TextRef::Static("UART Baud (Dropdown)")))?;
            anchored_dropdown(left.raw(), [Key(102), Key(103), Key(104)], 110, &opts, m.dropdown, m.w as u16, t)
        })?;
        roller(r.raw(), Key(120), Length::Px(112), 116, &["48kHz", "96kHz", "192kHz", "PCM24", "DSD64", "FLAC"], m.roller, t)
    })
}

fn view_spinbox(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(8).justify(Justify::Center), |c| {
        let mut buf = [0u8; 24];
        let txt = format_fixed_decimal(&mut buf, m.spin.value, m.spin.decimals, "", " V");
        let lbl = c.raw().text_fmt(format_args!("Target: {} (pow10={:?})", txt, m.spin.cursor_digit.unwrap_or(0)))?;
        c.label(Key(99), t.caption().text(lbl))?;
        spin_box(c.raw(), Key(100), m.spin, Length::Fill(1), t)
    })
}

fn view_segmented(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(4), |c| {
        if m.is_micro() {
            return ipv4_input(c.raw(), Key(102), m.ipv4, Length::Fill(1), t);
        }
        pin_input(c.raw(), Key(101), &m.pin, Length::Fill(1), t)?;
        ipv4_input(c.raw(), Key(102), m.ipv4, Length::Fill(1), t)?;
        hex_input(c.raw(), Key(103), m.hex, Length::Fill(1), t)
    })
}

fn view_datetime(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    if m.is_micro() {
        return date_picker(ui.raw(), Key(101), m.date, Length::Fill(1), 28, t);
    }
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(6), |c| {
        c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Px(74)).gap(6), |r| {
            date_picker(r.raw(), Key(101), m.date, Length::Fill(1), 70, t)?;
            time_picker(r.raw(), Key(102), m.time, Length::Fill(1), 70, t)
        })?;
        duration_picker(c.raw(), Key(103), m.dur, Length::Fill(1), t)?;
        weekday_repeat(c.raw(), Key(104), m.repeat, Length::Fill(1), t)
    })
}

fn view_calendar(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(4), |c| {
        let lbl = c.raw().text_fmt(format_args!("{:04}-{:02}-{:02}", m.cal.selected.year, m.cal.selected.month, m.cal.selected.day))?;
        c.label(Key(99), t.caption().text(lbl))?;
        calendar(c.raw(), Key(100), m.cal, Length::Fill(1), if m.is_micro() { 48 } else { 150 }, t)
    })
}

fn view_textbox_ime(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(4), |c| {
        c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Px(if m.is_micro() { 24 } else { 32 })).gap(4), |r| {
            text_box_with_focus(r.raw(), Key(101), &m.ime_ed, "input...", true, t)?;
            if !m.is_micro() {
                let mode_lbl = match m.ime.mode() {
                    InputMode::ZhPinyin => "CN",
                    InputMode::ZhT9 => "T9",
                    InputMode::Numeric => "123",
                    _ => "abc",
                };
                r.button(Key(103), mode_lbl, IconKind::None, ButtonVariant::Secondary)?;
                r.button(Key(104), "Clr", IconKind::None, ButtonVariant::Outline)?;
            }
            Ok(())
        })?;
        if !m.is_micro() {
            soft_keyboard(c.raw(), Key(102), &m.ime, 132, t)?;
        }
        Ok(())
    })
}

fn view_richtext(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(8), |c| {
        let lbl = c.raw().text_fmt(format_args!("Link clicks: {} ({})", m.rich_clicks, if m.rich_narrow { "140px" } else { "Full" }))?;
        c.label(Key(100), t.caption().text(lbl))?;
        rich_text(c.raw(), Key(101), if m.rich_narrow { Length::Px(140) } else { Length::Fill(1) }, if m.is_micro() { 44 } else { 90 }, t)
    })
}

fn view_gauge(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let spec = GaugeSpec { min: 0, max: 100, value: m.gauge_val, ticks: 9, diameter: if m.is_micro() { 48 } else { 88 }, label: TextRef::Static("RPM") };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(6), |c| {
        c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).justify(Justify::SpaceAround).align_cross(Align::Center), |r| {
            gauge(r.raw(), Key(101), spec, t)?;
            if !m.is_micro() {
                r.raw().custom(Key(102), NodeProps::new().size(Length::Px(88), Length::Px(88)).fg(t.text).accent(t.accent).bg(t.surface_alt))?;
                spinner(r.raw(), Key(104), 32, m.now, t)?;
            }
            Ok(())
        })?;
        c.raw().custom(Key(103), NodeProps::new().width(Length::Fill(1)).height(Length::Px(if m.is_micro() { 10 } else { 18 })).range(0, 100, 1).value(m.gauge_val).bg(t.surface_alt).accent(t.accent))
    })
}

fn view_chart(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(4), |c| {
        if !m.is_micro() {
            let lbl = c.raw().text_fmt(format_args!("Chart #{} Cursor={} (tap to move)", m.chart_mode, m.chart_cursor))?;
            c.label(Key(100), t.caption().text(lbl))?;
        }
        c.raw().custom(Key(101), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).bg(t.surface).fg(t.text).accent(t.accent).border(t.border, 1).clickable(true))
    })
}

fn view_waveform(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(6), |c| {
        c.raw().custom(Key(101), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).bg(t.surface).fg(t.text).accent(t.accent).border(t.border, 1).clickable(true))?;
        if !m.is_micro() {
            c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Px(54)).gap(6), |r| {
                r.raw().custom(Key(102), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).bg(t.surface).fg(t.text).accent(t.accent))?;
                r.raw().custom(Key(103), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).bg(t.surface).fg(t.text).accent(t.accent))
            })?;
        }
        Ok(())
    })
}

fn view_table_list(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(4), |c| {
        if !m.is_micro() {
            c.button(Key(101), if m.vlist_mode { "VirtualList (1000 rows)" } else { "DataTable (selectable)" }, IconKind::Sliders, ButtonVariant::Secondary)?;
        }
        if m.vlist_mode {
            let vp = if m.is_micro() { 48u16 } else { 130u16 };
            let rh = NonZeroU16::new(if m.is_micro() { 16 } else { 28 }).unwrap();
            virtual_list_with_policy(c.raw(), [Key(720), Key(721), Key(722)], 1000, rh, m.vlist_offset, vp, ScrollPolicy::FREE, |list, idx| {
                let s = list.text_fmt(format_args!("#{:04} CH{} OK", idx + 1, (idx % 4) + 1))?;
                list.button(Key(1000 + idx), t.card().height(Length::Px(u32::from(rh.get()) - 2)).text(s))
            })
        } else {
            let cols = [
                TableColumn::new("Node", Length::Fill(1), TextAlign::Start),
                TableColumn::new("State", Length::Px(64), TextAlign::End),
            ];
            let r0: &[&str] = &["IMU_0", "48Hz"];
            let r1: &[&str] = &["ADC_1", "OK"];
            let r2: &[&str] = &["CAN_2", "12ms"];
            let rows: &[&[&str]] = &[r0, r1, r2];
            data_table(c.raw(), 200, &cols, rows, m.table_sel, if m.is_micro() { 18 } else { 26 }, t)
        }
    })
}

fn view_tabs_nav(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let names = ["Overview", "Channels", "Alarms"];
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(6), |c| {
        let items = [(Key(110), TextRef::Static(names[0])), (Key(111), TextRef::Static(names[1])), (Key(112), TextRef::Static(names[2]))];
        tab_strip(c.raw(), Key(100), &items, Key(110 + u32::from(m.tabs_idx)), TabLayout::Scroll, t)?;
        let depth = m.nav.current();
        if depth == 0 {
            c.card(Key(105), SurfaceSpec::CARD, |card| {
                card.paragraph(Key(106), TextRef::Static(names[m.tabs_idx as usize % 3]))?;
                card.button(Key(120), "Push Detail ->", IconKind::ChevronRight, ButtonVariant::Primary)
            })
        } else {
            c.card(Key(107), SurfaceSpec::CARD, |card| {
                card.paragraph(Key(108), TextRef::Static("Route Stack Depth = 1"))?;
                card.button(Key(121), "<- Pop Back", IconKind::Reset, ButtonVariant::Outline)
            })
        }
    })
}

fn view_menu(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let mut t = ui.theme();
    if m.menu_inverse {
        t = if is_1bpp_micro(m.profile) { Theme::MONO_LIGHT } else { Theme::LIGHT };
    }
    let vals = MenuValues::new("LIULI ", "Tap >  Hold OK", m.menu_level);
    with_menu(false, m.menu_level, m.menu_inverse, |menu| {
        if m.is_micro() {
            menu.component(&m.menu, t).render(ui.raw())
        } else {
            MENU_PAGE.mount(ui.raw(), &vals, menu, &m.menu, t)
        }
    })
}

fn view_hmi(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(4), |c| {
        form_row(
            c.raw(),
            240,
            FormRowSpec::new(TextRef::Static("Sample Rate")).with_icon(IconKind::Sliders).with_compact(m.is_micro()),
            t,
            |tr| tr.toggle(Key(250), t.toggle(m.form_toggle)),
        )?;
        accordion_header(c.raw(), Key(200), TextRef::Static("Diagnostics"), Some(TextRef::Static("2 ch")), m.accordion_open, t)?;
        if !m.is_micro() {
            tree_row(c.raw(), Key(210), TreeNodeSpec::new(TextRef::Static("Sensor Bus"), 1).with_children(true, m.tree_expanded).with_selected(m.tree_expanded), t)?;
            wizard_steps(c.raw(), Key(220), &["Init", "Cal", "Run"], m.wizard_step, 28, t)?;
        }
        softkey_bar(c.raw(), 280, &["F1", "F2", "F3"], Some(m.wizard_step as usize % 3), t)
    })
}

fn view_overlays(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(6), |c| {
        c.raw().wrap(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(6), |w| {
            w.button(Key(101), NodeProps { width: Length::Px(130), height: Length::Px(32), text: TextRef::Static("Confirm"), ..t.button(ButtonVariant::Primary) })?;
            w.button(Key(102), NodeProps { width: Length::Px(130), height: Length::Px(32), text: TextRef::Static("BottomSheet"), ..t.button(ButtonVariant::Secondary) })?;
            w.button(Key(103), NodeProps { width: Length::Px(130), height: Length::Px(32), text: TextRef::Static("Drawer"), ..t.button(ButtonVariant::Outline) })?;
            w.button(Key(104), NodeProps { width: Length::Px(130), height: Length::Px(32), text: TextRef::Static("Toast"), ..t.button(ButtonVariant::Surface) })
        })?;
        if m.overlay_mode == 1 {
            centered_confirm_dialog(c.raw(), [Key(930), Key(933), Key(931), Key(932)], [TextRef::Static("Confirm Save"), TextRef::Static("Cancel")], t)?;
        } else if m.overlay_mode == 2 {
            m.sheet.view(c.raw(), [Key(940), Key(941), Key(942)], m.w as u16, t, |s| {
                s.button(Key(945), NodeProps { text: TextRef::Static("Snapshot Saved"), ..t.primary_button() })
            })?;
        } else if m.overlay_mode == 3 {
            let items = [
                (Key(955), TextRef::Static("Dashboard"), IconKind::Gauge),
                (Key(956), TextRef::Static("Close"), IconKind::Check),
            ];
            m.drawer.view(c.raw(), [Key(950), Key(951), Key(952), Key(953)], &items, m.w as u16, t, |_| Ok(()))?;
        }
        if m.toast_until.is_some() {
            toast(c.raw(), Key(960), TextRef::Static("Action Saved"), t)?;
        }
        Ok(())
    })
}

fn view_qrcode(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.row(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(8).align_cross(Align::Center), |r| {
        qr_code(r.raw(), Key(100), &m.qr, if m.is_micro() { 56 } else { 128 }, t)?;
        if !m.is_micro() {
            r.column(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(6), |col| {
                let lbl = col.raw().text_fmt(format_args!("V{} ({}x{}) {:?}", m.qr.version(), m.qr.size(), m.qr.size(), m.qr_ecc))?;
                col.label(Key(99), t.caption().text(lbl))?;
                col.button(Key(101), "Next Payload", IconKind::Reset, ButtonVariant::Primary)?;
                col.button(Key(102), "Toggle ECC", IconKind::Check, ButtonVariant::Outline)
            })?;
        }
        Ok(())
    })
}

fn view_transactions(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(6), |c| {
        let s = c.raw().text_fmt(format_args!("Committed: {}%  Rollbacks: {}", m.tx_val, m.tx_rollback_err))?;
        c.label(Key(100), t.title().text(s))?;
        c.raw().custom(Key(103), NodeProps::new().width(Length::Fill(1)).height(Length::Px(14)).range(0, 100, 1).value(m.tx_val).bg(t.surface_alt).accent(t.accent))?;
        if !m.is_micro() {
            c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(6), |r| {
                r.button(Key(101), "+10 Commit", IconKind::Check, ButtonVariant::Primary)?;
                r.button(Key(102), "-5 Commit", IconKind::Reset, ButtonVariant::Secondary)
            })?;
        }
        Ok(())
    })
}

fn view_layout(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let cols = if m.w < 200 { 1 } else if m.w >= 280 { 3 } else { 2 };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(4), |c| {
        let lbl = c.raw().text_fmt(format_args!("{}x{} ({} cols)", m.w, m.h, cols))?;
        c.label(Key(99), t.caption().text(lbl))?;
        c.grid(Key(100), cols, NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(4), |g| {
            g.button(Key(101), "Card A", IconKind::Gauge, ButtonVariant::Primary)?;
            if !m.is_micro() {
                g.button(Key(102), "Card B", IconKind::Sliders, ButtonVariant::Secondary)?;
                g.button(Key(103), "Card C", IconKind::Check, ButtonVariant::Outline)?;
            }
            Ok(())
        })
    })
}

fn view_scrolling(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(4), |c| {
        let lbl = c.raw().text_fmt(format_args!("Scroll Y={}px", m.scroll_y))?;
        c.label(Key(99), t.caption().text(lbl))?;
        c.scroll_y(Key(500), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(4).scroll_policy(ScrollPolicy::FREE), |list| {
            for i in 0..8u32 {
                let s = list.raw().text_fmt(format_args!("Telemetry Row #{}", i + 1))?;
                list.raw().button(Key(510 + i), NodeProps { text: s, icon: IconKind::Waveform, ..t.button(if i % 2 == 0 { ButtonVariant::Surface } else { ButtonVariant::Secondary }) })?;
            }
            Ok(())
        })
    })
}

fn view_indev(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(6), |c| {
        c.toggle_row(Key(11), Key(200), Key(101), TextRef::Static(m.txt("Focus Enable", "焦点链路")), m.indev_chk)?;
        number_editor(c.raw(), Key(102), 0..=100, m.indev_val, 5, t)?;
        c.button(Key(103), "Reset Value", IconKind::Reset, ButtonVariant::Primary)
    })
}

fn view_themes(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let names = ["Liuli", "MD1", "MD2", "MD3", "iOS", "Fluent"];
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(6), |c| {
        if m.is_micro() {
            return c.button(Key(101), names[m.theme_preset_idx as usize % 6], IconKind::Check, ButtonVariant::Primary);
        }
        c.raw().wrap(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(4), |w| {
            for (i, n) in names.into_iter().enumerate() {
                let act = m.theme_preset_idx as usize == i;
                w.button(Key(101 + i as u32), NodeProps { width: Length::Px(82), height: Length::Px(26), text: TextRef::Static(n), ..t.button(if act { ButtonVariant::Primary } else { ButtonVariant::Secondary }) })?;
            }
            w.button(Key(107), NodeProps { width: Length::Px(82), height: Length::Px(26), text: TextRef::Static(if m.dark { "Light" } else { "Dark" }), ..t.button(ButtonVariant::Outline) })
        })?;
        c.card(Key(110), SurfaceSpec::CARD, |card| {
            card.title(Key(111), TextRef::Static(names[m.theme_preset_idx as usize % 6]))?;
            card.button(Key(112), "Primary Action", IconKind::Check, ButtonVariant::Primary)
        })
    })
}

fn view_animations(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let names = ["SlideLeft", "SlideUp", "ZoomIn", "Pop", "Bounce", "Flip"];
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(6), |c| {
        c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(6), |r| {
            r.button(Key(101), names[m.anim_kind_idx % names.len()], IconKind::Sliders, ButtonVariant::Outline)?;
            r.button(Key(102), "Trigger ->", IconKind::ChevronRight, ButtonVariant::Primary)
        })?;
        c.card(Key(700), SurfaceSpec::CARD, |card| {
            let s = card.raw().text_fmt(format_args!("Page #{}", m.anim_page_num))?;
            card.title(Key(701), s)
        })?;
        m.trans.frame().apply(c.raw(), Key(700))
    })
}

fn view_fonts(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(6), |c| {
        if m.is_micro() {
            return c.label(Key(100), t.paragraph().text(TextRef::Static("X11 8x13B + 6x10 A1")));
        }
        c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(4), |r| {
            let v0 = if m.font_script == 0 { ButtonVariant::Primary } else { ButtonVariant::Outline };
            let v1 = if m.font_script == 1 { ButtonVariant::Primary } else { ButtonVariant::Outline };
            let v2 = if m.font_script == 2 { ButtonVariant::Primary } else { ButtonVariant::Outline };
            r.button(Key(101), "CJK+EN", IconKind::None, v0)?;
            r.button(Key(102), "Arabic", IconKind::None, v1)?;
            r.button(Key(103), "Deva", IconKind::None, v2)
        })?;
        let fw = if m.is_round() { m.w.saturating_sub(76) } else { m.w.saturating_sub(24) };
        c.raw().custom(Key(110), NodeProps::new().size(Length::Px(u32::from(fw)), Length::Px(42)).bg(t.surface))?;
        let rev = u32::from(m.field.as_ref().map_or(1, |f| f.revision() + 1)) + u32::from(m.font_script) * 100;
        c.raw().set_custom_rev(Key(110), rev)?;
        c.card(Key(120), SurfaceSpec::CARD, |card| {
            card.caption(Key(121), TextRef::Static("GlyphCache + BiDi Shaping"))
        })
    })
}

fn view_layers(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    if m.is_micro() {
        return ui.label(Key(99), t.paragraph().text(TextRef::Static("RGB+A4 Layer -> 1bpp")));
    }
    let spec = SurfaceSpec::CARD.with_elevation(Elevation::Floating).with_material(if m.glass_on { Material::GLASS } else { Material::Solid }).with_compositor(Compositor::isolated(m.glass_alpha, Projection(m.tilt_deg)));
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(6), |c| {
        c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(6), |r| {
            r.button(Key(101), "Tilt +16°", IconKind::Reset, ButtonVariant::Outline)?;
            r.button(Key(102), if m.glass_on { "Glass" } else { "Solid" }, IconKind::Check, ButtonVariant::Secondary)?;
            let stamp = r.raw().text_fmt(format_args!("Stamp {}", m.stamp_hits))?;
            r.raw().button(Key(103), NodeProps { text: stamp, ..t.primary_button() })
        })?;
        c.with_effects(EffectsConfig::GLASS, |gc| {
            gc.surface_column(Key(99), spec, NodeProps::new().size(Length::Fill(1), Length::Fill(1)).padding(EdgeInsets::all(6)), |inner| {
                inner.raw().custom(Key(100), NodeProps::new().size(Length::Fill(1), Length::Fill(1)))
            })
        })
    })
}

fn view_dma_sample(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.row(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(6), |r| {
        r.raw().custom(Key(101), NodeProps::new().size(Length::Px(if m.is_micro() { 54 } else { 90 }), Length::Fill(1)).fg(t.text).accent(t.accent))?;
        r.raw().custom(Key(102), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).bg(t.surface).fg(t.text).accent(t.accent).border(t.border, 1))
    })
}

// ---------------------------------------------------------------------------
// Export DocApp via official `liuli-web` Canvas Host ABI (`liuli_web_mount_v1`)
// ---------------------------------------------------------------------------
pub fn create(
    storage: &mut Storage,
    screen: Rect,
) -> Result<Engine<'_, 'static, DocApp, FontSet<'static>>, BuildError> {
    let scene = unsafe { doc_scene() };
    let profile = unsafe { doc_profile() };
    let mut model = DocModel::new(scene, profile);
    model.w = screen.w;
    model.h = screen.h;
    if scene == SCENE_FONTS_I18N && !is_1bpp_micro(profile) {
        model.rebuild_field(0);
    }
    let fonts = if is_1bpp_micro(profile) { mono_fonts() } else { color_fonts() };
    let focus = if scene == SCENE_INDEV_FOCUS {
        InitialFocusRing::Visible
    } else {
        InitialFocusRing::OnNavigation
    };
    Engine::new_in_place_with_focus(storage, model, fonts, screen, InstantMs(0), focus)
}

liuli_web::export_app!(create);
'''


def ensure_offline_vendor(vendor_dir: Path, work_dir: Path, cargo_home_tmp: Path, root: Path) -> None:
    """Create a sandbox-writable Cargo vendor tree from Cargo.lock cached crates."""
    import json
    import tarfile

    vendor_dir.mkdir(parents=True, exist_ok=True)
    orig_cargo_home = Path(os.environ.get("CARGO_HOME") or (Path.home() / ".cargo"))
    reg_roots = [p for p in (orig_cargo_home / "registry" / "src").glob("*") if p.is_dir()]
    cache_roots = [p for p in (orig_cargo_home / "registry" / "cache").glob("*") if p.is_dir()]
    lock_data = tomllib.loads((root / "Cargo.lock").read_text(encoding="utf-8"))
    for pkg in lock_data.get("package", []):
        csum = pkg.get("checksum")
        if not csum:
            continue
        dirname = f"{pkg['name']}-{pkg['version']}"
        dst_pkg = vendor_dir / dirname
        if (dst_pkg / ".cargo-checksum.json").is_file():
            continue
        copied = False
        for rr in reg_roots:
            cand = rr / dirname
            if cand.is_dir():
                if dst_pkg.exists():
                    shutil.rmtree(dst_pkg)
                shutil.copytree(cand, dst_pkg)
                copied = True
                break
        if not copied:
            for cr in cache_roots:
                tgz = cr / f"{dirname}.crate"
                if tgz.is_file():
                    if dst_pkg.exists():
                        shutil.rmtree(dst_pkg)
                    with tarfile.open(tgz, "r:gz") as tf:
                        tf.extractall(vendor_dir)
                    copied = True
                    break
        if copied and dst_pkg.is_dir():
            (dst_pkg / ".cargo-checksum.json").write_text(
                json.dumps({"package": csum, "files": {}}), encoding="utf-8"
            )

    vendor_posix = vendor_dir.as_posix()
    cfg_txt = (
        f'[source.crates-io]\nreplace-with = "vendored-sources"\n\n'
        f'[source.vendored-sources]\ndirectory = "{vendor_posix}"\n'
    )
    cargo_cfg_dir = work_dir / ".cargo"
    cargo_cfg_dir.mkdir(parents=True, exist_ok=True)
    (cargo_cfg_dir / "config.toml").write_text(cfg_txt, encoding="utf-8", newline="\n")
    cargo_home_tmp.mkdir(parents=True, exist_ok=True)
    (cargo_home_tmp / "config.toml").write_text(cfg_txt, encoding="utf-8", newline="\n")


def main() -> int:
    WORK_DIR.mkdir(parents=True, exist_ok=True)
    TARGET_DIR.mkdir(parents=True, exist_ok=True)
    (WORK_DIR / "src").mkdir(parents=True, exist_ok=True)

    vendor_dir = TARGET_DIR.parent / "wasm-vendor"
    cargo_home_tmp = TARGET_DIR.parent / "wasm-cargo-home"
    ensure_offline_vendor(vendor_dir, WORK_DIR, cargo_home_tmp, ROOT)

    pkgs = workspace_pkg_dirs(ROOT)
    (WORK_DIR / "Cargo.toml").write_text(
        CARGO_TOML_TMPL.format(
            liuli=pkgs["liuli"].as_posix(),
            liuli_web=pkgs["liuli-web"].as_posix(),
            liuli_widgets=pkgs["liuli-widgets"].as_posix(),
            liuli_themes=pkgs["liuli-themes"].as_posix(),
            liuli_menu_demo=pkgs["liuli-menu-demo"].as_posix(),
            liuli_widget_demo=pkgs["liuli-widget-demo"].as_posix(),
        ),
        encoding="utf-8",
        newline="\n",
    )
    lib_src = LIB_RS.replace("{widget_demo_assets}", (pkgs["liuli-widget-demo"] / "assets").as_posix())
    (WORK_DIR / "src" / "lib.rs").write_text(lib_src, encoding="utf-8", newline="\n")

    lock_src = ROOT / "Cargo.lock"
    if lock_src.is_file():
        shutil.copy2(lock_src, WORK_DIR / "Cargo.lock")

    env = os.environ.copy()
    env["CARGO_HOME"] = str(cargo_home_tmp)
    env["CARGO_TARGET_DIR"] = str(TARGET_DIR)
    env["LIULI_PLANNED"] = "1"
    env["LIULI_MAX_NODES"] = "160"
    env["LIULI_MAX_DEPTH"] = "20"
    env["LIULI_TEXT_SLOTS_LIMIT"] = "384"
    env["LIULI_MAX_COMMANDS"] = "1024"
    env["LIULI_MAX_TEXT_BYTES"] = "4096"
    env["LIULI_MAX_EFFECTS"] = "32"
    env["LIULI_MAX_PART_STYLES"] = "48"
    env["LIULI_MAX_LAYOUT_EXTRAS"] = "48"

    cmd = [
        "cargo",
        "build",
        "--manifest-path",
        str(WORK_DIR / "Cargo.toml"),
        "--target",
        "wasm32-unknown-unknown",
        "--release",
        "--offline",
    ]
    print("Building live liuli-web WASM runtime in", WORK_DIR)
    res = subprocess.run(cmd, cwd=str(WORK_DIR), env=env)
    if res.returncode != 0:
        return res.returncode

    wasm_path = TARGET_DIR / "wasm32-unknown-unknown" / "release" / "liuli_wasm_demos.wasm"
    if not wasm_path.is_file():
        print(f"error: expected wasm output at {wasm_path}")
        return 1

    wasm_bytes = wasm_path.read_bytes()
    b64 = base64.b64encode(wasm_bytes).decode("ascii")
    OUT_JS.parent.mkdir(parents=True, exist_ok=True)
    OUT_JS.write_text(f'window.LIULI_WASM_B64 = "{b64}";\n', encoding="utf-8", newline="\n")
    print(f"Wrote {OUT_JS.relative_to(ROOT)} ({len(wasm_bytes):,} B wasm -> {len(b64) + 28:,} B JS)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
