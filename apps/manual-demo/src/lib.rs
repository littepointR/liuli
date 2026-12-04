use core::num::NonZeroU16;
use std::sync::OnceLock;

use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::RgbColor;

use liuli::component::Component;
use liuli::enhanced::ShapingFont;
use liuli::enhanced::field::{FieldStyle, TextField};
use liuli::prelude::*;
use liuli::render::mono::{MonoFrame, changed_columns};
use liuli::text::misc_fixed::{bold_8x13, medium_6x10};
use liuli_menu_demo::{
    HEADER as MENU_HEADER, HELP as MENU_HELP, MENU as MENU_KEY, MONO_STYLE, PAGE as MENU_PAGE,
    Setting, Values as MenuValues, with_menu,
};
use liuli_themes::{ThemeVariant, fluent, ios, md1, md2, md3, mono};
use liuli_widgets::flow::mono::{MonoPage, MonoPagePointer};
use liuli_widgets::tokens::{EffectsConfig, InteractionStyle, Motion, Typography, ViewportClass};
use liuli_widgets::*;

#[link(wasm_import_module = "liuli_doc")]
unsafe extern "C" {
    fn doc_scene() -> u32;
    fn doc_profile() -> u32;
    fn doc_has_cmd() -> i32;
    fn doc_cmd_id() -> u32;
    fn doc_cmd_arg() -> i32;
}

#[cfg(feature = "replay-probe")]
#[link(wasm_import_module = "liuli_test")]
unsafe extern "C" {
    fn bounds(key: u32, x: i32, y: i32, w: u32, h: u32);
}

#[cfg(feature = "replay-probe")]
static VIEWS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

#[cfg(feature = "replay-probe")]
#[unsafe(no_mangle)]
pub extern "C" fn doc_views() -> u32 {
    VIEWS.load(core::sync::atomic::Ordering::Relaxed)
}

// ---------------------------------------------------------------------------
// Display Panel Capability Descriptors
// ---------------------------------------------------------------------------
#[derive(Clone, Copy)]
struct PanelSpec {
    size: Size,
    color_mode: ColorMode,
    dark_default: bool,
    true_black: bool,
    round: bool,
    reduced_motion: bool,
    supports_cjk: bool,
}

impl PanelSpec {
    const fn for_profile(prof: u32) -> Self {
        match prof {
            // IPS RGB565
            0 => Self {
                size: Size::new(320, 200),
                color_mode: ColorMode::FullColor,
                dark_default: true,
                true_black: false,
                round: false,
                reduced_motion: false,
                supports_cjk: true,
            },
            // QSPI AMOLED (pure black background)
            1 => Self {
                size: Size::new(320, 200),
                color_mode: ColorMode::FullColor,
                dark_default: true,
                true_black: true,
                round: false,
                reduced_motion: false,
                supports_cjk: true,
            },
            // Round GC9A01
            2 => Self {
                size: Size::new(240, 240),
                color_mode: ColorMode::FullColor,
                dark_default: true,
                true_black: false,
                round: true,
                reduced_motion: false,
                supports_cjk: true,
            },
            // 4bpp Grayscale
            3 => Self {
                size: Size::new(256, 144),
                color_mode: ColorMode::Grayscale,
                dark_default: true,
                true_black: false,
                round: false,
                reduced_motion: false,
                supports_cjk: true,
            },
            // 0.96" OLED (1bpp dark)
            4 => Self {
                size: Size::new(128, 64),
                color_mode: ColorMode::Monochrome1Bit,
                dark_default: true,
                true_black: false,
                round: false,
                reduced_motion: false,
                supports_cjk: false,
            },
            // ST7565 FSTN LCD (1bpp light)
            5 => Self {
                size: Size::new(128, 64),
                color_mode: ColorMode::Monochrome1Bit,
                dark_default: false,
                true_black: false,
                round: false,
                reduced_motion: false,
                supports_cjk: false,
            },
            // SSD1680 E-Ink (1bpp light, reduced motion)
            6 => Self {
                size: Size::new(296, 152),
                color_mode: ColorMode::Monochrome1Bit,
                dark_default: false,
                true_black: false,
                round: false,
                reduced_motion: true,
                supports_cjk: true,
            },
            _ => Self {
                size: Size::new(320, 200),
                color_mode: ColorMode::FullColor,
                dark_default: true,
                true_black: false,
                round: false,
                reduced_motion: false,
                supports_cjk: true,
            },
        }
    }

    const fn viewport_class(&self) -> ViewportClass {
        ViewportClass::from_size(self.size)
    }

    const fn is_micro(&self) -> bool {
        self.viewport_class().is_micro()
    }

    const fn is_monochrome(&self) -> bool {
        matches!(self.color_mode, ColorMode::Monochrome1Bit)
    }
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
    t.with_density(MICRO_DENSITY).with_typography(
        Typography::COMPACT_CAPTIONS
            .with_body(FontId::Small12)
            .with_title(FontId::Body16),
    )
}

// Assets
static COLOR_BODY_LF4: &[u8] = include_bytes!("../assets/ime_body16.lf4");
static COLOR_SMALL_LF4: &[u8] = include_bytes!("../assets/ime_small12.lf4");
static SHOWCASE_TTF: &[u8] = include_bytes!("../assets/showcase.ttf");
static EXAMPLE_TTF: &[u8] = include_bytes!("../assets/example.ttf");
static ARABIC_TTF: &[u8] = include_bytes!("../assets/Arabic.ttf");
static DEVANAGARI_TTF: &[u8] = include_bytes!("../assets/Devanagari.ttf");
static CASSETTE_RAW: &[u8] = include_bytes!("../assets/cassette.l565");

static FONT_COLOR: OnceLock<FontSet<'static>> = OnceLock::new();
static FONT_MONO: OnceLock<FontSet<'static>> = OnceLock::new();

fn color_fonts() -> FontSet<'static> {
    *FONT_COLOR.get_or_init(|| {
        let body = Lf4Font::from_bytes(COLOR_BODY_LF4).expect("color body lf4");
        let small = Lf4Font::from_bytes(COLOR_SMALL_LF4).expect("color small lf4");
        FontSet::new(body, small)
    })
}

const TELEMETRY_AXIS: ChartAxisSpec<'static> =
    ChartAxisSpec::DEFAULT.with_auto_range(true).with_unit("%");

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
    panel: PanelSpec,
    w: u32,
    h: u32,
    now: InstantMs,
    dark: bool,
    zh: bool,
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
    telemetry: TelemetryInteraction,
    wave: WaveformBuffer<24>,
    wave_phase: i32,
    wave_revision: u32,
    wave_running: bool,
    table_sel: Option<u16>,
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
    mono_changed: u32,
    mono_published_level: u8,
}

// Profiles mount one scene at a time. Each scene numbers only its own dependencies.
output_sources! { struct TableInputs for DocModel { Selection: Option<u16> => table_sel } }
const DOC_TABLE: liuli_widgets::SelectableTable =
    liuli_widgets::selectable_table!(200, 2, TableInputs::Selection.source());
output_sources! { struct ButtonInputs for DocModel {
    Hits: u16 => btn_hits, Variant: u8 => btn_variant_idx, Disabled: bool => disabled_btn
} }
output_sources! { struct CalendarInputs for DocModel { Date: [CalendarState] => cal } }
output_sources! { struct QrInputs for DocModel { Matrix: [QrCode] => qr, Ecc: [QrEcc] => qr_ecc } }
output_sources! { struct ImeInputs for DocModel {
    Editor: [ImeController<64>] => ime_ctrl @ |c| c.editor.revision(),
    Keyboard: [ImeController<64>] => ime_ctrl @ |c| c.ime.revision(),
    Mode: [ImeController<64>] => ime_ctrl @ |c| c.ime.mode() as u8
} }
output_sources! { struct ScrollInputs for DocModel { Offset: i32 => scroll_y } }
output_sources! { struct CheckInputs for DocModel {
    A: bool => toggle_a, B: bool => toggle_b, Checked: bool => chk_a, Radio: u8 => radio_idx
} }
output_sources! { struct SlideInputs for DocModel {
    Value: i16 => slider_val, Tick: i16 => tick_slider, Range: [RangeSliderState] => range, Kelvin: i16 => kelvin
} }
output_sources! { struct KnobInputs for DocModel {
    Gain: i16 => knob_gain, Mix: i16 => knob_mix
} }
output_sources! { struct ChartInputs for DocModel {
    Mode: u8 => chart_mode, Cursor: usize => chart_cursor
} }
output_sources! { struct TxInputs for DocModel {
    Committed: i16 => tx_val, Rollbacks: u32 => tx_rollback_err
} }
output_sources! { struct FocusInputs for DocModel {
    Value: i16 => indev_val, Checked: bool => indev_chk
} }
output_sources! { struct SpinInputs for DocModel {
    State: [SpinBoxState] => spin
} }
output_sources! { struct SegmentsInputs for DocModel {
    Pin: [PinInputState<4>] => pin, Ipv4: [Ipv4InputState] => ipv4, Hex: [HexInputState] => hex
} }
output_sources! { struct DaysInputs for DocModel {
    State: [WeekdayRepeatState] => repeat
} }
output_sources! { struct GaugeInputs for DocModel {
    Value: i16 => gauge_val, Time: [InstantMs] => now
} }
output_sources! { struct WaveInputs for DocModel {
    Revision: u32 => wave_revision
} }
impl WaveInputs {
    const PEAK: Source<i16> = Source::new(Self::END);
}
output_sources! { struct HmiInputs for DocModel {
    Toggle: bool => form_toggle
} }
output_sources! { struct LayerInputs for DocModel {
    Stamp: u16 => stamp_hits
} }
output_sources! { struct DmaInputs for DocModel {
    Band: i32 => dma_highlight_band
} }
output_sources! { struct MenuInputs for DocModel {
    Level: u8 => menu_level
} }

fn read_scene(m: &DocModel, source: Source) -> Option<SourceValue<'_>> {
    if m.uses_mono_page() {
        return m.mono_page_rev.get(source.index()).map(SourceValue::scalar);
    }
    match m.scene {
        SCENE_BUTTON => ButtonInputs::read(m, source),
        SCENE_TABLE_LIST => TableInputs::read(m, source),
        SCENE_TEXTBOX_IME => ImeInputs::read(m, source),
        SCENE_CALENDAR => CalendarInputs::read(m, source),
        SCENE_QRCODE => QrInputs::read(m, source),
        SCENE_SCROLLING => ScrollInputs::read(m, source),
        SCENE_SWITCH_CHECK | SCENE_THEMES => CheckInputs::read(m, source),
        SCENE_SLIDER => SlideInputs::read(m, source),
        SCENE_ARC_KNOB => KnobInputs::read(m, source),
        SCENE_CHART => ChartInputs::read(m, source),
        SCENE_TRANSACTIONS => TxInputs::read(m, source),
        SCENE_INDEV_FOCUS => FocusInputs::read(m, source),
        SCENE_SPINBOX => SpinInputs::read(m, source),
        SCENE_SEGMENTED => SegmentsInputs::read(m, source),
        SCENE_DATETIME => DaysInputs::read(m, source),
        SCENE_GAUGE => GaugeInputs::read(m, source),
        SCENE_WAVEFORM if source.index() == WaveInputs::PEAK.index() => {
            Some(SourceValue::scalar(&m.wave.peak_hold))
        }
        SCENE_WAVEFORM => WaveInputs::read(m, source),
        SCENE_HMI => HmiInputs::read(m, source),
        SCENE_IMAGES_LAYERS => LayerInputs::read(m, source),
        SCENE_DMA_BANDS => DmaInputs::read(m, source),
        SCENE_MENU | SCENE_HERO_U545 | SCENE_MONO_XRAY => MenuInputs::read(m, source),
        _ => None,
    }
}

fn set_layout_value<T: PartialEq>(slot: &mut T, next: T) -> Change {
    if *slot == next {
        return Change::Unchanged;
    }
    *slot = next;
    Change::View
}

fn with_values<R>(m: &DocModel, f: impl FnOnce(OutputValues<'_>) -> R) -> R {
    f(OutputValues::new(&|source| read_scene(m, source)))
}

impl DocModel {
    fn new(scene: u32, profile: u32) -> Self {
        let panel = PanelSpec::for_profile(profile);
        let (w, h) = (panel.size.width, panel.size.height);
        let mut wave = WaveformBuffer::new();
        for i in 0..24i16 {
            wave.push(((i * 17) % 90) - 45);
        }
        let qr = QrCode::encode_bytes(b"https://liuli.dev/v1", QrEcc::Medium).unwrap();
        let dark = panel.dark_default;
        let ime_mode = if panel.supports_cjk {
            InputMode::ZhPinyin
        } else {
            InputMode::EnLower
        };
        let mut sheet = BottomSheet::new([0, 0, 0], OverlayPolicy::LightDismiss)
            .with_relative_detents([0, 45, 75], 36, 128);
        sheet.sync_viewport(h as u16, InstantMs(0));
        let drawer_w = NavigationDrawer::responsive_width(
            w as u16,
            &Self::theme_for_panel(panel, dark, scene, 0),
        );
        let mut m = Self {
            scene,
            panel,
            w,
            h,
            now: InstantMs(0),
            dark,
            zh: true,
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
            roller: RollerState::new(
                &["48kHz", "96kHz", "192kHz", "PCM24", "DSD64", "FLAC"],
                2,
                true,
            ),
            spin: SpinBoxState::new(2450, 0, 3600, 10)
                .with_decimals(2)
                .with_digit_cursor(1)
                .with_suffix(" V")
                .with_buttons(!panel.is_micro()),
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
            cal: CalendarState::new(CalendarDate::new(2026, 11, 15)).with_bounds(
                Some(CalendarDate::new(2026, 11, 5)),
                Some(CalendarDate::new(2026, 11, 28)),
            ),
            ime_ctrl: ImeController::with_editor(ime_mode, FixedTextEditor::from_text("liuli")),
            rich_narrow: false,
            rich_clicks: 0,
            rich_ptr: false,
            gauge_val: 72,
            chart_mode: 0,
            chart_cursor: 4,
            telemetry: TelemetryInteraction::new(),
            wave,
            wave_phase: 0,
            wave_revision: 0,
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
            sheet,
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
            mono_page: MonoPage::new(&MENU_PAGE, MONO_STYLE, Rect::new(0, 0, w, h)),
            mono_frame: MonoFrame::new(),
            mono_page_rev: [1; 8],
            mono_changed: 0,
            mono_published_level: 0,
        };
        if m.uses_mono_page() {
            // Prime baseline at 0% & Display row silently, then launch the U545 bouncy entrance glide to 25% & Level.
            m.menu_level = 0;
            m.mono_page.set_reduced_motion(true);
            m.step_mono_page(InstantMs(0));
            with_menu::<{ u16::MAX }, { MONO_STYLE.row_height }, _>(
                m.use_zh(),
                m.menu_level,
                m.menu_inverse,
                |menu| {
                    m.mono_page
                        .input(menu, RawInput::Nav(NavDir::Next), InstantMs(0));
                },
            );
            m.step_mono_page(InstantMs(0));
            m.mono_page.set_reduced_motion(false);
            m.menu_level = 25;
            with_menu::<{ u16::MAX }, { MONO_STYLE.row_height }, _>(
                m.use_zh(),
                m.menu_level,
                m.menu_inverse,
                |menu| {
                    m.mono_page
                        .input(menu, RawInput::Nav(NavDir::Prev), InstantMs(0));
                },
            );
            m.step_mono_page(InstantMs(0));
        }
        if scene == SCENE_FONTS_I18N {
            m.rebuild_field(0);
        }
        m.mono_changed = 0;
        m
    }

    fn uses_mono_page(&self) -> bool {
        self.panel.is_micro()
            && self.panel.is_monochrome()
            && matches!(self.scene, SCENE_HERO_U545 | SCENE_MENU | SCENE_MONO_XRAY)
    }

    fn set_qr(&mut self, payload: u8, ecc: QrEcc) -> Change {
        if self.qr_payload_idx == payload && self.qr_ecc == ecc {
            return Change::Unchanged;
        }
        let Some(code) = QrCode::encode_bytes(qr_payload(payload), ecc) else {
            return Change::Unchanged;
        };
        self.qr_payload_idx = payload;
        QrInputs::Matrix
            .set(self, code)
            .merge(QrInputs::Ecc.set(self, ecc))
    }

    fn take_mono_change(&mut self) -> Change {
        let mask = core::mem::take(&mut self.mono_changed);
        if mask == 0 {
            Change::Unchanged
        } else {
            Change::Sources(mask)
        }
    }

    fn change_menu_level(&mut self, level: u8) -> Change {
        let change = MenuInputs::Level.set(self, level);
        if change != Change::Unchanged && !liuli_menu_demo::level_changes_only_header(&self.menu) {
            Change::View
        } else {
            change
        }
    }

    fn step_mono_page(&mut self, now: InstantMs) -> bool {
        self.mono_page.invert(self.menu_inverse);
        let prev = self.mono_frame.0;
        let prefix = if self.scene == SCENE_HERO_U545 {
            "U545 "
        } else {
            "LIULI "
        };
        let vals = MenuValues::new(prefix, "Tap >  Hold OK  2s <", self.menu_level);
        let drew = with_menu::<{ u16::MAX }, { MONO_STYLE.row_height }, _>(
            self.use_zh(),
            self.menu_level,
            self.menu_inverse,
            |menu| {
                if self.mono_published_level == self.menu_level {
                    self.mono_page.draw(&mut self.mono_frame, &vals, menu, now)
                } else {
                    let old =
                        MenuValues::new(prefix, "Tap >  Hold OK  2s <", self.mono_published_level);
                    self.mono_page.draw_updated(
                        &mut self.mono_frame,
                        &old,
                        &vals,
                        liuli_menu_demo::level_readers(self.mono_page.menu_state()),
                        menu,
                        now,
                    )
                }
            },
        );
        self.mono_published_level = self.menu_level;
        let mut any_diff = false;
        for (p, old_page) in prev.iter().enumerate() {
            if let Some(new_page) = self.mono_frame.page(p)
                && changed_columns(old_page, new_page).is_some()
            {
                self.mono_page_rev[p] = self.mono_page_rev[p].wrapping_add(1);
                self.mono_changed |= 1 << p;
                any_diff = true;
            }
        }
        drew || any_diff
    }

    fn feed_mono_input(&mut self, input: RawInput, now: InstantMs) -> bool {
        let out = with_menu::<{ u16::MAX }, { MONO_STYLE.row_height }, _>(
            self.use_zh(),
            self.menu_level,
            self.menu_inverse,
            |menu| self.mono_page.input(menu, input, now),
        );
        match out {
            MenuOutcome::Action(Setting::Level(v)) => {
                self.menu_level = v;
            }
            MenuOutcome::Action(Setting::Invert(inv)) => {
                self.menu_inverse = inv;
                self.mono_page.invert(inv);
            }
            _ => {}
        }
        self.step_mono_page(now) || !matches!(out, MenuOutcome::Ignored)
    }

    fn viewport_class(&self) -> ViewportClass {
        ViewportClass::from_size(Size::new(self.w, self.h))
    }

    fn is_micro(&self) -> bool {
        self.viewport_class().is_micro()
    }

    fn is_round(&self) -> bool {
        self.panel.round
    }

    fn is_compact_h(&self) -> bool {
        !self.is_micro() && self.h <= 160
    }

    fn use_zh(&self) -> bool {
        self.zh && self.panel.supports_cjk
    }

    fn txt(&self, ascii: &'static str, zh: &'static str) -> &'static str {
        if self.use_zh() { zh } else { ascii }
    }

    fn theme_for_panel(panel: PanelSpec, dark: bool, scene: u32, theme_preset_idx: u8) -> Theme {
        if scene == SCENE_THEMES {
            let v = if dark {
                ThemeVariant::Dark
            } else {
                ThemeVariant::Light
            };
            let font = if panel.is_micro() {
                FontId::Small12
            } else {
                FontId::Body16
            };
            let base = match theme_preset_idx {
                1 => md1::theme(v, font),
                2 => md2::theme(v, font),
                3 => md3::theme(rgb8(103, 80, 164), v, font),
                4 => ios::theme(v, font),
                5 => fluent::theme(v, font),
                6 => mono::theme(v, font),
                _ => (if dark { Theme::DARK } else { Theme::LIGHT })
                    .with_typography(Typography::STANDARD.with_body(font)),
            };
            return match panel.color_mode {
                ColorMode::Monochrome1Bit => {
                    let themed = if theme_preset_idx == 6 {
                        base
                    } else {
                        let mono_c = if dark {
                            ColorScheme::MONO_DARK
                        } else {
                            ColorScheme::MONO_LIGHT
                        };
                        let effects = if panel.reduced_motion {
                            EffectsConfig::FLAT
                        } else {
                            EffectsConfig::FLAT.with_press_depth(true)
                        };
                        base.with_colors(mono_c)
                            .with_interaction(InteractionStyle::MONO)
                            .with_effects(effects)
                    };
                    if panel.is_micro() {
                        apply_micro_metrics(themed)
                    } else if panel.reduced_motion {
                        themed
                            .with_density(Density::MONO_COMPACT)
                            .with_motion(Motion::REDUCED)
                            .with_effects(EffectsConfig::FLAT)
                    } else {
                        themed.with_density(Density::MONO_COMPACT)
                    }
                }
                ColorMode::Grayscale => base
                    .with_color_mode(ColorMode::Grayscale)
                    .with_density(Density::MONO_COMPACT),
                ColorMode::FullColor => {
                    if panel.round {
                        base.with_density(Density::COMPACT)
                    } else if panel.true_black && dark {
                        let mut c = base.colors;
                        c.background = Rgb565::BLACK;
                        base.with_colors(c)
                    } else {
                        base
                    }
                }
            };
        }

        match panel.color_mode {
            ColorMode::Monochrome1Bit => {
                let v = if panel.dark_default {
                    ThemeVariant::Dark
                } else {
                    ThemeVariant::Light
                };
                let font = if panel.is_micro() {
                    FontId::Small12
                } else {
                    FontId::Body16
                };
                let t = mono::theme(v, font);
                if panel.is_micro() {
                    apply_micro_metrics(t)
                } else if panel.reduced_motion {
                    t.with_motion(Motion::REDUCED)
                        .with_effects(EffectsConfig::FLAT)
                } else {
                    t
                }
            }
            ColorMode::Grayscale => {
                let t = (if dark { Theme::DARK } else { Theme::LIGHT })
                    .with_density(Density::MONO_COMPACT);
                let mut c = t.colors;
                if dark {
                    c.accent = rgb8(224, 224, 224);
                    c.focus = rgb8(255, 255, 255);
                    c.on_accent = rgb8(18, 18, 18);
                }
                t.with_colors(c).with_color_mode(ColorMode::Grayscale)
            }
            ColorMode::FullColor => {
                let mut t = if dark { Theme::DARK } else { Theme::LIGHT };
                if panel.round {
                    t = t.with_density(Density::COMPACT);
                }
                if panel.true_black && dark {
                    t.colors.background = Rgb565::BLACK;
                }
                t
            }
        }
    }

    fn active_theme(&self) -> Theme {
        Self::theme_for_panel(self.panel, self.dark, self.scene, self.theme_preset_idx)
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
        let px = match self.viewport_class() {
            ViewportClass::Micro => 13,
            _ if self.is_compact_h() => 16,
            _ => 18,
        };
        let (fw, fh) = self.field.as_ref().map_or((1, 1), |f| {
            (f.style().width.max(1), f.style().height.max(1))
        });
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
            match self.panel.color_mode {
                ColorMode::Monochrome1Bit if self.panel.reduced_motion => {
                    mono::theme(ThemeVariant::Dark, FontId::Body16)
                        .with_motion(Motion::REDUCED)
                        .with_effects(EffectsConfig::FLAT)
                }
                ColorMode::Grayscale => Theme::LIGHT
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
    type ViewState = ();
    #[cfg(not(feature = "full-rebuild"))]
    const OUTPUT_VIEW: Option<OutputView<DocModel, ()>> =
        Some(OutputView::model(read_scene, |m, _, out| {
            doc_view(m).build(out)
        }));

    #[cfg(feature = "full-rebuild")]
    fn view(m: &DocModel) -> impl Scene {
        doc_view(m)
    }

    fn custom_view_sources(m: &DocModel, key: Key) -> u32 {
        if m.uses_mono_page() && (990..=997).contains(&key.0) {
            return 1 << (key.0 - 990);
        }
        match (m.scene, key.0) {
            (SCENE_TEXTBOX_IME, 101) => ImeInputs::Editor.source().mask(),
            (SCENE_TEXTBOX_IME, 102) => ImeInputs::Keyboard.source().mask(),
            (SCENE_QRCODE, 100) => QrInputs::Matrix.source().mask(),
            (SCENE_CALENDAR, 100) => CalendarInputs::Date.source().mask(),
            (SCENE_SLIDER, 103) => SlideInputs::Range.source().mask(),
            (SCENE_SPINBOX, 100) => SpinInputs::State.source().mask(),
            (SCENE_SEGMENTED, 101) => SegmentsInputs::Pin.source().mask(),
            (SCENE_SEGMENTED, 102) => SegmentsInputs::Ipv4.source().mask(),
            (SCENE_SEGMENTED, 103) => SegmentsInputs::Hex.source().mask(),
            (SCENE_DATETIME, 104) => DaysInputs::State.source().mask(),
            (SCENE_GAUGE, 101 | 102) => GaugeInputs::Value.source().mask(),
            (SCENE_GAUGE, 104) => GaugeInputs::Time.source().mask(),
            (SCENE_CHART, 101) => ChartInputs::MASK,
            (SCENE_WAVEFORM, 101) => WaveInputs::Revision.source().mask(),
            (SCENE_WAVEFORM, 102) => WaveInputs::PEAK.mask(),
            (SCENE_DMA_BANDS, 102) => DmaInputs::Band.source().mask(),
            _ => 0,
        }
    }

    type Msg = DocMsg;

    const ADAPTIVE_LAYOUT: bool = true;
    const NESTED_SCROLL: bool = true;

    fn resolve_layout(m: &mut Self::Model, cx: &mut LayoutContext<'_>) -> bool {
        #[cfg(feature = "replay-probe")]
        for key in (99..=250).chain([300, 316, 332]) {
            if let Some(slot) = cx.tree.find_slot_by_key(Key(key)) {
                let r = cx.tree.projected_screen_rect(slot);
                unsafe {
                    bounds(key, r.x, r.y, r.w, r.h);
                }
            }
        }
        if m.uses_mono_page() {
            if cx.focus != Some(Key(998)) {
                cx.requested_focus = Some(Key(998));
            }
            return false;
        }
        if m.scene == SCENE_FONTS_I18N
            && let Some(field) = m.field.as_mut()
            && field.sync_layout(cx, Key(110)).unwrap_or(false)
        {
            return true;
        }
        if matches!(m.scene, SCENE_MENU | SCENE_HERO_U545 | SCENE_MONO_XRAY) {
            let t = m.effective_menu_theme();
            return with_menu::<{ u16::MAX }, 16, _>(false, m.menu_level, m.menu_inverse, |menu| {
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
        if m.scene != SCENE_TEXTBOX_IME || key != Key(101) {
            return None;
        }
        let change = ImeInputs::Editor.edit(m, |ctrl| {
            if !ctrl.editor.apply(input) {
                return false;
            }
            let _ = ctrl.ime.clear_composing();
            true
        });
        if change == Change::Unchanged {
            return None;
        }
        m.now = now;
        Some(change)
    }

    fn next_deadline(m: &Self::Model, _now: InstantMs) -> Option<InstantMs> {
        let mut next: Option<InstantMs> = m.toast_until;
        if matches!(m.scene, SCENE_GAUGE | SCENE_WAVEFORM)
            && (m.scene != SCENE_WAVEFORM || m.wave_running)
        {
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
        if matches!(m.scene, SCENE_MENU | SCENE_HERO_U545 | SCENE_MONO_XRAY) && !m.uses_mono_page()
        {
            m.menu.bind_animation(MENU_KEY, f);
        }
    }

    fn on_timer(m: &mut Self::Model, now: InstantMs) -> Change {
        m.now = now;
        let mut outputs = Change::Unchanged;
        while unsafe { doc_has_cmd() } != 0 {
            let cmd = unsafe { doc_cmd_id() };
            let arg = unsafe { doc_cmd_arg() };
            if cmd == 91 && m.uses_mono_page() {
                m.mono_page.pressed(arg != 0, now);
                m.step_mono_page(now);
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
                    m.feed_mono_input(ev, now);
                    if arg == 2 {
                        m.mono_page.pressed(false, now);
                        let _ = m.step_mono_page(now);
                    }
                }
                continue;
            }
            let change = match (m.scene, cmd) {
                (SCENE_QRCODE, 1) => m.set_qr(arg.clamp(0, 2) as u8, m.qr_ecc),
                (SCENE_QRCODE, 2) => m.set_qr(
                    m.qr_payload_idx,
                    if arg != 0 { QrEcc::Medium } else { QrEcc::Low },
                ),
                (SCENE_TRANSACTIONS, 1) => {
                    TxInputs::Rollbacks.set(m, m.tx_rollback_err.wrapping_add(1))
                }
                (SCENE_TRANSACTIONS, 2) => TxInputs::Committed.set(
                    m,
                    i32::from(m.tx_val).saturating_add(arg).clamp(0, 100) as i16,
                ),
                (SCENE_SLIDER, 1) => SlideInputs::Value.set(m, arg.clamp(0, 100) as i16),
                (SCENE_SLIDER, 2) => SlideInputs::Kelvin.set(m, arg.clamp(2700, 6500) as i16),
                (SCENE_ARC_KNOB, 1) => KnobInputs::Gain.set(m, arg.clamp(0, 100) as i16),
                (SCENE_ARC_KNOB, 2) => KnobInputs::Mix.set(m, arg.clamp(0, 100) as i16),
                (SCENE_SPINBOX, 1) => SpinInputs::State.edit(m, |s| s.step_by(arg)),
                (SCENE_SPINBOX, 2) => SpinInputs::State.edit(m, |s| {
                    s.cycle_digit_cursor(3);
                    true
                }),
                (SCENE_CHART, 1) => ChartInputs::Mode.set(m, arg.clamp(0, 2) as u8),
                (SCENE_CHART, 2) => ChartInputs::Cursor.set(m, arg.clamp(0, 7) as usize),
                (SCENE_DMA_BANDS, 1) => DmaInputs::Band.set(m, arg),
                (SCENE_WAVEFORM, 1) => {
                    m.wave_running = arg != 0;
                    Change::Unchanged
                }
                (SCENE_BUTTON, 1) => {
                    set_layout_value(&mut m.btn_variant_idx, arg.clamp(0, 5) as u8)
                }
                (SCENE_BUTTON, 2) => set_layout_value(&mut m.disabled_btn, arg != 0),
                (SCENE_THEMES, 1) => {
                    set_layout_value(&mut m.theme_preset_idx, arg.clamp(0, 6) as u8)
                }
                (SCENE_THEMES, 2) => set_layout_value(&mut m.dark, arg != 0),
                (SCENE_ANIMATIONS, 1) => {
                    set_layout_value(&mut m.anim_kind_idx, arg.clamp(0, 5) as usize)
                }
                (SCENE_ANIMATIONS, 2) => {
                    m.anim_page_num = (m.anim_page_num % 3) + 1;
                    m.trans.start(ANIM_KINDS[m.anim_kind_idx], now, 420);
                    Change::View
                }
                (SCENE_IMAGES_LAYERS, 1) => {
                    set_layout_value(&mut m.tilt_deg, arg.clamp(0, 75) as u8)
                }
                (SCENE_IMAGES_LAYERS, 2) => set_layout_value(&mut m.glass_on, arg != 0),
                (SCENE_FONTS_I18N, 1) => {
                    m.rebuild_field(arg.clamp(0, 2) as u8);
                    Change::View
                }
                (SCENE_OVERLAYS, 1) => {
                    m.overlay_mode = arg.clamp(0, 3) as u8;
                    if m.overlay_mode == 2 {
                        m.sheet.open_detent(1, now);
                    } else {
                        m.sheet.close(now);
                    }
                    m.drawer.set_open(m.overlay_mode == 3, now);
                    Change::View
                }
                (SCENE_TABLE_LIST, 1) => set_layout_value(&mut m.vlist_mode, arg != 0),
                (SCENE_TABLE_LIST, 2) => set_layout_value(&mut m.vlist_offset, arg.max(0)),
                (SCENE_MENU | SCENE_HERO_U545 | SCENE_MONO_XRAY, 1) => {
                    let change = set_layout_value(&mut m.menu_inverse, arg != 0);
                    if m.uses_mono_page() {
                        m.step_mono_page(now);
                        m.take_mono_change()
                    } else {
                        change
                    }
                }
                (SCENE_MENU | SCENE_HERO_U545 | SCENE_MONO_XRAY, 2) => {
                    let level = [25u8, 50, 75, 100][arg.clamp(0, 3) as usize];
                    if m.uses_mono_page() {
                        m.menu_level = level;
                        m.step_mono_page(now);
                        m.take_mono_change()
                    } else {
                        m.change_menu_level(level)
                    }
                }
                _ => Change::Unchanged,
            };
            outputs = outputs.merge(change);
        }
        if m.uses_mono_page() {
            if m.mono_page.needs_frame() {
                m.step_mono_page(now);
            }
            return outputs.merge(m.take_mono_change());
        }
        if let Some(until) = m.toast_until
            && now >= until
        {
            m.toast_until = None;
            outputs = Change::View;
        }
        if m.scene == SCENE_WAVEFORM && m.wave_running {
            m.wave_phase = (m.wave_phase + 1) % 16;
            let amp = match m.wave_phase {
                0..=3 => 25 + m.wave_phase * 20,
                4..=7 => 85 - (m.wave_phase - 4) * 35,
                8..=11 => -30 - (m.wave_phase - 8) * 18,
                _ => -80 + (m.wave_phase - 12) * 24,
            } as i16;
            let peak = m.wave.peak_hold;
            m.wave.push(amp);
            outputs = outputs.merge(WaveInputs::Revision.set(m, m.wave_revision.wrapping_add(1)));
            if m.wave.peak_hold != peak {
                outputs = outputs.merge(Change::Sources(WaveInputs::PEAK.mask()));
            }
        } else if m.scene == SCENE_GAUGE {
            outputs = outputs.merge(GaugeInputs::Value.set(m, ((m.gauge_val + 3) % 101).max(8)));
            outputs = outputs.merge(Change::Sources(GaugeInputs::Time.source().mask()));
        }
        outputs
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
            let (_, cp) = m
                .scroll_pull
                .on_overscroll(unconsumed_delta, at_end, phase, now);
            let cg = m
                .scroll_glow
                .on_overscroll(unconsumed_delta, at_end, phase, now);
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
            SCENE_SLIDER => k == 103,
            SCENE_ARC_KNOB => k == 110 || k == 111,
            SCENE_DROPDOWN_ROLLER => k == 120,
            SCENE_SPINBOX => k == 100,
            SCENE_SEGMENTED => matches!(k, 101 | 102 | 103),
            SCENE_DATETIME => matches!(k, 101 | 102 | 103 | 104),
            SCENE_CALENDAR => k == 100,
            SCENE_TEXTBOX_IME => matches!(k, 101 | 102),
            SCENE_RICHTEXT => {
                k == 101
                    && matches!(
                        ev.phase,
                        PointerPhase::Down | PointerPhase::Up | PointerPhase::Cancel
                    )
            }
            SCENE_CHART => k == 101 && matches!(ev.phase, PointerPhase::Down | PointerPhase::Move),
            SCENE_OVERLAYS => m.overlay_mode == 2 && k == 942,
            SCENE_FONTS_I18N => k == 110 && ev.phase == PointerPhase::Down,
            SCENE_MENU | SCENE_HERO_U545 | SCENE_MONO_XRAY if m.uses_mono_page() => k == 998,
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
                    m.take_mono_change()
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
                    return ScrollInputs::Offset.set(m, offset);
                }
                if matches!(m.scene, SCENE_MENU | SCENE_HERO_U545 | SCENE_MONO_XRAY)
                    && key.0 >= MENU_KEY.0
                {
                    return with_menu::<{ u16::MAX }, 16, _>(
                        false,
                        m.menu_level,
                        m.menu_inverse,
                        |menu| menu.scroll(&mut m.menu, key, offset),
                    );
                }
                Change::Unchanged
            }
            DocMsg::Pointer(key, ev) => match m.scene {
                SCENE_MENU | SCENE_HERO_U545 | SCENE_MONO_XRAY
                    if m.uses_mono_page() && key == Key(998) =>
                {
                    let outcome = with_menu::<{ u16::MAX }, { MONO_STYLE.row_height }, _>(
                        m.use_zh(),
                        m.menu_level,
                        m.menu_inverse,
                        |menu| {
                            m.mono_page.on_pointer_with_softkeys(
                                menu, MENU_HELP, 3, ev.local, ev.phase, now,
                            )
                        },
                    );
                    let ch = match outcome {
                        MonoPagePointer::Softkey(0) => {
                            m.feed_mono_input(RawInput::Nav(NavDir::Next), now)
                        }
                        MonoPagePointer::Softkey(1) => m.feed_mono_input(RawInput::Activate, now),
                        MonoPagePointer::Softkey(2) => m.feed_mono_input(RawInput::Back, now),
                        MonoPagePointer::Menu(MenuOutcome::Action(Setting::Level(v))) => {
                            m.menu_level = v;
                            true
                        }
                        MonoPagePointer::Menu(MenuOutcome::Action(Setting::Invert(inv))) => {
                            m.menu_inverse = inv;
                            m.mono_page.invert(inv);
                            true
                        }
                        MonoPagePointer::Menu(MenuOutcome::Navigated) => true,
                        MonoPagePointer::Menu(MenuOutcome::Ignored) => {
                            if ev.phase == PointerPhase::Up
                                && m.mono_page
                                    .item_rect(MENU_HEADER)
                                    .is_some_and(|r| r.contains_point(ev.local))
                            {
                                if m.mono_page.menu_state().depth() > 0 {
                                    m.feed_mono_input(RawInput::Back, now)
                                } else {
                                    m.menu_level = match m.menu_level {
                                        0..=24 => 25,
                                        25..=49 => 50,
                                        50..=74 => 75,
                                        75..=99 => 100,
                                        _ => 25,
                                    };
                                    true
                                }
                            } else {
                                false
                            }
                        }
                        MonoPagePointer::Menu(MenuOutcome::DepthLimit)
                        | MonoPagePointer::Softkey(_) => false,
                    };
                    if ch || m.step_mono_page(now) {
                        m.take_mono_change()
                    } else {
                        Change::Unchanged
                    }
                }
                SCENE_SLIDER => {
                    if key == Key(103) {
                        SlideInputs::Range.edit(m, |s| s.on_pointer(ev.size, ev))
                    } else {
                        Change::Unchanged
                    }
                }
                SCENE_ARC_KNOB => {
                    if matches!(ev.phase, PointerPhase::Down | PointerPhase::Move) {
                        let v = arc_knob_from_pointer(ev, 0, 100, 1);
                        if key == Key(110) {
                            KnobInputs::Gain.set(m, v)
                        } else {
                            KnobInputs::Mix.set(m, v)
                        }
                    } else {
                        Change::Unchanged
                    }
                }
                SCENE_DROPDOWN_ROLLER => {
                    if m.roller.on_pointer(ev.size, ev) {
                        Change::View
                    } else {
                        Change::Unchanged
                    }
                }
                SCENE_SPINBOX => SpinInputs::State.edit(m, |s| s.on_pointer(ev.size, ev)),
                SCENE_SEGMENTED => match key.0 {
                    101 => SegmentsInputs::Pin.edit(m, |s| s.on_pointer(ev.size, ev)),
                    103 => SegmentsInputs::Hex.edit(m, |s| s.on_pointer(ev.size, ev)),
                    _ => SegmentsInputs::Ipv4.edit(m, |s| s.on_pointer(ev.size, ev)),
                },
                SCENE_DATETIME => {
                    let ch = match key.0 {
                        101 => m.date.on_pointer(ev.size, ev),
                        102 => m.time.on_pointer(ev.size, ev),
                        103 => m.dur.on_pointer(ev.size, ev),
                        _ => return DaysInputs::State.edit(m, |s| s.on_pointer(ev.size, ev)),
                    };
                    if ch { Change::View } else { Change::Unchanged }
                }
                SCENE_CALENDAR => CalendarInputs::Date.edit(m, |cal| cal.on_pointer(ev.size, ev)),
                SCENE_TEXTBOX_IME => {
                    if key == Key(102) {
                        ImeInputs::Keyboard.edit(m, |ctrl| {
                            let (changed, done) =
                                ctrl.on_keyboard_pointer(&DEFAULT_PINYIN_DICT, ev);
                            changed || done
                        })
                    } else {
                        let font = if m.is_micro() {
                            medium_6x10()
                        } else {
                            color_fonts().get(FontId::Body16).clone()
                        };
                        ImeInputs::Editor.edit(m, |ctrl| ctrl.on_textbox_pointer(ev, Some(&font)))
                    }
                }
                SCENE_RICHTEXT => match ev.phase {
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
                },
                SCENE_CHART => {
                    if m.chart_mode != 0 {
                        return Change::Unchanged;
                    }
                    m.telemetry.cursor = ChartCursor {
                        sample_index: Some(m.chart_cursor),
                    };
                    if m.telemetry.on_pointer(ev)
                        && let Some(index) = m.telemetry.sample_index()
                    {
                        ChartInputs::Cursor.set(m, index)
                    } else {
                        Change::Unchanged
                    }
                }
                SCENE_OVERLAYS if key == Key(942) => m.sheet.handle_pointer(ev, now),
                SCENE_FONTS_I18N => {
                    if let Some(field) = m.field.as_mut()
                        && field.on_pointer(ev)
                    {
                        Change::View
                    } else {
                        Change::Unchanged
                    }
                }
                _ => Change::Unchanged,
            },
            DocMsg::Action(ev) => match m.scene {
                SCENE_BUTTON => {
                    if ev.kind == ActionKind::Activate {
                        let hits = ButtonInputs::Hits.set(m, m.btn_hits.wrapping_add(1));
                        if (101..=106).contains(&ev.key.0)
                            && m.btn_variant_idx != (ev.key.0 - 101) as u8
                        {
                            m.btn_variant_idx = (ev.key.0 - 101) as u8;
                            return Change::View;
                        } else if ev.key == Key(107) {
                            m.disabled_btn = !m.disabled_btn;
                            return Change::View;
                        }
                        return hits;
                    }
                    Change::Unchanged
                }
                SCENE_SWITCH_CHECK => match ev.key.0 {
                    101 if matches!(ev.kind, ActionKind::Toggle | ActionKind::Activate) => {
                        CheckInputs::A.set(m, !m.toggle_a)
                    }
                    102 if matches!(ev.kind, ActionKind::Toggle | ActionKind::Activate) => {
                        CheckInputs::B.set(m, !m.toggle_b)
                    }
                    103 if matches!(ev.kind, ActionKind::Toggle | ActionKind::Activate) => {
                        CheckInputs::Checked.set(m, !m.chk_a)
                    }
                    104..=106 if ev.kind == ActionKind::Activate => {
                        CheckInputs::Radio.set(m, (ev.key.0 - 104) as u8)
                    }
                    _ => return Change::Unchanged,
                },
                SCENE_SLIDER => match (ev.key.0, ev.kind) {
                    (101, ActionKind::SetValue(v)) => SlideInputs::Value.set(m, v),
                    (101, ActionKind::Adjust(d)) => {
                        SlideInputs::Value.set(m, (m.slider_val + d * 5).clamp(0, 100))
                    }
                    (102, ActionKind::SetValue(v)) => SlideInputs::Tick.set(m, v),
                    (102, ActionKind::Adjust(d)) => {
                        SlideInputs::Tick.set(m, (m.tick_slider + d * 10).clamp(0, 100))
                    }
                    (103, _) => SlideInputs::Range.edit(m, |s| s.on_action(ev)),
                    (104, ActionKind::SetValue(v)) => SlideInputs::Kelvin.set(m, v),
                    (104, ActionKind::Adjust(d)) => {
                        SlideInputs::Kelvin.set(m, (m.kelvin + d * 200).clamp(2700, 6500))
                    }
                    _ => return Change::Unchanged,
                },
                SCENE_ARC_KNOB => {
                    let delta = match ev.kind {
                        ActionKind::Adjust(d) => d * 4,
                        ActionKind::Activate => 10,
                        _ => return Change::Unchanged,
                    };
                    if ev.key == Key(111) {
                        KnobInputs::Mix.set(m, (m.knob_mix + delta).rem_euclid(101))
                    } else {
                        KnobInputs::Gain.set(m, (m.knob_gain + delta).rem_euclid(101))
                    }
                }
                SCENE_DROPDOWN_ROLLER => {
                    let (dd_ch, _) = m.dropdown.on_action(ev, Key(102), Key(103), 110, 4);
                    if matches!(dd_ch, Change::View) {
                        return Change::View;
                    }
                    if ev.key == Key(120) && m.roller.handle_action(ev.kind) {
                        return Change::View;
                    }
                    Change::Unchanged
                }
                SCENE_SPINBOX => {
                    if ev.kind == ActionKind::Activate {
                        match ev.key.0 {
                            101 | 102 => {
                                return SpinInputs::State.edit(m, |s| {
                                    s.on_action(UiAction {
                                        key: Key(100),
                                        kind: ActionKind::Adjust(if ev.key == Key(101) {
                                            -1
                                        } else {
                                            1
                                        }),
                                    })
                                });
                            }
                            103 => {
                                return SpinInputs::State.edit(m, |s| {
                                    s.cycle_digit_cursor(3);
                                    true
                                });
                            }
                            _ => {}
                        }
                    }
                    SpinInputs::State.edit(m, |s| s.on_action(ev))
                }
                SCENE_SEGMENTED => match ev.key.0 {
                    101 => SegmentsInputs::Pin.edit(m, |s| s.on_action(ev)),
                    102 => SegmentsInputs::Ipv4.edit(m, |s| s.on_action(ev)),
                    103 => SegmentsInputs::Hex.edit(m, |s| s.on_action(ev)),
                    _ => Change::Unchanged,
                },
                SCENE_DATETIME => {
                    let ch = match ev.key.0 {
                        101 => m.date.on_action(ev),
                        102 => m.time.on_action(ev),
                        103 => m.dur.on_action(ev),
                        104 => return DaysInputs::State.edit(m, |s| s.on_action(ev)),
                        _ => false,
                    };
                    if ch { Change::View } else { Change::Unchanged }
                }
                SCENE_CALENDAR => CalendarInputs::Date.edit(m, |cal| cal.on_action(ev)),
                SCENE_TEXTBOX_IME => {
                    if ev.key == Key(102) {
                        return ImeInputs::Keyboard.edit(m, |ctrl| match ev.kind {
                            ActionKind::Nav(dir) => ctrl.on_keyboard_nav(&DEFAULT_PINYIN_DICT, dir),
                            kind => {
                                let (changed, done) =
                                    ctrl.on_keyboard_action(&DEFAULT_PINYIN_DICT, kind);
                                changed || done
                            }
                        });
                    }
                    if ev.kind != ActionKind::Activate {
                        return Change::Unchanged;
                    }
                    ImeInputs::Editor.edit(m, |ctrl| match ev.key.0 {
                        103 => {
                            let mode = match ctrl.ime.mode() {
                                InputMode::EnLower => InputMode::ZhPinyin,
                                InputMode::ZhPinyin => InputMode::ZhT9,
                                InputMode::ZhT9 => InputMode::Numeric,
                                _ => InputMode::EnLower,
                            };
                            ctrl.ime.set_mode(mode);
                            true
                        }
                        104 | 108 => {
                            ctrl.editor.clear();
                            let _ = ctrl.cancel_preedit();
                            true
                        }
                        105..=107 => {
                            let input = match ev.key.0 {
                                105 => TextInput::Commit("OK"),
                                106 => TextInput::Commit("1"),
                                _ => TextInput::Backspace,
                            };
                            let edited = ctrl.editor.apply(input);
                            let cleared = !matches!(ctrl.ime.clear_composing(), ImeEvent::None);
                            edited || cleared
                        }
                        _ => false,
                    })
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
                                return GaugeInputs::Value
                                    .set(m, (m.gauge_val + d * 5).clamp(0, 100))
                                    .merge(Change::Sources(GaugeInputs::Time.source().mask()));
                            }
                            ActionKind::Activate => {
                                return GaugeInputs::Value
                                    .set(m, (m.gauge_val + 15) % 101)
                                    .merge(Change::Sources(GaugeInputs::Time.source().mask()));
                            }
                            _ => {}
                        }
                    }
                    Change::Unchanged
                }
                SCENE_CHART => {
                    if ev.kind == ActionKind::Activate {
                        ChartInputs::Mode.set(m, (m.chart_mode + 1) % 3)
                    } else if let ActionKind::Adjust(d) = ev.kind {
                        ChartInputs::Cursor.set(
                            m,
                            (m.chart_cursor as isize + d as isize).rem_euclid(8) as usize,
                        )
                    } else {
                        Change::Unchanged
                    }
                }
                SCENE_WAVEFORM if ev.kind == ActionKind::Activate => {
                    m.wave_running = !m.wave_running;
                    Change::Unchanged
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
                        if !m.vlist_mode
                            && let Some(row) =
                                DOC_TABLE.row_action(if m.is_micro() { 2 } else { 3 }, ev)
                        {
                            return TableInputs::Selection.set(m, Some(row));
                        }
                    }
                    Change::Unchanged
                }
                SCENE_TABS_NAV => {
                    if ev.kind == ActionKind::Activate {
                        match ev.key.0 {
                            110..=112 => {
                                m.tabs_idx = (ev.key.0 - 110) as u8;
                                return Change::View;
                            }
                            120 => {
                                let _ = m.nav.push(1);
                                return Change::View;
                            }
                            121 => {
                                let _ = m.nav.pop();
                                return Change::View;
                            }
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
                            ActionKind::Activate if ev.key == Key(998) => {
                                m.feed_mono_input(RawInput::Activate, now)
                            }
                            ActionKind::Dismiss => m.feed_mono_input(RawInput::Back, now),
                            ActionKind::Adjust(d) => m.feed_mono_input(
                                RawInput::Nav(if d >= 0 { NavDir::Next } else { NavDir::Prev }),
                                now,
                            ),
                            _ => false,
                        };
                        return if res {
                            m.take_mono_change()
                        } else {
                            Change::Unchanged
                        };
                    }
                    let t = m.effective_menu_theme();
                    match with_menu::<{ u16::MAX }, 16, _>(
                        false,
                        m.menu_level,
                        m.menu_inverse,
                        |menu| {
                            let mut menu = menu;
                            menu.motion = (!t.motion.reduced).then_some(t.motion.page);
                            menu.handle(&mut m.menu, ev, t, now)
                        },
                    ) {
                        MenuOutcome::Action(Setting::Level(v)) => m.change_menu_level(v),
                        MenuOutcome::Action(Setting::Invert(inv)) => {
                            m.menu_inverse = inv;
                            Change::View
                        }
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
                            250 => return HmiInputs::Toggle.set(m, !m.form_toggle),
                            281..=283 => m.wizard_step = (ev.key.0 - 281) as u8,
                            _ => return Change::Unchanged,
                        }
                        return Change::View;
                    } else if ev.kind == ActionKind::Toggle && ev.key == Key(250) {
                        return HmiInputs::Toggle.set(m, !m.form_toggle);
                    }
                    Change::Unchanged
                }
                SCENE_OVERLAYS => {
                    if m.overlay_mode == 2 {
                        let ch = m.sheet.handle_action(Key(940), Key(942), ev, now);
                        if matches!(ch, Change::View) {
                            if !m.sheet.open {
                                m.overlay_mode = 0;
                            }
                            return Change::View;
                        }
                    }
                    if m.overlay_mode == 3 {
                        let items = [
                            (
                                Key(955),
                                TextRef::Static(if m.is_micro() { "Dash" } else { "Dashboard" }),
                                IconKind::Gauge,
                            ),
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
                            101 => {
                                m.overlay_mode = 1;
                            }
                            102 => {
                                m.overlay_mode = 2;
                                m.sheet.open_detent(1, now);
                            }
                            103 => {
                                m.overlay_mode = 3;
                                m.drawer.set_open(true, now);
                            }
                            104 => {
                                m.toast_until = Some(now.saturating_add(1600));
                            }
                            931 | 932 => {
                                m.overlay_mode = 0;
                                m.toast_until = Some(now.saturating_add(1200));
                            }
                            945 => {
                                m.sheet.close(now);
                                m.overlay_mode = 0;
                                m.toast_until = Some(now.saturating_add(1200));
                            }
                            _ => return Change::Unchanged,
                        }
                        return Change::View;
                    }
                    Change::Unchanged
                }
                SCENE_QRCODE if ev.kind == ActionKind::Activate => match ev.key.0 {
                    101 => m.set_qr((m.qr_payload_idx + 1) % 3, m.qr_ecc),
                    102 => m.set_qr(
                        m.qr_payload_idx,
                        if m.qr_ecc == QrEcc::Low {
                            QrEcc::Medium
                        } else {
                            QrEcc::Low
                        },
                    ),
                    _ => Change::Unchanged,
                },
                SCENE_TRANSACTIONS => match (ev.key.0, ev.kind) {
                    (101, ActionKind::Activate) => {
                        return TxInputs::Committed.set(m, (m.tx_val + 10).min(100));
                    }
                    (102, ActionKind::Activate) => {
                        return TxInputs::Committed.set(m, (m.tx_val - 5).max(0));
                    }
                    (_, ActionKind::Adjust(d)) => {
                        return TxInputs::Committed.set(m, (m.tx_val + d * 5).clamp(0, 100));
                    }
                    _ => Change::Unchanged,
                },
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
                SCENE_INDEV_FOCUS => match (ev.key.0, ev.kind) {
                    (101, ActionKind::Activate | ActionKind::Toggle) => {
                        FocusInputs::Checked.set(m, !m.indev_chk)
                    }
                    (102, ActionKind::SetValue(v)) => FocusInputs::Value.set(m, v),
                    (102, ActionKind::Adjust(d)) => {
                        FocusInputs::Value.set(m, (m.indev_val + d * 5).clamp(0, 100))
                    }
                    (103, ActionKind::Activate) => FocusInputs::Value
                        .set(m, 45)
                        .merge(FocusInputs::Checked.set(m, true)),
                    _ => Change::Unchanged,
                },
                SCENE_THEMES => {
                    if ev.key == Key(113)
                        && matches!(ev.kind, ActionKind::Toggle | ActionKind::Activate)
                    {
                        return CheckInputs::A.set(m, !m.toggle_a);
                    }
                    if ev.kind == ActionKind::Activate {
                        if (101..=107).contains(&ev.key.0) {
                            m.theme_preset_idx = (ev.key.0 - 101) as u8;
                            return Change::View;
                        }
                        if ev.key == Key(108) {
                            m.dark = !m.dark;
                            return Change::View;
                        }
                        if ev.key == Key(109) {
                            m.theme_preset_idx = (m.theme_preset_idx + 1) % 7;
                            return Change::View;
                        }
                        if ev.key == Key(112) {
                            return CheckInputs::A.set(m, !m.toggle_a);
                        }
                    }
                    Change::Unchanged
                }
                SCENE_ANIMATIONS if ev.kind == ActionKind::Activate => {
                    match ev.key.0 {
                        101 => m.anim_kind_idx = (m.anim_kind_idx + 1) % ANIM_KINDS.len(),
                        102 => {
                            m.anim_page_num = if m.anim_page_num >= 3 {
                                1
                            } else {
                                m.anim_page_num + 1
                            };
                            m.trans.start(ANIM_KINDS[m.anim_kind_idx], now, 420);
                        }
                        _ => return Change::Unchanged,
                    }
                    Change::View
                }
                SCENE_IMAGES_LAYERS if ev.kind == ActionKind::Activate => {
                    match ev.key.0 {
                        101 => {
                            m.tilt_deg = (m.tilt_deg + 16) % 72;
                        }
                        102 => {
                            m.glass_on = !m.glass_on;
                        }
                        103 => return LayerInputs::Stamp.set(m, m.stamp_hits.wrapping_add(1)),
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
                    let next = match m.dma_highlight_band {
                        -1 => 1,
                        1 => 3,
                        _ => -1,
                    };
                    DmaInputs::Band.set(m, next)
                }
                _ => Change::Unchanged,
            },
        }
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
                let (bg_col, ink_col) = if m.panel.dark_default {
                    (Rgb565::BLACK, Rgb565::WHITE)
                } else {
                    (Rgb565::WHITE, Rgb565::BLACK)
                };
                let w = m.mono_frame.width();
                let h = m.mono_frame.height();
                let page_y = page * 8;
                let row_h = h.saturating_sub(page_y).min(8);
                canvas.fill(Rect::new(0, 0, w as u32, row_h as u32), bg_col)?;
                for bit in 0..row_h {
                    let y = page_y + bit;
                    let mut col = 0usize;
                    while col < w {
                        if m.mono_frame.pixel(col, y) {
                            let start = col;
                            while col < w && m.mono_frame.pixel(col, y) {
                                col += 1;
                            }
                            canvas.fill(
                                Rect::new(start as i32, bit as i32, (col - start) as u32, 1),
                                ink_col,
                            )?;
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
            (SCENE_TEXTBOX_IME, 102) => {
                paint_soft_keyboard(&m.ime_ctrl.ime, &DEFAULT_PINYIN_DICT, props, canvas)
            }
            (SCENE_RICHTEXT, 101) => {
                let t = m.active_theme();
                let spans = [
                    TextSpan::badge("OK", t.on_accent, t.accent),
                    TextSpan::new(" Node ")
                        .with_icon(IconKind::Gauge)
                        .with_bold(true),
                    TextSpan::new("v1.0 ").with_strikethrough(true),
                    TextSpan::new("Inspect").with_underline(true).with_link(1),
                ];
                paint_rich_text_with(&spans, RichTextOptions::DEFAULT, props, canvas)
            }
            (SCENE_GAUGE, 101) => {
                let d = if m.is_micro() {
                    40
                } else if m.is_round() {
                    58
                } else if m.is_compact_h() {
                    70
                } else {
                    86
                };
                paint_gauge(
                    GaugeSpec {
                        min: 0,
                        max: 100,
                        value: m.gauge_val,
                        ticks: 9,
                        diameter: d,
                        label: TextRef::Static("RPM"),
                    },
                    props,
                    canvas,
                )
            }
            (SCENE_GAUGE, 102) => paint_segmented_arc_gauge(
                (m.gauge_val / 10).max(1) as u8,
                10,
                6,
                8,
                if m.is_micro() { "LD" } else { "LOAD" },
                props,
                canvas,
            ),
            (SCENE_GAUGE, 103) => paint_meter(props, canvas),
            (SCENE_GAUGE, 104) => paint_spinner(m.now, props, canvas),
            (SCENE_CHART, 101) => {
                let s0 = ChartSeries {
                    name: "CH1",
                    color: props.accent,
                    values: &[18, 42, 65, 55, 84, 72, 68, 78],
                };
                let s1 = ChartSeries {
                    name: "CH2",
                    color: rgb8(245, 158, 11),
                    values: &[30, 28, 36, 48, 52, 60, 46, 54],
                };
                match m.chart_mode {
                    1 => paint_area_chart(s0, ChartAxisSpec::DEFAULT, props, canvas),
                    2 => paint_donut_chart(
                        &[
                            DonutSlice {
                                label: "DMA",
                                value: 62,
                                color: props.accent,
                            },
                            DonutSlice {
                                label: "CPU",
                                value: 38,
                                color: rgb8(245, 158, 11),
                            },
                        ],
                        55,
                        "62%",
                        props,
                        canvas,
                    ),
                    _ => m.telemetry.paint_with_cursor(
                        &[s0, s1],
                        TELEMETRY_AXIS,
                        Some(
                            ThresholdBand::new(rgb8(239, 68, 68))
                                .with_upper(80)
                                .with_lower(20),
                        ),
                        ChartCursor {
                            sample_index: Some(m.chart_cursor),
                        },
                        props,
                        canvas,
                    ),
                }
            }
            (SCENE_WAVEFORM, 101) => paint_waveform(&m.wave, -100, 100, true, props, canvas),
            (SCENE_WAVEFORM, 102) => paint_vu_meter(
                u16::from(m.wave.peak_hold.clamp(0, 100) as u8),
                100,
                88,
                10,
                false,
                props,
                canvas,
            ),
            (SCENE_WAVEFORM, 103) => paint_status_grid(
                2,
                4,
                &[20, 65, 92, 40, 80, 15, 55, 70],
                0,
                100,
                rgb8(34, 197, 94),
                rgb8(239, 68, 68),
                props,
                canvas,
            ),
            (SCENE_HMI, 210) => paint_tree_row(
                TreeNodeSpec::new(TextRef::Static("Sensor Bus"), 1)
                    .with_children(true, m.tree_expanded)
                    .with_selected(m.tree_expanded),
                props,
                st,
                canvas,
            ),
            (SCENE_HMI, 220) => {
                paint_wizard_steps(&["Init", "Cal", "Run"], m.wizard_step, 0, props, canvas)
            }
            (SCENE_QRCODE, 100) => {
                paint_qr_code(&m.qr, if m.is_micro() { 1 } else { 2 }, props, canvas)
            }
            (SCENE_TRANSACTIONS, 103) => paint_meter(props, canvas),
            (SCENE_IMAGES_LAYERS, 100) => {
                let sz = canvas.size();
                let bmp = cassette_bmp();
                let max_w = sz.width.min(u32::from(bmp.width()));
                let max_h = sz.height.min(u32::from(bmp.height()));
                if max_w > 0 && max_h > 0 {
                    let rect = Rect::new(
                        ((sz.width - max_w) / 2) as i32,
                        ((sz.height - max_h) / 2) as i32,
                        max_w,
                        max_h,
                    );
                    canvas.bitmap_fit(rect, bmp, ImageFit::Contain, m.tilt_deg, 15)
                } else {
                    Ok(())
                }
            }
            (SCENE_DMA_BANDS, 101) => {
                let d = if m.is_micro() { 44 } else { 70 };
                paint_gauge(
                    GaugeSpec {
                        min: 0,
                        max: 100,
                        value: 64,
                        ticks: 8,
                        diameter: d,
                        label: TextRef::Static("DMA"),
                    },
                    props,
                    canvas,
                )
            }
            (SCENE_DMA_BANDS, 102) => {
                paint_waveform(&m.wave, -100, 100, true, props, canvas)?;
                if m.dma_highlight_band >= 0 {
                    let band_y = m.dma_highlight_band * 8;
                    let sz = canvas.size();
                    if band_y >= 0 && (band_y as u32) < sz.height {
                        let band_h = 16u32.min(sz.height.saturating_sub(band_y as u32));
                        if band_h >= 2 && sz.width > 4 {
                            let h_col = if canvas.is_monochrome() {
                                props.fg
                            } else {
                                props.focus_color
                            };
                            canvas.stroke_rect(
                                Rect::new(1, band_y, sz.width - 2, band_h),
                                h_col,
                                1,
                            )?;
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
fn doc_view(m: &DocModel) -> impl Scene {
    #[cfg(feature = "replay-probe")]
    VIEWS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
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
        Props::new()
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

const BUTTON_VARIANTS: [(ButtonVariant, &str); 6] = [
    (ButtonVariant::Primary, "Primary"),
    (ButtonVariant::Secondary, "Secondary"),
    (ButtonVariant::Outline, "Outline"),
    (ButtonVariant::Ghost, "Ghost"),
    (ButtonVariant::Danger, "Danger"),
    (ButtonVariant::Surface, "Surface"),
];
const BUTTON_STATUS: Output = text_output!(
    [
        v = ButtonInputs::Variant.source(),
        hits = ButtonInputs::Hits.source(),
        off = ButtonInputs::Disabled.source()
    ],
    "{} #{} ({})",
    BUTTON_VARIANTS[v as usize % BUTTON_VARIANTS.len()].1,
    hits,
    if off { "OFF" } else { "ON" }
);

fn view_buttons(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let idx = (m.btn_variant_idx as usize) % BUTTON_VARIANTS.len();
    if m.is_micro() {
        return ui.column(
            Key(10),
            Props::new().size(Length::Fill(1), Length::Fill(1)).gap(2),
            |c| {
                with_values(m, |v| {
                    c.raw().output(Key(100), t.caption(), v, &BUTTON_STATUS)
                })?;
                c.row(
                    Key(20),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .gap(3),
                    |r| {
                        let b0 = t.button_state(BUTTON_VARIANTS[idx].0, !m.disabled_btn);
                        r.raw().button(
                            Key(101 + idx as u32),
                            b0.checked(!m.disabled_btn)
                                .text(TextRef::Static(BUTTON_VARIANTS[idx].1)),
                        )?;
                        let d_idx = if idx == 4 { 0 } else { 4 };
                        r.raw().button(
                            Key(101 + d_idx as u32),
                            t.button(BUTTON_VARIANTS[d_idx].0)
                                .checked(false)
                                .text(TextRef::Static(BUTTON_VARIANTS[d_idx].1)),
                        )
                    },
                )?;
                c.row(
                    Key(30),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .gap(3)
                        .align_cross(Align::Center),
                    |r| {
                        r.raw().button(
                            Key(107),
                            t.button(ButtonVariant::Outline)
                                .checked(m.disabled_btn)
                                .text(TextRef::Static(if m.disabled_btn {
                                    "Enable"
                                } else {
                                    "Disable"
                                })),
                        )?;
                        badge_button(
                            r.raw(),
                            [Key(108), Key(109), Key(110)],
                            TextRef::Static("Alarm"),
                            TextRef::Static("12"),
                            t.danger,
                            t,
                        )
                    },
                )
            },
        );
    }
    let compact = m.is_compact_h();
    let round = m.is_round();
    let cols = if round { 2 } else { 3 };
    let gap = if compact {
        3
    } else if round {
        4
    } else {
        6
    };
    let btn_h = if compact {
        22
    } else if round {
        24
    } else {
        28
    };
    ui.column(
        Key(10),
        Props::new().size(Length::Fill(1), Length::Fill(1)).gap(gap),
        |c| {
            with_values(m, |v| {
                c.raw().output(Key(100), t.caption(), v, &BUTTON_STATUS)
            })?;
            c.grid(
                Key(20),
                cols,
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .gap(gap),
                |g| {
                    for (i, (v, name)) in BUTTON_VARIANTS.into_iter().enumerate() {
                        let is_sel = idx == i;
                        let en = !(m.disabled_btn && is_sel);
                        let base = t.button_state(v, en);
                        g.raw().button(
                            Key(101 + i as u32),
                            base.size(Length::Fill(1), Length::Px(btn_h))
                                .padding(EdgeInsets::symmetric(4, 2))
                                .checked(is_sel && en)
                                .text(TextRef::Static(name)),
                        )?;
                    }
                    Ok(())
                },
            )?;
            c.row(
                Key(30),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .gap(gap)
                    .align_cross(Align::Center),
                |r| {
                    r.raw().button(
                        Key(107),
                        t.button(ButtonVariant::Outline)
                            .size(Length::Fill(1), Length::Px(btn_h))
                            .checked(m.disabled_btn)
                            .text(TextRef::Static(if m.disabled_btn {
                                "Enable"
                            } else {
                                "Disable"
                            })),
                    )?;
                    badge_button(
                        r.raw(),
                        [Key(108), Key(109), Key(110)],
                        TextRef::Static("Alarms"),
                        TextRef::Static("12"),
                        t.danger,
                        t,
                    )
                },
            )
        },
    )
}

fn view_switch_check(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let read = |s| read_scene(m, s);
    let values = OutputValues::new(&read);
    let t = ui.theme();
    if m.is_micro() {
        ui.column(
            Key(10),
            Props::new().size(Length::Fill(1), Length::Fill(1)).gap(3),
            |c| {
                c.row(
                    Key(11),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .gap(4)
                        .align_cross(Align::Center),
                    |r| {
                        r.raw().row(
                            Key(201),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Content)
                                .gap(3)
                                .align_cross(Align::Center),
                            |a| {
                                a.label(
                                    Key(211),
                                    Props::new()
                                        .width(Length::Fill(1))
                                        .height(Length::Content)
                                        .fg(t.text)
                                        .font(t.font())
                                        .text(TextRef::Static("Auto")),
                                )?;
                                ThemedUi::new(a, t)
                                    .toggle(Key(101), liuli_widgets::bind!(values, CheckInputs::A))
                            },
                        )?;
                        r.raw().row(
                            Key(202),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Content)
                                .gap(3)
                                .align_cross(Align::Center),
                            |b| {
                                b.label(
                                    Key(212),
                                    Props::new()
                                        .width(Length::Fill(1))
                                        .height(Length::Content)
                                        .fg(t.text)
                                        .font(t.font())
                                        .text(TextRef::Static("Sync")),
                                )?;
                                ThemedUi::new(b, t)
                                    .toggle(Key(102), liuli_widgets::bind!(values, CheckInputs::B))
                            },
                        )
                    },
                )?;
                checkbox(c.raw(), Key(103), TextRef::Static("Write Lock"), m.chk_a, t)?;
                c.row(
                    Key(13),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .gap(2),
                    |r| {
                        for (i, lbl) in ["Lo", "Md", "Hi"].into_iter().enumerate() {
                            radio(
                                r.raw(),
                                Key(104 + i as u32),
                                TextRef::Static(lbl),
                                m.radio_idx as usize == i,
                                t,
                            )?;
                        }
                        Ok(())
                    },
                )
            },
        )
    } else {
        let gap = if m.is_compact_h() {
            3
        } else if m.is_round() {
            4
        } else {
            6
        };
        let r_labels = if m.w < 200 {
            ["Lo", "Mid", "Hi"]
        } else {
            ["Slow", "Mid", "Fast"]
        };
        ui.column(
            Key(10),
            Props::new().size(Length::Fill(1), Length::Fill(1)).gap(gap),
            |c| {
                c.toggle_row(
                    Key(11),
                    Key(201),
                    Key(101),
                    TextRef::Static(m.txt("Auto Sync", "自动同步")),
                    liuli_widgets::bind!(values, CheckInputs::A),
                )?;
                c.toggle_row(
                    Key(12),
                    Key(202),
                    Key(102),
                    TextRef::Static(m.txt("High Contrast", "高对比模式")),
                    liuli_widgets::bind!(values, CheckInputs::B),
                )?;
                checkbox(
                    c.raw(),
                    Key(103),
                    TextRef::Static(m.txt("Write Protect", "锁定关键参数")),
                    m.chk_a,
                    t,
                )?;
                c.row(
                    Key(13),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .gap(4),
                    |r| {
                        for (i, lbl) in r_labels.into_iter().enumerate() {
                            radio(
                                r.raw(),
                                Key(104 + i as u32),
                                TextRef::Static(lbl),
                                m.radio_idx as usize == i,
                                t,
                            )?;
                        }
                        Ok(())
                    },
                )
            },
        )
    }?;
    with_values(m, |v| {
        ui.raw().bind_output(
            Key(103),
            v,
            &const {
                output!(
                    checked(NodeKind::Custom),
                    [x = CheckInputs::Checked.source()],
                    x
                )
            },
        )?;
        ui.raw().bind_output(
            Key(104),
            v,
            &const {
                output!(
                    checked(NodeKind::Custom),
                    [x = CheckInputs::Radio.source()],
                    x == 0
                )
            },
        )?;
        ui.raw().bind_output(
            Key(105),
            v,
            &const {
                output!(
                    checked(NodeKind::Custom),
                    [x = CheckInputs::Radio.source()],
                    x == 1
                )
            },
        )?;
        ui.raw().bind_output(
            Key(106),
            v,
            &const {
                output!(
                    checked(NodeKind::Custom),
                    [x = CheckInputs::Radio.source()],
                    x == 2
                )
            },
        )?;
        Ok(())
    })
}

fn view_slider(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let gap = if m.is_micro() || m.is_compact_h() {
        2
    } else if m.is_round() {
        4
    } else {
        8
    };
    ui.column(Key(10), Props::new().size(Length::Fill(1), Length::Fill(1)).gap(gap), |c| {
        const SHORT: Output = text_output!([v = SlideInputs::Value.source(), ref r = SlideInputs::Range.source()], "V={} R={}-{}", v, r.low, r.high);
        const LONG: Output = text_output!([v = SlideInputs::Value.source(), ref r = SlideInputs::Range.source(), k = SlideInputs::Kelvin.source()], "V={} R={}-{} {}K", v, r.low, r.high, k);
        with_values(m, |v| c.raw().output(Key(100), t.caption(), v, if m.is_micro() { &SHORT } else { &LONG }))?;
        with_values(m, |v| number_editor(c.raw(), Key(101), 0..=100, liuli_widgets::bind!(v, SlideInputs::Value), 5, t))?;
        if !m.is_micro() {
            with_values(m, |v| number_editor(c.raw(), Key(102), 0..=100, liuli_widgets::bind!(v, SlideInputs::Tick), 10, t))?;
        }
        range_slider(c.raw(), Key(103), m.range, Length::Fill(1), t)?;
        if !m.is_micro() {
            color_temp_slider(c.raw(), Key(104), m.kelvin, 2700, 6500, t)?;
        }
        Ok(())
    })?;
    with_values(m, |v| {
        ui.raw().bind_output(Key(103), v, &const { output!(widget(NodeKind::Custom), [ref x = SlideInputs::Range.source()], LeafUpdate::new().revision(x.revision()).segment(Some(x.active_segment()))) })?;
        if !m.is_micro() {
            ui.raw().bind_output(
                Key(104),
                v,
                &const {
                    output!(
                        value(NodeKind::Custom),
                        [x = SlideInputs::Kelvin.source()],
                        x
                    )
                },
            )?;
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
    ui.column(
        Key(10),
        Props::new()
            .size(Length::Fill(1), Length::Fill(1))
            .gap(gap)
            .align_cross(Align::Center),
        |c| {
            const READING: Output = text_output!(
                [g = KnobInputs::Gain.source(), m = KnobInputs::Mix.source()],
                "GAIN {}% / MIX {}%",
                g,
                m
            );
            with_values(m, |v| c.raw().output(Key(100), t.caption(), v, &READING))?;
            c.row(
                Key(11),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Fill(1))
                    .justify(Justify::SpaceAround)
                    .align_cross(Align::Center),
                |r| {
                    arc_knob(
                        r.raw(),
                        Key(110),
                        d,
                        0..=100,
                        m.knob_gain,
                        5,
                        TextRef::Static("GAIN"),
                        t,
                    )?;
                    arc_knob(
                        r.raw(),
                        Key(111),
                        d,
                        0..=100,
                        m.knob_mix,
                        5,
                        TextRef::Static("MIX"),
                        t,
                    )
                },
            )
        },
    )?;
    with_values(m, |v| {
        ui.raw().bind_output(
            Key(110),
            v,
            &const { output!(value(NodeKind::Custom), [x = KnobInputs::Gain.source()], x) },
        )?;
        ui.raw().bind_output(
            Key(111),
            v,
            &const { output!(value(NodeKind::Custom), [x = KnobInputs::Mix.source()], x) },
        )?;
        Ok(())
    })
}

fn view_dropdown_roller(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let micro_opts = [
        TextRef::Static("9600"),
        TextRef::Static("115k"),
        TextRef::Static("921k"),
        TextRef::Static("1.5M"),
    ];
    let full_opts = [
        TextRef::Static("9600 bps"),
        TextRef::Static("115200 bps"),
        TextRef::Static("921600 bps"),
        TextRef::Static("1.5 Mbps"),
    ];
    if m.is_micro() {
        return ui.row(
            Key(10),
            NodeProps::new()
                .size(Length::Fill(1), Length::Fill(1))
                .gap(4)
                .align_cross(Align::Center),
            |r| {
                r.column(
                    Key(11),
                    Props::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .gap(3),
                    |left| {
                        left.caption(Key(101), TextRef::Static("UART Baud"))?;
                        dropdown(
                            left.raw(),
                            [Key(102), Key(103), Key(104)],
                            110,
                            &micro_opts,
                            m.dropdown,
                            t,
                        )
                    },
                )?;
                roller(r.raw(), Key(120), Length::Px(54), 54, m.roller, t)
            },
        );
    }
    let roller_w = if m.is_round() { 68 } else { 108 };
    let roller_h = if m.is_compact_h() { 108 } else { 116 };
    ui.row(
        Key(10),
        NodeProps::new()
            .size(Length::Fill(1), Length::Fill(1))
            .gap(if m.is_round() { 6 } else { 10 })
            .align_cross(Align::Center),
        |r| {
            r.column(
                Key(11),
                Props::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .gap(6),
                |left| {
                    left.caption(
                        Key(101),
                        TextRef::Static(if m.is_round() {
                            "UART Baud"
                        } else {
                            "UART Baud (Dropdown)"
                        }),
                    )?;
                    dropdown(
                        left.raw(),
                        [Key(102), Key(103), Key(104)],
                        110,
                        &full_opts,
                        m.dropdown,
                        t,
                    )
                },
            )?;
            roller(
                r.raw(),
                Key(120),
                Length::Px(roller_w),
                roller_h,
                m.roller,
                t,
            )
        },
    )
}

struct SpinReading<'a>(&'a SpinBoxState, bool);
impl core::fmt::Display for SpinReading<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut buf = [0; 24];
        let txt = format_fixed_decimal(&mut buf, self.0.value, self.0.decimals, "", " V");
        let digit = self.0.cursor_digit.unwrap_or(0);
        if self.1 {
            write!(f, "{} (d={})", txt, digit)
        } else {
            write!(f, "Target: {} (pow10={})", txt, digit)
        }
    }
}

fn view_spinbox(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(
        Key(10),
        Props::new()
            .size(Length::Fill(1), Length::Fill(1))
            .gap(if m.is_micro() { 3 } else { 8 })
            .justify(Justify::Center),
        |c| {
            const SHORT: Output =
                text_output!([ref s = SpinInputs::State.source()], "{}", SpinReading(s, true));
            const LONG: Output =
                text_output!([ref s = SpinInputs::State.source()], "{}", SpinReading(s, false));
            with_values(m, |v| {
                c.raw().output(
                    Key(99),
                    t.caption(),
                    v,
                    if m.is_micro() { &SHORT } else { &LONG },
                )
            })?;
            spin_box(c.raw(), Key(100), m.spin, Length::Fill(1), t)?;
            if m.is_micro() {
                c.row(
                    Key(11),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .gap(3),
                    |r| {
                        r.raw().button(
                            Key(101),
                            t.button(ButtonVariant::Outline).text(TextRef::Static("-1")),
                        )?;
                        r.raw().button(
                            Key(102),
                            t.button(ButtonVariant::Outline).text(TextRef::Static("+1")),
                        )?;
                        r.raw().button(
                            Key(103),
                            t.button(ButtonVariant::Secondary)
                                .text(TextRef::Static("Digit")),
                        )
                    },
                )?;
            }
            Ok(())
        },
    )?;
    with_values(m, |v| {
        ui.raw().bind_output(Key(100), v, &const { output!(widget(NodeKind::Custom), [ref x = SpinInputs::State.source()], LeafUpdate::new().revision(x.revision()).segment(x.active_segment())) })?;
        Ok(())
    })
}

fn view_segmented(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(
        Key(10),
        Props::new()
            .size(Length::Fill(1), Length::Fill(1))
            .gap(if m.is_compact_h() { 3 } else { 4 })
            .justify(Justify::Center),
        |c| {
            if m.is_micro() {
                ipv4_input(c.raw(), Key(102), m.ipv4, Length::Fill(1), t)?;
                return hex_input(c.raw(), Key(103), m.hex, Length::Fill(1), t);
            }
            pin_input(c.raw(), Key(101), &m.pin, Length::Fill(1), t)?;
            ipv4_input(c.raw(), Key(102), m.ipv4, Length::Fill(1), t)?;
            hex_input(c.raw(), Key(103), m.hex, Length::Fill(1), t)
        },
    )?;
    with_values(m, |v| {
        if !m.is_micro() {
            ui.raw().bind_output(Key(101), v, &const { output!(widget(NodeKind::Custom), [ref x = SegmentsInputs::Pin.source()], LeafUpdate::new().revision(x.revision()).segment(Some(x.len().min(3) as u8))) })?;
        }
        ui.raw().bind_output(Key(102), v, &const { output!(widget(NodeKind::Custom), [ref x = SegmentsInputs::Ipv4.source()], LeafUpdate::new().revision(x.revision()).segment(Some(x.active_segment()))) })?;
        ui.raw().bind_output(Key(103), v, &const { output!(widget(NodeKind::Custom), [ref x = SegmentsInputs::Hex.source()], LeafUpdate::new().revision(x.revision()).segment(Some(x.active_nibble.min(x.nibbles.saturating_sub(1))))) })?;
        Ok(())
    })
}

fn view_datetime(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    if m.is_micro() {
        ui.column(
            Key(10),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .gap(4)
                .justify(Justify::Center),
            |c| {
                date_picker(c.raw(), Key(101), m.date, Length::Fill(1), 24, t)?;
                weekday_repeat(c.raw(), Key(104), m.repeat, Length::Fill(1), t)
            },
        )
    } else {
        let compact = m.is_compact_h() || m.is_round();
        let picker_h: u16 = if compact { 52 } else { 70 };
        let gap = if compact { 3 } else { 6 };
        ui.column(
            Key(10),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .gap(gap)
                .justify(Justify::Center),
            |c| {
                c.row(
                    Key(11),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Px(u32::from(picker_h) + 2))
                        .gap(gap),
                    |r| {
                        date_picker(r.raw(), Key(101), m.date, Length::Fill(1), picker_h, t)?;
                        time_picker(r.raw(), Key(102), m.time, Length::Fill(1), picker_h, t)
                    },
                )?;
                duration_picker(c.raw(), Key(103), m.dur, Length::Fill(1), t)?;
                weekday_repeat(c.raw(), Key(104), m.repeat, Length::Fill(1), t)
            },
        )
    }?;
    with_values(m, |v| {
        ui.raw().bind_output(Key(104), v, &const { output!(widget(NodeKind::Custom), [ref x = DaysInputs::State.source()], LeafUpdate::new().revision(x.revision()).segment(Some(x.active_segment()))) })?;
        Ok(())
    })
}

fn view_calendar(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let cal_height = if m.is_micro() {
        56
    } else if m.is_compact_h() {
        108
    } else if m.is_round() {
        130
    } else {
        150
    };
    const GRID: Output = output!(widget(NodeKind::Custom), [ref cal = CalendarInputs::Date.source()], LeafUpdate::new().revision(cal.revision()));
    with_values(m, |v| {
        if m.is_micro() {
            calendar(ui.raw(), Key(100), m.cal, Length::Fill(1), cal_height, t)?;
            return ui.raw().bind_output(Key(100), v, &GRID);
        }
        ui.column(Key(10), Props::new().size(Length::Fill(1), Length::Fill(1)).gap(4), |c| {
            const DATE: Output = text_output!([ref cal = CalendarInputs::Date.source()], "{:04}-{:02}-{:02}", cal.selected.year, cal.selected.month, cal.selected.day);
            c.raw().output(Key(99), t.caption(), v, &DATE)?;
            calendar(c.raw(), Key(100), m.cal, Length::Fill(1), cal_height, t)?;
            c.raw().bind_output(Key(100), v, &GRID)
        })
    })
}

fn view_textbox_ime(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    const EDITOR: Output = output!(widget(NodeKind::Custom), [ref c = ImeInputs::Editor.source()],
        LeafUpdate::new().revision(c.editor.revision()).text(format_args!("{}", c.editor.display_or("input..."))));
    let t = ui.theme();
    if m.is_micro() {
        return ui.column(Key(10), Props::new().size(Length::Fill(1), Length::Fill(1)).gap(3), |c| {
            with_values(m, |v| c.raw().output(Key(101), liuli_widgets::ime::text_box_props(&t).checked(true), v, &EDITOR))?;
            const LENGTH: Output = text_output!([ref c = ImeInputs::Editor.source()], "Text ({} ch)", c.editor.text().chars().count());
            with_values(m, |v| c.raw().output(Key(109), t.caption(), v, &LENGTH))?;
            c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Content).gap(2), |r| {
                r.raw().button(Key(105), t.button(ButtonVariant::Secondary).padding(EdgeInsets::symmetric(2, 1)).text(TextRef::Static("+OK")))?;
                r.raw().button(Key(106), t.button(ButtonVariant::Secondary).padding(EdgeInsets::symmetric(2, 1)).text(TextRef::Static("+1")))?;
                r.raw().button(Key(107), t.button(ButtonVariant::Outline).padding(EdgeInsets::symmetric(2, 1)).text(TextRef::Static("Bs")))?;
                r.raw().button(Key(108), t.button(ButtonVariant::Outline).padding(EdgeInsets::symmetric(2, 1)).text(TextRef::Static("Clr")))
            })
        });
    }
    let row_h = if m.is_compact_h() { 26 } else { 32 };
    let kb_h = if m.is_compact_h() {
        96
    } else if m.is_round() {
        116
    } else {
        132
    };
    ui.column(Key(10), Props::new().size(Length::Fill(1), Length::Fill(1)).gap(4), |c| {
        c.row(Key(11), NodeProps::new().width(Length::Fill(1)).height(Length::Px(row_h)).gap(4), |r| {
            with_values(m, |v| r.raw().output(Key(101), liuli_widgets::ime::text_box_props(&t).checked(true), v, &EDITOR))?;
            const MODE: Output = output!(widget(NodeKind::Button), [ref c = ImeInputs::Mode.source()],
                LeafUpdate::new().text(format_args!("{}", match c.ime.mode() {
                    InputMode::ZhPinyin => "CN", InputMode::ZhT9 => "T9", InputMode::Numeric => "123", _ => "abc"
                })));
            with_values(m, |v| r.raw().output(Key(103), NodeProps { width: Length::Px(38), height: Length::Fill(1), padding: EdgeInsets::ZERO, ..t.button(ButtonVariant::Secondary).into() }, v, &MODE))?;
            r.raw().button(Key(104), t.button(ButtonVariant::Outline).width(Length::Px(38)).height(Length::Fill(1)).padding(EdgeInsets::ZERO).text(TextRef::Static("Clr")))
        })?;
        soft_keyboard(c.raw(), Key(102), &m.ime_ctrl.ime, kb_h, t)?;
        const KEYBOARD: Output = output!(widget(NodeKind::Custom), [ref c = ImeInputs::Keyboard.source()], LeafUpdate::new().revision(c.ime.revision()));
        with_values(m, |v| c.raw().bind_output(Key(102), v, &KEYBOARD))
    })
}

fn view_richtext(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let narrow_w = (m.w / 2).clamp(72, 140);
    let box_h = if m.is_micro() {
        40
    } else if m.is_compact_h() {
        96
    } else if m.is_round() {
        124
    } else {
        110
    };
    ui.column(
        Key(10),
        Props::new()
            .size(Length::Fill(1), Length::Fill(1))
            .gap(if m.is_micro() { 3 } else { 6 }),
        |c| {
            let lbl = if m.is_micro() {
                c.raw().text_fmt(format_args!(
                    "Tap:{} ({})",
                    m.rich_clicks,
                    if m.rich_narrow { "Narrow" } else { "Full" }
                ))?
            } else {
                c.raw().text_fmt(format_args!(
                    "Link clicks: {} ({})",
                    m.rich_clicks,
                    if m.rich_narrow { "Narrow" } else { "Full" }
                ))?
            };
            c.caption(Key(100), lbl)?;
            c.raw().custom(
                Key(101),
                NodeProps {
                    width: if m.rich_narrow {
                        Length::Px(narrow_w)
                    } else {
                        Length::Fill(1)
                    },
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
        },
    )
}

fn view_gauge(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let d: u32 = if m.is_micro() {
        40
    } else if m.is_round() {
        58
    } else if m.is_compact_h() {
        70
    } else {
        86
    };
    let spin_d: u16 = if m.is_micro() {
        18
    } else if m.is_round() {
        24
    } else {
        32
    };
    let meter_h: u32 = if m.is_micro() {
        8
    } else if m.is_compact_h() {
        14
    } else {
        18
    };
    ui.column(
        Key(10),
        Props::new()
            .size(Length::Fill(1), Length::Fill(1))
            .gap(if m.is_micro() { 4 } else { 8 })
            .justify(Justify::Center),
        |c| {
            c.row(
                Key(11),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .justify(Justify::SpaceAround)
                    .align_cross(Align::Center),
                |r| {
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
                    r.raw().custom(
                        Key(102),
                        NodeProps::new()
                            .size(Length::Px(d), Length::Px(d))
                            .fg(t.text)
                            .accent(t.accent)
                            .bg(t.surface_alt)
                            .font(t.font()),
                    )?;
                    spinner(r.raw(), Key(104), spin_d, m.now, t)
                },
            )?;
            c.raw().custom(
                Key(103),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Px(meter_h))
                    .range(0, 100, 1)
                    .value(m.gauge_val)
                    .bg(t.surface_alt)
                    .accent(t.accent),
            )
        },
    )?;
    with_values(m, |v| {
        ui.raw().bind_output(
            Key(101),
            v,
            &const {
                output!(
                    widget(NodeKind::Custom),
                    [x = GaugeInputs::Value.source()],
                    LeafUpdate::new().value(x)
                )
            },
        )?;
        ui.raw().bind_output(
            Key(102),
            v,
            &const {
                output!(
                    widget(NodeKind::Custom),
                    [x = GaugeInputs::Value.source()],
                    LeafUpdate::new().revision((x / 10).max(1) as u32)
                )
            },
        )?;
        ui.raw().bind_output(
            Key(103),
            v,
            &const {
                output!(
                    widget(NodeKind::Custom),
                    [x = GaugeInputs::Value.source()],
                    LeafUpdate::new().value(x)
                )
            },
        )?;
        if !t.motion.reduced {
            const SPINNER: Output = output!(
                widget(NodeKind::Custom),
                [now = GaugeInputs::Time.source()],
                {
                    let (start, sweep) = liuli_widgets::data::spinner_arc(now, false);
                    LeafUpdate::new().range(0, sweep).value(start)
                }
            );
            ui.raw().bind_output(Key(104), v, &SPINNER)?;
        }
        Ok(())
    })
}

fn view_chart(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(
        Key(10),
        Props::new().size(Length::Fill(1), Length::Fill(1)).gap(3),
        |c| {
            if !m.is_micro() {
                const READING: Output = text_output!(
                    [
                        mode = ChartInputs::Mode.source(),
                        cursor = ChartInputs::Cursor.source()
                    ],
                    "Chart #{} Cursor={} (tap to move)",
                    mode,
                    cursor
                );
                with_values(m, |v| c.raw().output(Key(100), t.caption(), v, &READING))?;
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
                        .input(InputSpec::CANVAS_2D)
                },
            )
        },
    )?;
    with_values(m, |v| {
        ui.raw().bind_output(
            Key(101),
            v,
            &const {
                output!(
                    widget(NodeKind::Custom),
                    [
                        mode = ChartInputs::Mode.source(),
                        cursor = ChartInputs::Cursor.source()
                    ],
                    LeafUpdate::new().revision(
                        (u32::from(mode) << 3) | if mode == 0 { cursor as u32 } else { 0 }
                    )
                )
            },
        )?;
        Ok(())
    })
}

fn view_waveform(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let bot_h = if m.is_micro() {
        16
    } else if m.is_compact_h() {
        38
    } else {
        52
    };
    let gap = if m.is_micro() { 2 } else { 5 };
    ui.column(
        Key(10),
        Props::new().size(Length::Fill(1), Length::Fill(1)).gap(gap),
        |c| {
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
            c.row(
                Key(11),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Px(bot_h))
                    .gap(gap),
                |r| {
                    r.raw().custom(
                        Key(102),
                        NodeProps::new()
                            .size(Length::Fill(1), Length::Fill(1))
                            .bg(t.surface)
                            .fg(t.text)
                            .accent(t.accent),
                    )?;
                    r.raw().custom(
                        Key(103),
                        NodeProps::new()
                            .size(Length::Fill(1), Length::Fill(1))
                            .bg(t.surface)
                            .fg(t.text)
                            .accent(t.accent),
                    )
                },
            )
        },
    )?;
    with_values(m, |v| {
        ui.raw().bind_output(
            Key(101),
            v,
            &const {
                output!(
                    widget(NodeKind::Custom),
                    [rev = WaveInputs::Revision.source()],
                    LeafUpdate::new().revision(rev)
                )
            },
        )?;
        ui.raw().bind_output(
            Key(102),
            v,
            &const {
                output!(
                    widget(NodeKind::Custom),
                    [peak = WaveInputs::PEAK],
                    LeafUpdate::new().revision(peak.clamp(0, 100) as u32)
                )
            },
        )?;
        Ok(())
    })
}

fn view_table_list(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let gap = if m.is_micro() { 2 } else { 4 };
    ui.column(
        Key(10),
        Props::new().size(Length::Fill(1), Length::Fill(1)).gap(gap),
        |c| {
            if m.is_micro() {
                c.raw().button(
                    Key(101),
                    t.button(ButtonVariant::Secondary)
                        .height(Length::Px(14))
                        .padding(EdgeInsets::symmetric(4, 1))
                        .text(TextRef::Static(if m.vlist_mode {
                            "Mode: VirtualList"
                        } else {
                            "Mode: DataTable"
                        })),
                )?;
            } else {
                let icon = if m.is_round() {
                    IconKind::None
                } else {
                    IconKind::Sliders
                };
                c.button(
                    Key(101),
                    if m.vlist_mode {
                        "VirtualList (1000 rows)"
                    } else {
                        "DataTable (selectable)"
                    },
                    icon,
                    ButtonVariant::Secondary,
                )?;
            }
            if m.vlist_mode {
                let vp = if m.is_micro() {
                    40u16
                } else if m.is_compact_h() {
                    96
                } else if m.is_round() {
                    128
                } else {
                    142
                };
                let rh = NonZeroU16::new(if m.is_micro() {
                    15
                } else if m.is_compact_h() {
                    22
                } else {
                    26
                })
                .unwrap();
                virtual_list_with_policy(
                    c.raw(),
                    [Key(720), Key(721), Key(722)],
                    1000,
                    rh,
                    m.vlist_offset,
                    vp,
                    ScrollPolicy::FREE,
                    |list, idx| {
                        let s =
                            list.text_fmt(format_args!("#{:04} CH{} OK", idx + 1, (idx % 4) + 1))?;
                        let sel = m.vlist_sel == idx;
                        let bp = t.button(if sel {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Surface
                        });
                        list.button(
                            Key(1000 + idx),
                            bp.height(Length::Px(u32::from(rh.get()) - 2))
                                .padding(EdgeInsets::symmetric(t.density.pad_x, 0))
                                .checked(sel)
                                .text(s)
                                .text_align(TextAlign::Start),
                        )
                    },
                )
            } else {
                let state_w = if m.is_micro() { 40 } else { 58 };
                let cols = [
                    TableColumn::new("Node", Length::Fill(1), TextAlign::Start),
                    TableColumn::new("State", Length::Px(state_w), TextAlign::End),
                ];
                let r0: &[&str] = &["IMU_0", "48Hz"];
                let r1: &[&str] = &["ADC_1", "OK"];
                let r2: &[&str] = &["CAN_2", "12ms"];
                let rows: &[&[&str]] = if m.is_micro() {
                    &[r0, r1]
                } else {
                    &[r0, r1, r2]
                };
                let row_h = if m.is_micro() {
                    14
                } else if m.is_compact_h() {
                    20
                } else {
                    26
                };
                with_values(m, |values| {
                    DOC_TABLE.show(c.raw(), values, &cols, rows, row_h, t)
                })
            }
        },
    )
}

fn view_tabs_nav(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let names = if m.w < 230 {
        ["Main", "Chan", "Alarm"]
    } else {
        ["Overview", "Channels", "Alarms"]
    };
    ui.column(
        Key(10),
        Props::new()
            .size(Length::Fill(1), Length::Fill(1))
            .gap(if m.is_micro() { 2 } else { 6 }),
        |c| {
            let items = [
                (Key(110), TextRef::Static(names[0])),
                (Key(111), TextRef::Static(names[1])),
                (Key(112), TextRef::Static(names[2])),
            ];
            tab_strip(
                c.raw(),
                Key(100),
                &items,
                Key(110 + u32::from(m.tabs_idx)),
                TabLayout::Scroll,
                t,
            )?;
            let depth = m.nav.current();
            if m.is_micro() {
                return c.card(
                    Key(105 + u32::from(depth > 0) * 2),
                    SurfaceSpec::CARD,
                    |card| {
                        card.row(
                            Key(109),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Content)
                                .gap(4)
                                .align_cross(Align::Center),
                            |r| {
                                let msg = if depth == 0 {
                                    names[m.tabs_idx as usize % 3]
                                } else {
                                    "Depth = 1"
                                };
                                r.raw().label(
                                    Key(106 + u32::from(depth > 0) * 2),
                                    Props::new()
                                        .width(Length::Fill(1))
                                        .height(Length::Content)
                                        .fg(t.text)
                                        .font(t.font())
                                        .text(TextRef::Static(msg)),
                                )?;
                                if depth == 0 {
                                    r.raw().button(
                                        Key(120),
                                        t.button(ButtonVariant::Primary)
                                            .width(Length::Px(52))
                                            .height(Length::Px(16))
                                            .padding(EdgeInsets::ZERO)
                                            .text(TextRef::Static("Push->")),
                                    )
                                } else {
                                    r.raw().button(
                                        Key(121),
                                        t.button(ButtonVariant::Outline)
                                            .width(Length::Px(52))
                                            .height(Length::Px(16))
                                            .padding(EdgeInsets::ZERO)
                                            .text(TextRef::Static("<-Back")),
                                    )
                                }
                            },
                        )
                    },
                );
            }
            let icon_p = if m.is_round() {
                IconKind::None
            } else {
                IconKind::ChevronRight
            };
            let icon_b = if m.is_round() {
                IconKind::None
            } else {
                IconKind::Reset
            };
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
        },
    )
}

fn view_menu(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    if m.uses_mono_page() {
        return ui.raw().stack(
            Key(980),
            NodeProps::new().size(Length::Fill(1), Length::Fill(1)),
            |s| {
                s.column(
                    Key(981),
                    Props::new().size(Length::Fill(1), Length::Fill(1)).gap(0),
                    |col| {
                        let page_w = m.mono_frame.width() as u32;
                        let frame_h = m.mono_frame.height();
                        for p in 0..m.mono_frame.pages() {
                            let k = Key(990 + p as u32);
                            let page_h = frame_h.saturating_sub(p * 8).min(8) as u32;
                            col.custom(
                                k,
                                NodeProps::new()
                                    .size(Length::Px(page_w), Length::Px(page_h))
                                    .clickable(false)
                                    .focusable(false),
                            )?;
                            const fn page(p: u8) -> Output {
                                Output::new(NodeKind::Custom, 1 << p, |mask, inputs, key, out| {
                                    let rev = inputs
                                        .get(Source::<u32>::new(mask.trailing_zeros() as u8))?;
                                    out.widget(
                                        key,
                                        NodeKind::Custom,
                                        LeafUpdate::new().revision(rev),
                                    )
                                })
                                .as_widget()
                            }
                            const PAGES: [Output; 8] = [
                                page(0),
                                page(1),
                                page(2),
                                page(3),
                                page(4),
                                page(5),
                                page(6),
                                page(7),
                            ];
                            with_values(m, |v| col.bind_output(k, v, &PAGES[p]))?;
                        }
                        Ok(())
                    },
                )?;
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
            },
        );
    }
    let t = m.effective_menu_theme();
    let vals = MenuValues::new("LIULI ", "Tap >  Hold OK", m.menu_level);
    with_menu::<{ u16::MAX }, 16, _>(false, m.menu_level, m.menu_inverse, |menu| {
        let mut menu = menu;
        menu.motion = (!t.motion.reduced).then_some(t.motion.page);
        if m.is_micro() {
            menu.component(&m.menu, t).render(ui.raw())
        } else {
            MENU_PAGE.mount(ui.raw(), &vals, menu, &m.menu, t)?;
            if liuli_menu_demo::level_changes_only_header(&m.menu) {
                const TITLE: Output =
                    text_output!([level = MenuInputs::Level.source()], "LIULI {}%", level);
                const GAUGE: Output = output!(
                    progress,
                    [level = MenuInputs::Level.source()],
                    i16::from(level)
                );
                with_values(m, |v| {
                    liuli_menu_demo::bind_level_header(ui.raw(), v, &TITLE, &GAUGE)
                })?;
            }
            Ok(())
        }
    })
}

fn view_hmi(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let compact = m.is_compact_h();
    let gap = if m.is_micro() || compact { 2 } else { 4 };
    ui.column(
        Key(10),
        Props::new().size(Length::Fill(1), Length::Fill(1)).gap(gap),
        |c| {
            let form_spec = if m.is_micro() {
                FormRowSpec::new(TextRef::Static("Sample"))
            } else {
                FormRowSpec::new(TextRef::Static("Sample Rate")).with_icon(IconKind::Sliders)
            };
            form_row(c.raw(), 240, form_spec, t, |tr| {
                tr.toggle(Key(250), t.toggle(m.form_toggle))
            })?;
            accordion_header(
                c.raw(),
                Key(200),
                TextRef::Static(if m.is_micro() { "Diag" } else { "Diagnostics" }),
                Some(TextRef::Static("2 ch")),
                m.accordion_open,
                t,
            )?;
            if !m.is_micro() {
                if !compact {
                    tree_row(
                        c.raw(),
                        Key(210),
                        TreeNodeSpec::new(TextRef::Static("Sensor Bus"), 1)
                            .with_children(true, m.tree_expanded)
                            .with_selected(m.tree_expanded),
                        t,
                    )?;
                }
                wizard_steps(
                    c.raw(),
                    Key(220),
                    &["Init", "Cal", "Run"],
                    m.wizard_step,
                    if compact { 20 } else { 26 },
                    t,
                )?;
            }
            softkey_bar(
                c.raw(),
                280,
                &["F1", "F2", "F3"],
                Some(m.wizard_step as usize % 3),
                t,
            )
        },
    )?;
    with_values(m, |v| {
        ui.raw().bind_output(
            Key(250),
            v,
            &const { Output::toggle(HmiInputs::Toggle.source()) },
        )?;
        Ok(())
    })
}

fn view_overlays(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let items = [
        (
            Key(955),
            TextRef::Static(if m.is_micro() { "Dash" } else { "Dashboard" }),
            IconKind::Gauge,
        ),
        (Key(956), TextRef::Static("Close"), IconKind::Check),
    ];
    let gap = if m.is_micro() { 3 } else { 6 };
    let btn_h = if m.is_micro() {
        22
    } else if m.is_compact_h() {
        26
    } else {
        30
    };
    m.drawer.view(
        ui.raw(),
        [Key(950), Key(951), Key(952), Key(953)],
        &items,
        m.w as u16,
        t,
        |content| {
            let mut content = ThemedUi::new(content, t);
            content.column(
                Key(10),
                Props::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .gap(gap)
                    .justify(Justify::Center),
                |c| {
                    c.grid(
                        Key(11),
                        2,
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Content)
                            .gap(gap),
                        |g| {
                            g.raw().button(
                                Key(101),
                                t.button(ButtonVariant::Primary)
                                    .width(Length::Fill(1))
                                    .height(Length::Px(btn_h))
                                    .padding(EdgeInsets::ZERO)
                                    .text(TextRef::Static("Confirm")),
                            )?;
                            g.raw().button(
                                Key(102),
                                t.button(ButtonVariant::Secondary)
                                    .width(Length::Fill(1))
                                    .height(Length::Px(btn_h))
                                    .padding(EdgeInsets::ZERO)
                                    .text(TextRef::Static(if m.w < 200 {
                                        "Sheet"
                                    } else {
                                        "BottomSheet"
                                    })),
                            )?;
                            g.raw().button(
                                Key(103),
                                t.button(ButtonVariant::Outline)
                                    .width(Length::Fill(1))
                                    .height(Length::Px(btn_h))
                                    .padding(EdgeInsets::ZERO)
                                    .text(TextRef::Static("Drawer")),
                            )?;
                            g.raw().button(
                                Key(104),
                                t.button(ButtonVariant::Surface)
                                    .width(Length::Fill(1))
                                    .height(Length::Px(btn_h))
                                    .padding(EdgeInsets::ZERO)
                                    .text(TextRef::Static("Toast")),
                            )
                        },
                    )?;
                    if m.overlay_mode == 1 {
                        dialog(
                            c.raw(),
                            DialogKeys::new([Key(930), Key(933), Key(931), Key(932)]),
                            DialogSpec::confirm(
                                if m.is_micro() { "OK" } else { "Confirm Save" },
                                "Cancel",
                            ),
                            t,
                        )?;
                    } else if m.overlay_mode == 2 {
                        m.sheet.view_responsive(
                            c.raw(),
                            [Key(940), Key(941), Key(942)],
                            t,
                            |s| {
                                s.button(
                                    Key(945),
                                    t.primary_button().padding(EdgeInsets::ZERO).text(
                                        TextRef::Static(if m.is_micro() {
                                            "Saved"
                                        } else {
                                            "Snapshot Saved"
                                        }),
                                    ),
                                )
                            },
                        )?;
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
                            |ov| {
                                toast(
                                    ov,
                                    Key(960),
                                    TextRef::Static(if m.is_micro() {
                                        "Saved"
                                    } else {
                                        "Action Saved"
                                    }),
                                    t,
                                )
                            },
                        )?;
                    }
                    Ok(())
                },
            )
        },
    )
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
    let icon_n = if m.w < 220 {
        IconKind::None
    } else {
        IconKind::Reset
    };
    let icon_e = if m.w < 220 {
        IconKind::None
    } else {
        IconKind::Check
    };
    ui.row(Key(10), NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(if m.is_micro() { 4 } else { 8 }).align_cross(Align::Center), |r| {
        qr_code(r.raw(), Key(100), &m.qr, qr_sz, t)?;
        const MATRIX: Output = output!(widget(NodeKind::Custom), [ref q = QrInputs::Matrix.source()], LeafUpdate::new().revision(q.revision()));
        with_values(m, |v| r.raw().bind_output(Key(100), v, &MATRIX))?;
        r.column(Key(11), Props::new().width(Length::Fill(1)).height(Length::Content).gap(if m.is_micro() { 3 } else { 6 }), |col| {
            const SHORT: Output = text_output!([ref q = QrInputs::Matrix.source(), e = QrInputs::Ecc.source()], "V{} {:?}", q.version(), e);
            const LONG: Output = text_output!([ref q = QrInputs::Matrix.source(), e = QrInputs::Ecc.source()], "V{} ({}x{}) {:?}", q.version(), q.size(), q.size(), e);
            with_values(m, |v| col.raw().output(Key(99), t.caption(), v, if m.is_micro() { &SHORT } else { &LONG }))?;
            col.button(Key(101), if m.w < 220 { "Next" } else { "Next Payload" }, icon_n, ButtonVariant::Primary)?;
            col.button(Key(102), if m.w < 220 { "ECC" } else { "Toggle ECC" }, icon_e, ButtonVariant::Outline)
        })
    })
}

fn view_transactions(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(
        Key(10),
        Props::new()
            .size(Length::Fill(1), Length::Fill(1))
            .gap(if m.is_micro() { 3 } else { 6 })
            .justify(Justify::Center),
        |c| {
            const SHORT: Output = text_output!(
                [
                    x = TxInputs::Committed.source(),
                    r = TxInputs::Rollbacks.source()
                ],
                "TX {}%  RB:{}",
                x,
                r
            );
            const LONG: Output = text_output!(
                [
                    x = TxInputs::Committed.source(),
                    r = TxInputs::Rollbacks.source()
                ],
                "Committed: {}%  RB: {}",
                x,
                r
            );
            let (props, reading) = if m.is_micro() {
                (t.caption(), &SHORT)
            } else {
                (t.title(), &LONG)
            };
            with_values(m, |v| c.raw().output(Key(100), props, v, reading))?;
            c.raw().custom(
                Key(103),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Px(if m.is_micro() { 8 } else { 14 }))
                    .range(0, 100, 1)
                    .value(m.tx_val)
                    .bg(t.surface_alt)
                    .accent(t.accent),
            )?;
            c.row(
                Key(11),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .gap(if m.is_micro() { 4 } else { 6 }),
                |r| {
                    if m.is_micro() {
                        r.raw().button(
                            Key(101),
                            t.button(ButtonVariant::Outline)
                                .text(TextRef::Static("+10")),
                        )?;
                        r.raw().button(
                            Key(102),
                            t.button(ButtonVariant::Outline).text(TextRef::Static("-5")),
                        )
                    } else {
                        let icon_p = if m.is_round() {
                            IconKind::None
                        } else {
                            IconKind::Check
                        };
                        let icon_m = if m.is_round() {
                            IconKind::None
                        } else {
                            IconKind::Reset
                        };
                        r.button(Key(101), "+10 Commit", icon_p, ButtonVariant::Primary)?;
                        r.button(Key(102), "-5 Commit", icon_m, ButtonVariant::Secondary)
                    }
                },
            )
        },
    )?;
    with_values(m, |v| {
        ui.raw().bind_output(
            Key(103),
            v,
            &const {
                output!(
                    widget(NodeKind::Custom),
                    [x = TxInputs::Committed.source()],
                    LeafUpdate::new().value(x)
                )
            },
        )?;
        Ok(())
    })
}

fn view_layout(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let cols = if m.is_micro() || m.w >= 280 { 3 } else { 2 };
    ui.column(
        Key(10),
        Props::new()
            .size(Length::Fill(1), Length::Fill(1))
            .gap(if m.is_micro() { 3 } else { 4 }),
        |c| {
            let lbl = c
                .raw()
                .text_fmt(format_args!("{}x{} ({} cols)", m.w, m.h, cols))?;
            c.caption(Key(99), lbl)?;
            c.grid(
                Key(100),
                cols,
                NodeProps::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .gap(if m.is_micro() { 3 } else { 5 }),
                |g| {
                    let cards = [
                        (
                            101u32,
                            if m.is_micro() { "A" } else { "Card A" },
                            IconKind::Gauge,
                        ),
                        (
                            102u32,
                            if m.is_micro() { "B" } else { "Card B" },
                            IconKind::Sliders,
                        ),
                        (
                            103u32,
                            if m.is_micro() { "C" } else { "Card C" },
                            IconKind::Check,
                        ),
                    ];
                    for (i, (kid, text, ic)) in cards.into_iter().enumerate() {
                        let sel = usize::from(m.layout_sel) == i;
                        let bp = t.button(if sel {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Outline
                        });
                        g.raw().button(
                            Key(kid),
                            bp.size(Length::Fill(1), Length::Fill(1))
                                .padding(EdgeInsets::symmetric(2, 2))
                                .icon(if m.w < 220 { IconKind::None } else { ic })
                                .text(TextRef::Static(text))
                                .checked(sel),
                        )?;
                    }
                    Ok(())
                },
            )
        },
    )
}

fn view_scrolling(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let gap = if m.is_micro() { 2 } else { 4 };
    ui.column(
        Key(10),
        Props::new().size(Length::Fill(1), Length::Fill(1)).gap(gap),
        |c| {
            const OFFSET: Output =
                text_output!([y = ScrollInputs::Offset.source()], "Scroll Y={}px", y);
            with_values(m, |v| c.raw().output(Key(99), t.caption(), v, &OFFSET))?;
            c.scroll_y(
                Key(500),
                NodeProps::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .gap(gap)
                    .scroll_policy(ScrollPolicy::FREE),
                |list| {
                    for i in 0..8u32 {
                        let sel = m.scroll_sel == i;
                        let s = if m.is_micro() {
                            list.raw().text_fmt(format_args!("Row #{} OK", i + 1))?
                        } else {
                            list.raw()
                                .text_fmt(format_args!("Telemetry Row #{}", i + 1))?
                        };
                        let var = if sel {
                            ButtonVariant::Primary
                        } else if i % 2 == 0 {
                            ButtonVariant::Surface
                        } else {
                            ButtonVariant::Secondary
                        };
                        list.raw().button(
                            Key(510 + i),
                            t.button(var)
                                .text(s)
                                .icon(if m.is_micro() {
                                    IconKind::None
                                } else {
                                    IconKind::Waveform
                                })
                                .checked(sel)
                                .text_align(TextAlign::Start),
                        )?;
                    }
                    Ok(())
                },
            )
        },
    )
}

fn view_indev(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let read = |s| read_scene(m, s);
    let values = OutputValues::new(&read);
    let t = ui.theme();
    if m.is_micro() {
        ui.column(
            Key(10),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .gap(3)
                .justify(Justify::Center),
            |c| {
                c.row(
                    Key(11),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .gap(4)
                        .align_cross(Align::Center),
                    |r| {
                        r.raw().label(
                            Key(200),
                            Props::new()
                                .width(Length::Fill(1))
                                .height(Length::Content)
                                .fg(t.text)
                                .font(t.font())
                                .text(TextRef::Static("Focus En")),
                        )?;
                        r.toggle(Key(101), liuli_widgets::bind!(values, FocusInputs::Checked))
                    },
                )?;
                number_editor(
                    c.raw(),
                    Key(102),
                    0..=100,
                    liuli_widgets::bind!(values, FocusInputs::Value),
                    5,
                    t,
                )?;
                c.raw().button(
                    Key(103),
                    t.button(ButtonVariant::Primary)
                        .text(TextRef::Static("Reset")),
                )
            },
        )
    } else {
        ui.column(
            Key(10),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .gap(6)
                .justify(Justify::Center),
            |c| {
                c.toggle_row(
                    Key(11),
                    Key(200),
                    Key(101),
                    TextRef::Static(m.txt("Focus Enable", "焦点链路")),
                    liuli_widgets::bind!(values, FocusInputs::Checked),
                )?;
                number_editor(
                    c.raw(),
                    Key(102),
                    0..=100,
                    liuli_widgets::bind!(values, FocusInputs::Value),
                    5,
                    t,
                )?;
                c.button(
                    Key(103),
                    "Reset Value",
                    IconKind::Reset,
                    ButtonVariant::Primary,
                )
            },
        )
    }
}

fn view_themes(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let names = ["Liuli", "MD1", "MD2", "MD3", "iOS", "Fluent", "Mono"];
    let idx = (m.theme_preset_idx as usize) % names.len();
    if m.is_micro() {
        ui.column(
            Key(10),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .gap(3)
                .justify(Justify::Center),
            |c| {
                c.row(
                    Key(11),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .gap(3),
                    |r| {
                        r.raw().button(
                            Key(109),
                            t.button(ButtonVariant::Secondary)
                                .width(Length::Fill(1))
                                .padding(EdgeInsets::symmetric(3, 1))
                                .text(TextRef::Static(names[idx]))
                                .checked(true),
                        )?;
                        r.raw().button(
                            Key(108),
                            t.button(ButtonVariant::Outline)
                                .width(Length::Px(44))
                                .padding(EdgeInsets::ZERO)
                                .text(TextRef::Static(if m.dark { "Light" } else { "Dark" })),
                        )
                    },
                )?;
                c.card(Key(110), SurfaceSpec::CARD, |card| {
                    card.row(
                        Key(115),
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Content)
                            .gap(4)
                            .align_cross(Align::Center),
                        |r| {
                            with_values(m, |v| {
                                r.toggle(Key(113), liuli_widgets::bind!(v, CheckInputs::A))
                            })?;
                            r.raw().button(
                                Key(112),
                                t.button(ButtonVariant::Primary)
                                    .width(Length::Fill(1))
                                    .padding(EdgeInsets::symmetric(4, 1))
                                    .text(TextRef::Static("Action")),
                            )
                        },
                    )
                })
            },
        )
    } else {
        let btn_h = if m.is_compact_h() { 20 } else { 24 };
        let narrow_font = if m.w < 220 { FontId::Small12 } else { t.font() };
        ui.column(
            Key(10),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .gap(if m.is_compact_h() { 4 } else { 6 }),
            |c| {
                c.grid(
                    Key(11),
                    4,
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .gap(3),
                    |g| {
                        for (i, n) in names.into_iter().enumerate() {
                            let act = idx == i;
                            g.raw().button(
                                Key(101 + i as u32),
                                t.button(if act {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Secondary
                                })
                                .size(Length::Fill(1), Length::Px(btn_h))
                                .padding(EdgeInsets::ZERO)
                                .font(narrow_font)
                                .text(TextRef::Static(n))
                                .checked(act),
                            )?;
                        }
                        g.raw().button(
                            Key(108),
                            t.button(ButtonVariant::Outline)
                                .width(Length::Fill(1))
                                .height(Length::Px(btn_h))
                                .padding(EdgeInsets::ZERO)
                                .font(narrow_font)
                                .text(TextRef::Static(if m.dark { "Light" } else { "Dark" })),
                        )
                    },
                )?;
                c.card(Key(110), SurfaceSpec::CARD, |card| {
                    card.row(
                        Key(115),
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Content)
                            .gap(6)
                            .align_cross(Align::Center),
                        |r| {
                            r.raw().label(
                                Key(111),
                                Props::new()
                                    .width(Length::Fill(1))
                                    .height(Length::Content)
                                    .fg(t.text)
                                    .font(t.typography.title)
                                    .text(TextRef::Static(names[idx])),
                            )?;
                            with_values(m, |v| {
                                r.toggle(Key(113), liuli_widgets::bind!(v, CheckInputs::A))
                            })?;
                            r.raw().button(
                                Key(112),
                                t.button(ButtonVariant::Primary)
                                    .width(Length::Px(if m.w < 220 { 54 } else { 78 }))
                                    .height(Length::Px(btn_h))
                                    .padding(EdgeInsets::ZERO)
                                    .font(narrow_font)
                                    .text(TextRef::Static("Action")),
                            )
                        },
                    )
                })
            },
        )
    }
}

fn view_animations(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let names = ["SlideLeft", "SlideUp", "ZoomIn", "Pop", "Bounce", "Flip"];
    let narrow = m.w < 220;
    ui.column(
        Key(10),
        Props::new()
            .size(Length::Fill(1), Length::Fill(1))
            .gap(if m.is_micro() { 3 } else { 6 }),
        |c| {
            c.row(
                Key(11),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .gap(if m.is_micro() { 3 } else { 6 }),
                |r| {
                    r.raw().button(
                        Key(101),
                        t.button(ButtonVariant::Outline)
                            .icon(if narrow {
                                IconKind::None
                            } else {
                                IconKind::Sliders
                            })
                            .padding(EdgeInsets::symmetric(4, 2))
                            .text(TextRef::Static(names[m.anim_kind_idx % names.len()])),
                    )?;
                    r.raw().button(
                        Key(102),
                        t.button(ButtonVariant::Primary)
                            .icon(if narrow {
                                IconKind::None
                            } else {
                                IconKind::ChevronRight
                            })
                            .padding(EdgeInsets::symmetric(4, 2))
                            .text(TextRef::Static(if narrow {
                                "Next ->"
                            } else {
                                "Trigger ->"
                            })),
                    )
                },
            )?;
            c.card(Key(700), SurfaceSpec::CARD, |card| {
                let s = card
                    .raw()
                    .text_fmt(format_args!("Page #{}", m.anim_page_num))?;
                card.title(Key(701), s)?;
                card.progress_bar(Key(702), ((m.anim_page_num as i16) * 33).min(100))
            })?;
            m.trans.frame().apply(c.raw(), Key(700))
        },
    )
}

fn view_fonts(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(
        Key(10),
        Props::new()
            .size(Length::Fill(1), Length::Fill(1))
            .gap(if m.is_micro() { 3 } else { 6 }),
        |c| {
            c.row(
                Key(11),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .gap(if m.is_micro() { 2 } else { 4 }),
                |r| {
                    let v0 = if m.font_script == 0 {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Outline
                    };
                    let v1 = if m.font_script == 1 {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Outline
                    };
                    let v2 = if m.font_script == 2 {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Outline
                    };
                    r.raw().button(
                        Key(101),
                        t.button(v0)
                            .padding(EdgeInsets::ZERO)
                            .checked(m.font_script == 0)
                            .text(TextRef::Static(if m.is_micro() { "CJK" } else { "CJK+EN" })),
                    )?;
                    r.raw().button(
                        Key(102),
                        t.button(v1)
                            .padding(EdgeInsets::ZERO)
                            .checked(m.font_script == 1)
                            .text(TextRef::Static(if m.is_micro() {
                                "Arab"
                            } else {
                                "Arabic"
                            })),
                    )?;
                    r.raw().button(
                        Key(103),
                        t.button(v2)
                            .padding(EdgeInsets::ZERO)
                            .checked(m.font_script == 2)
                            .text(TextRef::Static("Deva")),
                    )
                },
            )?;
            c.raw().custom(
                Key(110),
                NodeProps::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .bg(t.surface)
                    .clickable(true),
            )?;
            let rev = u32::from(m.field.as_ref().map_or(1, |f| f.revision() + 1))
                + u32::from(m.font_script) * 100;
            c.raw().set_custom_rev(Key(110), rev)?;
            if !m.is_micro() && !m.is_compact_h() {
                c.card(Key(120), SurfaceSpec::CARD, |card| {
                    card.caption(Key(121), TextRef::Static("GlyphCache + BiDi Shaping"))
                })?;
            }
            Ok(())
        },
    )
}

fn view_layers(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let narrow = m.w < 260;
    let tilt_lbl = m.txt("Tilt +16", "Tilt +16°");
    let spec = SurfaceSpec::CARD
        .with_elevation(Elevation::Floating)
        .with_material(if m.glass_on && !m.panel.is_monochrome() {
            Material::GLASS
        } else {
            Material::Solid
        })
        .with_compositor(Compositor::isolated(m.glass_alpha, Projection(m.tilt_deg)));
    ui.column(
        Key(10),
        Props::new()
            .size(Length::Fill(1), Length::Fill(1))
            .gap(if m.is_micro() { 3 } else { 6 }),
        |c| {
            c.row(
                Key(11),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .gap(if m.is_micro() { 2 } else { 6 }),
                |r| {
                    r.raw().button(
                        Key(101),
                        t.button(ButtonVariant::Outline)
                            .icon(if narrow {
                                IconKind::None
                            } else {
                                IconKind::Reset
                            })
                            .padding(EdgeInsets::symmetric(2, 1))
                            .text(TextRef::Static(tilt_lbl)),
                    )?;
                    r.raw().button(
                        Key(102),
                        t.button(ButtonVariant::Secondary)
                            .icon(if narrow {
                                IconKind::None
                            } else {
                                IconKind::Check
                            })
                            .padding(EdgeInsets::symmetric(2, 1))
                            .text(TextRef::Static(if m.glass_on { "Glass" } else { "Solid" })),
                    )?;
                    const STAMP: Output = output!(
                        widget(NodeKind::Button),
                        [n = LayerInputs::Stamp.source()],
                        LeafUpdate::new().text(format_args!("Stp {}", n))
                    );
                    with_values(m, |v| {
                        r.raw().output(
                            Key(103),
                            NodeProps {
                                padding: EdgeInsets::symmetric(2, 1),
                                ..t.primary_button().into()
                            },
                            v,
                            &STAMP,
                        )
                    })
                },
            )?;
            c.with_effects(
                if m.panel.is_monochrome() {
                    EffectsConfig::FLAT
                } else {
                    EffectsConfig::GLASS
                },
                |gc| {
                    gc.surface_column(
                        Key(99),
                        spec,
                        NodeProps::new()
                            .size(Length::Fill(1), Length::Fill(1))
                            .padding(EdgeInsets::all(if m.is_micro() { 2 } else { 6 })),
                        |inner| {
                            inner.raw().custom(
                                Key(100),
                                NodeProps::new().size(Length::Fill(1), Length::Fill(1)),
                            )
                        },
                    )
                },
            )
        },
    )
}

fn view_dma_sample(m: &DocModel, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.row(
        Key(10),
        NodeProps::new()
            .size(Length::Fill(1), Length::Fill(1))
            .gap(if m.is_micro() { 4 } else { 6 }),
        |r| {
            r.raw().custom(
                Key(101),
                NodeProps::new()
                    .size(
                        Length::Px(if m.is_micro() { 52 } else { 86 }),
                        Length::Fill(1),
                    )
                    .fg(t.text)
                    .accent(t.accent),
            )?;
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
        },
    )?;
    with_values(m, |v| {
        ui.raw().bind_output(
            Key(102),
            v,
            &const {
                output!(
                    widget(NodeKind::Custom),
                    [band = DmaInputs::Band.source()],
                    LeafUpdate::new().revision(band as u32)
                )
            },
        )?;
        Ok(())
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
    let panel = PanelSpec::for_profile(profile);
    let mut model = DocModel::new(scene, profile);
    model.w = screen.w;
    model.h = screen.h;
    if scene == SCENE_FONTS_I18N {
        model.rebuild_field(0);
    }
    let fonts = if panel.supports_cjk {
        color_fonts()
    } else {
        mono_fonts()
    };
    let focus = if scene == SCENE_INDEV_FOCUS || panel.is_micro() {
        InitialFocusRing::Visible
    } else {
        InitialFocusRing::OnNavigation
    };
    Engine::new_in_place_with_focus(storage, model, fonts, screen, InstantMs(0), focus)
}

liuli_web::export_app!(create);
