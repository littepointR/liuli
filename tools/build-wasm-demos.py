#!/usr/bin/env python3
"""Compile real liuli scenes via host/web (`liuli-web`) to offline WASM for interactive docs."""
from __future__ import annotations

import argparse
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
use liuli::render::mono::{MonoFont, MonoFrame, changed_columns};
use liuli::text::misc_fixed::{bold_8x13, medium_6x10};
use liuli_menu_demo::{MENU as MENU_KEY, PAGE as MENU_PAGE, Setting, Values as MenuValues, with_menu};
use liuli_themes::{ThemeVariant, fluent, ios, md1, md2, md3, mono};
use liuli_widgets::flow::mono::{MonoPage, MonoStyle};
use liuli_widgets::tokens::{EffectsConfig, InteractionStyle, Motion, Typography};
use liuli_widgets::*;

#[link(wasm_import_module = "liuli_doc")]
unsafe extern "C" {
    fn doc_scene() -> u32;
    fn doc_profile() -> u32;
    fn doc_has_cmd() -> i32;
    fn doc_cmd_id() -> u32;
    fn doc_cmd_arg() -> i32;
    fn doc_mono_invert(x: i32, y: i32, w: i32, h: i32);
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

const MICRO_DENSITY: Density = Density {
    control_height: 16,
    pad_x: 4,
    pad_y: 2,
    spacing: 2,
    card_pad: 3,
    title_height: 13,
    caption_height: 11,
    progress_height: 7,
    sparkline_height: 28,
    toggle_width: 28,
};

fn apply_micro_metrics(t: Theme) -> Theme {
    t.with_density(MICRO_DENSITY)
        .with_typography(Typography::COMPACT_CAPTIONS.with_body(FontId::Small12).with_title(FontId::Body16))
}

// Assets
static COLOR_BODY_LF4: &[u8] = include_bytes!("{widgets_example_assets}/ime_body16.lf4");
static COLOR_SMALL_LF4: &[u8] = include_bytes!("{widgets_example_assets}/ime_small12.lf4");
static SHOWCASE_TTF: &[u8] = include_bytes!("{widget_demo_assets}/showcase.ttf");
static EXAMPLE_TTF: &[u8] = include_bytes!("{widget_demo_assets}/example.ttf");
static ARABIC_TTF: &[u8] = include_bytes!("{widget_demo_assets}/Arabic.ttf");
static DEVANAGARI_TTF: &[u8] = include_bytes!("{widget_demo_assets}/Devanagari.ttf");
static CASSETTE_RAW: &[u8] = include_bytes!("{widget_demo_assets}/cassette.l565");

static FONT_COLOR: OnceLock<FontSet<'static>> = OnceLock::new();
static FONT_MONO: OnceLock<FontSet<'static>> = OnceLock::new();

fn color_fonts() -> FontSet<'static> {
    *FONT_COLOR.get_or_init(|| {
        let body = Lf4Font::from_bytes(COLOR_BODY_LF4).expect("color body lf4");
        let small = Lf4Font::from_bytes(COLOR_SMALL_LF4).expect("color small lf4");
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

pub struct DocModel {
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
    roller: RollerState<'static>,
    roller_ptr: bool,
    spin: SpinBoxState,
    pin: PinInputState<4>,
    ipv4: Ipv4InputState,
    hex: HexInputState,
    date: DatePickerState,
    time: TimePickerState,
    dur: DurationPickerState,
    repeat: WeekdayRepeatState,
    cal: CalendarState,
    ime_ctrl: ImeController<64>,
    rich_narrow: bool,
    rich_clicks: u16,
    rich_ptr: bool,
    gauge_val: i16,
    chart_mode: u8,
    chart_cursor: usize,
    wave: WaveformBuffer<24>,
    wave_phase: i32,
    wave_running: bool,
    table_sel: Option<usize>,
    vlist_offset: i32,
    vlist_sel: u32,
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
    scroll_sel: u32,
    scroll_pull: PullToRefresh,
    scroll_glow: OverscrollGlow,
    indev_val: i16,
    indev_chk: bool,
    theme_preset_idx: u8, // 0=Liuli,1=MD1,2=MD2,3=MD3,4=iOS,5=Fluent,6=Mono
    anim_kind_idx: usize,
    anim_page_num: u8,
    trans: PageTransition,
    font_script: u8, // 0=LF4 CJK+EN, 1=Arabic RTL, 2=Devanagari
    field: Option<TextField<'static>>,
    layout_sel: u8,
    tilt_deg: u8,
    glass_alpha: u8,
    glass_on: bool,
    stamp_hits: u16,
    dma_highlight_band: i32,
    mono_page: MonoPage<'static, { MENU_PAGE.node_count() }, 3, { MENU_PAGE.meters() }>,
    mono_frame: MonoFrame<128, 8>,
    mono_page_rev: [u32; 8],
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
        let ime_mode = if is_1bpp_micro(profile) {
            InputMode::EnLower
        } else {
            InputMode::ZhPinyin
        };
        let sheet_detents = if is_1bpp_micro(profile) {
            [0, 36, 52]
        } else if h <= 160 {
            [0, 68, 108]
        } else {
            [0, 78, 128]
        };
        let drawer_w = if is_1bpp_micro(profile) { 84 } else { 132 };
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
            roller: RollerState::new(&["48kHz", "96kHz", "192kHz", "PCM24", "DSD64", "FLAC"], 2, true),
            roller_ptr: false,
            spin: SpinBoxState::new(2450, 0, 3600, 10)
                .with_decimals(2)
                .with_digit_cursor(1)
                .with_suffix(" V")
                .with_buttons(!is_1bpp_micro(profile)),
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
            ime_ctrl: ImeController::with_editor(ime_mode, FixedTextEditor::from_text("liuli")),
            rich_narrow: false,
            rich_clicks: 0,
            rich_ptr: false,
            gauge_val: 72,
            chart_mode: 0,
            chart_cursor: 4,
            wave,
            wave_phase: 0,
            wave_running: true,
            table_sel: Some(1),
            vlist_offset: 0,
            vlist_sel: 1,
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
            sheet: BottomSheet::new(sheet_detents, OverlayPolicy::LightDismiss),
            drawer: NavigationDrawer::new(drawer_w, 480),
            toast_until: None,
            qr_payload_idx: 0,
            qr_ecc: QrEcc::Medium,
            qr,
            tx_val: 50,
            tx_rollback_err: 0,
            scroll_y: 0,
            scroll_sel: 0,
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
            layout_sel: 0,
            tilt_deg: 28,
            glass_alpha: 10,
            glass_on: true,
            stamp_hits: 0,
            dma_highlight_band: -1,
            mono_page: MonoPage::new(
                &MENU_PAGE,
                MonoStyle {
                    title: MonoFont::new(bold_8x13()).unwrap(),
                    body: MonoFont::new(medium_6x10()).unwrap(),
                    inset: 2,
                    gap: 3,
                    row_height: 13,
                    meter_height: 6,
                    title_leading: 1,
                },
                Rect::new(0, 0, 128, 64),
            ),
            mono_frame: MonoFrame::new(),
            mono_page_rev: [1; 8],
        };
        if m.uses_mono_page() {
            // Prime baseline at 0% & Display row silently, then launch the U545 bouncy entrance glide to 25% & Level.
            m.menu_level = 0;
            m.mono_page.set_reduced_motion(true);
            m.step_mono_page(InstantMs(0));
            with_menu(false, m.menu_level, m.menu_inverse, |menu| {
                m.mono_page.input(menu, RawInput::Nav(NavDir::Next), InstantMs(0));
            });
            m.step_mono_page(InstantMs(0));
            m.mono_page.set_reduced_motion(false);
            m.menu_level = 25;
            m.mono_page.invalidate_values();
            with_menu(false, m.menu_level, m.menu_inverse, |menu| {
                m.mono_page.input(menu, RawInput::Nav(NavDir::Prev), InstantMs(0));
            });
            m.step_mono_page(InstantMs(0));
        }
        if scene == SCENE_FONTS_I18N {
            m.rebuild_field(0);
        }
        m
    }

    fn uses_mono_page(&self) -> bool {
        is_1bpp_micro(self.profile) && matches!(self.scene, SCENE_HERO_U545 | SCENE_MENU | SCENE_MONO_XRAY)
    }

    fn step_mono_page(&mut self, now: InstantMs) -> bool {
        self.mono_page.invert(self.menu_inverse);
        let prev = self.mono_frame.0;
        let prefix = if self.scene == SCENE_HERO_U545 { "U545 " } else { "LIULI " };
        let vals = MenuValues::new(prefix, "Tap >  Hold OK  2s <", self.menu_level);
        let drew = with_menu(false, self.menu_level, self.menu_inverse, |menu| {
            self.mono_page.draw(&mut self.mono_frame, &vals, menu, now)
        });
        let mut any_diff = false;
        for p in 0..8 {
            if changed_columns(&prev[p], &self.mono_frame.0[p]).is_some() {
                self.mono_page_rev[p] = self.mono_page_rev[p].wrapping_add(1);
                any_diff = true;
            }
        }
        drew || any_diff
    }

    fn feed_mono_input(&mut self, input: RawInput, now: InstantMs) -> bool {
        let out = with_menu(false, self.menu_level, self.menu_inverse, |menu| {
            self.mono_page.input(menu, input, now)
        });
        match out {
            MenuOutcome::Action(Setting::Level(v)) => {
                self.menu_level = v;
                self.mono_page.invalidate_values();
            }
            MenuOutcome::Action(Setting::Invert(inv)) => {
                self.menu_inverse = inv;
                self.mono_page.invert(inv);
            }
            _ => {}
        }
        self.step_mono_page(now) || !matches!(out, MenuOutcome::Ignored)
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

    fn is_compact_h(&self) -> bool {
        !self.is_micro() && self.h <= 160
    }

    fn txt(&self, ascii: &'static str, zh: &'static str) -> &'static str {
        if self.is_mono_1bpp() { ascii } else { zh }
    }

    fn active_theme(&self) -> Theme {
        if self.scene == SCENE_THEMES {
            let v = if self.dark { ThemeVariant::Dark } else { ThemeVariant::Light };
            let font = if self.is_micro() { FontId::Small12 } else { FontId::Body16 };
            let base = match self.theme_preset_idx {
                1 => md1::theme(v, font),
                2 => md2::theme(v, font),
                3 => md3::theme(md3::SEED_PRESETS[0].1, v, font),
                4 => ios::theme(v, font),
                5 => fluent::theme(v, font),
                6 => mono::theme(v, font),
                _ => (if self.dark { Theme::DARK } else { Theme::LIGHT })
                    .with_typography(Typography::STANDARD.with_body(font)),
            };
            return match self.profile {
                PROF_OLED_1BPP | PROF_ST7565 => {
                    if self.theme_preset_idx == 6 {
                        apply_micro_metrics(base)
                    } else {
                        let mono_c = if self.dark { ColorScheme::MONO_DARK } else { ColorScheme::MONO_LIGHT };
                        apply_micro_metrics(
                            base.with_colors(mono_c)
                                .with_interaction(InteractionStyle::MONO)
                                .with_effects(EffectsConfig::FLAT.with_press_depth(true)),
                        )
                    }
                }
                PROF_EINK_SSD1680 => {
                    if self.theme_preset_idx == 6 {
                        base.with_density(Density::MONO_COMPACT)
                            .with_motion(Motion::REDUCED)
                            .with_effects(EffectsConfig::FLAT)
                    } else {
                        let mono_c = if self.dark { ColorScheme::MONO_DARK } else { ColorScheme::MONO_LIGHT };
                        base.with_colors(mono_c)
                            .with_density(Density::MONO_COMPACT)
                            .with_interaction(InteractionStyle::MONO)
                            .with_motion(Motion::REDUCED)
                            .with_effects(EffectsConfig::FLAT)
                    }
                }
                PROF_GRAY4 => base.with_color_mode(ColorMode::Grayscale).with_density(Density::MONO_COMPACT),
                PROF_ROUND_GC9A01 => base.with_density(Density::COMPACT),
                PROF_AMOLED if self.dark => {
                    let mut c = base.colors;
                    c.background = Rgb565::BLACK;
                    base.with_colors(c)
                }
                _ => base,
            };
        }

        match self.profile {
            PROF_OLED_1BPP => apply_micro_metrics(mono::theme(ThemeVariant::Dark, FontId::Small12)),
            PROF_ST7565 => apply_micro_metrics(mono::theme(ThemeVariant::Light, FontId::Small12)),
            PROF_EINK_SSD1680 => mono::theme(ThemeVariant::Light, FontId::Body16)
                .with_motion(Motion::REDUCED)
                .with_effects(EffectsConfig::FLAT),
            PROF_GRAY4 => {
                let t = (if self.dark { Theme::DARK } else { Theme::LIGHT })
                    .with_density(Density::MONO_COMPACT);
                let mut c = t.colors;
                if self.dark {
                    c.accent = rgb8(224, 224, 224);
                    c.focus = rgb8(255, 255, 255);
                    c.on_accent = rgb8(18, 18, 18);
                }
                t.with_colors(c).with_color_mode(ColorMode::Grayscale)
            }
            PROF_ROUND_GC9A01 => (if self.dark { Theme::DARK } else { Theme::LIGHT })
                .with_density(Density::COMPACT),
            PROF_AMOLED => {
                let mut t = Theme::DARK;
                t.colors.background = Rgb565::BLACK;
                t
            }
            _ => if self.dark { Theme::DARK } else { Theme::LIGHT },
        }
    }

    fn field_box_dims(&self) -> (u16, u16, u16) {
        let pad = if self.is_round() {
            72
        } else if self.is_micro() {
            6
        } else if self.is_compact_h() {
            12
        } else {
            16
        };
        let fw = self.w.saturating_sub(pad) as u16;
        let fh = if self.is_micro() { 22 } else if self.is_compact_h() { 32 } else { 40 };
        let px = if self.is_micro() { 13 } else if self.is_compact_h() { 16 } else { 18 };
        (fw, fh, px)
    }

    fn rebuild_field(&mut self, script: u8) {
        self.font_script = script;
        let text = match script {
            1 => "مرحبا / liuli",
            2 => "नमस्ते / liuli",
            _ => "琉璃演示 / liuli",
        };
        let t = self.active_theme();
        let faces = [SHOWCASE_TTF, EXAMPLE_TTF, ARABIC_TTF, DEVANAGARI_TTF]
            .into_iter()
            .filter_map(|b| ShapingFont::from_bytes(b, 0))
            .collect();
        let (fw, fh, px) = self.field_box_dims();
        self.field = TextField::new(
            text.into(),
            faces,
            FieldStyle {
                width: fw,
                height: fh,
                px,
                foreground: t.text,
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

pub enum DocMsg {
    Action(UiAction),
    Pointer(Key, PointerEvent),
    Scroll(Key, i32),
    MonoBack,
}

impl DocModel {
    fn effective_menu_theme(&self) -> Theme {
        let t = self.active_theme();
        if self.menu_inverse {
            match self.profile {
                PROF_EINK_SSD1680 => mono::theme(ThemeVariant::Dark, FontId::Body16)
                    .with_motion(Motion::REDUCED)
                    .with_effects(EffectsConfig::FLAT),
                PROF_GRAY4 => Theme::LIGHT
                    .with_color_mode(ColorMode::Grayscale)
                    .with_density(Density::MONO_COMPACT),
                _ => Theme::LIGHT.with_density(t.density),
            }
        } else {
            t
        }
    }
}

pub struct DocApp;

impl App for DocApp {
    type Model = DocModel;
    type Msg = DocMsg;

    const ADAPTIVE_LAYOUT: bool = true;
    const NESTED_SCROLL: bool = true;

    fn resolve_layout(m: &mut Self::Model, cx: &mut LayoutContext<'_>) -> bool {
        unsafe { doc_mono_invert(0, 0, 0, 0) };
        if m.uses_mono_page() {
            if cx.focus != Some(Key(998)) {
                cx.requested_focus = Some(Key(998));
            }
            return false;
        }
        if matches!(m.scene, SCENE_MENU | SCENE_HERO_U545 | SCENE_MONO_XRAY) {
            let t = m.effective_menu_theme();
            return with_menu(false, m.menu_level, m.menu_inverse, |menu| {
                menu.resolve_layout(&mut m.menu, t, cx)
            });
        }
        false
    }

    fn layout_committed(m: &mut Self::Model) {
        m.menu.layout_committed();
    }

    fn local_back(m: &Self::Model, focus: Option<Key>) -> Option<Self::Msg> {
        if m.uses_mono_page() && focus == Some(Key(998)) && m.mono_page.menu_state().depth() > 0 {
            return Some(DocMsg::MonoBack);
        }
        None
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
        if m.scene == SCENE_TEXTBOX_IME && key == Key(101) && m.ime_ctrl.editor.apply(input) {
            let _ = m.ime_ctrl.ime.clear_composing();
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
        if m.uses_mono_page() && m.mono_page.needs_frame() {
            let tick = m.now.saturating_add(16);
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
        if matches!(m.scene, SCENE_MENU | SCENE_HERO_U545 | SCENE_MONO_XRAY) && !m.uses_mono_page() {
            m.menu.bind_animation(MENU_KEY, f);
        }
    }

    fn on_timer(m: &mut Self::Model, now: InstantMs) -> Change {
        m.now = now;
        let mut changed = false;
        while unsafe { doc_has_cmd() } != 0 {
            let cmd = unsafe { doc_cmd_id() };
            let arg = unsafe { doc_cmd_arg() };
            if cmd == 91 && m.uses_mono_page() {
                m.mono_page.pressed(arg != 0, now);
                if m.step_mono_page(now) {
                    changed = true;
                }
                continue;
            }
            if cmd == 92 && m.uses_mono_page() {
                let raw = match arg {
                    0 => Some(RawInput::Nav(NavDir::Next)),
                    1 => Some(RawInput::Nav(NavDir::Prev)),
                    2 => Some(RawInput::Activate),
                    3 => Some(RawInput::Back),
                    _ => None,
                };
                if let Some(ev) = raw {
                    if arg == 2 {
                        m.mono_page.pressed(true, now);
                    }
                    if m.feed_mono_input(ev, now) {
                        changed = true;
                    }
                    if arg == 2 {
                        m.mono_page.pressed(false, now);
                        let _ = m.step_mono_page(now);
                    }
                }
                continue;
            }
            if cmd == 90 {
                continue;
            }
            changed = true;
            match m.scene {
                SCENE_BUTTON => if cmd == 1 { m.btn_variant_idx = (arg.clamp(0, 5)) as u8; } else if cmd == 2 { m.disabled_btn = arg != 0; }
                SCENE_THEMES => if cmd == 1 { m.theme_preset_idx = arg.clamp(0, 6) as u8; } else if cmd == 2 { m.dark = arg != 0; }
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
                    if cmd == 1 {
                        m.menu_inverse = arg != 0;
                        if m.uses_mono_page() {
                            m.mono_page.invert(m.menu_inverse);
                            let _ = m.step_mono_page(now);
                        }
                    } else if cmd == 2 {
                        m.menu_level = [25u8, 50, 75, 100][arg.clamp(0, 3) as usize];
                        if m.uses_mono_page() {
                            m.mono_page.invalidate_values();
                            let _ = m.step_mono_page(now);
                        }
                    }
                }
                _ => {}
            }
        }
        if m.uses_mono_page() && m.mono_page.needs_frame() && m.step_mono_page(now) {
            changed = true;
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
            SCENE_SLIDER => matches!(k, 103 | 104),
            SCENE_ARC_KNOB => k == 110 || k == 111,
            SCENE_DROPDOWN_ROLLER => k == 120 && matches!(ev.phase, PointerPhase::Down | PointerPhase::Cancel),
            SCENE_SPINBOX => k == 100,
            SCENE_SEGMENTED => matches!(k, 101 | 102 | 103),
            SCENE_DATETIME => matches!(k, 101 | 102 | 103 | 104),
            SCENE_CALENDAR => k == 100,
            SCENE_TEXTBOX_IME => matches!(k, 101 | 102),
            SCENE_RICHTEXT => k == 101 && matches!(ev.phase, PointerPhase::Down | PointerPhase::Up | PointerPhase::Cancel),
            SCENE_CHART => k == 101 && matches!(ev.phase, PointerPhase::Down | PointerPhase::Move),
            SCENE_OVERLAYS => m.overlay_mode == 2 && k == 942,
            SCENE_MENU | SCENE_HERO_U545 | SCENE_MONO_XRAY if m.uses_mono_page() => {
                k == 998 && matches!(ev.phase, PointerPhase::Down | PointerPhase::Up | PointerPhase::Cancel)
            }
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
            DocMsg::MonoBack => {
                if m.uses_mono_page() && m.feed_mono_input(RawInput::Back, now) {
                    Change::View
                } else {
                    Change::Unchanged
                }
            }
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
                SCENE_MENU | SCENE_HERO_U545 | SCENE_MONO_XRAY if m.uses_mono_page() && key == Key(998) => {
                    match ev.phase {
                        PointerPhase::Down => {
                            m.mono_page.pressed(true, now);
                            if m.step_mono_page(now) { Change::View } else { Change::Unchanged }
                        }
                        PointerPhase::Cancel => {
                            m.mono_page.pressed(false, now);
                            if m.step_mono_page(now) { Change::View } else { Change::Unchanged }
                        }
                        PointerPhase::Up => {
                            m.mono_page.pressed(false, now);
                            let depth = m.mono_page.menu_state().depth();
                            let ch = if ev.local.y < 14 {
                                if depth > 0 {
                                    m.feed_mono_input(RawInput::Back, now)
                                } else {
                                    m.menu_level = match m.menu_level {
                                        0..=24 => 25,
                                        25..=49 => 50,
                                        50..=74 => 75,
                                        75..=99 => 100,
                                        _ => 25,
                                    };
                                    m.mono_page.invalidate_values();
                                    m.step_mono_page(now)
                                }
                            } else if ev.local.y < 54 {
                                if depth > 0 && ev.local.y < 27 {
                                    m.feed_mono_input(RawInput::Back, now)
                                } else {
                                    let body_y = if depth > 0 { 27 } else { 14 };
                                    let row_y = ev.local.y.saturating_sub(body_y).saturating_add(m.mono_page.menu_state().offset());
                                    let target_idx = (row_y.max(0) / 13) as usize;
                                    let (cur_idx, count) = match (depth, m.mono_page.menu_state().selected()) {
                                        (0, Some(1)) => (0usize, 2usize),
                                        (0, _) => (1, 2),
                                        (1, Some(3)) => (0, 2),
                                        (1, Some(4)) => (1, 2),
                                        (1, Some(5)) => (0, 2),
                                        (1, Some(6)) => (1, 2),
                                        (2, Some(35)) => (0, 4),
                                        (2, Some(60)) => (1, 4),
                                        (2, Some(85)) => (2, 4),
                                        (2, Some(110)) => (3, 4),
                                        _ => (0, 2),
                                    };
                                    let target_idx = target_idx.min(count.saturating_sub(1));
                                    if target_idx == cur_idx {
                                        m.feed_mono_input(RawInput::Activate, now)
                                    } else if target_idx > cur_idx {
                                        let mut changed_any = false;
                                        for _ in 0..(target_idx - cur_idx) {
                                            changed_any |= m.feed_mono_input(RawInput::Nav(NavDir::Next), now);
                                        }
                                        changed_any
                                    } else {
                                        let mut changed_any = false;
                                        for _ in 0..(cur_idx - target_idx) {
                                            changed_any |= m.feed_mono_input(RawInput::Nav(NavDir::Prev), now);
                                        }
                                        changed_any
                                    }
                                }
                            } else {
                                let raw = if ev.local.x >= 92 {
                                    RawInput::Back
                                } else if ev.local.x >= 44 {
                                    RawInput::Activate
                                } else {
                                    RawInput::Nav(NavDir::Next)
                                };
                                m.feed_mono_input(raw, now)
                            };
                            if ch || m.step_mono_page(now) { Change::View } else { Change::Unchanged }
                        }
                        PointerPhase::Move => Change::Unchanged,
                    }
                }
                SCENE_SLIDER => {
                    if key == Key(103) {
                        if m.range.on_pointer(ev.size, ev) { Change::View } else { Change::Unchanged }
                    } else if matches!(ev.phase, PointerPhase::Down | PointerPhase::Move) {
                        let pad = 6i32;
                        let uw = (ev.size.width as i32 - pad * 2).max(1);
                        let rel = (ev.local.x - pad).clamp(0, uw);
                        let next_k = (2700 + ((rel as i64 * (6500 - 2700) + uw as i64 / 2) / uw as i64) as i16).clamp(2700, 6500);
                        if next_k != m.kelvin {
                            m.kelvin = next_k;
                            Change::View
                        } else {
                            Change::Unchanged
                        }
                    } else {
                        Change::Unchanged
                    }
                }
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
                SCENE_DROPDOWN_ROLLER => {
                    if ev.phase == PointerPhase::Cancel {
                        m.roller_ptr = false;
                        Change::Unchanged
                    } else if ev.phase == PointerPhase::Down {
                        m.roller_ptr = true;
                        let step = if ev.local.y < (ev.size.height as i32) / 3 { -1 } else { 1 };
                        if m.roller.step(step) { Change::View } else { Change::Unchanged }
                    } else {
                        Change::Unchanged
                    }
                }
                SCENE_SPINBOX => {
                    if m.spin.on_pointer(ev.size, ev) { Change::View } else { Change::Unchanged }
                }
                SCENE_SEGMENTED => {
                    let ch = match key.0 {
                        101 => m.pin.on_pointer(ev.size, ev),
                        103 => m.hex.on_pointer(ev.size, ev),
                        _ => m.ipv4.on_pointer(ev.size, ev),
                    };
                    if ch { Change::View } else { Change::Unchanged }
                }
                SCENE_DATETIME => {
                    let ch = match key.0 {
                        101 => m.date.on_pointer(ev.size, ev),
                        102 => m.time.on_pointer(ev.size, ev),
                        103 => {
                            if ev.phase == PointerPhase::Down && ev.size.width > 0 {
                                let col = ((ev.local.x.max(0) as usize * 3) / ev.size.width as usize).min(2) as u8;
                                m.dur.active_field = col;
                                let step = if ev.local.y < (ev.size.height as i32) / 2 { 1 } else { -1 };
                                m.dur.step(step)
                            } else {
                                false
                            }
                        }
                        _ => m.repeat.on_pointer(ev.size, ev),
                    };
                    if ch { Change::View } else { Change::Unchanged }
                }
                SCENE_CALENDAR => {
                    if m.cal.on_pointer(ev.size, ev) { Change::View } else { Change::Unchanged }
                }
                SCENE_TEXTBOX_IME => {
                    if key == Key(102) {
                        let rev = m.ime_ctrl.ime.revision();
                        let (ch, done) = m.ime_ctrl.on_keyboard_pointer(&DEFAULT_PINYIN_DICT, ev);
                        if ch || done || m.ime_ctrl.ime.revision() != rev {
                            return Change::View;
                        }
                    } else {
                        let font = if m.is_micro() { medium_6x10() } else { color_fonts().get(FontId::Body16).clone() };
                        if m.ime_ctrl.on_textbox_pointer(ev, Some(&font)) {
                            return Change::View;
                        }
                    }
                    Change::Unchanged
                }
                SCENE_RICHTEXT => {
                    match ev.phase {
                        PointerPhase::Down => {
                            m.rich_ptr = true;
                            Change::Unchanged
                        }
                        PointerPhase::Cancel => {
                            m.rich_ptr = false;
                            Change::Unchanged
                        }
                        PointerPhase::Up => {
                            m.rich_ptr = true;
                            m.rich_clicks += 1;
                            m.rich_narrow = !m.rich_narrow;
                            Change::View
                        }
                        PointerPhase::Move => Change::Unchanged,
                    }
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
                    let (dd_ch, _) = m.dropdown.on_action(ev, Key(102), Key(103), 110, 4);
                    if matches!(dd_ch, Change::View) {
                        return Change::View;
                    }
                    if ev.key == Key(120) {
                        if ev.kind == ActionKind::Activate && m.roller_ptr {
                            m.roller_ptr = false;
                            return Change::Unchanged;
                        }
                        if m.roller.handle_action(ev.kind) {
                            return Change::View;
                        }
                    }
                    Change::Unchanged
                }
                SCENE_SPINBOX => {
                    if ev.kind == ActionKind::Activate {
                        match ev.key.0 {
                            101 => if m.spin.on_action(UiAction { key: Key(100), kind: ActionKind::Adjust(-1) }) { return Change::View; },
                            102 => if m.spin.on_action(UiAction { key: Key(100), kind: ActionKind::Adjust(1) }) { return Change::View; },
                            103 => { m.spin.cycle_digit_cursor(3); return Change::View; }
                            _ => {}
                        }
                    }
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
                    if ev.key == Key(102) {
                        match ev.kind {
                            ActionKind::Nav(dir) => {
                                if m.ime_ctrl.on_keyboard_nav(&DEFAULT_PINYIN_DICT, dir) {
                                    return Change::View;
                                }
                            }
                            kind => {
                                let rev = m.ime_ctrl.ime.revision();
                                let (ch, done) = m.ime_ctrl.on_keyboard_action(&DEFAULT_PINYIN_DICT, kind);
                                if ch || done || m.ime_ctrl.ime.revision() != rev {
                                    return Change::View;
                                }
                            }
                        }
                        return Change::Unchanged;
                    }
                    if let ActionKind::Activate = ev.kind {
                        match ev.key.0 {
                            103 => {
                                let next = match m.ime_ctrl.ime.mode() {
                                    InputMode::EnLower => InputMode::ZhPinyin,
                                    InputMode::ZhPinyin => InputMode::ZhT9,
                                    InputMode::ZhT9 => InputMode::Numeric,
                                    _ => InputMode::EnLower,
                                };
                                m.ime_ctrl.ime.set_mode(next);
                                return Change::View;
                            }
                            104 | 108 => {
                                m.ime_ctrl.editor.clear();
                                let _ = m.ime_ctrl.cancel_preedit();
                                return Change::View;
                            }
                            105 => {
                                let _ = m.ime_ctrl.editor.apply(TextInput::Commit("OK"));
                                let _ = m.ime_ctrl.ime.clear_composing();
                                return Change::View;
                            }
                            106 => {
                                let _ = m.ime_ctrl.editor.apply(TextInput::Commit("1"));
                                let _ = m.ime_ctrl.ime.clear_composing();
                                return Change::View;
                            }
                            107 => {
                                let _ = m.ime_ctrl.editor.apply(TextInput::Backspace);
                                let _ = m.ime_ctrl.ime.clear_composing();
                                return Change::View;
                            }
                            _ => {}
                        }
                    }
                    Change::Unchanged
                }
                SCENE_RICHTEXT => {
                    if ev.key == Key(101) && ev.kind == ActionKind::Activate {
                        if m.rich_ptr {
                            m.rich_ptr = false;
                            return Change::Unchanged;
                        }
                        m.rich_clicks += 1;
                        m.rich_narrow = !m.rich_narrow;
                        return Change::View;
                    }
                    Change::Unchanged
                }
                SCENE_GAUGE => {
                    if ev.key == Key(101) {
                        match ev.kind {
                            ActionKind::Adjust(d) => {
                                m.gauge_val = (m.gauge_val + d * 5).clamp(0, 100);
                                return Change::View;
                            }
                            ActionKind::Activate => {
                                m.gauge_val = (m.gauge_val + 15) % 101;
                                return Change::View;
                            }
                            _ => {}
                        }
                    }
                    Change::Unchanged
                }
                SCENE_CHART => {
                    if ev.kind == ActionKind::Activate {
                        m.chart_mode = (m.chart_mode + 1) % 3;
                        Change::View
                    } else if let ActionKind::Adjust(d) = ev.kind {
                        m.chart_cursor = (m.chart_cursor as isize + d as isize).rem_euclid(8) as usize;
                        Change::View
                    } else {
                        Change::Unchanged
                    }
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
                        if ev.key.0 >= 1000 {
                            m.vlist_sel = ev.key.0 - 1000;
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
                    if m.uses_mono_page() {
                        let res = match ev.kind {
                            ActionKind::Activate if ev.key == Key(998) => m.feed_mono_input(RawInput::Activate, now),
                            ActionKind::Dismiss => m.feed_mono_input(RawInput::Back, now),
                            ActionKind::Adjust(d) => m.feed_mono_input(RawInput::Nav(if d >= 0 { NavDir::Next } else { NavDir::Prev }), now),
                            _ => false,
                        };
                        return if res { Change::View } else { Change::Unchanged };
                    }
                    let t = m.effective_menu_theme();
                    match with_menu(false, m.menu_level, m.menu_inverse, |menu| {
                        let mut menu = menu;
                        menu.motion = (!t.motion.reduced).then_some(t.motion.page);
                        menu.handle(&mut m.menu, ev, t, now)
                    }) {
                        MenuOutcome::Action(Setting::Level(v)) => { m.menu_level = v; Change::View }
                        MenuOutcome::Action(Setting::Invert(inv)) => { m.menu_inverse = inv; Change::View }
                        MenuOutcome::Navigated => Change::View,
                        _ => Change::Unchanged,
                    }
                }
                SCENE_HMI => {
                    if ev.key == Key(220) {
                        if let ActionKind::SetValue(v) = ev.kind {
                            m.wizard_step = v.clamp(0, 2) as u8;
                            return Change::View;
                        }
                    }
                    if ev.kind == ActionKind::Activate {
                        match ev.key.0 {
                            200 => m.accordion_open = !m.accordion_open,
                            210 => m.tree_expanded = !m.tree_expanded,
                            220 => m.wizard_step = (m.wizard_step + 1) % 3,
                            250 => m.form_toggle = !m.form_toggle,
                            281..=283 => m.wizard_step = (ev.key.0 - 281) as u8,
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
                    if m.overlay_mode == 3 {
                        let items = [
                            (Key(955), TextRef::Static(if m.is_micro() { "Dash" } else { "Dashboard" }), IconKind::Gauge),
                            (Key(956), TextRef::Static("Close"), IconKind::Check),
                        ];
                        let ch = m.drawer.handle_action(Key(951), &items, ev, now);
                        if matches!(ch, Change::View) {
                            if !m.drawer.open {
                                m.overlay_mode = 0;
                                m.toast_until = Some(now.saturating_add(1200));
                            }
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
                            931 | 932 => { m.overlay_mode = 0; m.toast_until = Some(now.saturating_add(1200)); }
                            945 => { m.sheet.close(now); m.overlay_mode = 0; m.toast_until = Some(now.saturating_add(1200)); }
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
                SCENE_LAYOUT if ev.kind == ActionKind::Activate => {
                    if (101..=103).contains(&ev.key.0) {
                        m.layout_sel = (ev.key.0 - 101) as u8;
                        return Change::View;
                    }
                    Change::Unchanged
                }
                SCENE_SCROLLING if ev.kind == ActionKind::Activate => {
                    if (510..=517).contains(&ev.key.0) {
                        m.scroll_sel = ev.key.0 - 510;
                        return Change::View;
                    }
                    Change::Unchanged
                }
                SCENE_INDEV_FOCUS => {
                    match (ev.key.0, ev.kind) {
                        (101, ActionKind::Activate | ActionKind::Toggle) => { m.indev_chk = !m.indev_chk; Change::View }
                        (102, ActionKind::SetValue(v)) => { m.indev_val = v; Change::View }
                        (102, ActionKind::Adjust(d)) => { m.indev_val = (m.indev_val + d * 5).clamp(0, 100); Change::View }
                        (103, ActionKind::Activate) => { m.indev_val = 45; m.indev_chk = true; Change::View }
                        _ => Change::Unchanged,
                    }
                }
                SCENE_THEMES => {
                    if ev.key == Key(113) && matches!(ev.kind, ActionKind::Toggle | ActionKind::Activate) {
                        m.toggle_a = !m.toggle_a;
                        return Change::View;
                    }
                    if ev.kind == ActionKind::Activate {
                        if (101..=107).contains(&ev.key.0) {
                            m.theme_preset_idx = (ev.key.0 - 101) as u8;
                            return Change::View;
                        }
                        if ev.key == Key(108) { m.dark = !m.dark; return Change::View; }
                        if ev.key == Key(109) { m.theme_preset_idx = (m.theme_preset_idx + 1) % 7; return Change::View; }
                        if ev.key == Key(112) { m.toggle_a = !m.toggle_a; return Change::View; }
                    }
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
                SCENE_DMA_BANDS if ev.kind == ActionKind::Activate && ev.key == Key(102) => {
                    m.dma_highlight_band = match m.dma_highlight_band {
                        -1 => 1,
                        1 => 3,
                        _ => -1,
                    };
                    Change::View
                }
                _ => Change::Unchanged,
            },
        }
    }

    fn view(m: &Self::Model) -> impl Scene {
        let theme = m.active_theme();
        let pad: u16 = if m.is_round() {
            36
        } else if m.uses_mono_page() {
            0
        } else if m.is_micro() {
            3
        } else if m.is_compact_h() {
            6
        } else {
            8
        };
        let scene_id = m.scene;
        layout(
            Key(1),
            NodeProps::new()
                .size(Length::Fill(1), Length::Fill(1))
                .padding(EdgeInsets::all(pad))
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
        if m.uses_mono_page() {
            if key == Key(998) {
                return Ok(());
            }
            if (990..=997).contains(&key.0) {
                let page = (key.0 - 990) as usize;
                let (bg_col, ink_col) = if m.profile == PROF_ST7565 {
                    (Rgb565::WHITE, Rgb565::BLACK)
                } else {
                    (Rgb565::BLACK, Rgb565::WHITE)
                };
                canvas.fill(Rect::new(0, 0, 128, 8), bg_col)?;
                for bit in 0..8usize {
                    let mask = 1u8 << bit;
                    let mut col = 0usize;
                    while col < 128 {
                        if (m.mono_frame.0[page][col] & mask) != 0 {
                            let start = col;
                            while col < 128 && (m.mono_frame.0[page][col] & mask) != 0 {
                                col += 1;
                            }
                            canvas.fill(Rect::new(start as i32, bit as i32, (col - start) as u32, 1), ink_col)?;
                        } else {
                            col += 1;
                        }
                    }
                }
                return Ok(());
            }
        }
        let st = canvas.state;
        match (m.scene, key.0) {
            (SCENE_SWITCH_CHECK, 103) => paint_checkbox(props, st, canvas),
            (SCENE_SWITCH_CHECK, 104..=106) => paint_radio(props, st, canvas),
            (SCENE_SLIDER, 103) => paint_range_slider(m.range, props, st, canvas),
            (SCENE_SLIDER, 104) => paint_color_temp_slider(props, st, canvas),
            (SCENE_ARC_KNOB, 110..=111) => paint_arc_knob(props, st, canvas),
            (SCENE_DROPDOWN_ROLLER, 120) => paint_roller(m.roller, props, st, canvas),
            (SCENE_SPINBOX, 100) => paint_spin_box(m.spin, props, st, canvas),
            (SCENE_SEGMENTED, 101) => paint_pin_input(&m.pin, props, st, canvas),
            (SCENE_SEGMENTED, 102) => paint_ipv4_input(m.ipv4, props, st, canvas),
            (SCENE_SEGMENTED, 103) => paint_hex_input(m.hex, props, st, canvas),
            (SCENE_DATETIME, 101) => paint_date_picker(m.date, props, st, canvas),
            (SCENE_DATETIME, 102) => paint_time_picker(m.time, props, st, canvas),
            (SCENE_DATETIME, 103) => paint_duration_picker(m.dur, props, st, canvas),
            (SCENE_DATETIME, 104) => paint_weekday_repeat(m.repeat, None, props, st, canvas),
            (SCENE_CALENDAR, 100) => paint_calendar(m.cal, props, st, canvas),
            (SCENE_TEXTBOX_IME, 101) => paint_text_box(&m.ime_ctrl.editor, props, st, canvas),
            (SCENE_TEXTBOX_IME, 102) => paint_soft_keyboard(&m.ime_ctrl.ime, &DEFAULT_PINYIN_DICT, props, canvas),
            (SCENE_RICHTEXT, 101) => {
                let t = m.active_theme();
                let spans = [
                    TextSpan::badge("OK", t.on_accent, t.accent),
                    TextSpan::new(" Node ").with_icon(IconKind::Gauge).with_bold(true),
                    TextSpan::new("v1.0 ").with_strikethrough(true),
                    TextSpan::new("Inspect").with_underline(true).with_link(1),
                ];
                paint_rich_text_with(&spans, RichTextOptions::DEFAULT, props, canvas)
            }
            (SCENE_GAUGE, 101) => {
                let d = if m.is_micro() { 40 } else if m.is_round() { 58 } else if m.is_compact_h() { 70 } else { 86 };
                paint_gauge(GaugeSpec { min: 0, max: 100, value: m.gauge_val, ticks: 9, diameter: d, label: TextRef::Static("RPM") }, props, canvas)
            }
            (SCENE_GAUGE, 102) => paint_segmented_arc_gauge((m.gauge_val / 10).max(1) as u8, 10, 6, 8, if m.is_micro() { "LD" } else { "LOAD" }, props, canvas),
            (SCENE_GAUGE, 103) => paint_meter(props, canvas),
            (SCENE_GAUGE, 104) => paint_spinner(m.now, props, canvas),
            (SCENE_CHART, 101) => {
                let s0 = ChartSeries { name: "CH1", color: props.accent, values: &[18, 42, 65, 55, 84, 72, 68, 78] };
                let s1 = ChartSeries { name: "CH2", color: rgb8(245, 158, 11), values: &[30, 28, 36, 48, 52, 60, 46, 54] };
                match m.chart_mode {
                    1 => paint_area_chart(s0, ChartAxisSpec::DEFAULT, props, canvas),
                    2 => paint_donut_chart(
                        &[DonutSlice { label: "DMA", value: 62, color: props.accent }, DonutSlice { label: "CPU", value: 38, color: rgb8(245, 158, 11) }],
                        55,
                        "62%",
                        props,
                        canvas,
                    ),
                    _ => paint_telemetry_chart(
                        &[s0, s1],
                        ChartAxisSpec::DEFAULT.with_auto_range(true).with_unit("%"),
                        Some(ThresholdBand::new(rgb8(239, 68, 68)).with_upper(80).with_lower(20)),
                        ChartCursor { sample_index: Some(m.chart_cursor) },
                        props,
                        canvas,
                    ),
                }
            }
            (SCENE_WAVEFORM, 101) => paint_waveform(&m.wave, -100, 100, true, props, canvas),
            (SCENE_WAVEFORM, 102) => paint_vu_meter(u16::from(m.wave.peak_hold.clamp(0, 100) as u8), 100, 88, 10, false, props, canvas),
            (SCENE_WAVEFORM, 103) => paint_status_grid(2, 4, &[20, 65, 92, 40, 80, 15, 55, 70], 0, 100, rgb8(34, 197, 94), rgb8(239, 68, 68), props, canvas),
            (SCENE_HMI, 210) => paint_tree_row(TreeNodeSpec::new(TextRef::Static("Sensor Bus"), 1).with_children(true, m.tree_expanded).with_selected(m.tree_expanded), props, st, canvas),
            (SCENE_HMI, 220) => paint_wizard_steps(&["Init", "Cal", "Run"], m.wizard_step, 0, props, canvas),
            (SCENE_QRCODE, 100) => paint_qr_code(&m.qr, if m.is_micro() { 1 } else { 2 }, props, canvas),
            (SCENE_TRANSACTIONS, 103) => paint_meter(props, canvas),
            (SCENE_IMAGES_LAYERS, 100) => {
                let sz = canvas.size();
                let bmp = cassette_bmp();
                let mut bw = sz.width.min(180);
                let mut bh = bw * 136 / 240;
                if bh > sz.height && sz.height > 0 {
                    bh = sz.height;
                    bw = (bh * 240 / 136).min(sz.width).max(1);
                }
                if bw > 0 && bh > 0 {
                    canvas.bitmap(Rect::new(((sz.width - bw) / 2) as i32, ((sz.height - bh) / 2) as i32, bw, bh), bmp, m.tilt_deg, 15)
                } else {
                    Ok(())
                }
            }
            (SCENE_DMA_BANDS, 101) => {
                let d = if m.is_micro() { 44 } else { 70 };
                paint_gauge(GaugeSpec { min: 0, max: 100, value: 64, ticks: 8, diameter: d, label: TextRef::Static("DMA") }, props, canvas)
            }
            (SCENE_DMA_BANDS, 102) => {
                paint_waveform(&m.wave, -100, 100, true, props, canvas)?;
                if m.dma_highlight_band >= 0 {
                    let band_y = m.dma_highlight_band * 8;
                    let sz = canvas.size();
                    if band_y >= 0 && (band_y as u32) < sz.height {
                        let band_h = 16u32.min(sz.height.saturating_sub(band_y as u32));
                        if band_h >= 2 && sz.width > 4 {
                            let h_col = if canvas.is_monochrome() { props.fg } else { props.focus_color };
                            canvas.stroke_rect(Rect::new(1, band_y, sz.width - 2, band_h), h_col, 1)?;
                        }
                    }
                }
                Ok(())
            }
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
    let vars = [
        (ButtonVariant::Primary, "Primary"),
        (ButtonVariant::Secondary, "Secondary"),
        (ButtonVariant::Outline, "Outline"),
        (ButtonVariant::Ghost, "Ghost"),
        (ButtonVariant::Danger, "Danger"),
        (ButtonVariant::Surface, "Surface"),
    ];
    let idx = (m.btn_variant_idx as usize) % vars.len();
    if m.is_micro() {
        return ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(2), |c| {
            let lbl = c.raw().text_fmt(format_args!("{} #{} ({})", vars[idx].1, m.btn_hits, if m.disabled_btn { "OFF" } else { "ON" }))?;
            c.label(Key(100), t.caption().text(lbl))?;
            c.row(Key(20), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(3), |r| {
                let b0 = t.button_state(vars[idx].0, !m.disabled_btn);
                r.raw().button(Key(101 + idx as u32), NodeProps { checked: !m.disabled_btn, text: TextRef::Static(vars[idx].1), ..b0 })?;
                let d_idx = if idx == 4 { 0 } else { 4 };
                r.raw().button(Key(101 + d_idx as u32), NodeProps { checked: false, text: TextRef::Static(vars[d_idx].1), ..t.button(vars[d_idx].0) })
            })?;
            c.row(Key(30), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(3).align_cross(Align::Center), |r| {
                r.raw().button(Key(107), NodeProps { checked: m.disabled_btn, text: TextRef::Static(if m.disabled_btn { "Enable" } else { "Disable" }), ..t.button(ButtonVariant::Outline) })?;
                badge_button(r.raw(), [Key(108), Key(109), Key(110)], TextRef::Static("Alarm"), TextRef::Static("12"), t.danger, t)
            })
        });
    }
    let compact = m.is_compact_h();
    let round = m.is_round();
    let cols = if round { 2 } else { 3 };
    let gap = if compact { 3 } else if round { 4 } else { 6 };
    let btn_h = if compact { 22 } else if round { 24 } else { 28 };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(gap), |c| {
        let status = c.raw().text_fmt(format_args!("{} #{} ({})", vars[idx].1, m.btn_hits, if m.disabled_btn { "OFF" } else { "ON" }))?;
        c.label(Key(100), t.caption().text(status))?;
        c.grid(Key(20), cols, NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(gap), |g| {
            for (i, (v, name)) in vars.into_iter().enumerate() {
                let is_sel = idx == i;
                let en = !(m.disabled_btn && is_sel);
                let base = t.button_state(v, en);
                g.raw().button(
                    Key(101 + i as u32),
                    NodeProps {
                        width: Length::Fill(1),
                        height: Length::Px(btn_h),
                        padding: EdgeInsets::symmetric(4, 2),
                        checked: is_sel && en,
                        text: TextRef::Static(name),
                        ..base
                    },
                )?;
            }
            Ok(())
        })?;
        c.row(Key(30), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(gap).align_cross(Align::Center), |r| {
            r.raw().button(
                Key(107),
                NodeProps {
                    width: Length::Fill(1),
                    height: Length::Px(btn_h),
                    checked: m.disabled_btn,
                    text: TextRef::Static(if m.disabled_btn { "Enable" } else { "Disable" }),
                    ..t.button(ButtonVariant::Outline)
                },
            )?;
            badge_button(r.raw(), [Key(108), Key(109), Key(110)], TextRef::Static("Alarms"), TextRef::Static("12"), t.danger, t)
        })
    })
}

fn view_switch_check(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    if m.is_micro() {
        return ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(3), |c| {
            c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(4).align_cross(Align::Center), |r| {
                r.raw().row(Key(201), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(3).align_cross(Align::Center), |a| {
                    a.label(Key(211), NodeProps::new().width(Length::Fill(1)).height(Length::Content).fg(t.text).font(t.font()).text(TextRef::Static("Auto")))?;
                    a.toggle(Key(101), t.toggle(m.toggle_a))
                })?;
                r.raw().row(Key(202), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(3).align_cross(Align::Center), |b| {
                    b.label(Key(212), NodeProps::new().width(Length::Fill(1)).height(Length::Content).fg(t.text).font(t.font()).text(TextRef::Static("Sync")))?;
                    b.toggle(Key(102), t.toggle(m.toggle_b))
                })
            })?;
            checkbox(c.raw(), Key(103), TextRef::Static("Write Lock"), m.chk_a, t)?;
            c.row(Key(13), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(2), |r| {
                for (i, lbl) in ["Lo", "Md", "Hi"].into_iter().enumerate() {
                    radio(r.raw(), Key(104 + i as u32), TextRef::Static(lbl), m.radio_idx as usize == i, t)?;
                }
                Ok(())
            })
        });
    }
    let gap = if m.is_compact_h() { 3 } else if m.is_round() { 4 } else { 6 };
    let r_labels = if m.w < 200 { ["Lo", "Mid", "Hi"] } else { ["Slow", "Mid", "Fast"] };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(gap), |c| {
        c.toggle_row(Key(11), Key(201), Key(101), TextRef::Static(m.txt("Auto Sync", "自动同步")), m.toggle_a)?;
        c.toggle_row(Key(12), Key(202), Key(102), TextRef::Static(m.txt("High Contrast", "高对比模式")), m.toggle_b)?;
        checkbox(c.raw(), Key(103), TextRef::Static(m.txt("Write Protect", "锁定关键参数")), m.chk_a, t)?;
        c.row(Key(13), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(4), |r| {
            for (i, lbl) in r_labels.into_iter().enumerate() {
                radio(r.raw(), Key(104 + i as u32), TextRef::Static(lbl), m.radio_idx as usize == i, t)?;
            }
            Ok(())
        })
    })
}

fn view_slider(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let gap = if m.is_micro() || m.is_compact_h() { 2 } else if m.is_round() { 4 } else { 8 };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(gap), |c| {
        let lbl = if m.is_micro() {
            c.raw().text_fmt(format_args!("V={} R={}-{}", m.slider_val, m.range.low, m.range.high))?
        } else {
            c.raw().text_fmt(format_args!("V={} R={}-{} {}K", m.slider_val, m.range.low, m.range.high, m.kelvin))?
        };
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
    let d: u16 = if m.is_micro() {
        42
    } else if m.is_round() {
        68
    } else if m.is_compact_h() {
        82
    } else {
        96
    };
    let gap = if m.is_micro() { 2 } else { 6 };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(gap).align_cross(Align::Center), |c| {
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
    let micro_opts = [TextRef::Static("9600"), TextRef::Static("115k"), TextRef::Static("921k"), TextRef::Static("1.5M")];
    let full_opts = [TextRef::Static("9600 bps"), TextRef::Static("115200 bps"), TextRef::Static("921600 bps"), TextRef::Static("1.5 Mbps")];
    if m.is_micro() {
        return ui.row(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(4).align_cross(Align::Center), |r| {
            r.column(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(3), |left| {
                left.label(Key(101), t.caption().text(TextRef::Static("UART Baud")))?;
                dropdown(left.raw(), [Key(102), Key(103), Key(104)], 110, &micro_opts, m.dropdown, t)
            })?;
            roller(r.raw(), Key(120), Length::Px(54), 54, m.roller, t)
        });
    }
    let roller_w = if m.is_round() { 68 } else { 108 };
    let roller_h = if m.is_compact_h() { 108 } else { 116 };
    ui.row(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(if m.is_round() { 6 } else { 10 }).align_cross(Align::Center), |r| {
        r.column(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(6), |left| {
            left.label(Key(101), t.caption().text(TextRef::Static(if m.is_round() { "UART Baud" } else { "UART Baud (Dropdown)" })))?;
            dropdown(left.raw(), [Key(102), Key(103), Key(104)], 110, &full_opts, m.dropdown, t)
        })?;
        roller(r.raw(), Key(120), Length::Px(roller_w), roller_h, m.roller, t)
    })
}

fn view_spinbox(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(if m.is_micro() { 3 } else { 8 }).justify(Justify::Center), |c| {
        let mut buf = [0u8; 24];
        let txt = format_fixed_decimal(&mut buf, m.spin.value, m.spin.decimals, "", " V");
        let lbl = if m.is_micro() {
            c.raw().text_fmt(format_args!("{} (d={})", txt, m.spin.cursor_digit.unwrap_or(0)))?
        } else {
            c.raw().text_fmt(format_args!("Target: {} (pow10={:?})", txt, m.spin.cursor_digit.unwrap_or(0)))?
        };
        c.label(Key(99), t.caption().text(lbl))?;
        spin_box(c.raw(), Key(100), m.spin, Length::Fill(1), t)?;
        if m.is_micro() {
            c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(3), |r| {
                r.raw().button(Key(101), NodeProps { text: TextRef::Static("-1"), ..t.button(ButtonVariant::Outline) })?;
                r.raw().button(Key(102), NodeProps { text: TextRef::Static("+1"), ..t.button(ButtonVariant::Outline) })?;
                r.raw().button(Key(103), NodeProps { text: TextRef::Static("Digit"), ..t.button(ButtonVariant::Secondary) })
            })?;
        }
        Ok(())
    })
}

fn view_segmented(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(if m.is_compact_h() { 3 } else { 4 }).justify(Justify::Center), |c| {
        if m.is_micro() {
            ipv4_input(c.raw(), Key(102), m.ipv4, Length::Fill(1), t)?;
            return hex_input(c.raw(), Key(103), m.hex, Length::Fill(1), t);
        }
        pin_input(c.raw(), Key(101), &m.pin, Length::Fill(1), t)?;
        ipv4_input(c.raw(), Key(102), m.ipv4, Length::Fill(1), t)?;
        hex_input(c.raw(), Key(103), m.hex, Length::Fill(1), t)
    })
}

fn view_datetime(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    if m.is_micro() {
        return ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(4).justify(Justify::Center), |c| {
            date_picker(c.raw(), Key(101), m.date, Length::Fill(1), 24, t)?;
            weekday_repeat(c.raw(), Key(104), m.repeat, Length::Fill(1), t)
        });
    }
    let compact = m.is_compact_h() || m.is_round();
    let picker_h: u16 = if compact { 52 } else { 70 };
    let gap = if compact { 3 } else { 6 };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(gap).justify(Justify::Center), |c| {
        c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Px(u32::from(picker_h) + 2)).gap(gap), |r| {
            date_picker(r.raw(), Key(101), m.date, Length::Fill(1), picker_h, t)?;
            time_picker(r.raw(), Key(102), m.time, Length::Fill(1), picker_h, t)
        })?;
        duration_picker(c.raw(), Key(103), m.dur, Length::Fill(1), t)?;
        weekday_repeat(c.raw(), Key(104), m.repeat, Length::Fill(1), t)
    })
}

fn view_calendar(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    if m.is_micro() {
        return calendar(ui.raw(), Key(100), m.cal, Length::Fill(1), 56, t);
    }
    let cal_h = if m.is_compact_h() { 108 } else if m.is_round() { 130 } else { 150 };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(4), |c| {
        let lbl = c.raw().text_fmt(format_args!("{:04}-{:02}-{:02}", m.cal.selected.year, m.cal.selected.month, m.cal.selected.day))?;
        c.label(Key(99), t.caption().text(lbl))?;
        calendar(c.raw(), Key(100), m.cal, Length::Fill(1), cal_h, t)
    })
}

fn view_textbox_ime(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    if m.is_micro() {
        return ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(3), |c| {
            text_box_with_focus(c.raw(), Key(101), &m.ime_ctrl.editor, "input...", true, t)?;
            let lbl = c.raw().text_fmt(format_args!("Text ({} ch)", m.ime_ctrl.editor.text().chars().count()))?;
            c.label(Key(109), t.caption().text(lbl))?;
            c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(2), |r| {
                r.raw().button(Key(105), NodeProps { padding: EdgeInsets::symmetric(2, 1), text: TextRef::Static("+OK"), ..t.button(ButtonVariant::Secondary) })?;
                r.raw().button(Key(106), NodeProps { padding: EdgeInsets::symmetric(2, 1), text: TextRef::Static("+1"), ..t.button(ButtonVariant::Secondary) })?;
                r.raw().button(Key(107), NodeProps { padding: EdgeInsets::symmetric(2, 1), text: TextRef::Static("Bs"), ..t.button(ButtonVariant::Outline) })?;
                r.raw().button(Key(108), NodeProps { padding: EdgeInsets::symmetric(2, 1), text: TextRef::Static("Clr"), ..t.button(ButtonVariant::Outline) })
            })
        });
    }
    let row_h = if m.is_compact_h() { 26 } else { 32 };
    let kb_h = if m.is_compact_h() { 96 } else if m.is_round() { 116 } else { 132 };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(4), |c| {
        c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Px(row_h)).gap(4), |r| {
            text_box_with_focus(r.raw(), Key(101), &m.ime_ctrl.editor, "input...", true, t)?;
            let mode_lbl = match m.ime_ctrl.ime.mode() {
                InputMode::ZhPinyin => "CN",
                InputMode::ZhT9 => "T9",
                InputMode::Numeric => "123",
                _ => "abc",
            };
            r.raw().button(Key(103), NodeProps { width: Length::Px(38), height: Length::Fill(1), padding: EdgeInsets::ZERO, text: TextRef::Static(mode_lbl), ..t.button(ButtonVariant::Secondary) })?;
            r.raw().button(Key(104), NodeProps { width: Length::Px(38), height: Length::Fill(1), padding: EdgeInsets::ZERO, text: TextRef::Static("Clr"), ..t.button(ButtonVariant::Outline) })
        })?;
        soft_keyboard(c.raw(), Key(102), &m.ime_ctrl.ime, kb_h, t)
    })
}

fn view_richtext(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let narrow_w = (m.w / 2).clamp(72, 140);
    let box_h = if m.is_micro() { 40 } else if m.is_compact_h() { 96 } else if m.is_round() { 124 } else { 110 };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(if m.is_micro() { 3 } else { 6 }), |c| {
        let lbl = if m.is_micro() {
            c.raw().text_fmt(format_args!("Tap:{} ({})", m.rich_clicks, if m.rich_narrow { "Narrow" } else { "Full" }))?
        } else {
            c.raw().text_fmt(format_args!("Link clicks: {} ({})", m.rich_clicks, if m.rich_narrow { "Narrow" } else { "Full" }))?
        };
        c.label(Key(100), t.caption().text(lbl))?;
        c.raw().custom(
            Key(101),
            NodeProps {
                width: if m.rich_narrow { Length::Px(narrow_w) } else { Length::Fill(1) },
                height: Length::Px(box_h),
                padding: EdgeInsets::all(4),
                bg: Some(t.surface),
                fg: t.text,
                accent: t.accent,
                focus_color: t.focus,
                focus_ring: t.interaction.focus,
                border_color: Some(t.border),
                border_width: 1,
                radius: t.shape.radius_md,
                font: t.font(),
                clickable: true,
                focusable: true,
                ..NodeProps::new()
            },
        )
    })
}

fn view_gauge(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let d: u32 = if m.is_micro() { 40 } else if m.is_round() { 58 } else if m.is_compact_h() { 70 } else { 86 };
    let spin_d: u16 = if m.is_micro() { 18 } else if m.is_round() { 24 } else { 32 };
    let meter_h: u32 = if m.is_micro() { 8 } else if m.is_compact_h() { 14 } else { 18 };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(if m.is_micro() { 4 } else { 8 }).justify(Justify::Center), |c| {
        c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).justify(Justify::SpaceAround).align_cross(Align::Center), |r| {
            r.raw().custom(
                Key(101),
                NodeProps {
                    focus_color: t.focus,
                    focus_ring: t.interaction.focus,
                    ..NodeProps::new()
                        .width(Length::Px(d))
                        .height(Length::Px(d))
                        .bg(t.surface_alt)
                        .fg(t.text)
                        .accent(t.accent)
                        .font(t.font())
                        .text(TextRef::Static("RPM"))
                        .range(0, 100, 1)
                        .value(m.gauge_val)
                        .editable(true)
                        .focusable(true)
                        .clickable(true)
                        .state_motion(t.motion.state(MotionState::Value, None))
                },
            )?;
            r.raw().custom(Key(102), NodeProps::new().size(Length::Px(d), Length::Px(d)).fg(t.text).accent(t.accent).bg(t.surface_alt).font(t.font()))?;
            spinner(r.raw(), Key(104), spin_d, m.now, t)
        })?;
        c.raw().custom(Key(103), NodeProps::new().width(Length::Fill(1)).height(Length::Px(meter_h)).range(0, 100, 1).value(m.gauge_val).bg(t.surface_alt).accent(t.accent))
    })
}

fn view_chart(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(3), |c| {
        if !m.is_micro() {
            let lbl = c.raw().text_fmt(format_args!("Chart #{} Cursor={} (tap to move)", m.chart_mode, m.chart_cursor))?;
            c.label(Key(100), t.caption().text(lbl))?;
        }
        c.raw().custom(
            Key(101),
            NodeProps {
                focus_color: t.focus,
                focus_ring: t.interaction.focus,
                ..NodeProps::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .bg(t.surface)
                    .fg(t.text)
                    .accent(t.accent)
                    .border(t.border, 1)
                    .radius(t.shape.radius_md)
                    .clickable(true)
                    .focusable(true)
                    .editable(true)
            },
        )
    })
}

fn view_waveform(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let bot_h = if m.is_micro() { 16 } else if m.is_compact_h() { 38 } else { 52 };
    let gap = if m.is_micro() { 2 } else { 5 };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(gap), |c| {
        c.raw().custom(
            Key(101),
            NodeProps {
                focus_color: t.focus,
                focus_ring: t.interaction.focus,
                ..NodeProps::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .bg(t.surface)
                    .fg(t.text)
                    .accent(t.accent)
                    .border(t.border, 1)
                    .radius(t.shape.radius_md)
                    .clickable(true)
                    .focusable(true)
            },
        )?;
        c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Px(bot_h)).gap(gap), |r| {
            r.raw().custom(Key(102), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).bg(t.surface).fg(t.text).accent(t.accent))?;
            r.raw().custom(Key(103), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).bg(t.surface).fg(t.text).accent(t.accent))
        })
    })
}

fn view_table_list(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let gap = if m.is_micro() { 2 } else { 4 };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(gap), |c| {
        if m.is_micro() {
            c.raw().button(
                Key(101),
                NodeProps {
                    height: Length::Px(14),
                    padding: EdgeInsets::symmetric(4, 1),
                    text: TextRef::Static(if m.vlist_mode { "Mode: VirtualList" } else { "Mode: DataTable" }),
                    ..t.button(ButtonVariant::Secondary)
                },
            )?;
        } else {
            let icon = if m.is_round() { IconKind::None } else { IconKind::Sliders };
            c.button(Key(101), if m.vlist_mode { "VirtualList (1000 rows)" } else { "DataTable (selectable)" }, icon, ButtonVariant::Secondary)?;
        }
        if m.vlist_mode {
            let vp = if m.is_micro() { 40u16 } else if m.is_compact_h() { 96 } else if m.is_round() { 128 } else { 142 };
            let rh = NonZeroU16::new(if m.is_micro() { 15 } else if m.is_compact_h() { 22 } else { 26 }).unwrap();
            virtual_list_with_policy(c.raw(), [Key(720), Key(721), Key(722)], 1000, rh, m.vlist_offset, vp, ScrollPolicy::FREE, |list, idx| {
                let s = list.text_fmt(format_args!("#{:04} CH{} OK", idx + 1, (idx % 4) + 1))?;
                let sel = m.vlist_sel == idx;
                let bp = t.button(if sel { ButtonVariant::Primary } else { ButtonVariant::Surface });
                list.button(Key(1000 + idx), NodeProps { height: Length::Px(u32::from(rh.get()) - 2), padding: EdgeInsets::symmetric(t.density.pad_x, 0), checked: sel, text: s, text_align: TextAlign::Start, ..bp })
            })
        } else {
            let state_w = if m.is_micro() { 40 } else { 58 };
            let cols = [
                TableColumn::new("Node", Length::Fill(1), TextAlign::Start),
                TableColumn::new("State", Length::Px(state_w), TextAlign::End),
            ];
            let r0: &[&str] = &["IMU_0", "48Hz"];
            let r1: &[&str] = &["ADC_1", "OK"];
            let r2: &[&str] = &["CAN_2", "12ms"];
            let rows: &[&[&str]] = if m.is_micro() { &[r0, r1] } else { &[r0, r1, r2] };
            let row_h = if m.is_micro() { 14 } else if m.is_compact_h() { 20 } else { 26 };
            data_table(c.raw(), 200, &cols, rows, m.table_sel, row_h, t)
        }
    })
}

fn view_tabs_nav(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let names = if m.w < 230 {
        ["Main", "Chan", "Alarm"]
    } else {
        ["Overview", "Channels", "Alarms"]
    };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(if m.is_micro() { 2 } else { 6 }), |c| {
        let items = [(Key(110), TextRef::Static(names[0])), (Key(111), TextRef::Static(names[1])), (Key(112), TextRef::Static(names[2]))];
        tab_strip(c.raw(), Key(100), &items, Key(110 + u32::from(m.tabs_idx)), TabLayout::Scroll, t)?;
        let depth = m.nav.current();
        if m.is_micro() {
            return c.card(Key(105 + u32::from(depth > 0) * 2), SurfaceSpec::CARD, |card| {
                card.row(Key(109), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(4).align_cross(Align::Center), |r| {
                    let msg = if depth == 0 { names[m.tabs_idx as usize % 3] } else { "Depth = 1" };
                    r.raw().label(Key(106 + u32::from(depth > 0) * 2), NodeProps::new().width(Length::Fill(1)).height(Length::Content).fg(t.text).font(t.font()).text(TextRef::Static(msg)))?;
                    if depth == 0 {
                        r.raw().button(Key(120), NodeProps { width: Length::Px(52), height: Length::Px(16), padding: EdgeInsets::ZERO, text: TextRef::Static("Push->"), ..t.button(ButtonVariant::Primary) })
                    } else {
                        r.raw().button(Key(121), NodeProps { width: Length::Px(52), height: Length::Px(16), padding: EdgeInsets::ZERO, text: TextRef::Static("<-Back"), ..t.button(ButtonVariant::Outline) })
                    }
                })
            });
        }
        let icon_p = if m.is_round() { IconKind::None } else { IconKind::ChevronRight };
        let icon_b = if m.is_round() { IconKind::None } else { IconKind::Reset };
        if depth == 0 {
            c.card(Key(105), SurfaceSpec::CARD, |card| {
                card.paragraph(Key(106), TextRef::Static(names[m.tabs_idx as usize % 3]))?;
                card.button(Key(120), "Push Detail ->", icon_p, ButtonVariant::Primary)
            })
        } else {
            c.card(Key(107), SurfaceSpec::CARD, |card| {
                card.paragraph(Key(108), TextRef::Static("Route Stack Depth = 1"))?;
                card.button(Key(121), "<- Pop Back", icon_b, ButtonVariant::Outline)
            })
        }
    })
}

fn view_menu(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    if m.uses_mono_page() {
        return ui.raw().stack(Key(980), NodeProps::new().size(Length::Fill(1), Length::Fill(1)), |s| {
            s.column(Key(981), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(0), |col| {
                for p in 0..8usize {
                    let k = Key(990 + p as u32);
                    col.custom(
                        k,
                        NodeProps::new()
                            .size(Length::Px(128), Length::Px(8))
                            .clickable(false)
                            .focusable(false),
                    )?;
                    col.set_custom_rev(k, m.mono_page_rev[p])?;
                }
                Ok(())
            })?;
            s.custom(
                Key(998),
                NodeProps {
                    focus_ring: FocusRingStyle::OFF,
                    ..NodeProps::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .clickable(true)
                        .focusable(true)
                },
            )
        });
    }
    let t = m.effective_menu_theme();
    let vals = MenuValues::new("LIULI ", "Tap >  Hold OK", m.menu_level);
    with_menu(false, m.menu_level, m.menu_inverse, |menu| {
        let mut menu = menu;
        menu.motion = (!t.motion.reduced).then_some(t.motion.page);
        if m.is_micro() {
            menu.component(&m.menu, t).render(ui.raw())
        } else {
            MENU_PAGE.mount(ui.raw(), &vals, menu, &m.menu, t)
        }
    })
}

fn view_hmi(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let compact = m.is_compact_h();
    let gap = if m.is_micro() || compact { 2 } else { 4 };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(gap), |c| {
        let form_spec = if m.is_micro() {
            FormRowSpec::new(TextRef::Static("Sample"))
        } else {
            FormRowSpec::new(TextRef::Static("Sample Rate")).with_icon(IconKind::Sliders)
        };
        form_row(c.raw(), 240, form_spec, t, |tr| tr.toggle(Key(250), t.toggle(m.form_toggle)))?;
        accordion_header(c.raw(), Key(200), TextRef::Static(if m.is_micro() { "Diag" } else { "Diagnostics" }), Some(TextRef::Static("2 ch")), m.accordion_open, t)?;
        if !m.is_micro() {
            if !compact {
                tree_row(c.raw(), Key(210), TreeNodeSpec::new(TextRef::Static("Sensor Bus"), 1).with_children(true, m.tree_expanded).with_selected(m.tree_expanded), t)?;
            }
            wizard_steps(c.raw(), Key(220), &["Init", "Cal", "Run"], m.wizard_step, if compact { 20 } else { 26 }, t)?;
        }
        softkey_bar(c.raw(), 280, &["F1", "F2", "F3"], Some(m.wizard_step as usize % 3), t)
    })
}

fn view_overlays(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let items = [
        (Key(955), TextRef::Static(if m.is_micro() { "Dash" } else { "Dashboard" }), IconKind::Gauge),
        (Key(956), TextRef::Static("Close"), IconKind::Check),
    ];
    let gap = if m.is_micro() { 3 } else { 6 };
    let btn_h = if m.is_micro() { 22 } else if m.is_compact_h() { 26 } else { 30 };
    m.drawer.view(ui.raw(), [Key(950), Key(951), Key(952), Key(953)], &items, m.w as u16, t, |content| {
        let mut content = ThemedUi::new(content, t);
        content.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(gap).justify(Justify::Center), |c| {
            c.grid(Key(11), 2, NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(gap), |g| {
                g.raw().button(Key(101), NodeProps { width: Length::Fill(1), height: Length::Px(btn_h), padding: EdgeInsets::ZERO, text: TextRef::Static("Confirm"), ..t.button(ButtonVariant::Primary) })?;
                g.raw().button(Key(102), NodeProps { width: Length::Fill(1), height: Length::Px(btn_h), padding: EdgeInsets::ZERO, text: TextRef::Static(if m.w < 200 { "Sheet" } else { "BottomSheet" }), ..t.button(ButtonVariant::Secondary) })?;
                g.raw().button(Key(103), NodeProps { width: Length::Fill(1), height: Length::Px(btn_h), padding: EdgeInsets::ZERO, text: TextRef::Static("Drawer"), ..t.button(ButtonVariant::Outline) })?;
                g.raw().button(Key(104), NodeProps { width: Length::Fill(1), height: Length::Px(btn_h), padding: EdgeInsets::ZERO, text: TextRef::Static("Toast"), ..t.button(ButtonVariant::Surface) })
            })?;
            if m.overlay_mode == 1 {
                dialog(
                    c.raw(),
                    DialogKeys::new([Key(930), Key(933), Key(931), Key(932)]),
                    DialogSpec::confirm(if m.is_micro() { "OK" } else { "Confirm Save" }, "Cancel"),
                    t,
                )?;
            } else if m.overlay_mode == 2 {
                m.sheet.view(c.raw(), [Key(940), Key(941), Key(942)], m.w as u16, t, |s| {
                    s.button(Key(945), NodeProps { padding: EdgeInsets::ZERO, text: TextRef::Static(if m.is_micro() { "Saved" } else { "Snapshot Saved" }), ..t.primary_button() })
                })?;
            }
            if m.toast_until.is_some() {
                c.raw().overlay(
                    Key(961),
                    OverlayPolicy::Modeless,
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Fill(1))
                        .stack_align(StackAlign::BottomCenter)
                        .padding(EdgeInsets::all(if m.is_micro() { 3 } else { 8 })),
                    |ov| toast(ov, Key(960), TextRef::Static(if m.is_micro() { "Saved" } else { "Action Saved" }), t),
                )?;
            }
            Ok(())
        })
    })
}

fn view_qrcode(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let qr_sz = if m.is_micro() {
        52
    } else if m.is_round() {
        80
    } else if m.is_compact_h() {
        104
    } else {
        128
    };
    let icon_n = if m.w < 220 { IconKind::None } else { IconKind::Reset };
    let icon_e = if m.w < 220 { IconKind::None } else { IconKind::Check };
    ui.row(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(if m.is_micro() { 4 } else { 8 }).align_cross(Align::Center), |r| {
        qr_code(r.raw(), Key(100), &m.qr, qr_sz, t)?;
        r.column(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(if m.is_micro() { 3 } else { 6 }), |col| {
            let lbl = if m.is_micro() {
                col.raw().text_fmt(format_args!("V{} {:?}", m.qr.version(), m.qr_ecc))?
            } else {
                col.raw().text_fmt(format_args!("V{} ({}x{}) {:?}", m.qr.version(), m.qr.size(), m.qr.size(), m.qr_ecc))?
            };
            col.label(Key(99), t.caption().text(lbl))?;
            col.button(Key(101), if m.w < 220 { "Next" } else { "Next Payload" }, icon_n, ButtonVariant::Primary)?;
            col.button(Key(102), if m.w < 220 { "ECC" } else { "Toggle ECC" }, icon_e, ButtonVariant::Outline)
        })
    })
}

fn view_transactions(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(if m.is_micro() { 3 } else { 6 }).justify(Justify::Center), |c| {
        let s = if m.is_micro() {
            c.raw().text_fmt(format_args!("TX {}%  RB:{}", m.tx_val, m.tx_rollback_err))?
        } else {
            c.raw().text_fmt(format_args!("Committed: {}%  RB: {}", m.tx_val, m.tx_rollback_err))?
        };
        c.label(Key(100), if m.is_micro() { t.caption().text(s) } else { t.title().text(s) })?;
        c.raw().custom(Key(103), NodeProps::new().width(Length::Fill(1)).height(Length::Px(if m.is_micro() { 8 } else { 14 })).range(0, 100, 1).value(m.tx_val).bg(t.surface_alt).accent(t.accent))?;
        c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(if m.is_micro() { 4 } else { 6 }), |r| {
            if m.is_micro() {
                r.raw().button(Key(101), NodeProps { text: TextRef::Static("+10"), ..t.button(ButtonVariant::Outline) })?;
                r.raw().button(Key(102), NodeProps { text: TextRef::Static("-5"), ..t.button(ButtonVariant::Outline) })
            } else {
                let icon_p = if m.is_round() { IconKind::None } else { IconKind::Check };
                let icon_m = if m.is_round() { IconKind::None } else { IconKind::Reset };
                r.button(Key(101), "+10 Commit", icon_p, ButtonVariant::Primary)?;
                r.button(Key(102), "-5 Commit", icon_m, ButtonVariant::Secondary)
            }
        })
    })
}

fn view_layout(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let cols = if m.is_micro() || m.w >= 280 { 3 } else { 2 };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(if m.is_micro() { 3 } else { 4 }), |c| {
        let lbl = c.raw().text_fmt(format_args!("{}x{} ({} cols)", m.w, m.h, cols))?;
        c.label(Key(99), t.caption().text(lbl))?;
        c.grid(Key(100), cols, NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(if m.is_micro() { 3 } else { 5 }), |g| {
            let cards = [
                (101u32, if m.is_micro() { "A" } else { "Card A" }, IconKind::Gauge),
                (102u32, if m.is_micro() { "B" } else { "Card B" }, IconKind::Sliders),
                (103u32, if m.is_micro() { "C" } else { "Card C" }, IconKind::Check),
            ];
            for (i, (kid, text, ic)) in cards.into_iter().enumerate() {
                let sel = usize::from(m.layout_sel) == i;
                let bp = t.button(if sel { ButtonVariant::Primary } else { ButtonVariant::Outline });
                g.raw().button(
                    Key(kid),
                    NodeProps {
                        width: Length::Fill(1),
                        height: Length::Fill(1),
                        padding: EdgeInsets::symmetric(2, 2),
                        icon: if m.w < 220 { IconKind::None } else { ic },
                        text: TextRef::Static(text),
                        checked: sel,
                        ..bp
                    },
                )?;
            }
            Ok(())
        })
    })
}

fn view_scrolling(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let gap = if m.is_micro() { 2 } else { 4 };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(gap), |c| {
        let lbl = c.raw().text_fmt(format_args!("Scroll Y={}px", m.scroll_y))?;
        c.label(Key(99), t.caption().text(lbl))?;
        c.scroll_y(Key(500), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(gap).scroll_policy(ScrollPolicy::FREE), |list| {
            for i in 0..8u32 {
                let sel = m.scroll_sel == i;
                let s = if m.is_micro() {
                    list.raw().text_fmt(format_args!("Row #{} OK", i + 1))?
                } else {
                    list.raw().text_fmt(format_args!("Telemetry Row #{}", i + 1))?
                };
                let var = if sel { ButtonVariant::Primary } else if i % 2 == 0 { ButtonVariant::Surface } else { ButtonVariant::Secondary };
                list.raw().button(
                    Key(510 + i),
                    NodeProps {
                        text: s,
                        icon: if m.is_micro() { IconKind::None } else { IconKind::Waveform },
                        checked: sel,
                        text_align: TextAlign::Start,
                        ..t.button(var)
                    },
                )?;
            }
            Ok(())
        })
    })
}

fn view_indev(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    if m.is_micro() {
        return ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(3).justify(Justify::Center), |c| {
            c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(4).align_cross(Align::Center), |r| {
                r.raw().label(Key(200), NodeProps::new().width(Length::Fill(1)).height(Length::Content).fg(t.text).font(t.font()).text(TextRef::Static("Focus En")))?;
                r.toggle(Key(101), m.indev_chk)
            })?;
            number_editor(c.raw(), Key(102), 0..=100, m.indev_val, 5, t)?;
            c.raw().button(Key(103), NodeProps { text: TextRef::Static("Reset"), ..t.button(ButtonVariant::Primary) })
        });
    }
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(6).justify(Justify::Center), |c| {
        c.toggle_row(Key(11), Key(200), Key(101), TextRef::Static(m.txt("Focus Enable", "焦点链路")), m.indev_chk)?;
        number_editor(c.raw(), Key(102), 0..=100, m.indev_val, 5, t)?;
        c.button(Key(103), "Reset Value", IconKind::Reset, ButtonVariant::Primary)
    })
}

fn view_themes(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let names = ["Liuli", "MD1", "MD2", "MD3", "iOS", "Fluent", "Mono"];
    let idx = (m.theme_preset_idx as usize) % names.len();
    if m.is_micro() {
        return ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(3).justify(Justify::Center), |c| {
            c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(3), |r| {
                r.raw().button(Key(109), NodeProps { width: Length::Fill(1), padding: EdgeInsets::symmetric(3, 1), text: TextRef::Static(names[idx]), checked: true, ..t.button(ButtonVariant::Secondary) })?;
                r.raw().button(Key(108), NodeProps { width: Length::Px(44), padding: EdgeInsets::ZERO, text: TextRef::Static(if m.dark { "Light" } else { "Dark" }), ..t.button(ButtonVariant::Outline) })
            })?;
            c.card(Key(110), SurfaceSpec::CARD, |card| {
                card.row(Key(115), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(4).align_cross(Align::Center), |r| {
                    r.toggle(Key(113), m.toggle_a)?;
                    r.raw().button(Key(112), NodeProps { width: Length::Fill(1), padding: EdgeInsets::symmetric(4, 1), text: TextRef::Static("Action"), ..t.button(ButtonVariant::Primary) })
                })
            })
        });
    }
    let btn_h = if m.is_compact_h() { 20 } else { 24 };
    let narrow_font = if m.w < 220 { FontId::Small12 } else { t.font() };
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(if m.is_compact_h() { 4 } else { 6 }), |c| {
        c.grid(Key(11), 4, NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(3), |g| {
            for (i, n) in names.into_iter().enumerate() {
                let act = idx == i;
                g.raw().button(
                    Key(101 + i as u32),
                    NodeProps {
                        width: Length::Fill(1),
                        height: Length::Px(btn_h),
                        padding: EdgeInsets::ZERO,
                        font: narrow_font,
                        text: TextRef::Static(n),
                        checked: act,
                        ..t.button(if act { ButtonVariant::Primary } else { ButtonVariant::Secondary })
                    },
                )?;
            }
            g.raw().button(
                Key(108),
                NodeProps {
                    width: Length::Fill(1),
                    height: Length::Px(btn_h),
                    padding: EdgeInsets::ZERO,
                    font: narrow_font,
                    text: TextRef::Static(if m.dark { "Light" } else { "Dark" }),
                    ..t.button(ButtonVariant::Outline)
                },
            )
        })?;
        c.card(Key(110), SurfaceSpec::CARD, |card| {
            card.row(Key(115), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(6).align_cross(Align::Center), |r| {
                r.raw().label(Key(111), NodeProps { width: Length::Fill(1), height: Length::Content, fg: t.text, font: t.typography.title, text: TextRef::Static(names[idx]), ..NodeProps::new() })?;
                r.toggle(Key(113), m.toggle_a)?;
                r.raw().button(
                    Key(112),
                    NodeProps {
                        width: Length::Px(if m.w < 220 { 54 } else { 78 }),
                        height: Length::Px(btn_h),
                        padding: EdgeInsets::ZERO,
                        font: narrow_font,
                        text: TextRef::Static("Action"),
                        ..t.button(ButtonVariant::Primary)
                    },
                )
            })
        })
    })
}

fn view_animations(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let names = ["SlideLeft", "SlideUp", "ZoomIn", "Pop", "Bounce", "Flip"];
    let narrow = m.w < 220;
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(if m.is_micro() { 3 } else { 6 }), |c| {
        c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(if m.is_micro() { 3 } else { 6 }), |r| {
            r.raw().button(Key(101), NodeProps { icon: if narrow { IconKind::None } else { IconKind::Sliders }, padding: EdgeInsets::symmetric(4, 2), text: TextRef::Static(names[m.anim_kind_idx % names.len()]), ..t.button(ButtonVariant::Outline) })?;
            r.raw().button(Key(102), NodeProps { icon: if narrow { IconKind::None } else { IconKind::ChevronRight }, padding: EdgeInsets::symmetric(4, 2), text: TextRef::Static(if narrow { "Next ->" } else { "Trigger ->" }), ..t.button(ButtonVariant::Primary) })
        })?;
        c.card(Key(700), SurfaceSpec::CARD, |card| {
            let s = card.raw().text_fmt(format_args!("Page #{}", m.anim_page_num))?;
            card.title(Key(701), s)?;
            card.progress_bar(Key(702), ((m.anim_page_num as i16) * 33).min(100))
        })?;
        m.trans.frame().apply(c.raw(), Key(700))
    })
}

fn view_fonts(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let (fw, fh, _) = m.field_box_dims();
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(if m.is_micro() { 3 } else { 6 }), |c| {
        c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(if m.is_micro() { 2 } else { 4 }), |r| {
            let v0 = if m.font_script == 0 { ButtonVariant::Primary } else { ButtonVariant::Outline };
            let v1 = if m.font_script == 1 { ButtonVariant::Primary } else { ButtonVariant::Outline };
            let v2 = if m.font_script == 2 { ButtonVariant::Primary } else { ButtonVariant::Outline };
            r.raw().button(Key(101), NodeProps { padding: EdgeInsets::ZERO, checked: m.font_script == 0, text: TextRef::Static(if m.is_micro() { "CJK" } else { "CJK+EN" }), ..t.button(v0) })?;
            r.raw().button(Key(102), NodeProps { padding: EdgeInsets::ZERO, checked: m.font_script == 1, text: TextRef::Static(if m.is_micro() { "Arab" } else { "Arabic" }), ..t.button(v1) })?;
            r.raw().button(Key(103), NodeProps { padding: EdgeInsets::ZERO, checked: m.font_script == 2, text: TextRef::Static("Deva"), ..t.button(v2) })
        })?;
        c.raw().custom(Key(110), NodeProps::new().size(Length::Px(u32::from(fw)), Length::Px(u32::from(fh))).bg(t.surface))?;
        let rev = u32::from(m.field.as_ref().map_or(1, |f| f.revision() + 1)) + u32::from(m.font_script) * 100;
        c.raw().set_custom_rev(Key(110), rev)?;
        if !m.is_micro() && !m.is_compact_h() {
            c.card(Key(120), SurfaceSpec::CARD, |card| {
                card.caption(Key(121), TextRef::Static("GlyphCache + BiDi Shaping"))
            })?;
        }
        Ok(())
    })
}

fn view_layers(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let narrow = m.w < 260;
    let tilt_lbl = m.txt("Tilt +16", "Tilt +16°");
    let spec = SurfaceSpec::CARD
        .with_elevation(Elevation::Floating)
        .with_material(if m.glass_on && !m.is_mono_1bpp() { Material::GLASS } else { Material::Solid })
        .with_compositor(Compositor::isolated(m.glass_alpha, Projection(m.tilt_deg)));
    ui.column(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(if m.is_micro() { 3 } else { 6 }), |c| {
        c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(if m.is_micro() { 2 } else { 6 }), |r| {
            r.raw().button(Key(101), NodeProps { icon: if narrow { IconKind::None } else { IconKind::Reset }, padding: EdgeInsets::symmetric(2, 1), text: TextRef::Static(tilt_lbl), ..t.button(ButtonVariant::Outline) })?;
            r.raw().button(Key(102), NodeProps { icon: if narrow { IconKind::None } else { IconKind::Check }, padding: EdgeInsets::symmetric(2, 1), text: TextRef::Static(if m.glass_on { "Glass" } else { "Solid" }), ..t.button(ButtonVariant::Secondary) })?;
            let stamp = r.raw().text_fmt(format_args!("Stp {}", m.stamp_hits))?;
            r.raw().button(Key(103), NodeProps { padding: EdgeInsets::symmetric(2, 1), text: stamp, ..t.primary_button() })
        })?;
        c.with_effects(if m.is_mono_1bpp() { EffectsConfig::FLAT } else { EffectsConfig::GLASS }, |gc| {
            gc.surface_column(Key(99), spec, NodeProps::new().size(Length::Fill(1), Length::Fill(1)).padding(EdgeInsets::all(if m.is_micro() { 2 } else { 6 })), |inner| {
                inner.raw().custom(Key(100), NodeProps::new().size(Length::Fill(1), Length::Fill(1)))
            })
        })
    })
}

fn view_dma_sample(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.row(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(if m.is_micro() { 4 } else { 6 }), |r| {
        r.raw().custom(Key(101), NodeProps::new().size(Length::Px(if m.is_micro() { 52 } else { 86 }), Length::Fill(1)).fg(t.text).accent(t.accent))?;
        r.raw().custom(
            Key(102),
            NodeProps {
                focus_color: t.focus,
                focus_ring: t.interaction.focus,
                ..NodeProps::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .bg(t.surface)
                    .fg(t.text)
                    .accent(t.accent)
                    .border(t.border, 1)
                    .clickable(true)
                    .focusable(true)
            },
        )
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
    if scene == SCENE_FONTS_I18N {
        model.rebuild_field(0);
    }
    let fonts = if is_1bpp_micro(profile) { mono_fonts() } else { color_fonts() };
    let focus = if scene == SCENE_INDEV_FOCUS || is_1bpp_micro(profile) {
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
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--check",
        action="store_true",
        help="run host `cargo check --offline` on the generated scene crate without wasm32",
    )
    args = parser.parse_args()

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
        ),
        encoding="utf-8",
        newline="\n",
    )
    lib_src = (
        LIB_RS
        .replace("{widget_demo_assets}", (pkgs["liuli-widget-demo"] / "assets").as_posix())
        .replace("{widgets_example_assets}", (pkgs["liuli-widgets"] / "examples" / "assets").as_posix())
    )
    (WORK_DIR / "src" / "lib.rs").write_text(lib_src, encoding="utf-8", newline="\n")

    lock_src = ROOT / "Cargo.lock"
    if lock_src.is_file():
        shutil.copy2(lock_src, WORK_DIR / "Cargo.lock")

    env = os.environ.copy()
    env["CARGO_HOME"] = str(cargo_home_tmp)
    env["CARGO_TARGET_DIR"] = str(TARGET_DIR)
    env["LIULI_PLANNED"] = "1"
    env["LIULI_MAX_NODES"] = "192"
    env["LIULI_MAX_DEPTH"] = "24"
    env["LIULI_TEXT_SLOTS_LIMIT"] = "512"
    env["LIULI_MAX_COMMANDS"] = "1536"
    env["LIULI_MAX_TEXT_BYTES"] = "6144"
    env["LIULI_MAX_EFFECTS"] = "64"
    env["LIULI_MAX_PART_STYLES"] = "96"
    env["LIULI_MAX_LAYOUT_EXTRAS"] = "64"
    env["LIULI_MAX_ANIMATIONS"] = "24"

    if args.check:
        cmd = [
            "cargo",
            "check",
            "--manifest-path",
            str(WORK_DIR / "Cargo.toml"),
            "--offline",
        ]
        print("Checking generated liuli-web scene crate in", WORK_DIR)
        res = subprocess.run(cmd, cwd=str(WORK_DIR), env=env)
        return res.returncode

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
