pub mod controls;
pub mod graphics;
pub mod i18n;
pub mod inputs;
pub mod overview;
pub mod themes;
pub mod views;

pub use i18n::verify_locale_entries;
pub use inputs::InputSub;
pub use views::ViewSub;

use liuli::prelude::*;
use liuli_widgets::{
    AnimatedSeries, BottomSheet, ButtonVariant, CalendarDate, ChartCursor, CollapsingHeader,
    ColorMode, DatePickerState, DialogKeys, DropdownState, EffectsConfig, ImeController, InputMode,
    Ipv4InputState, MenuController, MenuOutcome, MultiLineState, NavigationDrawer, OverlayPresence,
    OverscrollGlow, PageTransition, PullToRefresh, QrCode, QrEcc, RangeSliderState,
    RichTextInteraction, RollerState, SpinBoxState, SwipeDismiss, TabController, TabLayout,
    TabPage, TabTransition, TelemetryInteraction, Theme, TimeOfDay, TimePickerState,
    TransitionFrame, TransitionKind, WaveformBuffer, WeekdayRepeat, WeekdayRepeatState,
    banner_action_triggered, softkey_bar_action,
};

pub const SHOWCASE_BODY_LF4: &[u8] = include_bytes!("../assets/showcase_body.lf4");
pub const SHOWCASE_SMALL_LF4: &[u8] = include_bytes!("../assets/showcase_small.lf4");

const SHOWCASE_SMALL_FONT: Lf4Font<'static> = match Lf4Font::from_bytes(SHOWCASE_SMALL_LF4) {
    Ok(font) => font,
    Err(_) => panic!("invalid bundled showcase caption font"),
};

const SPINNER_PERIOD_MS: u64 = 32;
const SAMPLE_PERIOD_MS: u64 = 320;
const PULL_REFRESH_DONE_MS: u64 = 640;
const TOAST_DURATION_MS: u64 = 1400;

pub fn showcase_fonts() -> Result<FontSet<'static>, liuli::text::FontError> {
    let body = Lf4Font::from_bytes(SHOWCASE_BODY_LF4)?;
    Ok(FontSet::new(body, SHOWCASE_SMALL_FONT))
}

#[derive(Clone, Copy, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum ShowcaseTab {
    #[default]
    Overview = 0,
    Themes = 1,
    Controls = 2,
    Views = 3,
    Inputs = 4,
    Graphics = 5,
}

impl ShowcaseTab {
    pub const ALL: [Self; 6] = [
        Self::Overview,
        Self::Themes,
        Self::Controls,
        Self::Views,
        Self::Inputs,
        Self::Graphics,
    ];

    pub const fn index(self) -> u8 {
        self as u8
    }

    pub const fn key(self) -> Key {
        Key(11 + self as u32)
    }

    pub const fn from_index(idx: u8) -> Self {
        match idx {
            1 => Self::Themes,
            2 => Self::Controls,
            3 => Self::Views,
            4 => Self::Inputs,
            5 => Self::Graphics,
            _ => Self::Overview,
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum DemoTheme {
    #[default]
    Liuli = 0,
    Md1 = 1,
    Md2 = 2,
    Md3 = 3,
    Ios = 4,
    Fluent = 5,
}

impl DemoTheme {
    pub const ALL: [Self; 6] = [
        Self::Liuli,
        Self::Md1,
        Self::Md2,
        Self::Md3,
        Self::Ios,
        Self::Fluent,
    ];

    pub const fn short_name(self) -> &'static str {
        match self {
            Self::Liuli => "Liuli",
            Self::Md1 => "MD1",
            Self::Md2 => "MD2",
            Self::Md3 => "MD3",
            Self::Ios => "iOS",
            Self::Fluent => "Fluent",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Liuli => Self::Md1,
            Self::Md1 => Self::Md2,
            Self::Md2 => Self::Md3,
            Self::Md3 => Self::Ios,
            Self::Ios => Self::Fluent,
            Self::Fluent => Self::Liuli,
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum DisplayProfile {
    #[default]
    FullColor = 0,
    Grayscale = 1,
    Mono1BitDark = 2,
    Mono1BitLight = 3,
}

impl DisplayProfile {
    pub const ALL: [Self; 4] = [
        Self::FullColor,
        Self::Grayscale,
        Self::Mono1BitDark,
        Self::Mono1BitLight,
    ];
}

#[derive(Clone, Copy, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum ModalKind {
    #[default]
    None = 0,
    ThemePicker = 1,
    Confirm = 2,
    BottomSheet = 3,
    NavDrawer = 4,
}

#[derive(Clone, Copy, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum MotionPreset {
    #[default]
    Standard = 0,
    Snappy = 1,
    Slow = 2,
    Reduced = 3,
}

impl MotionPreset {
    pub const fn next(self) -> Self {
        match self {
            Self::Standard => Self::Snappy,
            Self::Snappy => Self::Slow,
            Self::Slow => Self::Reduced,
            Self::Reduced => Self::Standard,
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum CurvePreset {
    #[default]
    Cubic = 0,
    Back = 1,
    Bounce = 2,
    Linear = 3,
}

impl CurvePreset {
    pub const ALL: [Self; 4] = [Self::Cubic, Self::Back, Self::Bounce, Self::Linear];

    pub const fn next(self) -> Self {
        match self {
            Self::Cubic => Self::Back,
            Self::Back => Self::Bounce,
            Self::Bounce => Self::Linear,
            Self::Linear => Self::Cubic,
        }
    }

    pub const fn easing(self) -> Easing {
        match self {
            Self::Cubic => Easing::EaseOutCubic,
            Self::Back => Easing::EaseOutBack,
            Self::Bounce => Easing::EaseOutBounce,
            Self::Linear => Easing::Linear,
        }
    }
}

const PAGE_TRANS_KINDS: [TransitionKind; 6] = [
    TransitionKind::SlideLeft,
    TransitionKind::SlideUp,
    TransitionKind::ZoomIn,
    TransitionKind::Pop,
    TransitionKind::Bounce,
    TransitionKind::Pulse,
];

fn subpage_rise_frame(p: i16) -> TransitionFrame {
    let mut f = TransitionFrame::IDENTITY;
    f.layout.y = ((1000 - i32::from(p)) * 30 / 1000).clamp(-120, 120) as i16;
    f
}

fn vlist_jump_down_frame(p: i16) -> TransitionFrame {
    let mut f = TransitionFrame::IDENTITY;
    f.layout.y = ((1000 - i32::from(p)) * 36 / 1000).clamp(-120, 120) as i16;
    f
}

fn vlist_jump_up_frame(p: i16) -> TransitionFrame {
    let mut f = TransitionFrame::IDENTITY;
    f.layout.y = ((i32::from(p) - 1000) * 36 / 1000).clamp(-120, 120) as i16;
    f
}

#[derive(Clone, Copy, Debug)]
pub struct OverviewAnim {
    pub chart_a: AnimatedSeries<8>,
    pub chart_b: AnimatedSeries<8>,
    pub spark: AnimatedSeries<12>,
}

impl OverviewAnim {
    pub fn new(chart_a: [i16; 8], chart_b: [i16; 8], spark: [i16; 12]) -> Self {
        Self {
            chart_a: AnimatedSeries::new(chart_a),
            chart_b: AnimatedSeries::new(chart_b),
            spark: AnimatedSeries::new(spark),
        }
    }

    pub fn push_sample(
        &mut self,
        load: i16,
        temp: i16,
        duration_ms: u32,
        curve: Curve,
        now: InstantMs,
    ) {
        self.chart_a.push_sample(load, duration_ms, curve, now);
        self.chart_b.push_sample(temp, duration_ms, curve, now);
        self.spark.push_sample(load, duration_ms, curve, now);
    }

    pub fn set_load_last(&mut self, load: i16, duration_ms: u32, curve: Curve, now: InstantMs) {
        self.chart_a.set_last(load, duration_ms, curve, now);
        self.spark.set_last(load, duration_ms, curve, now);
    }

    #[inline]
    pub fn revision(&self) -> u32 {
        self.chart_a
            .revision()
            .wrapping_mul(31)
            .wrapping_add(self.chart_b.revision())
            .max(1)
    }
}

impl Animation for OverviewAnim {
    fn advance(&mut self, now: InstantMs) -> bool {
        let mut changed = self.chart_a.advance(now);
        changed |= self.chart_b.advance(now);
        changed |= self.spark.advance(now);
        changed
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.chart_a
            .next_wakeup(now)
            .earlier(self.chart_b.next_wakeup(now))
            .earlier(self.spark.next_wakeup(now))
    }

    fn cancel(&mut self, now: InstantMs) {
        self.chart_a.cancel(now);
        self.chart_b.cancel(now);
        self.spark.cancel(now);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FlexPadsAnim {
    pub pads: [HeroTransition; 3],
    pub curr: [Rect; 3],
    pub parent: Rect,
}

impl FlexPadsAnim {
    pub const fn new() -> Self {
        let h = HeroTransition::new(DualCurve::new(
            Curve::Builtin(Easing::EaseOutCubic),
            Curve::Builtin(Easing::EaseOutCubic),
        ));
        Self {
            pads: [h; 3],
            curr: [Rect::ZERO; 3],
            parent: Rect::ZERO,
        }
    }

    pub fn set_easing(&mut self, easing: Easing) {
        let dc = DualCurve::uniform(Curve::Builtin(easing));
        for p in &mut self.pads {
            if !p.active() {
                *p = HeroTransition::new(dc);
            }
        }
    }

    pub fn start_capture(&mut self, parent: Rect, layout: &LayoutContext<'_>, duration_ms: u32) {
        self.parent = parent;
        for i in 0..3 {
            let key = Key(587 + i as u32);
            if let Some(r) = layout.current_rect(key) {
                self.curr[i] = r;
            }
            self.pads[i].capture_from_layout(key, layout, duration_ms, true);
        }
    }

    pub fn apply(&self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        if self.parent.is_empty() {
            return Ok(());
        }
        for i in 0..3 {
            if self.pads[i].active() && !self.curr[i].is_empty() {
                self.pads[i].apply(ui, Key(587 + i as u32), self.curr[i], self.parent)?;
            }
        }
        Ok(())
    }
}

impl Animation for FlexPadsAnim {
    fn advance(&mut self, now: InstantMs) -> bool {
        let mut changed = false;
        for p in &mut self.pads {
            changed |= p.advance(now);
        }
        changed
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.pads[0]
            .next_wakeup(now)
            .earlier(self.pads[1].next_wakeup(now))
            .earlier(self.pads[2].next_wakeup(now))
    }

    fn cancel(&mut self, now: InstantMs) {
        for p in &mut self.pads {
            p.cancel(now);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ScrollDemoAnim {
    pub pull: PullToRefresh,
    pub glow: OverscrollGlow,
    pub swipes: [SwipeDismiss; 2],
}

impl ScrollDemoAnim {
    pub fn new() -> Self {
        Self::for_theme(&Theme::DARK)
    }

    pub fn for_theme(theme: &Theme) -> Self {
        Self {
            pull: PullToRefresh::for_theme(theme),
            glow: OverscrollGlow::new(),
            swipes: [SwipeDismiss::default_card(), SwipeDismiss::default_card()],
        }
    }
}

impl Animation for ScrollDemoAnim {
    fn advance(&mut self, now: InstantMs) -> bool {
        let mut changed = self.pull.advance(now);
        changed |= self.glow.advance(now);
        changed |= self.swipes[0].advance(now);
        changed |= self.swipes[1].advance(now);
        changed
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.pull
            .next_wakeup(now)
            .earlier(self.glow.next_wakeup(now))
            .earlier(self.swipes[0].next_wakeup(now))
            .earlier(self.swipes[1].next_wakeup(now))
    }

    fn cancel(&mut self, now: InstantMs) {
        self.pull.cancel(now);
        self.glow.cancel(now);
        self.swipes[0].cancel(now);
        self.swipes[1].cancel(now);
    }
}

#[derive(Clone)]
pub struct ShowcaseModel {
    pub tab: ShowcaseTab,
    pub view_sub: ViewSub,
    pub input_sub: InputSub,
    pub viewport: Size,
    pub locale: LocaleId,
    pub dark: bool,
    pub theme_style: DemoTheme,
    pub display_profile: DisplayProfile,
    pub md3_seed_idx: usize,
    pub modal: ModalKind,
    pub closing_modal: ModalKind,
    pub now: InstantMs,
    pub last_spinner_ms: InstantMs,
    pub last_sample_ms: InstantMs,
    pub toast_until: Option<InstantMs>,
    pub refresh_until: Option<InstantMs>,

    // Overview telemetry
    pub live_sample: bool,
    pub load: i16,
    pub temp: i16,
    pub sample_phase: u16,
    pub sample_rev: u32,
    pub chart_a: [i16; 8],
    pub chart_b: [i16; 8],
    pub spark_history: [i16; 12],
    pub overview_anim: OverviewAnim,
    pub overview_chart_mode: u8,
    pub overview_rich_text: RichTextInteraction,
    pub overview_telemetry: TelemetryInteraction,
    pub chart_cursor: Option<usize>,
    pub waveform: WaveformBuffer<24>,

    // Themes & Overlays
    pub theme_stage_hits: u16,
    pub theme_stage_checked: bool,
    pub reveal_anim: Playback,
    pub modal_presence: OverlayPresence,
    pub toast_presence: OverlayPresence,
    pub bottom_sheet: BottomSheet<3>,
    pub nav_drawer: NavigationDrawer,

    // Controls
    pub last_button: Option<usize>,
    pub button_hits: u16,
    pub icon_idx: usize,
    pub badge_count: u16,
    pub level: i16,
    pub choice_key: Key,
    pub high_contrast: bool,
    pub radio_idx: u8,

    // Views (Virtual List + Strip + Menu + Coord Scroll + Table/Flex)
    pub vlist_offset: i32,
    pub vlist_selected: u32,
    pub vlist_jump: PageTransition,
    pub strip_physics: ScrollPhysics,
    pub coord_scroll_y: i32,
    pub menu: MenuController<3>,
    pub menu_inverse: bool,
    pub collapsing: CollapsingHeader,
    pub scroll_anim: ScrollDemoAnim,
    pub refresh_count: u16,
    pub selected_row: Option<u16>,
    pub justify: Justify,
    pub flex_pads: FlexPadsAnim,
    pub pending_flex_flip: bool,
    pub hmi_stage: bool,
    pub wizard_step: u8,
    pub tree_expanded: bool,
    pub qr: QrCode,

    // Inputs (IME + Complex scripts + Pickers + MultiLine + Structured)
    pub ime_ctrl: ImeController<128>,
    pub body_font: Lf4Font<'static>,
    pub bidi_focused: bool,
    #[cfg(feature = "enhanced")]
    pub script: usize,
    #[cfg(feature = "enhanced")]
    pub shaped_generation: u16,
    #[cfg(feature = "enhanced")]
    pub shaped: Option<alloc::sync::Arc<liuli::enhanced::field::TextField<'static>>>,
    pub dropdown: DropdownState,
    pub dropdown_presence: OverlayPresence,
    pub roller: RollerState<'static>,
    pub editor: MultiLineState<160>,
    pub spin_box: SpinBoxState,
    pub ipv4_input: Ipv4InputState,
    pub date_picker: DatePickerState,
    pub time_picker: TimePickerState,
    pub weekday_repeat: WeekdayRepeatState,
    pub range_slider: RangeSliderState,
    pub kelvin: i16,

    // Graphics & Motion
    pub gfx_angle: u8,
    pub gfx_scale: i16,
    pub gfx_glass: bool,
    pub gfx_pan: Point,
    pub gfx_origin: (u8, i16, Point),
    pub motion: liuli_widgets::Motion,
    pub motion_preset: MotionPreset,
    pub curve_preset: CurvePreset,
    pub page_anim_idx: usize,
    pub local_slow: bool,
    pub indicator_on: bool,
    pub preset_index: usize,
    pub preview: PageTransition,
    pub transition: PageTransition,
    pub dual_tab: TabTransition<ShowcaseTab>,
    pub sub_transition: PageTransition,
}

impl ShowcaseModel {
    pub fn new() -> Self {
        let chart_a = [24, 38, 52, 46, 70, 64, 82, 62];
        let chart_b = [40, 44, 48, 56, 52, 60, 58, 44];
        let spark_history = [32, 38, 44, 52, 48, 60, 68, 64, 72, 66, 58, 62];
        let mut waveform = WaveformBuffer::new();
        let wf_init: [i16; 12] = [0, 26, 54, 76, 80, 58, 18, -28, -66, -78, -50, -16];
        for &v in wf_init.iter().chain(wf_init.iter()) {
            waveform.push(v);
        }
        Self {
            tab: ShowcaseTab::Overview,
            view_sub: ViewSub::ListSnap,
            input_sub: InputSub::Keyboard,
            viewport: Size::new(800, 480),
            locale: LocaleId(1),
            dark: true,
            theme_style: DemoTheme::Liuli,
            display_profile: DisplayProfile::FullColor,
            md3_seed_idx: 0,
            modal: ModalKind::None,
            closing_modal: ModalKind::None,
            now: InstantMs(0),
            last_spinner_ms: InstantMs(0),
            last_sample_ms: InstantMs(0),
            toast_until: None,
            refresh_until: None,

            live_sample: true,
            load: 62,
            temp: 44,
            sample_phase: 0,
            sample_rev: 1,
            chart_a,
            chart_b,
            spark_history,
            overview_anim: OverviewAnim::new(chart_a, chart_b, spark_history),
            overview_chart_mode: 0,
            overview_rich_text: RichTextInteraction::new(),
            overview_telemetry: TelemetryInteraction::new(),
            chart_cursor: Some(5),
            waveform,

            theme_stage_hits: 0,
            theme_stage_checked: false,
            reveal_anim: Playback::IDLE,
            modal_presence: OverlayPresence::IDLE,
            toast_presence: OverlayPresence::IDLE,
            bottom_sheet: BottomSheet::new([0, 172, 276], OverlayPolicy::LightDismiss)
                .with_relative_detents([0, 38, 58], 136, 420),
            nav_drawer: NavigationDrawer::new(260, 1024),

            last_button: Some(0),
            button_hits: 0,
            icon_idx: 0,
            badge_count: 3,
            level: 35,
            choice_key: Key(326),
            high_contrast: false,
            radio_idx: 0,

            vlist_offset: 0,
            vlist_selected: 0,
            vlist_jump: PageTransition::IDLE,
            strip_physics: ScrollPhysics::ZERO,
            coord_scroll_y: 0,
            menu: MenuController::new(),
            menu_inverse: false,
            collapsing: CollapsingHeader::new(34, 68),
            scroll_anim: ScrollDemoAnim::new(),
            refresh_count: 0,
            selected_row: Some(0),
            justify: Justify::SpaceEvenly,
            flex_pads: FlexPadsAnim::new(),
            pending_flex_flip: false,
            hmi_stage: false,
            wizard_step: 1,
            tree_expanded: true,
            qr: QrCode::encode_bytes(b"LIULI:S2", QrEcc::Low).expect("qr"),

            ime_ctrl: ImeController::new(InputMode::ZhPinyin),
            body_font: Lf4Font::from_bytes(SHOWCASE_BODY_LF4).expect("showcase body font"),
            bidi_focused: false,
            #[cfg(feature = "enhanced")]
            script: 0,
            #[cfg(feature = "enhanced")]
            shaped_generation: 0,
            #[cfg(feature = "enhanced")]
            shaped: None,
            dropdown: DropdownState::new(0),
            dropdown_presence: OverlayPresence::IDLE,
            roller: RollerState::new(&i18n::REFRESH_MODES, 2, true),
            editor: MultiLineState::from_text("琉璃 UI\n文本编辑"),
            spin_box: SpinBoxState::new(245, 0, 1000, 5)
                .with_decimals(1)
                .with_digit_cursor(0)
                .with_suffix(" Hz"),
            ipv4_input: Ipv4InputState::new([192, 168, 1, 42]),
            date_picker: DatePickerState::new(CalendarDate::new(2026, 11, 30)),
            time_picker: TimePickerState::new(TimeOfDay::new(14, 30, 0), true, true),
            weekday_repeat: WeekdayRepeatState::new(WeekdayRepeat::WEEKDAYS),
            range_slider: RangeSliderState::new(20, 80, 0, 100, 5),
            kelvin: 4200,

            gfx_angle: 0,
            gfx_scale: 85,
            gfx_glass: false,
            gfx_pan: Point::zero(),
            gfx_origin: (0, 85, Point::zero()),
            motion: liuli_widgets::Motion::STANDARD,
            motion_preset: MotionPreset::Standard,
            curve_preset: CurvePreset::Cubic,
            page_anim_idx: 0,
            local_slow: true,
            indicator_on: false,
            preset_index: 0,
            preview: PageTransition::IDLE.with_easing(Easing::Linear),
            transition: PageTransition::IDLE,
            dual_tab: TabTransition::new(),
            sub_transition: PageTransition::IDLE,
        }
    }

    pub fn for_size(size: Size) -> Self {
        let mut m = Self::new();
        m.sync_viewport(size);
        m
    }

    pub fn sync_viewport(&mut self, size: Size) {
        self.viewport = size;
        let vh = size.height.min(u32::from(u16::MAX)) as u16;
        let vw = size.width.min(u32::from(u16::MAX)) as u16;
        let theme = self.theme();
        self.bottom_sheet.sync_viewport(vh, self.now);
        self.nav_drawer
            .set_drawer_width(NavigationDrawer::responsive_width(vw, &theme));
        if self.scroll_anim.pull.pull_px() == 0 && !self.scroll_anim.pull.is_refreshing() {
            let mut pull = PullToRefresh::for_theme(&theme);
            let eff = if self.effective_reduced() {
                liuli_widgets::Motion::REDUCED
            } else {
                self.motion
            };
            pull.apply_motion(eff, self.now);
            self.scroll_anim.pull = pull;
        }
    }

    #[inline]
    pub const fn is_narrow(&self) -> bool {
        self.viewport.width < 520
    }

    #[inline]
    pub const fn scrollable(&self) -> bool {
        self.viewport.width < 520 || self.viewport.height < 420
    }

    #[inline]
    pub const fn show_status_bar(&self) -> bool {
        !self.is_narrow() && self.viewport.height >= 400
    }

    #[inline]
    pub const fn is_mono_profile(&self) -> bool {
        matches!(
            self.display_profile,
            DisplayProfile::Mono1BitDark | DisplayProfile::Mono1BitLight
        )
    }

    #[inline]
    pub const fn pad(&self) -> u16 {
        if self.is_mono_profile() {
            if self.viewport.width < 400 || self.viewport.height < 360 {
                4
            } else {
                6
            }
        } else if self.viewport.width < 400 || self.viewport.height < 360 {
            6
        } else {
            8
        }
    }

    #[inline]
    pub const fn gap(&self) -> u16 {
        if self.is_mono_profile() {
            if self.viewport.width < 400 || self.viewport.height < 360 {
                4
            } else {
                5
            }
        } else if self.viewport.width < 400 || self.viewport.height < 360 {
            5
        } else {
            8
        }
    }

    #[inline]
    pub const fn body_font(&self) -> FontId {
        if self.viewport.width < 480 {
            FontId::Small12
        } else {
            FontId::Body16
        }
    }

    #[inline]
    pub const fn tab_height(&self) -> u32 {
        if self.is_mono_profile() {
            if self.viewport.height < 360 { 24 } else { 26 }
        } else if self.viewport.height < 400 || self.viewport.width < 480 {
            26
        } else {
            32
        }
    }

    #[inline]
    pub const fn util_height(&self) -> u32 {
        if self.is_mono_profile() {
            24
        } else if self.viewport.height < 400 || self.viewport.width < 480 {
            26
        } else {
            30
        }
    }

    #[inline]
    pub const fn content_width(&self) -> u32 {
        self.viewport.width.saturating_sub(self.pad() as u32 * 2)
    }

    pub const fn page_index(&self) -> u8 {
        self.tab.index()
    }

    #[inline]
    pub const fn variant(&self) -> liuli_themes::ThemeVariant {
        if self.dark {
            liuli_themes::ThemeVariant::Dark
        } else {
            liuli_themes::ThemeVariant::Light
        }
    }

    #[inline]
    pub const fn is_zh(&self) -> bool {
        self.locale.0 == 1
    }

    #[inline]
    pub(crate) fn card_height(&self) -> Length {
        if self.scrollable() {
            Length::Content
        } else {
            Length::Fill(1)
        }
    }

    #[inline]
    pub const fn effective_reduced(&self) -> bool {
        matches!(self.motion_preset, MotionPreset::Reduced) || self.motion.reduced
    }

    #[inline]
    pub const fn curve_easing(&self) -> Easing {
        self.curve_preset.easing()
    }

    #[inline]
    pub fn scale_ms(&self, base_ms: u32) -> u32 {
        if self.effective_reduced() {
            return 0;
        }
        match self.motion_preset {
            MotionPreset::Standard => base_ms,
            MotionPreset::Snappy => (base_ms / 2).max(16),
            MotionPreset::Slow => (base_ms * 9 / 5).max(16),
            MotionPreset::Reduced => 0,
        }
    }

    #[inline]
    pub const fn spring_config(&self) -> SpringConfig {
        match self.motion_preset {
            MotionPreset::Snappy => SpringConfig {
                stiffness: 360,
                damping: 38,
                ..SpringConfig::DEFAULT
            },
            MotionPreset::Slow => SpringConfig {
                stiffness: 95,
                damping: 18,
                ..SpringConfig::DEFAULT
            },
            MotionPreset::Standard | MotionPreset::Reduced => SpringConfig::DEFAULT,
        }
    }

    #[inline]
    pub fn active_modal(&self) -> ModalKind {
        match self.modal {
            ModalKind::BottomSheet if !self.bottom_sheet.open => ModalKind::None,
            ModalKind::NavDrawer if !self.nav_drawer.open => ModalKind::None,
            ModalKind::ThemePicker | ModalKind::Confirm if !self.modal_presence.is_open() => {
                ModalKind::None
            }
            other => other,
        }
    }

    pub fn sync_modal_state(&mut self) {
        if self.modal == ModalKind::None {
            match self.closing_modal {
                ModalKind::BottomSheet if self.bottom_sheet.open => {
                    self.modal = ModalKind::BottomSheet;
                    return;
                }
                ModalKind::NavDrawer if self.nav_drawer.open => {
                    self.modal = ModalKind::NavDrawer;
                    return;
                }
                ModalKind::ThemePicker | ModalKind::Confirm if self.modal_presence.is_open() => {
                    self.modal = self.closing_modal;
                    return;
                }
                _ => {}
            }
        }
        let active = self.active_modal();
        if self.modal != active {
            self.closing_modal = self.modal;
            self.modal = active;
        }
    }

    #[inline]
    pub fn rendered_modal(&self) -> ModalKind {
        let active = self.active_modal();
        if active != ModalKind::None {
            return active;
        }
        let closing = if self.closing_modal != ModalKind::None {
            self.closing_modal
        } else {
            self.modal
        };
        match closing {
            ModalKind::ThemePicker | ModalKind::Confirm if self.modal_presence.is_mounted() => {
                closing
            }
            ModalKind::BottomSheet if self.bottom_sheet.is_visible() => ModalKind::BottomSheet,
            ModalKind::NavDrawer if self.nav_drawer.is_visible() => ModalKind::NavDrawer,
            _ => ModalKind::None,
        }
    }

    fn sync_presence_timings(&mut self, now: InstantMs) {
        let eff = if self.effective_reduced() {
            liuli_widgets::Motion::REDUCED
        } else {
            self.motion
        };
        let easing = self.curve_easing();
        self.modal_presence
            .set_timing(self.scale_ms(180), self.scale_ms(150), easing, now);
        self.dropdown_presence
            .set_timing(self.scale_ms(160), self.scale_ms(130), easing, now);
        self.toast_presence
            .set_timing(self.scale_ms(180), self.scale_ms(150), easing, now);
        self.bottom_sheet.apply_motion(eff, now);
        self.nav_drawer.apply_motion(eff, now);
        self.scroll_anim.pull.apply_motion(eff, now);
        self.scroll_anim.glow.apply_motion(eff, now);
        self.scroll_anim.swipes[0].apply_motion(eff, now);
        self.scroll_anim.swipes[1].apply_motion(eff, now);
    }

    pub fn apply_motion_settings(&mut self, now: InstantMs) {
        let easing = self.curve_easing();
        let curve = Curve::Builtin(easing);
        self.motion = match self.motion_preset {
            MotionPreset::Standard => liuli_widgets::Motion::STANDARD.with_state_easing(easing),
            MotionPreset::Snappy => liuli_widgets::Motion::SNAPPY.with_state_easing(easing),
            MotionPreset::Slow => liuli_widgets::Motion {
                state_ms: (liuli_widgets::Motion::STANDARD.state_ms * 9 / 5).max(16),
                press_depth_ms: liuli_widgets::Motion::STANDARD.press_depth_ms * 9 / 5,
                flip_ms: liuli_widgets::Motion::STANDARD.flip_ms * 9 / 5,
                page: liuli_widgets::TransitionStyle::new(
                    TransitionKind::SlideLeft,
                    liuli_widgets::Motion::STANDARD.page.duration_ms * 9 / 5,
                    easing,
                ),
                ..liuli_widgets::Motion::STANDARD
            }
            .with_state_easing(easing),
            MotionPreset::Reduced => liuli_widgets::Motion::REDUCED,
        };
        self.transition = self.transition.with_curve(curve);
        self.dual_tab = self.dual_tab.with_curve(curve);
        self.sub_transition = self.sub_transition.with_curve(curve);
        self.vlist_jump = self.vlist_jump.with_curve(curve);
        self.sync_presence_timings(now);
        self.flex_pads.set_easing(easing);
        if self.effective_reduced() {
            self.transition.apply_motion(self.motion, now);
            self.dual_tab.apply_motion(self.motion, now);
            self.sub_transition.apply_motion(self.motion, now);
            self.vlist_jump.apply_motion(self.motion, now);
            self.modal_presence.cancel(now);
            self.dropdown_presence.cancel(now);
            self.toast_presence.cancel(now);
            self.bottom_sheet.cancel(now);
            self.nav_drawer.cancel(now);
            self.preview.apply_motion(self.motion, now);
            self.reveal_anim.finish(now);
            self.overview_anim.cancel(now);
            self.flex_pads.cancel(now);
        }
    }

    fn cancel_other_modals(&mut self, next: ModalKind, now: InstantMs) {
        if self.closing_modal != next
            && matches!(
                self.closing_modal,
                ModalKind::ThemePicker | ModalKind::Confirm
            )
        {
            self.modal_presence.cancel(now);
        }
        if next != ModalKind::BottomSheet {
            self.bottom_sheet.cancel(now);
        }
        if next != ModalKind::NavDrawer {
            self.nav_drawer.cancel(now);
        }
    }

    fn open_modal(&mut self, kind: ModalKind, now: InstantMs) {
        self.cancel_other_modals(kind, now);
        self.sync_presence_timings(now);
        self.modal = kind;
        self.closing_modal = kind;
        self.modal_presence.set_open(true, now);
    }

    fn close_modal(&mut self, now: InstantMs) {
        if self.modal != ModalKind::None {
            self.closing_modal = self.modal;
            self.modal = ModalKind::None;
        }
        self.sync_presence_timings(now);
        self.modal_presence.set_open(false, now);
    }

    fn open_bottom_sheet(&mut self, detent: usize, now: InstantMs) {
        self.cancel_other_modals(ModalKind::BottomSheet, now);
        self.sync_presence_timings(now);
        self.modal = ModalKind::BottomSheet;
        self.closing_modal = ModalKind::BottomSheet;
        self.bottom_sheet.open_detent(detent, now);
        if self.effective_reduced() {
            self.bottom_sheet.cancel(now);
        }
    }

    fn close_bottom_sheet(&mut self, now: InstantMs) {
        self.closing_modal = ModalKind::BottomSheet;
        self.modal = ModalKind::None;
        self.bottom_sheet.close(now);
        if self.effective_reduced() {
            self.bottom_sheet.cancel(now);
        }
    }

    fn open_nav_drawer(&mut self, now: InstantMs) {
        self.cancel_other_modals(ModalKind::NavDrawer, now);
        self.sync_presence_timings(now);
        self.nav_drawer.selected = self.tab.index() as usize;
        self.modal = ModalKind::NavDrawer;
        self.closing_modal = ModalKind::NavDrawer;
        self.nav_drawer.set_open(true, now);
        if self.effective_reduced() {
            self.nav_drawer.cancel(now);
        }
    }

    fn close_nav_drawer(&mut self, now: InstantMs) {
        self.closing_modal = ModalKind::NavDrawer;
        self.modal = ModalKind::None;
        self.nav_drawer.set_open(false, now);
        if self.effective_reduced() {
            self.nav_drawer.cancel(now);
        }
    }

    fn show_toast(&mut self, now: InstantMs) {
        self.toast_until = Some(now.saturating_add(TOAST_DURATION_MS));
        self.sync_presence_timings(now);
        self.toast_presence.set_open(true, now);
    }

    #[inline]
    pub(crate) fn spinner_ms(&self) -> InstantMs {
        if self.effective_reduced() {
            InstantMs(0)
        } else {
            self.last_spinner_ms
        }
    }

    pub fn theme(&self) -> Theme {
        if self.is_mono_profile() {
            let mono_variant = if self.display_profile == DisplayProfile::Mono1BitDark {
                liuli_themes::ThemeVariant::Dark
            } else {
                liuli_themes::ThemeVariant::Light
            };
            let mut m = liuli_themes::mono::theme(mono_variant, FontId::Body16);
            if self.viewport.width <= 160 || self.viewport.height <= 96 {
                m = m.with_density(liuli_widgets::Density::MICRO);
            }
            if self.motion_preset != MotionPreset::Standard
                || self.curve_preset != CurvePreset::Cubic
            {
                let state_curve = if self.curve_preset == CurvePreset::Cubic {
                    m.motion.state_curve
                } else {
                    None
                };
                m = m.with_motion(liuli_widgets::Motion {
                    state_ms: self.motion.state_ms,
                    state_curve,
                    ..self.motion
                });
            }
            return m;
        }
        let variant = self.variant();
        let t = match self.theme_style {
            DemoTheme::Liuli => {
                let base = if self.dark { Theme::DARK } else { Theme::LIGHT };
                base.with_motion(self.motion)
                    .with_effects(EffectsConfig::FLAT)
            }
            DemoTheme::Md1 => liuli_themes::md1::theme(variant, FontId::Body16),
            DemoTheme::Md2 => liuli_themes::md2::theme(variant, FontId::Body16),
            DemoTheme::Md3 => {
                let seeds = &crate::theme_showcase::SEED_PRESETS;
                let seed = seeds[self.md3_seed_idx % seeds.len()].1;
                liuli_themes::md3::theme(seed, variant, FontId::Body16)
            }
            DemoTheme::Ios => liuli_themes::ios::theme(variant, FontId::Body16),
            DemoTheme::Fluent => liuli_themes::fluent::theme(variant, FontId::Body16),
        };
        let t = if self.theme_style == DemoTheme::Liuli {
            t
        } else if self.motion.reduced {
            t.with_motion(liuli_widgets::Motion::REDUCED)
        } else if self.motion_preset == MotionPreset::Standard {
            if self.curve_preset == CurvePreset::Cubic {
                t
            } else {
                t.with_motion(t.motion.with_state_easing(self.motion.toggle_easing))
            }
        } else {
            t.with_motion(liuli_widgets::Motion {
                state_ms: self.motion.state_ms,
                toggle_easing: self.motion.toggle_easing,
                state_curve: self.motion.state_curve,
                reduced: self.motion.reduced,
                ..t.motion
            })
        };
        match self.display_profile {
            DisplayProfile::FullColor => t,
            DisplayProfile::Grayscale => t.with_color_mode(ColorMode::Grayscale),
            DisplayProfile::Mono1BitDark | DisplayProfile::Mono1BitLight => t,
        }
    }

    #[inline]
    pub(crate) fn accent_fg(&self, theme: Theme) -> Rgb565 {
        if self.display_profile != DisplayProfile::FullColor {
            theme.on_accent
        } else if self.theme_style == DemoTheme::Liuli {
            theme.background
        } else {
            theme.on_accent
        }
    }

    #[inline]
    pub(crate) fn adapt_color(&self, theme: Theme, col: Rgb565) -> Rgb565 {
        match self.display_profile {
            DisplayProfile::FullColor => col,
            DisplayProfile::Grayscale => gray8_to_rgb565(rgb565_to_gray8(col)),
            DisplayProfile::Mono1BitDark | DisplayProfile::Mono1BitLight => theme.surface_alt,
        }
    }

    pub(crate) fn styled_button(&self, variant: ButtonVariant, theme: Theme) -> Props<Button> {
        theme.button(variant)
    }

    fn set_level(&mut self, value: i16) -> Change {
        ControlField::Level.set(self, value.clamp(0, 100))
    }

    fn push_sample(&mut self, now: InstantMs) {
        self.sample_phase = self.sample_phase.wrapping_add(1);
        let wave = [0, 4, 9, 13, 15, 12, 6, -2, -9, -14, -10, -4];
        let delta = wave[(self.sample_phase as usize) % wave.len()];
        let load = (56 + delta).clamp(15, 96);
        let temp = (42 + delta / 2 + i16::from((self.sample_phase & 3) == 0)).clamp(28, 82);
        self.load = load;
        self.temp = temp;
        self.chart_a.rotate_left(1);
        self.chart_a[7] = load;
        self.chart_b.rotate_left(1);
        self.chart_b[7] = temp;
        self.spark_history.rotate_left(1);
        self.spark_history[11] = load;
        let dur = self.scale_ms(220);
        let curve = Curve::Builtin(self.curve_easing());
        self.overview_anim.push_sample(load, temp, dur, curve, now);
        self.waveform.decay_peak(3);
        self.waveform.push(((load - 50) * 2).clamp(-100, 100));
        self.sample_rev = self.sample_rev.wrapping_add(1).max(1);
    }

    fn set_wizard_step(&mut self, step: u8) {
        self.wizard_step = step % 3;
        let payload: &[u8] = match self.wizard_step {
            0 => b"LIULI:S1",
            1 => b"LIULI:S2",
            _ => b"LIULI:OK",
        };
        if let Some(q) = QrCode::encode_bytes(payload, QrEcc::Low) {
            self.qr = q;
        }
    }

    fn start_reveal(&mut self, now: InstantMs) {
        #[cfg(feature = "enhanced")]
        self.apply_theme_to_shaped();
        if !self.effective_reduced() && self.tab == ShowcaseTab::Themes {
            self.reveal_anim.play(now, Timing::once(self.scale_ms(320)));
        }
    }

    #[cfg(feature = "enhanced")]
    fn ensure_script(&mut self, theme: Theme) {
        if self.shaped.is_none() {
            self.refresh_script(theme);
        }
    }

    #[cfg(feature = "enhanced")]
    fn refresh_script(&mut self, theme: Theme) {
        let text = ["Pier A / سلام कि", "سلام", "कि / A"][self.script];
        self.shaped = Some(Self::new_shaped(theme, text, &mut self.shaped_generation));
    }

    #[cfg(feature = "enhanced")]
    fn new_shaped(
        theme: Theme,
        text: &str,
        generation: &mut u16,
    ) -> alloc::sync::Arc<liuli::enhanced::field::TextField<'static>> {
        *generation = generation.wrapping_add(1);
        alloc::sync::Arc::new(crate::pages::shaped_field(theme, text))
    }

    #[cfg(feature = "enhanced")]
    fn apply_theme_to_shaped(&mut self) {
        let fg = self.theme().text;
        if let Some(ref mut arc_field) = self.shaped
            && arc_field.style().foreground != fg
        {
            if let Some(field) = alloc::sync::Arc::get_mut(arc_field) {
                field.set_foreground(fg);
            } else {
                self.refresh_script(self.theme());
            }
        }
    }

    fn leave_tab(&mut self, now: InstantMs) {
        if self.active_modal() == ModalKind::Confirm {
            self.close_modal(now);
        }
        self.dropdown.open = false;
        self.dropdown_presence.cancel(now);
        if self.toast_until.take().is_some() {
            self.toast_presence.set_open(false, now);
        }
        self.ime_ctrl.cancel_preedit();
        if self.bottom_sheet.open {
            self.close_bottom_sheet(now);
        }
    }

    fn select_tab(&mut self, tab: ShowcaseTab, now: InstantMs) -> Change {
        if self.tab == tab {
            return Change::Unchanged;
        }
        let old_tab = self.tab;
        if old_tab == ShowcaseTab::Overview {
            self.overview_anim.cancel(now);
        }
        self.leave_tab(now);
        let anim_slot = self.page_anim_idx % PAGE_TRANS_KINDS.len();
        let kind = match anim_slot {
            0 => {
                if tab.index() >= old_tab.index() {
                    TransitionKind::SlideLeft
                } else {
                    TransitionKind::SlideRight
                }
            }
            i => PAGE_TRANS_KINDS[i],
        };
        let dual_style = match anim_slot {
            0 => Some(if tab.index() >= old_tab.index() {
                DualTransitionStyle::PushLeft
            } else {
                DualTransitionStyle::PushRight
            }),
            1 => Some(DualTransitionStyle::PushUp),
            2 => Some(DualTransitionStyle::PushDown),
            3 => Some(DualTransitionStyle::CrossFade),
            _ => None,
        };
        self.tab = tab;
        self.last_spinner_ms = now;
        self.last_sample_ms = now;
        if let Some(style) = dual_style {
            // Keep `transition.kind()` synchronized for introspection while band compositor handles the dual-page motion.
            self.transition.start(kind, now, 0);
            if self.effective_reduced() {
                self.dual_tab.apply_motion(self.motion, now);
            } else if self.is_mono_profile()
                && self.page_anim_idx == 0
                && self.curve_preset == CurvePreset::Cubic
            {
                self.dual_tab.switch_with_style(
                    old_tab,
                    tab,
                    style,
                    self.scale_ms(190),
                    Curve::Samples(&liuli_widgets::MONO_BOUNCY_POINTS),
                    now,
                );
            } else {
                self.dual_tab.switch_with_style(
                    old_tab,
                    tab,
                    style,
                    self.scale_ms(180),
                    Curve::Builtin(self.curve_easing()),
                    now,
                );
            }
        } else {
            self.dual_tab.cancel(now);
            self.transition.start(kind, now, self.scale_ms(180));
        }
        #[cfg(feature = "enhanced")]
        if tab == ShowcaseTab::Inputs {
            let t = self.theme();
            self.ensure_script(t);
        }
        Change::View
    }
}

impl Default for ShowcaseModel {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug)]
pub enum ShowcaseMsg {
    Action(UiAction),
    Pointer(Key, PointerEvent),
    Transform(TransformGesture),
    ListOffset(i32),
    MenuOffset(Key, i32),
    EditorText(bool),
    ImeText(bool),
}

pub struct ShowcaseApp;

output_sources! {
    struct ControlField for ShowcaseModel {
        Level: i16 => level,
        Locale: [LocaleId] => locale,
    }
}

output_pages! {
    struct TabFields for ShowcaseModel {
        @shared ControlField;
        match |m| m.tab {
            ShowcaseTab::Overview => OverviewField {
                Spinner: [InstantMs] => last_spinner_ms,
                ChartCursor: [Option<usize>] => chart_cursor,
                ChartMode: u8 => overview_chart_mode,
                Series: [OverviewAnim] => overview_anim,
            },
            ShowcaseTab::Themes => ThemeField {
                StageHits: u16 => theme_stage_hits,
                StageChecked: bool => theme_stage_checked,
            },
            ShowcaseTab::Controls => ButtonField {
                LastButton: [Option<usize>] => last_button,
                Hits: u16 => button_hits,
                Radio: u8 => radio_idx,
            },
            ShowcaseTab::Views => ViewsField {
                SelectedRow: Option<u16> => selected_row,
            },
            ShowcaseTab::Inputs => EditorField {
                Kelvin: i16 => kelvin,
                Spin: [SpinBoxState] => spin_box,
                Ipv4: [Ipv4InputState] => ipv4_input,
                Weekdays: [WeekdayRepeatState] => weekday_repeat,
                Range: [RangeSliderState] => range_slider,
            },
            ShowcaseTab::Graphics => GraphicsField {
                Angle: u8 => gfx_angle,
                Scale: i16 => gfx_scale,
                Pan: [Point] => gfx_pan,
                Indicator: bool => indicator_on,
                PageMotion: usize => page_anim_idx,
            },
        }
    }
}

/// Values from the current declaration travel through the tab builder, including
/// when the planner visits an alternative tab for the same model.
pub struct ShowcaseView<'m, 'a> {
    pub model: &'m ShowcaseModel,
    pub outputs: OutputValues<'a>,
}
impl core::ops::Deref for ShowcaseView<'_, '_> {
    type Target = ShowcaseModel;
    fn deref(&self) -> &ShowcaseModel {
        self.model
    }
}

pub(crate) fn subtab_theme(theme: Theme) -> Theme {
    let base = tab_theme(theme, if theme.is_monochrome() { 24 } else { 28 });
    if theme.is_monochrome() {
        return base;
    }
    Theme {
        parts: base.parts.merge(
            Tab::parts()
                .indicator(
                    PartStyle::new()
                        .layout(IndicatorLayout {
                            shape: IndicatorShape::Fill,
                            edge_offset: 2,
                            ..IndicatorLayout::UNDERLINE
                        })
                        .solid(theme.surface_alt),
                )
                .content(
                    PartStyle::new().on(VisualState::CHECKED, PartStyle::new().solid(theme.accent)),
                )
                .indicator(PartStyle::new().inset(2).radius(6))
                .track(PartStyle::new().thickness(0))
                .indicator(PartStyle::new().motion(IndicatorMotion::Slide)),
        ),
        ..base
    }
}

fn tab_theme(theme: Theme, height: u16) -> Theme {
    let radius = if theme.is_monochrome() {
        theme.shape.radius_md
    } else {
        6
    };
    theme
        .map_density(|d| liuli_widgets::Density {
            control_height: height,
            spacing: if theme.is_monochrome() { 2 } else { 4 },
            pad_x: 4,
            pad_y: 2,
            ..d
        })
        .with_radius(radius)
}

fn page_body(
    model: &ShowcaseView<'_, '_>,
    theme: Theme,
    ui: &mut Children<'_, '_>,
    scroll_key: Key,
    build: fn(&ShowcaseView<'_, '_>, Theme, &mut Children<'_, '_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    if model.scrollable() {
        ui.scroll_y(
            scroll_key,
            NodeProps::new()
                .size(Length::Fill(1), Length::Fill(1))
                .gap(8)
                .accent(theme.accent)
                .scroll_policy(theme.scroll_policy(ScrollPolicy::FREE)),
            |body| build(model, theme, body),
        )
    } else {
        build(model, theme, ui)
    }
}

fn page_declarations<'m, 'a>(
    model: &ShowcaseModel,
) -> [TabPage<ShowcaseTab, ShowcaseView<'m, 'a>>; 6] {
    let c = i18n::copy(model.locale);
    [
        TabPage::new(
            ShowcaseTab::Overview,
            Key(11),
            TextRef::Static(c.tabs[0]),
            |m, t, ui| page_body(m, t, ui, Key(100), overview::build),
        ),
        TabPage::new(
            ShowcaseTab::Themes,
            Key(12),
            TextRef::Static(c.tabs[1]),
            |m, t, ui| page_body(m, t, ui, Key(200), themes::build),
        ),
        TabPage::new(
            ShowcaseTab::Controls,
            Key(13),
            TextRef::Static(c.tabs[2]),
            |m, t, ui| page_body(m, t, ui, Key(299), controls::build),
        ),
        TabPage::new(
            ShowcaseTab::Views,
            Key(14),
            TextRef::Static(c.tabs[3]),
            views::build,
        ),
        TabPage::new(
            ShowcaseTab::Inputs,
            Key(15),
            TextRef::Static(c.tabs[4]),
            inputs::build,
        ),
        TabPage::new(
            ShowcaseTab::Graphics,
            Key(16),
            TextRef::Static(c.tabs[5]),
            graphics::build,
        ),
    ]
}

pub(crate) fn menu_theme(t: Theme, inverted: bool) -> Theme {
    let t = if inverted {
        if t.is_monochrome() {
            let flipped = if t.is_dark {
                Theme::MONO_COMPACT_LIGHT
            } else {
                Theme::MONO_COMPACT_DARK
            };
            Theme {
                parts: flipped.parts,
                ..t
            }
            .with_colors(flipped.colors)
            .with_elevations(flipped.elevations)
        } else {
            t.with_colors(if t.is_dark {
                Theme::LIGHT.colors
            } else {
                Theme::DARK.colors
            })
        }
    } else {
        t
    };
    #[cfg(feature = "enhanced")]
    let t = if t.is_monochrome() {
        t
    } else {
        t.with_motion(liuli_widgets::Motion {
            page: liuli_widgets::TransitionStyle::new(
                TransitionKind::FloatUp,
                260,
                Easing::EaseOutCubic,
            ),
            ..t.motion
        })
    };
    t
}

pub(crate) fn sections(
    model: &ShowcaseModel,
    ui: &mut Children<'_, '_>,
    key: Key,
    props: NodeProps,
    build: impl FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    if model.is_narrow() {
        ui.container(key, NodeKind::Column, props.height(Length::Content), build)
    } else {
        ui.row(key, props, build)
    }
}

fn nav_drawer_items(model: &ShowcaseModel) -> [(Key, TextRef, IconKind); 6] {
    let c = i18n::copy(model.locale);
    [
        (Key(952), TextRef::Static(c.tabs[0]), IconKind::Gauge),
        (Key(953), TextRef::Static(c.tabs[1]), IconKind::Waveform),
        (Key(954), TextRef::Static(c.tabs[2]), IconKind::Sliders),
        (Key(955), TextRef::Static(c.tabs[3]), IconKind::ChevronRight),
        (Key(956), TextRef::Static(c.tabs[4]), IconKind::Bell),
        (Key(957), TextRef::Static(c.tabs[5]), IconKind::Diagnostics),
    ]
}

fn build_utility_buttons(
    model: &ShowcaseModel,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let c = i18n::copy(model.locale);
    let narrow = model.viewport.width < 440;
    let h = model.util_height();

    ui.button(
        Key(6),
        model
            .styled_button(ButtonVariant::Surface, theme)
            .width(Length::Px(32))
            .height(Length::Px(h))
            .padding(EdgeInsets::ZERO)
            .icon(IconKind::Sliders),
    )?;
    ui.button(
        Key(7),
        model
            .styled_button(ButtonVariant::Secondary, theme)
            .width(if narrow {
                Length::Fill(1)
            } else {
                Length::Content
            })
            .height(Length::Px(h))
            .padding(EdgeInsets::symmetric(6, 0))
            .font(FontId::Small12)
            .text(TextRef::Static(if model.dark {
                c.dark_label
            } else {
                c.light_label
            })),
    )?;
    ui.button(
        Key(8),
        model
            .styled_button(ButtonVariant::Secondary, theme)
            .width(if narrow {
                Length::Fill(1)
            } else {
                Length::Content
            })
            .height(Length::Px(h))
            .padding(EdgeInsets::symmetric(6, 0))
            .font(FontId::Small12)
            .text(TextRef::Static(c.lang_label)),
    )?;
    let theme_lbl = if model.is_zh() && model.theme_style == DemoTheme::Liuli {
        i18n::THEME_ZH_NAMES[0]
    } else {
        model.theme_style.short_name()
    };
    ui.button(
        Key(9),
        model
            .styled_button(ButtonVariant::Primary, theme)
            .width(if narrow {
                Length::Fill(1)
            } else {
                Length::Content
            })
            .height(Length::Px(h))
            .padding(EdgeInsets::symmetric(8, 0))
            .font(FontId::Small12)
            .text(TextRef::Static(theme_lbl)),
    )?;
    if model.theme_style == DemoTheme::Fluent && model.rendered_modal() == ModalKind::None {
        ui.set_proximity_hover(Key(7), 72)?;
        ui.set_proximity_hover(Key(8), 72)?;
        ui.set_proximity_hover(Key(9), 72)?;
    }
    Ok(())
}

#[liuli::page_widget(name = Topbar)]
fn build_topbar(
    tabs: &TabController<'_, ShowcaseTab, ShowcaseView<'_, '_>>,
    model: &ShowcaseModel,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let base = tab_theme(theme, model.tab_height() as u16);
    let mut t = if theme.is_monochrome() {
        base
    } else {
        Theme {
            parts: if model.theme_style == DemoTheme::Ios {
                base.parts.merge(
                    Tab::parts()
                        .indicator(
                            PartStyle::new()
                                .layout(IndicatorLayout {
                                    shape: IndicatorShape::Fill,
                                    edge_offset: 2,
                                    ..IndicatorLayout::UNDERLINE
                                })
                                .solid(theme.surface_alt),
                        )
                        .content(
                            PartStyle::new()
                                .on(VisualState::CHECKED, PartStyle::new().solid(theme.accent)),
                        )
                        .indicator(PartStyle::new().inset(2).radius(7))
                        .track(PartStyle::new().thickness(0))
                        .indicator(PartStyle::new().motion(IndicatorMotion::Fade)),
                )
            } else {
                base.parts.merge(
                    Tab::parts().indicator(
                        PartStyle::new()
                            .layout(IndicatorLayout {
                                span: IndicatorSpan::Content,
                                thickness: 3,
                                edge_offset: 2,
                                ..IndicatorLayout::UNDERLINE
                            })
                            .radius(2)
                            .motion(IndicatorMotion::Slide),
                    ),
                )
            },
            ..base
        }
    };
    if model.viewport.width < 520 || model.viewport.height < 400 {
        t.typography.body = FontId::Small12;
    }

    if model.viewport.width < 440 {
        let tab_layout = if model.viewport.height < 360 {
            TabLayout::Scroll
        } else {
            TabLayout::Wrap { max_rows: 2 }
        };
        ui.column(
            Key(3),
            Props::new()
                .width(Length::Fill(1))
                .height(Length::Content)
                .gap(4),
            |bar| {
                // Keep Key(11) first in tree order (`startup_focus` regression invariant).
                tabs.header(bar, Key(10), tab_layout, t)?;
                bar.row(
                    Key(4),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .gap(4)
                        .align_cross(Align::Center),
                    |utils| build_utility_buttons(model, theme, utils),
                )
            },
        )
    } else {
        ui.row(
            Key(3),
            NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Px(if model.viewport.height < 400 {
                    30
                } else {
                    36
                }))
                .gap(6)
                .align_cross(Align::Center),
            |bar| {
                // Keep TabBar(Key(10)) first so Key(11) is initial focus target!
                tabs.header(bar, Key(10), TabLayout::Scroll, t)?;
                build_utility_buttons(model, theme, bar)
            },
        )?;
        #[cfg(feature = "enhanced")]
        if model.theme_style == DemoTheme::Ios && model.rendered_modal() == ModalKind::None {
            ui.decorate(
                Key(3),
                liuli_themes::ios::vibrant_bar_surface(model.variant()),
            )?;
        }
        Ok(())
    }
}

#[liuli::page_widget(name = StatusBar)]
fn build_status_bar(
    model: &ShowcaseModel,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let zh = model.is_zh();
    let mode = match (zh, model.dark) {
        (true, true) => "深色",
        (true, false) => "浅色",
        (false, true) => "Dark",
        (false, false) => "Light",
    };
    let theme_name = if zh && model.theme_style == DemoTheme::Liuli {
        i18n::THEME_ZH_NAMES[0]
    } else {
        model.theme_style.short_name()
    };
    let left_text = ui.text_fmt(format_args!(
        "{} · {} ({}) · {}x{}",
        if zh { "琉璃演示" } else { "Liuli UI" },
        theme_name,
        mode,
        model.viewport.width,
        model.viewport.height
    ))?;
    ui.row(
        Key(20),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Px(26))
            .padding(EdgeInsets::symmetric(10, 0))
            .justify(Justify::SpaceBetween)
            .align_cross(Align::Center)
            .bg(theme.surface)
            .border(theme.border, 1)
            .radius(theme.shape.radius_sm.min(6)),
        |row| {
            row.label(
                Key(21),
                Props::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .fg(theme.text)
                    .font(FontId::Small12)
                    .text(left_text),
            )
        },
    )
}

#[liuli::page_widget(name = ThemePickerModal)]
fn build_theme_picker_modal(
    model: &ShowcaseModel,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let zh = model.is_zh();
    let c = i18n::copy(model.locale);
    let card_w = (model.viewport.width * 7 / 10).clamp(216, 440);
    let cols = if model.viewport.width < 340 { 2 } else { 3 };
    ui.overlay(
        Key(900),
        model.modal_presence.policy(OverlayPolicy::LightDismiss),
        NodeProps {
            width: Length::Fill(1),
            height: Length::Fill(1),
            enabled: model.modal_presence.is_open(),
            overlay_color: theme.overlay,
            overlay_alpha: model
                .modal_presence
                .scrim_alpha(theme.interaction.modal_scrim_alpha),
            ..NodeProps::new()
        },
        |ov| {
            ov.column(
                Key(901),
                Props::new()
                    .width(Length::Px(card_w))
                    .height(Length::Content)
                    .padding(EdgeInsets::all(12))
                    .gap(8)
                    .align_cross(Align::Stretch)
                    .radius(theme.shape.radius_lg.max(8))
                    .smooth_corners(model.theme_style == DemoTheme::Ios)
                    .border(theme.border, theme.shape.border_width.max(1))
                    .bg(theme.colors.surface_floating),
                |col| {
                    col.grid(
                        Key(905),
                        cols,
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Content)
                            .gap(6),
                        |grid| {
                            for (i, &style) in DemoTheme::ALL.iter().enumerate() {
                                let active = model.theme_style == style;
                                let label = if zh {
                                    i18n::THEME_ZH_NAMES[i]
                                } else {
                                    i18n::THEME_EN_NAMES[i]
                                };
                                grid.button(
                                    Key(910 + i as u32),
                                    model
                                        .styled_button(
                                            if active {
                                                ButtonVariant::Primary
                                            } else {
                                                ButtonVariant::Secondary
                                            },
                                            theme,
                                        )
                                        .width(Length::Fill(1))
                                        .height(Length::Px(32))
                                        .padding(EdgeInsets::ZERO)
                                        .font(FontId::Small12)
                                        .text(TextRef::Static(label)),
                                )?;
                            }
                            Ok(())
                        },
                    )?;
                    col.grid(
                        Key(907),
                        2,
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Content)
                            .gap(6),
                        |grid| {
                            grid.button(
                                Key(925),
                                model
                                    .styled_button(ButtonVariant::Secondary, theme)
                                    .width(Length::Fill(1))
                                    .height(Length::Px(28))
                                    .padding(EdgeInsets::ZERO)
                                    .font(FontId::Small12)
                                    .text(TextRef::Static(if model.dark {
                                        c.light_label
                                    } else {
                                        c.dark_label
                                    })),
                            )?;
                            let speeds = if zh {
                                &i18n::MOTION_SPEED_ZH
                            } else {
                                &i18n::MOTION_SPEED_EN
                            };
                            let spd_lbl = grid.text_fmt(format_args!(
                                "{}{}",
                                if zh { "动效:" } else { "Speed:" },
                                speeds[model.motion_preset as usize]
                            ))?;
                            grid.button(
                                Key(920),
                                model
                                    .styled_button(ButtonVariant::Secondary, theme)
                                    .width(Length::Fill(1))
                                    .height(Length::Px(28))
                                    .padding(EdgeInsets::ZERO)
                                    .font(FontId::Small12)
                                    .text(spd_lbl),
                            )?;
                            let crv_lbl = grid.text_fmt(format_args!(
                                "{}{}",
                                if zh { "态:" } else { "Curve:" },
                                i18n::CURVE_NAMES[model.curve_preset as usize]
                            ))?;
                            grid.button(
                                Key(921),
                                model
                                    .styled_button(ButtonVariant::Secondary, theme)
                                    .width(Length::Fill(1))
                                    .height(Length::Px(28))
                                    .padding(EdgeInsets::ZERO)
                                    .font(FontId::Small12)
                                    .text(crv_lbl),
                            )?;
                            grid.button(
                                Key(926),
                                model
                                    .styled_button(ButtonVariant::Primary, theme)
                                    .width(Length::Fill(1))
                                    .height(Length::Px(28))
                                    .padding(EdgeInsets::ZERO)
                                    .font(FontId::Small12)
                                    .text(TextRef::Static(c.close_btn)),
                            )
                        },
                    )
                },
            )?;
            model.modal_presence.apply_dialog(ov, Key(901))
        },
    )
}

#[liuli::page_widget(name = BottomSheetModal)]
fn build_bottom_sheet_modal(
    model: &ShowcaseModel,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let c = i18n::copy(model.locale);
    model
        .bottom_sheet
        .view_responsive(ui, [Key(940), Key(941), Key(942)], theme, |panel| {
            panel.label(
                Key(943),
                Props::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .fg(theme.text)
                    .font(FontId::Body16)
                    .text_align(TextAlign::Center)
                    .text(TextRef::Static(c.sheet_title)),
            )?;
            panel.leaf(
                Key(944),
                NodeKind::Label,
                theme
                    .caption()
                    .text_align(TextAlign::Center)
                    .text(TextRef::Static(c.sheet_hint)),
            )?;
            panel.row(
                Key(945),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .gap(8),
                |r| {
                    for (i, &lbl) in c.sheet_detents.iter().enumerate() {
                        let active = model.bottom_sheet.spring.active_detent() == i;
                        r.button(
                            Key(946 + i as u32),
                            model
                                .styled_button(
                                    if active {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Secondary
                                    },
                                    theme,
                                )
                                .width(Length::Fill(1))
                                .height(Length::Px(32))
                                .padding(EdgeInsets::ZERO)
                                .font(FontId::Small12)
                                .text(TextRef::Static(lbl)),
                        )?;
                    }
                    Ok(())
                },
            )
        })
}

#[liuli::page_widget(name = NavDrawerModal)]
fn build_nav_drawer_modal(
    model: &ShowcaseModel,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let items = nav_drawer_items(model);
    let c = i18n::copy(model.locale);
    let vw = model.viewport.width.min(u32::from(u16::MAX)) as u16;
    let panel_w = u32::from(NavigationDrawer::responsive_width(vw, &theme));
    if !model.nav_drawer.open {
        ui.set_edge_pan(Key(1), EdgeMask::LEFT, 7)?;
    }
    model
        .nav_drawer
        .modal_view(ui, [Key(950), Key(951)], panel_w, theme, |drawer| {
            drawer.label(
                Key(959),
                Props::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .fg(theme.accent)
                    .font(FontId::Body16)
                    .text(TextRef::Static(c.drawer_title)),
            )?;
            for (i, &(k, label, icon)) in items.iter().enumerate() {
                let sel = i == model.tab.index() as usize;
                drawer.button(
                    k,
                    model
                        .styled_button(
                            if sel {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Surface
                            },
                            theme,
                        )
                        .height(Length::Px(32))
                        .padding(EdgeInsets::symmetric(8, 0))
                        .font(FontId::Small12)
                        .icon(icon)
                        .text_align(TextAlign::Start)
                        .text(label)
                        .checked(sel),
                )?;
            }
            drawer.button(
                Key(958),
                model
                    .styled_button(ButtonVariant::Outline, theme)
                    .height(Length::Px(30))
                    .padding(EdgeInsets::ZERO)
                    .font(FontId::Small12)
                    .text(TextRef::Static(c.close_btn)),
            )
        })
}

impl App for ShowcaseApp {
    type Model = ShowcaseModel;
    type ViewState = (u8, ());
    type Msg = ShowcaseMsg;

    const ADAPTIVE_LAYOUT: bool = true;
    const NESTED_SCROLL: bool = true;
    const OUTPUT_VIEW: Option<OutputView<ShowcaseModel, Self::ViewState>> =
        Some(OutputView::pages(TabFields::read, |model, outputs, out| {
            showcase_view(&ShowcaseView { model, outputs }).build(out)
        }));

    fn custom_view_sources(_model: &Self::Model, key: Key) -> u32 {
        // Knob and ticked slider use level. Checkbox and radio also use localized labels.
        match key.0 {
            102 | 110 | 115 | 710 | 712 | 775 | 776 | 780 | 8803 | 606 => 0,
            103 => ControlField::Locale.source().mask(),
            120 => overview::CURSOR.sources(),
            121 => overview::CHART_MODE.sources(),
            732 => graphics::IMAGE_OUTPUT.sources(),
            772 => EditorField::Spin.source().mask(),
            773 => EditorField::Ipv4.source().mask(),
            777 => EditorField::Weekdays.source().mask(),
            779 => EditorField::Range.source().mask(),
            331..=333 => ControlField::Locale.source().mask(),
            _ => u32::MAX,
        }
    }

    fn resolve_layout(model: &mut Self::Model, layout: &mut LayoutContext<'_>) -> bool {
        if let Some(root) = layout.current_rect(Key(1))
            && !root.is_empty()
            && root.size() != model.viewport
        {
            model.sync_viewport(root.size());
            return true;
        }
        #[cfg(feature = "enhanced")]
        if let Some(ref mut arc_field) = model.shaped {
            if let Some(field) = alloc::sync::Arc::get_mut(arc_field) {
                if field.sync_layout(layout, Key(745)).unwrap_or(false) {
                    return true;
                }
            } else if let Some(r) = layout.current_rect(Key(745))
                && !r.is_empty()
                && (i32::from(arc_field.style().width) != r.w as i32
                    || i32::from(arc_field.style().height) != r.h as i32)
            {
                model.refresh_script(model.theme());
                if let Some(ref mut fresh_arc) = model.shaped
                    && let Some(field) = alloc::sync::Arc::get_mut(fresh_arc)
                    && field.sync_layout(layout, Key(745)).unwrap_or(false)
                {
                    return true;
                }
            }
        }
        if core::mem::take(&mut model.pending_flex_flip) && !model.effective_reduced() {
            let dur = model.scale_ms(220);
            if let Some(parent) = layout.current_rect(Key(586)) {
                model.flex_pads.start_capture(parent, layout, dur);
                return true;
            }
        }
        if model.tab == ShowcaseTab::Views && model.view_sub == ViewSub::Menu {
            let val = model.level.clamp(0, 100) as u8;
            let theme = menu_theme(model.theme(), model.menu_inverse);
            liuli_menu_demo::with_menu::<{ u16::MAX }, 16, _>(
                model.is_zh(),
                val,
                model.menu_inverse,
                |m| model.menu.resolve_layout(&m, theme, layout),
            )
        } else {
            false
        }
    }

    fn layout_committed(model: &mut Self::Model) {
        model.menu.layout_committed();
    }

    fn local_back(model: &Self::Model, focus: Option<Key>) -> Option<Self::Msg> {
        if model.active_modal() != ModalKind::None {
            return None;
        }
        if model.tab == ShowcaseTab::Views && model.view_sub == ViewSub::Menu {
            let val = model.level.clamp(0, 100) as u8;
            return liuli_menu_demo::with_menu::<{ u16::MAX }, 16, _>(
                model.is_zh(),
                val,
                model.menu_inverse,
                |m| model.menu.local_back(&m, focus).map(ShowcaseMsg::Action),
            );
        }
        None
    }

    fn page_id(model: &Self::Model) -> u8 {
        model.tab.index()
    }

    fn transition(model: &Self::Model) -> Option<ActiveTransition> {
        model
            .dual_tab
            .active_transition(|t| PageToken::from_page_id(t.index()))
    }

    fn build_page(
        model: &Self::Model,
        page: PageToken,
        out: &mut ViewBuilder<'_>,
    ) -> Option<Result<(), BuildError>> {
        let tab = ShowcaseTab::from_index(page.as_page_id());
        let read = |s| TabFields::read(model, s);
        let outputs = OutputValues::in_page(&read, u8::MAX);
        Some(showcase_view_for_tab(&ShowcaseView { model, outputs }, tab).build(out))
    }

    fn page_restore(model: &Self::Model, page: u8) -> PageRestore {
        if ShowcaseTab::from_index(page) == ShowcaseTab::Views
            && model.view_sub == ViewSub::ListSnap
        {
            PageRestore {
                scroll_key: Some(Key(720)),
                scroll_y: model.vlist_offset,
                focus_key: Some(Key(2000 + model.vlist_selected)),
            }
        } else {
            PageRestore::default()
        }
    }

    fn animations(model: &mut Self::Model, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
        bind(Key(50), &mut model.transition);
        bind(Key(475), &mut model.preview);
        bind(Key(940), &mut model.bottom_sheet);
        bind(Key(950), &mut model.nav_drawer);
        bind(Key(530), &mut model.scroll_anim);
        bind(Key(260), &mut model.reveal_anim);
        bind(Key(101), &mut model.overview_anim);
        let sub_key = match model.tab {
            ShowcaseTab::Inputs => Key(705),
            _ => Key(405),
        };
        bind(sub_key, &mut model.sub_transition);
        bind(Key(720), &mut model.vlist_jump);
        bind(Key(586), &mut model.flex_pads);
        let modal_key = match model.rendered_modal() {
            ModalKind::Confirm => Key(931),
            _ => Key(901),
        };
        bind(modal_key, &mut model.modal_presence);
        bind(Key(751), &mut model.dropdown_presence);
        bind(Key(51), &mut model.toast_presence);
        if model.tab == ShowcaseTab::Views && model.view_sub == ViewSub::Menu {
            model.menu.bind_animation(liuli_menu_demo::MENU, bind);
        }
    }

    fn scroll_controller(model: &mut Self::Model, key: Key) -> Option<&mut ScrollPhysics> {
        (model.tab == ShowcaseTab::Views && model.view_sub == ViewSub::ListSnap && key == Key(450))
            .then_some(&mut model.strip_physics)
    }

    fn on_pre_scroll(
        model: &mut Self::Model,
        scroll_key: Key,
        delta: i32,
        _phase: ScrollPhase,
        now: InstantMs,
    ) -> (i32, Change) {
        if model.tab == ShowcaseTab::Views
            && model.view_sub == ViewSub::CoordScroll
            && scroll_key == Key(530)
        {
            let (used_pull, ch_pull) = model.scroll_anim.pull.on_pre_scroll(delta, now);
            let rem = delta - used_pull;
            let (used_hdr, ch_hdr) = if rem != 0 {
                model.collapsing.on_pre_scroll(rem, model.coord_scroll_y)
            } else {
                (0, Change::Unchanged)
            };
            let ch = if matches!(ch_pull, Change::View) || matches!(ch_hdr, Change::View) {
                Change::View
            } else {
                Change::Unchanged
            };
            (used_pull + used_hdr, ch)
        } else {
            (0, Change::Unchanged)
        }
    }

    fn on_scroll_update(model: &mut Self::Model, update: ScrollUpdate, _now: InstantMs) -> Change {
        if model.tab == ShowcaseTab::Views
            && model.view_sub == ViewSub::CoordScroll
            && update.key == Key(530)
        {
            model.coord_scroll_y = update.offset;
        }
        Change::Unchanged
    }

    fn on_overscroll(
        model: &mut Self::Model,
        scroll_key: Key,
        unconsumed_delta: i32,
        at_end: bool,
        phase: ScrollPhase,
        now: InstantMs,
    ) -> Change {
        if model.tab == ShowcaseTab::Views
            && model.view_sub == ViewSub::CoordScroll
            && scroll_key == Key(530)
        {
            let (triggered, ch_pull) =
                model
                    .scroll_anim
                    .pull
                    .on_overscroll(unconsumed_delta, at_end, phase, now);
            if triggered {
                model.refresh_until = Some(now.saturating_add(PULL_REFRESH_DONE_MS));
            }
            let ch_glow =
                model
                    .scroll_anim
                    .glow
                    .on_overscroll(unconsumed_delta, at_end, phase, now);
            if matches!(ch_pull, Change::View) || matches!(ch_glow, Change::View) {
                Change::View
            } else {
                Change::Unchanged
            }
        } else {
            Change::Unchanged
        }
    }

    fn accepts_text(model: &Self::Model, key: Key) -> bool {
        if model.tab != ShowcaseTab::Inputs {
            return false;
        }
        if (model.input_sub == InputSub::Keyboard && key == Key(740))
            || (model.input_sub == InputSub::Pickers && key == Key(240))
        {
            return true;
        }
        #[cfg(feature = "enhanced")]
        if model.input_sub == InputSub::Keyboard && key == Key(745) && model.shaped.is_some() {
            return true;
        }
        false
    }

    fn update_text(
        model: &mut Self::Model,
        key: Key,
        input: TextInput<'_>,
        now: InstantMs,
    ) -> Option<Change> {
        if model.tab != ShowcaseTab::Inputs {
            return None;
        }
        if model.input_sub == InputSub::Keyboard && key == Key(740) {
            model.bidi_focused = false;
            let changed = model.ime_ctrl.editor.apply(input);
            if changed {
                let _ = model.ime_ctrl.ime.clear_composing();
            }
            return Some(Self::update(model, ShowcaseMsg::ImeText(changed), now));
        }
        #[cfg(feature = "enhanced")]
        if model.input_sub == InputSub::Keyboard && key == Key(745) {
            model.bidi_focused = true;
            let t = model.theme();
            if let Some(ref mut arc_field) = model.shaped {
                if alloc::sync::Arc::get_mut(arc_field).is_none() {
                    let cur = alloc::string::String::from(arc_field.editor().text());
                    model.shaped = Some(ShowcaseModel::new_shaped(
                        t,
                        &cur,
                        &mut model.shaped_generation,
                    ));
                }
                if let Some(ref mut fresh) = model.shaped
                    && let Some(field) = alloc::sync::Arc::get_mut(fresh)
                {
                    let changed = field.apply(input).is_ok();
                    return Some(Self::update(model, ShowcaseMsg::ImeText(changed), now));
                }
            }
            return None;
        }
        if model.input_sub == InputSub::Pickers && key == Key(240) {
            let changed = model.editor.apply_text(input);
            return Some(Self::update(model, ShowcaseMsg::EditorText(changed), now));
        }
        None
    }

    fn on_action(model: &Self::Model, ev: UiAction) -> Option<Self::Msg> {
        let k = ev.key.0;
        let rendered = model.rendered_modal();
        if rendered == ModalKind::BottomSheet && (940..=949).contains(&k) {
            return Some(ShowcaseMsg::Action(ev));
        }
        if rendered == ModalKind::NavDrawer && (950..=959).contains(&k) {
            return Some(ShowcaseMsg::Action(ev));
        }
        let modal = model.active_modal();
        if modal != ModalKind::None {
            if modal == ModalKind::ThemePicker && (900..=926).contains(&k)
                || ev.kind == ActionKind::Dismiss
            {
                return Some(ShowcaseMsg::Action(ev));
            }
            if modal == ModalKind::Confirm
                && ((930..=933).contains(&k) || ev.kind == ActionKind::Dismiss)
            {
                return Some(ShowcaseMsg::Action(ev));
            }
            if modal == ModalKind::BottomSheet
                && ((940..=949).contains(&k) || ev.kind == ActionKind::Dismiss)
            {
                return Some(ShowcaseMsg::Action(ev));
            }
            if modal == ModalKind::NavDrawer
                && ((950..=959).contains(&k) || ev.kind == ActionKind::Dismiss)
            {
                return Some(ShowcaseMsg::Action(ev));
            }
            return None;
        }
        if model.tab == ShowcaseTab::Inputs
            && model.input_sub == InputSub::Pickers
            && model.dropdown.open
            && (ev.key == Key(751)
                || k == 750
                || (755..759).contains(&k)
                || ev.kind == ActionKind::Dismiss)
        {
            return Some(ShowcaseMsg::Action(ev));
        }
        Some(ShowcaseMsg::Action(ev))
    }

    fn on_scroll(model: &Self::Model, key: Key, offset: i32) -> Option<Self::Msg> {
        if model.tab == ShowcaseTab::Views && model.view_sub == ViewSub::ListSnap && key == Key(720)
        {
            return Some(ShowcaseMsg::ListOffset(offset));
        }
        if model.tab == ShowcaseTab::Views
            && model.view_sub == ViewSub::Menu
            && key.0 >= liuli_menu_demo::MENU.0
        {
            return Some(ShowcaseMsg::MenuOffset(key, offset));
        }
        None
    }

    fn on_pointer(model: &Self::Model, key: Key, event: PointerEvent) -> Option<Self::Msg> {
        let rendered = model.rendered_modal();
        if rendered == ModalKind::BottomSheet && matches!(key.0, 941 | 942) {
            return Some(ShowcaseMsg::Pointer(key, event));
        }
        if matches!(rendered, ModalKind::None | ModalKind::NavDrawer)
            && matches!(key.0, 1 | 950 | 951)
        {
            return Some(ShowcaseMsg::Pointer(key, event));
        }
        if model.active_modal() != ModalKind::None {
            return None;
        }
        let wants = match model.tab {
            ShowcaseTab::Overview => matches!(key.0, 103 | 120),
            ShowcaseTab::Controls => false,
            ShowcaseTab::Views => {
                model.view_sub == ViewSub::CoordScroll && matches!(key.0, 531 | 534)
            }
            ShowcaseTab::Inputs => match model.input_sub {
                InputSub::Keyboard => {
                    matches!(key.0, 740 | 741) || (cfg!(feature = "enhanced") && key.0 == 745)
                }
                InputSub::Pickers => matches!(key.0, 760 | 240),
                InputSub::Structured => {
                    matches!(key.0, 772 | 773 | 775 | 776 | 777 | 779)
                }
            },
            _ => false,
        };
        wants.then_some(ShowcaseMsg::Pointer(key, event))
    }

    fn accepts_transform(model: &Self::Model, key: Key) -> bool {
        model.tab == ShowcaseTab::Graphics && key == graphics::IMAGE
    }

    fn on_transform(_: &Self::Model, key: Key, gesture: TransformGesture) -> Option<Self::Msg> {
        (key == graphics::IMAGE).then_some(ShowcaseMsg::Transform(gesture))
    }

    fn update(model: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
        fn update_inner(model: &mut ShowcaseModel, msg: ShowcaseMsg, now: InstantMs) -> Change {
            match msg {
                ShowcaseMsg::ListOffset(y) => {
                    model.vlist_offset = y;
                    Change::View
                }
                ShowcaseMsg::MenuOffset(key, y) => {
                    let val = model.level.clamp(0, 100) as u8;
                    liuli_menu_demo::with_menu::<{ u16::MAX }, 16, _>(
                        model.is_zh(),
                        val,
                        model.menu_inverse,
                        |m| model.menu.on_scroll(&m, key, y),
                    )
                }
                ShowcaseMsg::EditorText(changed) | ShowcaseMsg::ImeText(changed) => {
                    if changed {
                        Change::View
                    } else {
                        Change::Unchanged
                    }
                }
                ShowcaseMsg::Transform(g) => {
                    let (angle, scale, pan) = match g.phase {
                        GesturePhase::Begin => {
                            model.gfx_origin = (model.gfx_angle, model.gfx_scale, model.gfx_pan);
                            return Change::Unchanged;
                        }
                        GesturePhase::Update => (
                            model.gfx_origin.0.wrapping_add(
                                (g.radians * (128.0 / core::f32::consts::PI)) as i16 as u8,
                            ),
                            (f32::from(model.gfx_origin.1) * g.scale).clamp(40.0, 125.0) as i16,
                            Point::new(
                                (model.gfx_origin.2.x + g.translation.x).clamp(-50, 50),
                                (model.gfx_origin.2.y + g.translation.y).clamp(-25, 25),
                            ),
                        ),
                        GesturePhase::Cancel => model.gfx_origin,
                        GesturePhase::End => return Change::Unchanged,
                    };
                    GraphicsField::Angle
                        .set(model, angle)
                        .merge(GraphicsField::Scale.set(model, scale))
                        .merge(GraphicsField::Pan.set(model, pan))
                }
                ShowcaseMsg::Pointer(key, ev) => match key.0 {
                    103 => {
                        if model.overview_rich_text.on_pointer(ev) == Some(1) {
                            OverviewField::ChartMode.set(model, (model.overview_chart_mode + 1) % 4)
                        } else {
                            Change::Unchanged
                        }
                    }
                    120 => {
                        model.overview_telemetry.cursor = ChartCursor {
                            sample_index: model.chart_cursor,
                        };
                        if model.overview_telemetry.on_pointer(ev) {
                            OverviewField::ChartCursor
                                .set(model, model.overview_telemetry.sample_index())
                        } else {
                            Change::Unchanged
                        }
                    }
                    740 => {
                        model.bidi_focused = false;
                        if model
                            .ime_ctrl
                            .on_textbox_pointer(ev, Some(&model.body_font))
                        {
                            Change::View
                        } else {
                            Change::Unchanged
                        }
                    }
                    741 => {
                        let rev = model.ime_ctrl.ime.revision();
                        #[cfg(feature = "enhanced")]
                        if model.bidi_focused && model.shaped.is_some() {
                            let t = model.theme();
                            let evt = liuli_widgets::soft_keyboard_on_pointer(
                                &mut model.ime_ctrl.ime,
                                &i18n::DICT,
                                ev,
                            );
                            let mut changed = false;
                            if let liuli_widgets::ImeEvent::Text(ti) = evt {
                                if let Some(ref mut arc_field) = model.shaped {
                                    if alloc::sync::Arc::get_mut(arc_field).is_none() {
                                        let cur =
                                            alloc::string::String::from(arc_field.editor().text());
                                        model.shaped = Some(ShowcaseModel::new_shaped(
                                            t,
                                            &cur,
                                            &mut model.shaped_generation,
                                        ));
                                    }
                                    if let Some(ref mut fresh) = model.shaped
                                        && let Some(field) = alloc::sync::Arc::get_mut(fresh)
                                        && field.apply(ti).is_ok()
                                    {
                                        changed = true;
                                    }
                                }
                            } else {
                                changed = !matches!(evt, liuli_widgets::ImeEvent::None);
                            }
                            changed |= rev != model.ime_ctrl.ime.revision();
                            return if changed {
                                Change::View
                            } else {
                                Change::Unchanged
                            };
                        }
                        let (ch, done) = model.ime_ctrl.on_keyboard_pointer(&i18n::DICT, ev);
                        if ch || done || rev != model.ime_ctrl.ime.revision() {
                            Change::View
                        } else {
                            Change::Unchanged
                        }
                    }
                    #[cfg(feature = "enhanced")]
                    745 if ev.phase == PointerPhase::Down => {
                        let mut changed = !model.bidi_focused;
                        model.bidi_focused = true;
                        let t = model.theme();
                        if let Some(ref mut arc_field) = model.shaped {
                            if alloc::sync::Arc::get_mut(arc_field).is_none() {
                                let cur = alloc::string::String::from(arc_field.editor().text());
                                model.shaped = Some(ShowcaseModel::new_shaped(
                                    t,
                                    &cur,
                                    &mut model.shaped_generation,
                                ));
                                changed = true;
                            }
                            if let Some(ref mut fresh) = model.shaped
                                && let Some(field) = alloc::sync::Arc::get_mut(fresh)
                            {
                                changed |= field.place_caret_from_pointer(ev, 0);
                            }
                        }
                        if changed {
                            Change::View
                        } else {
                            Change::Unchanged
                        }
                    }
                    531 | 534 => {
                        let idx = usize::from(key.0 == 534);
                        model.scroll_anim.swipes[idx].handle_pointer(ev, now).1
                    }
                    760 if model.roller.on_pointer(ev.size, ev) => Change::View,
                    240 if model.editor.on_pointer(ev.size, ev) => Change::View,
                    772 => EditorField::Spin.edit(model, |s| s.on_pointer(ev.size, ev)),
                    773 => EditorField::Ipv4.edit(model, |s| s.on_pointer(ev.size, ev)),
                    775 if model.date_picker.on_pointer(ev.size, ev) => Change::View,
                    776 if model.time_picker.on_pointer(ev.size, ev) => Change::View,
                    777 => EditorField::Weekdays.edit(model, |s| s.on_pointer(ev.size, ev)),
                    779 => EditorField::Range.edit(model, |s| s.on_pointer(ev.size, ev)),
                    941 | 942 => {
                        let ch = model.bottom_sheet.handle_pointer(ev, now);
                        if model.bottom_sheet.open {
                            model.modal = ModalKind::BottomSheet;
                            model.closing_modal = ModalKind::BottomSheet;
                        } else if model.modal == ModalKind::BottomSheet {
                            model.closing_modal = ModalKind::BottomSheet;
                            model.modal = ModalKind::None;
                        }
                        ch
                    }
                    1 | 950 | 951 => {
                        if key.0 == 1
                            && ev.phase == PointerPhase::Down
                            && !model.nav_drawer.is_visible()
                        {
                            model.cancel_other_modals(ModalKind::NavDrawer, now);
                            model.sync_presence_timings(now);
                            model.nav_drawer.selected = model.tab.index() as usize;
                            model.closing_modal = ModalKind::NavDrawer;
                        }
                        let ch = model.nav_drawer.handle_pointer(ev, now);
                        if model.nav_drawer.open {
                            model.modal = ModalKind::NavDrawer;
                            model.closing_modal = ModalKind::NavDrawer;
                        } else if model.modal == ModalKind::NavDrawer {
                            model.closing_modal = ModalKind::NavDrawer;
                            model.modal = ModalKind::None;
                        }
                        ch
                    }
                    _ => Change::Unchanged,
                },
                ShowcaseMsg::Action(ev) => {
                    // Closing or active BottomSheet / NavDrawer controls can recover mid-flight
                    if model.rendered_modal() == ModalKind::BottomSheet
                        && ((940..=949).contains(&ev.key.0)
                            || (model.active_modal() == ModalKind::BottomSheet
                                && ev.kind == ActionKind::Dismiss))
                    {
                        if let Change::View =
                            model
                                .bottom_sheet
                                .handle_action(Key(940), Key(942), ev, now)
                        {
                            if model.bottom_sheet.open {
                                model.modal = ModalKind::BottomSheet;
                                model.closing_modal = ModalKind::BottomSheet;
                            } else {
                                model.closing_modal = ModalKind::BottomSheet;
                                model.modal = ModalKind::None;
                            }
                            if model.effective_reduced() {
                                model.bottom_sheet.cancel(now);
                            }
                            return Change::View;
                        }
                        match ev.key.0 {
                            946 => {
                                model.close_bottom_sheet(now);
                                return Change::View;
                            }
                            947 | 948 => {
                                let idx = (ev.key.0 - 946) as usize;
                                model.open_bottom_sheet(idx, now);
                                return Change::View;
                            }
                            _ => return Change::Unchanged,
                        }
                    }
                    if model.rendered_modal() == ModalKind::NavDrawer
                        && ((950..=959).contains(&ev.key.0)
                            || (model.active_modal() == ModalKind::NavDrawer
                                && ev.kind == ActionKind::Dismiss))
                    {
                        let items = nav_drawer_items(model);
                        if ev.key.0 == 958 || ev.key.0 == 950 || ev.kind == ActionKind::Dismiss {
                            model.close_nav_drawer(now);
                            return Change::View;
                        }
                        if (952..=957).contains(&ev.key.0) {
                            let idx = (ev.key.0 - 952) as u8;
                            model.nav_drawer.selected = idx as usize;
                            model.close_nav_drawer(now);
                            model.select_tab(ShowcaseTab::from_index(idx), now);
                            return Change::View;
                        }
                        let ch = model.nav_drawer.handle_action(Key(950), &items, ev, now);
                        if matches!(ch, Change::View) {
                            if model.nav_drawer.open {
                                model.modal = ModalKind::NavDrawer;
                                model.closing_modal = ModalKind::NavDrawer;
                            } else {
                                model.closing_modal = ModalKind::NavDrawer;
                                model.modal = ModalKind::None;
                            }
                            if model.effective_reduced() {
                                model.nav_drawer.cancel(now);
                            }
                        }
                        return ch;
                    }

                    // Modal intercept first
                    match model.active_modal() {
                        ModalKind::ThemePicker => match ev.key.0 {
                            910..=915 => {
                                model.theme_style = DemoTheme::ALL[(ev.key.0 - 910) as usize];
                                model.start_reveal(now);
                                return Change::View;
                            }
                            920 => {
                                model.motion_preset = model.motion_preset.next();
                                model.apply_motion_settings(now);
                                return Change::View;
                            }
                            921 => {
                                model.curve_preset = model.curve_preset.next();
                                model.apply_motion_settings(now);
                                return Change::View;
                            }
                            925 => {
                                model.dark = !model.dark;
                                model.start_reveal(now);
                                return Change::View;
                            }
                            900 | 926 => {
                                model.close_modal(now);
                                return Change::View;
                            }
                            _ if ev.kind == ActionKind::Dismiss => {
                                model.close_modal(now);
                                return Change::View;
                            }
                            _ => return Change::Unchanged,
                        },
                        ModalKind::Confirm => match ev.key.0 {
                            932 => {
                                model.close_modal(now);
                                model.badge_count = 0;
                                model.show_toast(now);
                                return Change::View;
                            }
                            930 | 933 => {
                                model.close_modal(now);
                                return Change::View;
                            }
                            _ if ev.kind == ActionKind::Dismiss => {
                                model.close_modal(now);
                                return Change::View;
                            }
                            _ => return Change::Unchanged,
                        },
                        ModalKind::BottomSheet | ModalKind::NavDrawer | ModalKind::None => {}
                    }

                    // Top-level Tabs
                    if let Some(tab) = TabController::new(&page_declarations(model), model.tab)
                        .ok()
                        .and_then(|tabs| tabs.selection(ev))
                    {
                        return model.select_tab(tab, now);
                    }

                    // Shell Utilities
                    match ev.key.0 {
                        6 => {
                            model.open_nav_drawer(now);
                            return Change::View;
                        }
                        7 => {
                            model.dark = !model.dark;
                            model.start_reveal(now);
                            return Change::View;
                        }
                        8 => {
                            model.locale = LocaleId(u8::from(model.locale.0 == 0));
                            return Change::View;
                        }
                        9 => {
                            if ev.kind == ActionKind::LongPress {
                                model.theme_style = model.theme_style.next();
                                model.start_reveal(now);
                            } else {
                                model.open_modal(ModalKind::ThemePicker, now);
                            }
                            return Change::View;
                        }
                        _ => {}
                    }

                    // Tab-specific actions
                    match model.tab {
                        ShowcaseTab::Overview => match ev.key.0 {
                            105 => {
                                model.live_sample = !model.live_sample;
                                model.last_spinner_ms = now;
                                model.last_sample_ms = now;
                                Change::View
                            }
                            106 => {
                                model.push_sample(now);
                                Change::View
                            }
                            111 => {
                                model.load = (model.load - 8).clamp(5, 98);
                                model.chart_a[7] = model.load;
                                model.spark_history[11] = model.load;
                                let dur = model.scale_ms(200);
                                let curve = Curve::Builtin(model.curve_easing());
                                model
                                    .overview_anim
                                    .set_load_last(model.load, dur, curve, now);
                                model.sample_rev = model.sample_rev.wrapping_add(1).max(1);
                                Change::View
                            }
                            112 => {
                                model.load = (model.load + 8).clamp(5, 98);
                                model.chart_a[7] = model.load;
                                model.spark_history[11] = model.load;
                                let dur = model.scale_ms(200);
                                let curve = Curve::Builtin(model.curve_easing());
                                model
                                    .overview_anim
                                    .set_load_last(model.load, dur, curve, now);
                                model.sample_rev = model.sample_rev.wrapping_add(1).max(1);
                                Change::View
                            }
                            121 if ev.kind == ActionKind::Activate => OverviewField::ChartMode
                                .set(model, (model.overview_chart_mode + 1) % 4),
                            _ => Change::Unchanged,
                        },
                        ShowcaseTab::Themes => match ev.key.0 {
                            201..=206 => {
                                model.theme_style = DemoTheme::ALL[(ev.key.0 - 201) as usize];
                                model.start_reveal(now);
                                Change::View
                            }
                            210 => {
                                model.dark = !model.dark;
                                model.start_reveal(now);
                                Change::View
                            }
                            211 => {
                                if !model.effective_reduced() {
                                    model
                                        .reveal_anim
                                        .play(now, Timing::once(model.scale_ms(320)));
                                }
                                Change::View
                            }
                            212..=215 => {
                                model.theme_style = DemoTheme::Md3;
                                model.md3_seed_idx = (ev.key.0 - 212) as usize;
                                model.start_reveal(now);
                                Change::View
                            }
                            262 => {
                                let change = ThemeField::StageHits
                                    .set(model, model.theme_stage_hits.wrapping_add(1));
                                if model.is_mono_profile()
                                    || matches!(
                                        model.theme_style,
                                        DemoTheme::Liuli | DemoTheme::Md1
                                    )
                                {
                                    change
                                } else {
                                    Change::Unchanged
                                }
                            }
                            263 => {
                                let change =
                                    ThemeField::StageChecked.set(model, !model.theme_stage_checked);
                                if model.is_mono_profile() {
                                    // The Mono button switches its entire visual variant.
                                    Change::View
                                } else if matches!(
                                    model.theme_style,
                                    DemoTheme::Liuli | DemoTheme::Md1 | DemoTheme::Md3
                                ) {
                                    change
                                } else {
                                    Change::Unchanged
                                }
                            }
                            282..=285 => {
                                model.display_profile =
                                    DisplayProfile::ALL[(ev.key.0 - 282) as usize];
                                model.sync_viewport(model.viewport);
                                model.start_reveal(now);
                                Change::View
                            }
                            280 => {
                                model.open_bottom_sheet(1, now);
                                Change::View
                            }
                            _ => Change::Unchanged,
                        },
                        ShowcaseTab::Controls => match (ev.key.0, ev.kind) {
                            (304..=309, ActionKind::Activate) => {
                                let hits = model.button_hits.wrapping_add(1);
                                ButtonField::LastButton
                                    .set(model, Some((ev.key.0 - 304) as usize))
                                    .merge(ButtonField::Hits.set(model, hits))
                            }
                            (312, ActionKind::Activate) => {
                                model.icon_idx = (model.icon_idx + 1) % i18n::DEMO_ICONS.len();
                                Change::View
                            }
                            (316, ActionKind::Activate) => {
                                model.open_modal(ModalKind::Confirm, now);
                                Change::View
                            }
                            (710 | 712 | 713, ActionKind::SetValue(v)) => model.set_level(v),
                            (710 | 712 | 713, ActionKind::Adjust(d)) => {
                                model.set_level(model.level.saturating_add(d.saturating_mul(5)))
                            }
                            (326..=328, ActionKind::Activate) => {
                                model.choice_key = ev.key;
                                model.set_level(match ev.key.0 {
                                    326 => 50,
                                    327 => 20,
                                    _ => 85,
                                });
                                Change::View
                            }
                            (330 | 331, ActionKind::Activate | ActionKind::Toggle) => {
                                model.high_contrast = !model.high_contrast;
                                Change::View
                            }
                            (332 | 333, ActionKind::Activate) => {
                                ButtonField::Radio.set(model, u8::from(ev.key.0 == 333))
                            }
                            _ => Change::Unchanged,
                        },
                        ShowcaseTab::Views => {
                            if let Some(sub) =
                                TabController::new(&views::sub_pages(model), model.view_sub)
                                    .ok()
                                    .and_then(|t| t.selection(ev))
                                && sub != model.view_sub
                            {
                                model.view_sub = sub;
                                model.sub_transition.play_custom(
                                    subpage_rise_frame,
                                    now,
                                    Timing::once(model.scale_ms(160)),
                                );
                                return Change::View;
                            }
                            match model.view_sub {
                                ViewSub::ListSnap => match ev.key.0 {
                                    411 => {
                                        let dur = model.scale_ms(180);
                                        if model.vlist_selected < 250 {
                                            model.vlist_selected = 499;
                                            model.vlist_offset = 499 * 28;
                                            model.vlist_jump.play_custom(
                                                vlist_jump_down_frame,
                                                now,
                                                Timing::once(dur),
                                            );
                                        } else {
                                            model.vlist_selected = 0;
                                            model.vlist_offset = 0;
                                            model.vlist_jump.play_custom(
                                                vlist_jump_up_frame,
                                                now,
                                                Timing::once(dur),
                                            );
                                        }
                                        Change::View
                                    }
                                    448 => {
                                        model.strip_physics.scroll_by_stop(
                                            -1,
                                            now,
                                            !model.effective_reduced(),
                                        );
                                        Change::View
                                    }
                                    449 => {
                                        model.strip_physics.scroll_by_stop(
                                            1,
                                            now,
                                            !model.effective_reduced(),
                                        );
                                        Change::View
                                    }
                                    2000..=2999 => {
                                        model.vlist_selected = ev.key.0 - 2000;
                                        Change::View
                                    }
                                    _ => Change::Unchanged,
                                },
                                ViewSub::Menu => {
                                    let val = model.level.clamp(0, 100) as u8;
                                    let t = menu_theme(model.theme(), model.menu_inverse);
                                    let res = liuli_menu_demo::with_menu::<{ u16::MAX }, 16, _>(
                                        model.is_zh(),
                                        val,
                                        model.menu_inverse,
                                        |m| model.menu.on_action(&m, ev, t, now),
                                    );
                                    match res {
                                        MenuOutcome::Action(liuli_menu_demo::Setting::Level(v)) => {
                                            let changed = model.set_level(i16::from(v));
                                            if changed == Change::Unchanged
                                                || liuli_menu_demo::level_changes_only_header(
                                                    &model.menu.state,
                                                )
                                            {
                                                changed
                                            } else {
                                                Change::View
                                            }
                                        }
                                        MenuOutcome::Action(liuli_menu_demo::Setting::Invert(
                                            inv,
                                        )) => {
                                            if model.menu_inverse == inv {
                                                Change::Unchanged
                                            } else {
                                                model.menu_inverse = inv;
                                                Change::View
                                            }
                                        }
                                        MenuOutcome::Navigated => Change::View,
                                        _ => Change::Unchanged,
                                    }
                                }
                                ViewSub::CoordScroll => {
                                    if ev.key == Key(523) && ev.kind == ActionKind::Activate {
                                        model.collapsing.set_collapsed(false);
                                        model.scroll_anim.swipes[0].reset(now);
                                        model.scroll_anim.swipes[1].reset(now);
                                        return Change::View;
                                    }
                                    if matches!(ev.key.0, 531 | 534) {
                                        let idx = usize::from(ev.key.0 == 534);
                                        return model.scroll_anim.swipes[idx]
                                            .handle_action(ev.key, ev, now)
                                            .1;
                                    }
                                    Change::Unchanged
                                }
                                ViewSub::TableFlex => {
                                    if let Some(row) =
                                        views::TABLE.row_action(i18n::TABLE_ROWS_ZH.len(), ev)
                                    {
                                        return ViewsField::SelectedRow.set(model, Some(row));
                                    }
                                    if banner_action_triggered(592, ev) {
                                        model.set_wizard_step(model.wizard_step + 1);
                                        return Change::View;
                                    }
                                    if let Some(sk) = softkey_bar_action(596, 3, ev) {
                                        match sk {
                                            0 => model.set_wizard_step(model.wizard_step + 2),
                                            1 => model.set_wizard_step(model.wizard_step + 1),
                                            2 => model.hmi_stage = !model.hmi_stage,
                                            _ => {}
                                        }
                                        return Change::View;
                                    }
                                    match ev.key.0 {
                                        581..=584 => {
                                            let next =
                                                i18n::JUSTIFY_CHOICES[(ev.key.0 - 581) as usize].0;
                                            if next != model.justify {
                                                model.justify = next;
                                                model.pending_flex_flip =
                                                    !model.effective_reduced();
                                            }
                                            Change::View
                                        }
                                        590 => {
                                            model.hmi_stage = !model.hmi_stage;
                                            Change::View
                                        }
                                        591 if matches!(ev.kind, ActionKind::SetValue(_)) => {
                                            if let ActionKind::SetValue(v) = ev.kind {
                                                model.set_wizard_step(v.clamp(0, 2) as u8);
                                            }
                                            Change::View
                                        }
                                        591 => {
                                            model.set_wizard_step(model.wizard_step + 1);
                                            Change::View
                                        }
                                        578 => {
                                            model.tree_expanded = !model.tree_expanded;
                                            Change::View
                                        }
                                        _ => Change::Unchanged,
                                    }
                                }
                            }
                        }
                        ShowcaseTab::Inputs => {
                            if let Some(sub) =
                                TabController::new(&inputs::sub_pages(model), model.input_sub)
                                    .ok()
                                    .and_then(|t| t.selection(ev))
                                && sub != model.input_sub
                            {
                                model.dropdown.open = false;
                                model.dropdown_presence.cancel(now);
                                model.input_sub = sub;
                                model.sub_transition.play_custom(
                                    subpage_rise_frame,
                                    now,
                                    Timing::once(model.scale_ms(160)),
                                );
                                return Change::View;
                            }
                            match model.input_sub {
                                InputSub::Keyboard => match ev.key.0 {
                                    741 => {
                                        let rev = model.ime_ctrl.ime.revision();
                                        #[cfg(feature = "enhanced")]
                                        if model.bidi_focused && model.shaped.is_some() {
                                            let t = model.theme();
                                            let mut changed = false;
                                            match ev.kind {
                                                ActionKind::Nav(dir) => {
                                                    changed = liuli_widgets::soft_keyboard_on_nav(
                                                        &mut model.ime_ctrl.ime,
                                                        &i18n::DICT,
                                                        dir,
                                                    );
                                                }
                                                other => {
                                                    let evt =
                                                        liuli_widgets::soft_keyboard_on_action(
                                                            &mut model.ime_ctrl.ime,
                                                            &i18n::DICT,
                                                            other,
                                                        );
                                                    if let liuli_widgets::ImeEvent::Text(ti) = evt {
                                                        if let Some(ref mut arc_field) =
                                                            model.shaped
                                                        {
                                                            if alloc::sync::Arc::get_mut(arc_field)
                                                                .is_none()
                                                            {
                                                                let cur =
                                                                    alloc::string::String::from(
                                                                        arc_field.editor().text(),
                                                                    );
                                                                model.shaped = Some(
                                                                    ShowcaseModel::new_shaped(
                                                                        t,
                                                                        &cur,
                                                                        &mut model
                                                                            .shaped_generation,
                                                                    ),
                                                                );
                                                            }
                                                            if let Some(ref mut fresh) =
                                                                model.shaped
                                                                && let Some(field) =
                                                                    alloc::sync::Arc::get_mut(fresh)
                                                                && field.apply(ti).is_ok()
                                                            {
                                                                changed = true;
                                                            }
                                                        }
                                                    } else {
                                                        changed |= !matches!(
                                                            evt,
                                                            liuli_widgets::ImeEvent::None
                                                        );
                                                    }
                                                }
                                            }
                                            changed |= rev != model.ime_ctrl.ime.revision();
                                            return if changed {
                                                Change::View
                                            } else {
                                                Change::Unchanged
                                            };
                                        }
                                        let (ch, done) = match ev.kind {
                                            ActionKind::Nav(dir) => (
                                                model.ime_ctrl.on_keyboard_nav(&i18n::DICT, dir),
                                                false,
                                            ),
                                            other => model
                                                .ime_ctrl
                                                .on_keyboard_action(&i18n::DICT, other),
                                        };
                                        if ch || done || rev != model.ime_ctrl.ime.revision() {
                                            Change::View
                                        } else {
                                            Change::Unchanged
                                        }
                                    }
                                    742 => {
                                        let e = model.ime_ctrl.ime.toggle_zh_en();
                                        let _ = model.ime_ctrl.editor.apply_ime(e);
                                        Change::View
                                    }
                                    743 => {
                                        #[cfg(feature = "enhanced")]
                                        if model.bidi_focused && model.shaped.is_some() {
                                            let t = model.theme();
                                            model.shaped = Some(ShowcaseModel::new_shaped(
                                                t,
                                                "",
                                                &mut model.shaped_generation,
                                            ));
                                            let _ = model.ime_ctrl.ime.clear_composing();
                                            return Change::View;
                                        }
                                        model.ime_ctrl.editor.clear();
                                        let _ = model.ime_ctrl.cancel_preedit();
                                        Change::View
                                    }
                                    #[cfg(feature = "enhanced")]
                                    744 => {
                                        model.script = (model.script + 1) % 3;
                                        model.bidi_focused = true;
                                        let t = model.theme();
                                        model.refresh_script(t);
                                        Change::View
                                    }
                                    _ => Change::Unchanged,
                                },
                                InputSub::Pickers => {
                                    let (ch, _) = model.dropdown.on_action(
                                        ev,
                                        Key(750),
                                        Key(751),
                                        755,
                                        i18n::BAUD_OPTIONS.len(),
                                    );
                                    if matches!(ch, Change::View) {
                                        model.sync_presence_timings(now);
                                        model.dropdown_presence.set_open(model.dropdown.open, now);
                                        return Change::View;
                                    }
                                    match ev.key.0 {
                                        760 if model.roller.handle_action(ev.kind) => Change::View,
                                        240 if model.editor.on_action(ev) => Change::View,
                                        761 => {
                                            model.roller.step(-1);
                                            Change::View
                                        }
                                        762 => {
                                            model.roller.step(1);
                                            Change::View
                                        }
                                        241 => {
                                            let _ = model.editor.insert_str(" OK");
                                            Change::View
                                        }
                                        242 => {
                                            let _ = model.editor.insert_newline();
                                            let _ = model.editor.insert_str("Liuli");
                                            Change::View
                                        }
                                        246 => {
                                            model.editor =
                                                MultiLineState::from_text("琉璃 UI\n文本编辑");
                                            Change::View
                                        }
                                        _ => Change::Unchanged,
                                    }
                                }
                                InputSub::Structured => match ev.key.0 {
                                    772 => EditorField::Spin.edit(model, |s| s.on_action(ev)),
                                    773 => EditorField::Ipv4.edit(model, |s| s.on_action(ev)),
                                    775 if model.date_picker.on_action(ev) => Change::View,
                                    776 if model.time_picker.on_action(ev) => Change::View,
                                    777 => EditorField::Weekdays.edit(model, |s| s.on_action(ev)),
                                    779 => EditorField::Range.edit(model, |s| s.on_action(ev)),
                                    780 => {
                                        let delta = match ev.kind {
                                            ActionKind::SetValue(next) => {
                                                return EditorField::Kelvin
                                                    .set(model, next.clamp(2700, 6500));
                                            }
                                            ActionKind::Adjust(d) => d.saturating_mul(100),
                                            ActionKind::SwipeLeft => -200,
                                            ActionKind::SwipeRight => 200,
                                            _ => return Change::Unchanged,
                                        };
                                        let next =
                                            model.kelvin.saturating_add(delta).clamp(2700, 6500);
                                        EditorField::Kelvin.set(model, next)
                                    }
                                    _ => Change::Unchanged,
                                },
                            }
                        }
                        ShowcaseTab::Graphics => match ev.key.0 {
                            734 => {
                                GraphicsField::Angle.set(model, model.gfx_angle.wrapping_add(16))
                            }
                            735 => {
                                model.gfx_glass = !model.gfx_glass;
                                Change::View
                            }
                            601 => {
                                model.motion_preset =
                                    if model.motion_preset == MotionPreset::Standard {
                                        MotionPreset::Slow
                                    } else {
                                        MotionPreset::Standard
                                    };
                                model.apply_motion_settings(now);
                                Change::View
                            }
                            602 => {
                                model.motion_preset = MotionPreset::Snappy;
                                model.apply_motion_settings(now);
                                Change::View
                            }
                            603 => {
                                model.motion_preset = MotionPreset::Reduced;
                                model.apply_motion_settings(now);
                                Change::View
                            }
                            611 => {
                                model.curve_preset = model.curve_preset.next();
                                model.apply_motion_settings(now);
                                Change::View
                            }
                            615 => GraphicsField::PageMotion.set(
                                model,
                                (model.page_anim_idx + 1) % i18n::PAGE_TRANS_NAMES.len(),
                            ),
                            604 => {
                                model.local_slow = !model.local_slow;
                                Change::View
                            }
                            605 | 606 => GraphicsField::Indicator.set(model, !model.indicator_on),
                            471 | 472 | 473 => {
                                let len = TransitionKind::ALL.len();
                                if ev.key.0 == 471 {
                                    model.preset_index = (model.preset_index + len - 1) % len;
                                } else if ev.key.0 == 473 {
                                    model.preset_index = (model.preset_index + 1) % len;
                                }
                                model.preview.start(
                                    TransitionKind::ALL[model.preset_index],
                                    now,
                                    model.scale_ms(520),
                                );
                                Change::View
                            }
                            _ => Change::Unchanged,
                        },
                    }
                }
            }
        }
        let ch = update_inner(model, msg, now);
        model.sync_modal_state();
        ch
    }

    fn next_deadline(model: &Self::Model, now: InstantMs) -> Option<InstantMs> {
        let live_overview = model.live_sample
            && (model.tab == ShowcaseTab::Overview
                || model.dual_tab.is_visible(ShowcaseTab::Overview))
            && model.rendered_modal() == ModalKind::None;
        let sample_at =
            live_overview.then(|| model.last_sample_ms.saturating_add(SAMPLE_PERIOD_MS));
        let spinner_at = (live_overview && !model.effective_reduced())
            .then(|| model.last_spinner_ms.saturating_add(SPINNER_PERIOD_MS));
        let dual_at = match model.dual_tab.next_wakeup(now) {
            NextWakeup::Now => Some(now),
            NextWakeup::At(t) => Some(t),
            NextWakeup::OnEvent => None,
        };
        [
            dual_at,
            spinner_at,
            sample_at,
            model.toast_until,
            model.refresh_until,
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn on_timer(model: &mut Self::Model, now: InstantMs) -> Change {
        let mut dirty = false;
        let _ = model.dual_tab.tick(now);
        if let Some(until) = model.toast_until.filter(|&u| u <= now) {
            model.toast_until = None;
            model.sync_presence_timings(until);
            model.toast_presence.set_open(false, until);
            dirty = true;
        }
        if model.refresh_until.is_some_and(|until| until <= now) {
            model.refresh_until = None;
            model.scroll_anim.pull.finish_refresh(now);
            model.refresh_count = model.refresh_count.wrapping_add(1);
            dirty = true;
        }
        let live_overview = model.live_sample
            && (model.tab == ShowcaseTab::Overview
                || model.dual_tab.is_visible(ShowcaseTab::Overview))
            && model.rendered_modal() == ModalKind::None;
        if live_overview {
            let sample_due = now >= model.last_sample_ms.saturating_add(SAMPLE_PERIOD_MS);
            let spinner_due = !model.effective_reduced()
                && now >= model.last_spinner_ms.saturating_add(SPINNER_PERIOD_MS);
            if sample_due {
                model.push_sample(now);
                model.last_sample_ms = now;
                model.last_spinner_ms = now;
                dirty = true;
            } else if spinner_due && !dirty {
                model.now = now;
                return OverviewField::Spinner.set(model, now);
            } else if spinner_due {
                model.last_spinner_ms = now;
            }
        }
        model.sync_modal_state();
        if dirty {
            model.now = now;
            Change::View
        } else {
            Change::Unchanged
        }
    }

    fn paint_model(
        model: &Self::Model,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let theme = model.theme();
        match key.0 {
            103 | 120 | 121 => overview::paint(model, key, props, canvas),
            545 | 579 => views::paint(model, key, props, canvas),
            240 | 740 | 741 | 745 | 760 | 772 | 773 | 775 | 776 | 777 | 779 => {
                inputs::paint(model, key, props, canvas)
            }
            606 | 732 | 8803 => graphics::paint(model, key, props, canvas, theme),
            _ => Ok(()),
        }
    }
}

fn showcase_view(model: &ShowcaseView<'_, '_>) -> impl Scene {
    showcase_view_for_tab(model, model.tab)
}

fn showcase_view_for_tab(model: &ShowcaseView<'_, '_>, tab: ShowcaseTab) -> impl Scene {
    #[cfg(all(test, feature = "desktop"))]
    crate::output_tests::count_build();
    let theme = model.theme();
    let c = i18n::copy(model.locale);
    page! { scene(Key(1)) {
        apply: modal_edge_pan(model);
        bg: theme.background;
        monochrome: theme.is_monochrome();
        padding: EdgeInsets::all(model.pad());
        Column(Key(2)) {
            width: Fill; height: Fill; gap: 6;
            let pages = page_declarations(model);
            let tabs = TabController::new(&pages, tab)?;
            Topbar { tabs: &tabs; model: model; theme: theme; }
            Stack(Key(49)) {
                width: Fill; height: Fill;
                liuli_widgets::dsl::TabsPanel(Key(50)) {
                    tabs: &tabs; model: model; theme: theme; props: NodeProps::new().size(Length::Fill(1), Length::Fill(1)).gap(6);
                    apply: model.transition.frame().apply();
                }
            }
            if model.show_status_bar() { StatusBar { model: model; theme: theme; } }
        }
        if model.toast_until.is_some() || model.toast_presence.is_mounted() {
            Modal(Key(52)) {
                overlay_policy: OverlayPolicy::Modeless;
                width: Fill; height: Fill;
                stack_align: StackAlign::BottomCenter;
                padding: EdgeInsets::all(10);
                liuli_widgets::dsl::Toast(Key(51)) { text: TextRef::Static(c.toast_reset); theme: theme; apply: model.toast_presence.apply_toast(); }
            }
        }
        match model.rendered_modal() {
            ModalKind::None => {}
            ModalKind::ThemePicker => { ThemePickerModal { model: model; theme: theme; } }
            ModalKind::Confirm => {
                liuli_widgets::dsl::Dialog {
                    keys: DialogKeys::new([Key(930), Key(931), Key(932), Key(933)]);
                    confirm: c.confirm_yes;
                    cancel: c.confirm_no;
                    presence: &model.modal_presence;
                    theme: theme;
                }
            }
            ModalKind::BottomSheet => { BottomSheetModal { model: model; theme: theme; } }
            ModalKind::NavDrawer => { NavDrawerModal { model: model; theme: theme; } }
        }
    }}
}

fn modal_edge_pan(
    ui: &mut Children<'_, '_>,
    key: Key,
    model: &ShowcaseView<'_, '_>,
) -> Result<(), BuildError> {
    if model.rendered_modal() == ModalKind::None {
        ui.set_edge_pan(key, EdgeMask::LEFT, 7)?;
    }
    Ok(())
}
