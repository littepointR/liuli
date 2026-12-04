#![no_std]
#![forbid(unsafe_code)]

mod pages;

use liuli::prelude::*;
use liuli::text::misc_fixed::{BOLD_8X13, MEDIUM_6X10};
use liuli_themes::ThemeVariant;
use liuli_widgets::{
    BottomSheet, CalendarDate, CalendarState, CollapsingHeader, DatePickerState, DropdownState,
    DurationPickerState, FixedTextEditor, HexInputState, ImeController, InputMode, Ipv4InputState,
    MONO_BOUNCY_CURVE, Menu, MenuController, MenuItem, MenuOutcome, Motion, MultiLineState,
    NavigationDrawer, OverlayPresence, OverscrollGlow, PinInputState, PullToRefresh, QrCode, QrEcc,
    RangeSliderState, RollerState, SpinBoxState, SpringCursor, SwipeDismiss, Theme, TimeOfDay,
    TimePickerState, WaveformBuffer, WeekdayRepeat, WeekdayRepeatState,
};

pub const KEY_ROOT: Key = Key(1);
pub const KEY_SHELL: Key = Key(2);
pub const KEY_TAB_BAR: Key = Key(10);
pub const KEY_TAB_CTL: Key = Key(11);
pub const KEY_TAB_SEL: Key = Key(12);
pub const KEY_TAB_NUM: Key = Key(13);
pub const KEY_TAB_CLK: Key = Key(14);
pub const KEY_TAB_TXT: Key = Key(15);
pub const KEY_TAB_VIS: Key = Key(16);
pub const KEY_TAB_NAV: Key = Key(17);
pub const KEY_PAGE_BODY: Key = Key(20);
pub const KEY_PAGE_SCROLL: Key = Key(21);
pub const KEY_PAGE_COL: Key = Key(22);

// CTL page keys (100..=149)
pub const KEY_CTL_ROW1: Key = Key(100);
pub const KEY_CTL_PRI: Key = Key(101);
pub const KEY_CTL_OUT: Key = Key(102);
pub const KEY_CTL_INV: Key = Key(103);
pub const KEY_CTL_ROW2: Key = Key(104);
pub const KEY_CTL_TOGGLE: Key = Key(105);
pub const KEY_CTL_SLIDER: Key = Key(106);
pub const KEY_CTL_PROGRESS: Key = Key(107);
pub const KEY_CTL_CURSOR: Key = Key(108);
pub const KEY_CTL_BADGE_STACK: Key = Key(109);
pub const KEY_CTL_BADGE_BTN: Key = Key(110);
pub const KEY_CTL_BADGE_LBL: Key = Key(111);
pub const KEY_CTL_ROW3: Key = Key(112);
pub const KEY_CTL_TICKED: Key = Key(113);
pub const KEY_CTL_KNOB: Key = Key(114);
pub const KEY_CTL_ROW4: Key = Key(115);
pub const KEY_CTL_SPINNER: Key = Key(116);
pub const KEY_CTL_GAUGE: Key = Key(117);
pub const KEY_CTL_STATUS_LBL: Key = Key(118);
pub const KEY_CTL_CURSOR_STACK: Key = Key(119);
pub const KEY_CTL_CURSOR_ROW: Key = Key(120);
pub const CTL_CURSOR_SLOT_BASE: u32 = 121; // 121..=123

// SEL page keys (200..=249)
pub const KEY_SEL_STACK: Key = Key(200);
pub const KEY_SEL_SCROLL: Key = Key(201);
pub const KEY_SEL_GLOW: Key = Key(202);
pub const KEY_SEL_COL: Key = Key(203);
pub const KEY_SEL_PULL: Key = Key(204);
pub const KEY_SEL_PULL_LBL: Key = Key(205);
pub const KEY_SEL_COLLAPSE: Key = Key(206);
pub const KEY_SEL_COLLAPSE_LBL: Key = Key(207);
pub const KEY_SEL_CHECK: Key = Key(208);
pub const KEY_SEL_RADIO_ROW: Key = Key(209);
pub const KEY_SEL_RADIO_A: Key = Key(210);
pub const KEY_SEL_RADIO_B: Key = Key(211);
pub const KEY_SEL_DROPDOWN_WRAP: Key = Key(212);
pub const KEY_SEL_DROPDOWN_TRIG: Key = Key(213);
pub const KEY_SEL_DROPDOWN_LIST: Key = Key(214);
pub const SEL_DROPDOWN_ITEM_BASE: u32 = 215; // 215..=217
pub const KEY_SEL_ROLLER: Key = Key(220);
pub const KEY_SEL_SWIPE: Key = Key(221);
pub const KEY_SEL_SWIPE_BTN: Key = Key(222);
pub const KEY_SEL_SWIPE_RESET: Key = Key(223);

// NUM page keys (300..=349)
pub const KEY_NUM_HDR: Key = Key(300);
pub const KEY_NUM_MODE: Key = Key(301);
pub const KEY_NUM_SEG: Key = Key(302);
pub const KEY_NUM_SPIN: Key = Key(303);
pub const KEY_NUM_RANGE: Key = Key(304);
pub const KEY_NUM_KELVIN: Key = Key(305);
pub const KEY_NUM_PIN: Key = Key(306);
pub const KEY_NUM_IPV4: Key = Key(307);
pub const KEY_NUM_HEX: Key = Key(308);

// CLK page keys (400..=449)
pub const KEY_CLK_HDR: Key = Key(400);
pub const KEY_CLK_MODE: Key = Key(401);
pub const KEY_CLK_SEG: Key = Key(402);
pub const KEY_CLK_DATE: Key = Key(403);
pub const KEY_CLK_TIME: Key = Key(404);
pub const KEY_CLK_DUR: Key = Key(405);
pub const KEY_CLK_REPEAT: Key = Key(406);
pub const KEY_CLK_CAL: Key = Key(407);

// TXT page keys (500..=549)
pub const KEY_TXT_ROW: Key = Key(500);
pub const KEY_TXT_BOX: Key = Key(501);
pub const KEY_TXT_KBD_BTN: Key = Key(502);
pub const KEY_TXT_KBD: Key = Key(503);
pub const KEY_TXT_MULTI: Key = Key(504);
pub const KEY_TXT_RICH: Key = Key(505);

// VIS page keys (600..=649)
pub const KEY_VIS_HDR: Key = Key(600);
pub const KEY_VIS_MODE: Key = Key(601);
pub const KEY_VIS_PULSE: Key = Key(602);
pub const KEY_VIS_SPARK: Key = Key(603);
pub const KEY_VIS_WAVE: Key = Key(604);
pub const KEY_VIS_VU: Key = Key(605);
pub const KEY_VIS_AREA: Key = Key(606);
pub const KEY_VIS_MULTI: Key = Key(607);
pub const KEY_VIS_TELEM: Key = Key(608);
pub const KEY_VIS_BAR: Key = Key(609);
pub const KEY_VIS_STACK_BAR: Key = Key(610);
pub const KEY_VIS_HBAR: Key = Key(611);
pub const KEY_VIS_GRID: Key = Key(612);
pub const KEY_VIS_DONUT: Key = Key(613);
pub const KEY_VIS_SEG_GAUGE: Key = Key(614);
pub const VIS_TABLE_BASE: u32 = 2000; // 2000..=2200
pub const KEY_VIS_QR: Key = Key(640);
pub const KEY_VIS_QR_LBL: Key = Key(641);

// NAV / HMI / Overlay page keys (700..=799)
pub const KEY_NAV_DRAWER_WRAP: Key = Key(700);
pub const KEY_NAV_DRAWER_OV: Key = Key(701);
pub const KEY_NAV_DRAWER_PANEL: Key = Key(702);
pub const KEY_NAV_DRAWER_BODY: Key = Key(703);
pub const DRAWER_ITEM_BASE: u32 = 704; // 704..=706
pub const KEY_NAV_HDR: Key = Key(710);
pub const KEY_NAV_MODE: Key = Key(711);
pub const KEY_NAV_OPEN_SHEET: Key = Key(712);
pub const KEY_NAV_OPEN_DRAWER: Key = Key(713);
pub const KEY_NAV_OPEN_TOAST: Key = Key(714);
pub const KEY_NAV_MENU: Key = Key(1000);
pub const KEY_NAV_SHEET_OV: Key = Key(730);
pub const KEY_NAV_SHEET_PANEL: Key = Key(731);
pub const KEY_NAV_SHEET_HANDLE: Key = Key(732);
pub const KEY_NAV_SHEET_CLOSE: Key = Key(733);
pub const KEY_NAV_SHEET_VAL: Key = Key(734);
pub const KEY_NAV_TOAST_OV: Key = Key(735);
pub const KEY_NAV_TOAST_BTN: Key = Key(736);
pub const KEY_NAV_ACCORDION: Key = Key(800);
pub const KEY_NAV_ACCORDION_LBL: Key = Key(810);
pub const KEY_NAV_TREE: Key = Key(820);
pub const KEY_NAV_WIZARD: Key = Key(830);
pub const BANNER_BASE: u32 = 840; // 840..=844
pub const FORM_BASE: u32 = 850; // 850..=857
pub const KEY_NAV_FORM_TOGGLE: Key = Key(860);
pub const EMPTY_BASE: u32 = 870; // 870..=875
pub const SOFTKEY_BASE: u32 = 880; // 880..=885

pub const TABS: &[(Key, TextRef)] = &[
    (KEY_TAB_CTL, TextRef::Static("CTL")),
    (KEY_TAB_SEL, TextRef::Static("SEL")),
    (KEY_TAB_NUM, TextRef::Static("NUM")),
    (KEY_TAB_CLK, TextRef::Static("CLK")),
    (KEY_TAB_TXT, TextRef::Static("TXT")),
    (KEY_TAB_VIS, TextRef::Static("VIS")),
    (KEY_TAB_NAV, TextRef::Static("NAV")),
];

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum MonoPage {
    #[default]
    Ctl = 0,
    Sel = 1,
    Num = 2,
    Clk = 3,
    Txt = 4,
    Vis = 5,
    Nav = 6,
}

impl MonoPage {
    pub const ALL: [Self; 7] = [
        Self::Ctl,
        Self::Sel,
        Self::Num,
        Self::Clk,
        Self::Txt,
        Self::Vis,
        Self::Nav,
    ];

    pub const fn from_key(key: Key) -> Option<Self> {
        match key {
            KEY_TAB_CTL => Some(Self::Ctl),
            KEY_TAB_SEL => Some(Self::Sel),
            KEY_TAB_NUM => Some(Self::Num),
            KEY_TAB_CLK => Some(Self::Clk),
            KEY_TAB_TXT => Some(Self::Txt),
            KEY_TAB_VIS => Some(Self::Vis),
            KEY_TAB_NAV => Some(Self::Nav),
            _ => None,
        }
    }

    pub const fn tab_key(self) -> Key {
        match self {
            Self::Ctl => KEY_TAB_CTL,
            Self::Sel => KEY_TAB_SEL,
            Self::Num => KEY_TAB_NUM,
            Self::Clk => KEY_TAB_CLK,
            Self::Txt => KEY_TAB_TXT,
            Self::Vis => KEY_TAB_VIS,
            Self::Nav => KEY_TAB_NAV,
        }
    }

    pub const fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum NavAction {
    Reset,
    ToggleInvert,
    SetLevel(i16),
    OpenSheet,
    OpenDrawer,
    OpenToast,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
struct PageSlide {
    from_px: i16,
    offset_px: i16,
    playback: Playback,
}

impl PageSlide {
    const fn idle() -> Self {
        Self {
            from_px: 0,
            offset_px: 0,
            playback: Playback::IDLE,
        }
    }

    fn trigger(&mut self, dir: i8, width: u16, now: InstantMs) {
        let _ = self.advance(now);
        let span = i32::from(width.max(64));
        let next_start =
            (i32::from(self.offset_px) + i32::from(dir) * span).clamp(-span, span) as i16;
        self.from_px = next_start;
        self.offset_px = next_start;
        self.playback.play(now, Timing::once(190));
    }
}

impl Animation for PageSlide {
    fn advance(&mut self, now: InstantMs) -> bool {
        let prev = self.offset_px;
        let _ = self.playback.advance(now);
        let p = i32::from(MONO_BOUNCY_CURVE.sample(self.playback.progress()));
        self.offset_px = ((i32::from(self.from_px) * (1000 - p)) / 1000) as i16;
        if self.playback.finished_at(now) {
            self.offset_px = 0;
            self.playback = Playback::IDLE;
        }
        self.offset_px != prev
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.playback.next_wakeup(now)
    }

    fn cancel(&mut self, _now: InstantMs) {
        self.playback = Playback::IDLE;
        self.offset_px = 0;
        self.from_px = 0;
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
struct SpinClock {
    resting_ms: u32,
    phase_ms: u32,
    playback: Playback,
}

impl SpinClock {
    const fn idle() -> Self {
        Self {
            resting_ms: 0,
            phase_ms: 0,
            playback: Playback::IDLE,
        }
    }

    const fn phase_ms(&self) -> InstantMs {
        InstantMs(self.phase_ms as u64)
    }

    fn pulse(&mut self, now: InstantMs) {
        self.resting_ms = (self.resting_ms + 150) % 1200;
        self.phase_ms = self.resting_ms;
        self.playback.play(now, Timing::once(480));
    }
}

impl Animation for SpinClock {
    fn advance(&mut self, now: InstantMs) -> bool {
        if !self.playback.running() {
            return false;
        }
        let prev = self.phase_ms;
        let _ = self.playback.advance(now);
        if self.playback.finished_at(now) {
            self.playback = Playback::IDLE;
            self.phase_ms = self.resting_ms;
        } else {
            self.phase_ms = self.resting_ms + u32::from(self.playback.progress()) * 480 / 1000;
        }
        self.phase_ms != prev
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.playback.next_wakeup(now)
    }

    fn cancel(&mut self, _now: InstantMs) {
        self.playback = Playback::IDLE;
        self.phase_ms = self.resting_ms;
    }
}

/// Compile-time validated font bundle (`6x10` body + `8x13B` title).
pub const MONO_FONTS: FontSet<'static> =
    FontSet::new(MEDIUM_6X10, MEDIUM_6X10).with_title(BOLD_8X13);

/// Compile-time pre-encoded device identity QR code.
pub const U545_QR: QrCode = match QrCode::encode_bytes(b"LIULI-U545", QrEcc::Medium) {
    Some(qr) => qr,
    None => panic!("valid U545 QR"),
};

#[cfg(feature = "pinyin")]
pub(crate) static ACTIVE_IME_DICT: liuli_widgets::StaticPinyinDict =
    liuli_widgets::DEFAULT_PINYIN_DICT;
#[cfg(not(feature = "pinyin"))]
pub(crate) static ACTIVE_IME_DICT: liuli_widgets::AsciiImeDict = liuli_widgets::AsciiImeDict;

pub const fn mono_fonts() -> Result<FontSet<'static>, liuli::text::FontError> {
    Ok(MONO_FONTS)
}

pub struct MonoDemoModel {
    pub viewport: Size,
    pub variant: ThemeVariant,
    pub page: MonoPage,
    page_slide: PageSlide,
    pending_focus: Option<Key>,

    // CTL state
    pub taps: u16,
    pub toggle_on: bool,
    pub slider_val: i16,
    pub ticked_val: i16,
    pub knob_val: i16,
    pub progress_val: i16,
    pub badge_hits: u16,
    pub cursor: SpringCursor,
    pub cursor_idx: usize,
    cursor_slots: [(i16, u16); 3],
    cursor_resolved: bool,
    spin_clock: SpinClock,

    // SEL state
    pub checked: bool,
    pub radio_idx: usize,
    pub dropdown: DropdownState,
    pub roller: RollerState<'static>,
    pub swipe: SwipeDismiss,
    pub header: CollapsingHeader,
    pub pull: PullToRefresh,
    pub glow: OverscrollGlow,
    pub sel_scroll_y: i32,
    pub refreshes: u16,

    // NUM state (`0` = Spin/Range/Kelvin, `1` = PIN/IPv4/Hex)
    pub num_sub: u8,
    pub spin: SpinBoxState,
    pub range: RangeSliderState,
    pub kelvin: i16,
    pub pin: PinInputState<4>,
    pub ipv4: Ipv4InputState,
    pub hex: HexInputState,

    // CLK state (`0` = Date/Time/Dur/Repeat, `1` = Month Calendar)
    pub clk_sub: u8,
    pub date: DatePickerState,
    pub time: TimePickerState,
    pub dur: DurationPickerState,
    pub repeat: WeekdayRepeatState,
    pub cal: CalendarState,

    // TXT state
    pub ime_ctrl: ImeController<32>,
    pub kbd_open: bool,
    pub multi: MultiLineState<64>,

    // VIS state (`0..=5`)
    pub vis_mode: u8,
    pub wave: WaveformBuffer<16>,
    pub vis_tick: u16,
    pub table_sel: Option<u16>,

    // NAV state (`0` = Hierarchical Menu, `1` = Overlays & HMI)
    pub nav_sub: u8,
    pub menu: MenuController<3>,
    pub sheet: BottomSheet<3>,
    pub drawer: NavigationDrawer,
    pub toast: OverlayPresence,
    pub form_opt: bool,
    pub accordion_open: bool,
    pub tree_expanded: bool,
    pub wizard_step: u8,
    pub softkey_sel: usize,
}

impl MonoDemoModel {
    pub fn for_size(viewport: Size) -> Self {
        let mut wave = WaveformBuffer::<16>::new();
        for s in [-60i16, -20, 45, 78, 30, -35, -80, -10, 55, 90, 40, -25] {
            wave.push(s);
        }
        let mut multi = MultiLineState::<64>::new();
        multi.insert_str("SSD1306\n1bpp UI");
        let is_micro = liuli_widgets::ViewportClass::from_size(viewport).is_micro();
        let theme = liuli_themes::mono::theme_ref(true, !is_micro);
        let vw = viewport.width.min(u32::from(u16::MAX)) as u16;
        let est_col_w = (vw / 3).max(20);
        let fallback_slot_w = est_col_w.saturating_sub(4).max(14);
        let fallback_slots = [
            (2, fallback_slot_w),
            ((2 + est_col_w) as i16, fallback_slot_w),
            ((2 + est_col_w * 2) as i16, fallback_slot_w),
        ];
        let mut model = Self {
            viewport,
            variant: ThemeVariant::Dark,
            page: MonoPage::Ctl,
            page_slide: PageSlide::idle(),
            pending_focus: None,

            taps: 0,
            toggle_on: true,
            slider_val: 45,
            ticked_val: 60,
            knob_val: 50,
            progress_val: 35,
            badge_hits: 1,
            cursor: SpringCursor::new(fallback_slots[0].0, fallback_slots[0].1),
            cursor_idx: 0,
            cursor_slots: fallback_slots,
            cursor_resolved: false,
            spin_clock: SpinClock::idle(),

            checked: true,
            radio_idx: 0,
            dropdown: DropdownState::new(0),
            roller: RollerState::new(pages::ROLLER_MODES, 1, true),
            swipe: SwipeDismiss::new(28, 120),
            header: if is_micro {
                CollapsingHeader::new(14, 22).with_immediate_expand(true)
            } else {
                CollapsingHeader::new(20, 36).with_immediate_expand(true)
            },
            pull: PullToRefresh::for_theme(theme),
            glow: OverscrollGlow::new(),
            sel_scroll_y: 0,
            refreshes: 0,

            num_sub: 0,
            spin: SpinBoxState::new(125, 0, 500, 5)
                .with_decimals(1)
                .with_digit_cursor(0)
                .with_suffix(" C"),
            range: RangeSliderState::new(20, 75, 0, 100, 5),
            kelvin: 4200,
            pin: PinInputState::new(false),
            ipv4: Ipv4InputState::new([192, 168, 1, 10]),
            hex: HexInputState::new(0x1A2F, 4),

            clk_sub: 0,
            date: DatePickerState::new(CalendarDate::new(2026, 11, 30)),
            time: TimePickerState::new(TimeOfDay::new(14, 30, 0), false, false),
            dur: DurationPickerState::new(900, 36000),
            repeat: WeekdayRepeatState::new(WeekdayRepeat::WEEKDAYS),
            cal: CalendarState::new(CalendarDate::new(2026, 11, 30))
                .with_today(Some(CalendarDate::new(2026, 11, 30))),

            ime_ctrl: ImeController::with_editor(
                InputMode::EnLower,
                FixedTextEditor::from_text("U545"),
            ),
            kbd_open: false,
            multi,

            vis_mode: 0,
            wave,
            vis_tick: 0,
            table_sel: Some(0),

            nav_sub: 0,
            menu: MenuController::new(),
            sheet: BottomSheet::new([0, 42, 56], OverlayPolicy::LightDismiss)
                .with_relative_detents([0, 56, 78], 42, 180),
            drawer: NavigationDrawer::new(NavigationDrawer::responsive_width(vw, theme), 240),
            toast: OverlayPresence::IDLE,
            form_opt: true,
            accordion_open: true,
            tree_expanded: true,
            wizard_step: 1,
            softkey_sel: 1,
        };
        let motion = Motion::MONO;
        model.sync_viewport(viewport);
        model.cursor.apply_motion(motion, InstantMs(0));
        model.swipe.apply_motion(motion, InstantMs(0));
        model.pull.apply_motion(motion, InstantMs(0));
        model.glow.apply_motion(motion, InstantMs(0));
        model.sheet.apply_motion(motion, InstantMs(0));
        model.drawer.apply_motion(motion, InstantMs(0));
        model.toast.apply_motion(motion, InstantMs(0));
        model
    }

    #[inline]
    pub fn cursor_slot(&self, idx: usize) -> (i16, u16) {
        self.cursor_slots[idx.min(2)]
    }

    pub fn sync_viewport(&mut self, viewport: Size) {
        self.viewport = viewport;
        let vh = viewport.height.min(u32::from(u16::MAX)) as u16;
        let vw = viewport.width.min(u32::from(u16::MAX)) as u16;
        let theme = self.active_theme();
        self.sheet.sync_viewport(vh, InstantMs(0));
        self.drawer
            .set_drawer_width(NavigationDrawer::responsive_width(vw, theme));
        if self.pull.pull_px() == 0 && !self.pull.is_refreshing() {
            let mut pull = PullToRefresh::for_theme(theme);
            pull.apply_motion(Motion::MONO, InstantMs(0));
            self.pull = pull;
        }
    }

    #[inline]
    pub const fn spinner_phase_ms(&self) -> InstantMs {
        self.spin_clock.phase_ms()
    }

    #[inline]
    pub fn active_theme(&self) -> &'static Theme {
        let compact = !liuli_widgets::ViewportClass::from_size(self.viewport).is_micro();
        liuli_themes::mono::theme_ref(self.variant.is_dark(), compact)
    }

    pub fn switch_page(&mut self, target: MonoPage, now: InstantMs) -> bool {
        if self.page == target {
            return false;
        }
        let dir = if (target as u8) > (self.page as u8) {
            1
        } else {
            -1
        };
        self.page = target;
        self.page_slide
            .trigger(dir, self.viewport.width as u16, now);
        true
    }
}

pub(crate) fn with_nav_menu<R>(
    progress_val: i16,
    variant: ThemeVariant,
    f: impl FnOnce(Menu<'_, NavAction, 4>) -> R,
) -> R {
    let mut level_presets = [
        MenuItem::action(10, "25%", NavAction::SetLevel(25)),
        MenuItem::action(11, "50%", NavAction::SetLevel(50)),
        MenuItem::action(12, "75%", NavAction::SetLevel(75)),
        MenuItem::action(13, "100%", NavAction::SetLevel(100)),
    ];
    for (idx, item) in level_presets.iter_mut().enumerate() {
        item.checked = progress_val == ((idx + 1) * 25) as i16;
    }
    let disp_items = [
        MenuItem {
            checked: variant == ThemeVariant::Dark,
            ..MenuItem::action(20, "Dark OLED", NavAction::ToggleInvert)
        },
        MenuItem {
            checked: variant == ThemeVariant::Light,
            ..MenuItem::action(21, "Light Ink", NavAction::ToggleInvert)
        },
    ];
    let ov_items = [
        MenuItem::action(30, "Sheet", NavAction::OpenSheet),
        MenuItem::action(31, "Drawer", NavAction::OpenDrawer),
        MenuItem::action(32, "Toast", NavAction::OpenToast),
    ];
    let root_items = [
        MenuItem::branch(1, "Level", &level_presets),
        MenuItem::branch(2, "Display", &disp_items),
        MenuItem::branch(3, "Overlays", &ov_items),
        MenuItem::action(4, "Reset", NavAction::Reset),
    ];
    f(Menu::new(KEY_NAV_MENU, &root_items, "<"))
}

#[derive(Copy, Clone, Debug)]
pub enum MonoMsg {
    Action(UiAction),
    Pointer(Key, PointerEvent),
    FocusTab,
    CycleTab,
    CloseSubOverlay,
}

pub struct MonoDemoApp;

output_sources! {
    struct Inputs for MonoDemoModel {
        Progress: i16 => progress_val,
        Spinner: [SpinClock] => spin_clock,
    }
}

output_pages! {
    struct PageInputs for MonoDemoModel {
        @shared Inputs;
        @reserve 1;
        match |m| m.page {
            MonoPage::Ctl => ControlInputs {
                Slider: i16 => slider_val,
                Ticked: i16 => ticked_val,
                Knob: i16 => knob_val,
                Taps: u16 => taps,
                Badge: u16 => badge_hits,
                Toggle: bool => toggle_on,
                Cursor: usize => cursor_idx,
            },
            MonoPage::Sel => SelectionInputs {
                Checked: bool => checked,
                Radio: usize => radio_idx,
            },
            MonoPage::Num => NumberInputs {
                Kelvin: i16 => kelvin,
                Spin: [SpinBoxState] => spin,
                Range: [RangeSliderState] => range,
                Pin: [PinInputState<4>] => pin,
                Ip: [Ipv4InputState] => ipv4,
                Hex: [HexInputState] => hex,
            },
            MonoPage::Clk => ClockInputs {
                Date: [DatePickerState] => date,
                Time: [TimePickerState] => time,
                Duration: [DurationPickerState] => dur,
                Repeat: [WeekdayRepeatState] => repeat,
                Calendar: [CalendarState] => cal,
            },
            MonoPage::Txt => TextInputs {
                Multi: [MultiLineState<64>] => multi,
                Ime: [ImeController<32>] => ime_ctrl,
            },
            MonoPage::Vis => VisInputs {
                Wave: [WaveformBuffer<16>] => wave,
                SelectedRow: Option<u16> => table_sel,
            },
            MonoPage::Nav => NavInputs {
                Form: bool => form_opt,
                Step: u8 => wizard_step,
                Tree: bool => tree_expanded,
                Softkey: usize => softkey_sel,
            },
        }
    }
}

const ACTIVE_THEME: Source<Theme> = Source::new(Inputs::END);
fn read_output(model: &MonoDemoModel, source: Source) -> Option<SourceValue<'_>> {
    if source.index() == ACTIVE_THEME.index() {
        Some(SourceValue::borrowed(model.active_theme()))
    } else {
        PageInputs::read(model, source)
    }
}

/// The same control edit can change paint alone or require new input/animation configuration.
fn edit_control<T, P: PartialEq>(
    state: &mut T,
    source: Source<T>,
    policy: impl Fn(&T) -> P,
    edit: impl FnOnce(&mut T) -> bool,
) -> Change {
    let previous = policy(state);
    if !edit(state) {
        Change::Unchanged
    } else if previous == policy(state) {
        Change::Sources(source.mask())
    } else {
        Change::View
    }
}

impl MonoDemoApp {
    fn handle_nav_action(m: &mut MonoDemoModel, act: UiAction, now: InstantMs) -> Change {
        let t = m.active_theme();
        let outcome = with_nav_menu(m.progress_val, m.variant, |menu| {
            m.menu.on_action(&menu, act, t, now)
        });
        match outcome {
            MenuOutcome::Action(NavAction::SetLevel(lvl)) => {
                m.progress_val = lvl.clamp(0, 100);
                Change::View
            }
            MenuOutcome::Action(NavAction::ToggleInvert) => {
                m.variant = m.variant.toggle();
                Change::View
            }
            MenuOutcome::Action(NavAction::OpenSheet) => {
                m.nav_sub = 1;
                m.drawer.set_open(false, now);
                m.toast.set_open(false, now);
                m.sheet.open_detent(1, now);
                Change::View
            }
            MenuOutcome::Action(NavAction::OpenDrawer) => {
                m.nav_sub = 1;
                m.sheet.close(now);
                m.toast.set_open(false, now);
                m.drawer.set_open(true, now);
                Change::View
            }
            MenuOutcome::Action(NavAction::OpenToast) => {
                m.nav_sub = 1;
                m.sheet.close(now);
                m.drawer.set_open(false, now);
                m.toast.set_open(true, now);
                Change::View
            }
            MenuOutcome::Action(NavAction::Reset) => {
                m.progress_val = 35;
                m.variant = ThemeVariant::Dark;
                Change::View
            }
            MenuOutcome::Navigated => Change::View,
            MenuOutcome::Ignored | MenuOutcome::DepthLimit => Change::Unchanged,
        }
    }

    fn editor_change(key: Key) -> Change {
        let mask = match key {
            KEY_NUM_SPIN => NumberInputs::Spin.source().mask(),
            KEY_NUM_RANGE => NumberInputs::Range.source().mask(),
            KEY_NUM_IPV4 => NumberInputs::Ip.source().mask(),
            KEY_NUM_HEX => NumberInputs::Hex.source().mask(),
            KEY_NUM_PIN => NumberInputs::Pin.source().mask(),
            KEY_CLK_CAL => ClockInputs::Calendar.source().mask(),
            KEY_CLK_REPEAT => ClockInputs::Repeat.source().mask(),
            KEY_TXT_MULTI => TextInputs::Multi.source().mask(),
            KEY_TXT_KBD | KEY_TXT_BOX => TextInputs::Ime.source().mask(),
            _ => return Change::View,
        };
        Change::Sources(mask)
    }

    fn handle_pointer(m: &mut MonoDemoModel, key: Key, ev: PointerEvent, now: InstantMs) -> Change {
        let mut changed = false;
        match key {
            KEY_SEL_ROLLER => changed = m.roller.on_pointer(ev.size, ev),
            KEY_SEL_SWIPE => return m.swipe.handle_pointer(ev, now).1,
            KEY_NUM_SPIN => changed = m.spin.on_pointer(ev.size, ev),
            KEY_NUM_RANGE => changed = m.range.on_pointer(ev.size, ev),
            KEY_NUM_HEX => changed = m.hex.on_pointer(ev.size, ev),
            KEY_NUM_PIN => {
                return edit_control(
                    &mut m.pin,
                    NumberInputs::Pin.source(),
                    PinInputState::stays_editing,
                    |s| s.on_pointer(ev.size, ev),
                );
            }
            KEY_NUM_IPV4 => changed = m.ipv4.on_pointer(ev.size, ev),
            KEY_CLK_DATE => {
                return edit_control(
                    &mut m.date,
                    ClockInputs::Date.source(),
                    DatePickerState::wheel_targets,
                    |s| s.on_pointer(ev.size, ev),
                );
            }
            KEY_CLK_TIME => {
                return edit_control(
                    &mut m.time,
                    ClockInputs::Time.source(),
                    TimePickerState::wheel_targets,
                    |s| s.on_pointer(ev.size, ev),
                );
            }
            KEY_CLK_DUR => {
                return edit_control(
                    &mut m.dur,
                    ClockInputs::Duration.source(),
                    DurationPickerState::wheel_targets,
                    |s| s.on_pointer(ev.size, ev),
                );
            }
            KEY_CLK_REPEAT => changed = m.repeat.on_pointer(ev.size, ev),
            KEY_CLK_CAL => changed = m.cal.on_pointer(ev.size, ev),
            KEY_TXT_BOX => {
                changed = m.ime_ctrl.on_textbox_pointer(ev, Some(MONO_FONTS.body16()));
            }
            KEY_TXT_KBD => {
                let rev = m.ime_ctrl.ime.revision();
                let (ch, done) = m.ime_ctrl.on_keyboard_pointer(&ACTIVE_IME_DICT, ev);
                if done {
                    m.kbd_open = false;
                    return Change::View;
                }
                changed = ch
                    || done
                    || m.ime_ctrl.ime.revision() != rev
                    || matches!(
                        ev.phase,
                        PointerPhase::Down | PointerPhase::Up | PointerPhase::Cancel
                    );
            }
            KEY_TXT_MULTI => {
                changed = m.multi.on_pointer(ev.size, ev);
            }
            KEY_NAV_SHEET_PANEL | KEY_NAV_SHEET_HANDLE => return m.sheet.handle_pointer(ev, now),
            KEY_NAV_DRAWER_WRAP | KEY_NAV_DRAWER_PANEL => return m.drawer.handle_pointer(ev, now),
            _ => {}
        }
        if !changed {
            Change::Unchanged
        } else {
            Self::editor_change(key)
        }
    }

    fn handle_action(m: &mut MonoDemoModel, act: UiAction, now: InstantMs) -> Change {
        if let Some(target) = MonoPage::from_key(act.key)
            && act.kind == ActionKind::Activate
        {
            return if m.switch_page(target, now) {
                Change::View
            } else {
                Change::Unchanged
            };
        }
        if m.sheet.is_visible() {
            let c = m
                .sheet
                .handle_action(KEY_NAV_SHEET_OV, KEY_NAV_SHEET_HANDLE, act, now);
            if c == Change::View {
                return Change::View;
            }
        }
        if act.key == KEY_NAV_SHEET_CLOSE && act.kind == ActionKind::Activate {
            m.sheet.close(now);
            return Change::View;
        }
        if m.drawer.is_visible() {
            let items = pages::drawer_items();
            let c = m.drawer.handle_action(KEY_NAV_DRAWER_OV, items, act, now);
            if c == Change::View {
                return Change::View;
            }
        }
        if act.key == KEY_NAV_TOAST_OV && act.kind == ActionKind::Dismiss {
            m.toast.set_open(false, now);
            return Change::View;
        }
        if act.key == KEY_NAV_TOAST_BTN && act.kind == ActionKind::Activate {
            m.toast.set_open(false, now);
            return Change::View;
        }

        match (act.key, act.kind) {
            (KEY_CTL_PRI | KEY_CTL_OUT | KEY_CTL_BADGE_BTN, ActionKind::Activate) => {
                let mut change = ControlInputs::Taps.set(m, m.taps.saturating_add(1));
                if act.key == KEY_CTL_BADGE_BTN {
                    change =
                        change.merge(ControlInputs::Badge.set(m, m.badge_hits.saturating_add(1)));
                }
                change = change.merge(Inputs::Progress.set(m, (m.progress_val + 20) % 120));
                m.spin_clock.pulse(now);
                change.merge(Change::Sources(Inputs::Spinner.source().mask()))
            }
            (KEY_CTL_INV, ActionKind::Activate) => {
                m.variant = m.variant.toggle();
                Change::View
            }
            (KEY_CTL_TOGGLE, ActionKind::Toggle | ActionKind::Activate) => {
                let change = ControlInputs::Toggle.set(m, !m.toggle_on);
                m.spin_clock.pulse(now);
                change.merge(Change::Sources(Inputs::Spinner.source().mask()))
            }
            (KEY_CTL_SLIDER, ActionKind::SetValue(v)) => {
                ControlInputs::Slider.set(m, v.clamp(0, 100))
            }
            (KEY_CTL_SLIDER, ActionKind::Adjust(d)) => {
                ControlInputs::Slider.set(m, (m.slider_val + d * 10).clamp(0, 100))
            }
            (KEY_CTL_TICKED, ActionKind::SetValue(v)) => {
                ControlInputs::Ticked.set(m, v.clamp(0, 100))
            }
            (KEY_CTL_TICKED, ActionKind::Adjust(d)) => {
                ControlInputs::Ticked.set(m, (m.ticked_val + d * 10).clamp(0, 100))
            }
            (KEY_CTL_KNOB, ActionKind::SetValue(v)) => ControlInputs::Knob.set(m, v.clamp(0, 100)),
            (KEY_CTL_CURSOR, ActionKind::Activate) => {
                m.cursor_idx = (m.cursor_idx + 1) % 3;
                let (cx, cw) = m.cursor_slot(m.cursor_idx);
                m.cursor.aim(cx, cw, now);
                m.spin_clock.pulse(now);
                Change::Sources(
                    ControlInputs::Cursor.source().mask() | Inputs::Spinner.source().mask(),
                )
            }

            (KEY_SEL_CHECK, ActionKind::Activate | ActionKind::Toggle) => {
                SelectionInputs::Checked.set(m, !m.checked)
            }
            (KEY_SEL_RADIO_A, ActionKind::Activate | ActionKind::Toggle) => {
                SelectionInputs::Radio.set(m, 0)
            }
            (KEY_SEL_RADIO_B, ActionKind::Activate | ActionKind::Toggle) => {
                SelectionInputs::Radio.set(m, 1)
            }
            (KEY_SEL_ROLLER, k) => {
                if m.roller.handle_action(k) {
                    Change::View
                } else {
                    Change::Unchanged
                }
            }
            (KEY_SEL_SWIPE, _) => m.swipe.handle_action(KEY_SEL_SWIPE, act, now).1,
            (KEY_SEL_SWIPE_RESET, ActionKind::Activate) => {
                m.swipe.reset(now);
                Change::View
            }
            (k, _)
                if k == KEY_SEL_DROPDOWN_TRIG
                    || k == KEY_SEL_DROPDOWN_WRAP
                    || (SEL_DROPDOWN_ITEM_BASE..SEL_DROPDOWN_ITEM_BASE + 3).contains(&k.0) =>
            {
                m.dropdown
                    .on_action(
                        act,
                        KEY_SEL_DROPDOWN_TRIG,
                        KEY_SEL_DROPDOWN_WRAP,
                        SEL_DROPDOWN_ITEM_BASE,
                        3,
                    )
                    .0
            }

            (KEY_NUM_MODE, ActionKind::Activate) => {
                m.num_sub = 1 - m.num_sub;
                Change::View
            }
            (KEY_NUM_SEG, ActionKind::Activate) => {
                if m.num_sub == 0 {
                    m.spin.cycle_digit_cursor(m.spin.max_power_10());
                    Self::editor_change(KEY_NUM_SPIN)
                } else {
                    m.ipv4.advance_octet();
                    let _ = m.hex.on_action(UiAction {
                        key: KEY_NUM_HEX,
                        kind: ActionKind::Activate,
                    });
                    Self::editor_change(KEY_NUM_IPV4).merge(Self::editor_change(KEY_NUM_HEX))
                }
            }
            (KEY_NUM_SPIN, _) if m.spin.on_action(act) => Self::editor_change(act.key),
            (KEY_NUM_RANGE, _) if m.range.on_action(act) => Self::editor_change(act.key),
            (KEY_NUM_KELVIN, ActionKind::SetValue(v)) => {
                NumberInputs::Kelvin.set(m, v.clamp(2700, 6500))
            }
            (KEY_NUM_KELVIN, ActionKind::Adjust(d)) => {
                NumberInputs::Kelvin.set(m, (m.kelvin + d * 200).clamp(2700, 6500))
            }
            (KEY_NUM_KELVIN, ActionKind::Activate) => {
                let next = if m.kelvin >= 6000 {
                    2700
                } else {
                    m.kelvin + 800
                };
                NumberInputs::Kelvin.set(m, next)
            }
            (KEY_NUM_PIN, _) => edit_control(
                &mut m.pin,
                NumberInputs::Pin.source(),
                PinInputState::stays_editing,
                |s| s.on_action(act),
            ),
            (KEY_NUM_IPV4, _) if m.ipv4.on_action(act) => Self::editor_change(act.key),
            (KEY_NUM_HEX, _) if m.hex.on_action(act) => Self::editor_change(act.key),

            (KEY_CLK_MODE, ActionKind::Activate) => {
                m.clk_sub = 1 - m.clk_sub;
                Change::View
            }
            (KEY_CLK_SEG, ActionKind::Activate) => {
                let _ = m.date.on_action(UiAction {
                    key: KEY_CLK_DATE,
                    kind: ActionKind::Activate,
                });
                let _ = m.time.on_action(UiAction {
                    key: KEY_CLK_TIME,
                    kind: ActionKind::Activate,
                });
                let _ = m.dur.on_action(UiAction {
                    key: KEY_CLK_DUR,
                    kind: ActionKind::Activate,
                });
                Change::Sources(
                    ClockInputs::Date.source().mask()
                        | ClockInputs::Time.source().mask()
                        | ClockInputs::Duration.source().mask(),
                )
            }
            (KEY_CLK_DATE, _) => edit_control(
                &mut m.date,
                ClockInputs::Date.source(),
                DatePickerState::wheel_targets,
                |s| s.on_action(act),
            ),
            (KEY_CLK_TIME, _) => edit_control(
                &mut m.time,
                ClockInputs::Time.source(),
                TimePickerState::wheel_targets,
                |s| s.on_action(act),
            ),
            (KEY_CLK_DUR, _) => edit_control(
                &mut m.dur,
                ClockInputs::Duration.source(),
                DurationPickerState::wheel_targets,
                |s| s.on_action(act),
            ),
            (KEY_CLK_REPEAT, _) if m.repeat.on_action(act) => Self::editor_change(act.key),
            (KEY_CLK_CAL, _) if m.cal.on_action(act) => Self::editor_change(act.key),

            (KEY_TXT_KBD_BTN, ActionKind::Activate) => {
                m.kbd_open = !m.kbd_open;
                Change::View
            }
            (KEY_TXT_BOX, ActionKind::Activate) => {
                m.kbd_open = true;
                Change::View
            }
            (KEY_TXT_KBD, ActionKind::Nav(dir)) => {
                if m.ime_ctrl.on_keyboard_nav(&ACTIVE_IME_DICT, dir) {
                    Self::editor_change(act.key)
                } else {
                    Change::Unchanged
                }
            }
            (KEY_TXT_KBD, kind) => {
                let rev = m.ime_ctrl.ime.revision();
                let (ch, done) = m.ime_ctrl.on_keyboard_action(&ACTIVE_IME_DICT, kind);
                if done {
                    m.kbd_open = false;
                }
                if done {
                    Change::View
                } else if ch || m.ime_ctrl.ime.revision() != rev {
                    Self::editor_change(act.key)
                } else {
                    Change::Unchanged
                }
            }
            (KEY_TXT_MULTI, ActionKind::Activate) => {
                if m.multi.insert_str("!") {
                    Self::editor_change(act.key)
                } else {
                    Change::Unchanged
                }
            }
            (KEY_TXT_MULTI, _) if m.multi.on_action(act) => Self::editor_change(act.key),

            (KEY_VIS_MODE, ActionKind::Activate) => {
                m.vis_mode = (m.vis_mode + 1) % 6;
                Change::View
            }
            (KEY_VIS_PULSE, ActionKind::Activate) => {
                m.vis_tick = m.vis_tick.wrapping_add(1);
                let sample = ((i32::from(m.vis_tick) * 37) % 180) - 90;
                m.wave.push(sample as i16);
                if m.vis_mode == 0 {
                    Change::Sources(VisInputs::Wave.source().mask())
                } else {
                    Change::Unchanged
                }
            }
            _ if let Some(row) = pages::TABLE.row_action(2, act) => {
                VisInputs::SelectedRow.set(m, Some(row))
            }

            (KEY_NAV_MODE, ActionKind::Activate) => {
                m.nav_sub = 1 - m.nav_sub;
                Change::View
            }
            (KEY_NAV_OPEN_SHEET, ActionKind::Activate) => {
                m.drawer.set_open(false, now);
                m.toast.set_open(false, now);
                m.sheet.open_detent(1, now);
                Change::View
            }
            (KEY_NAV_OPEN_DRAWER, ActionKind::Activate) => {
                m.sheet.close(now);
                m.toast.set_open(false, now);
                m.drawer.set_open(!m.drawer.open, now);
                Change::View
            }
            (KEY_NAV_OPEN_TOAST, ActionKind::Activate) => {
                m.sheet.close(now);
                m.drawer.set_open(false, now);
                m.toast.set_open(!m.toast.is_open(), now);
                Change::View
            }
            (KEY_NAV_FORM_TOGGLE, ActionKind::Toggle | ActionKind::Activate) => {
                NavInputs::Form.set(m, !m.form_opt)
            }
            (KEY_NAV_ACCORDION, ActionKind::Activate) => {
                m.accordion_open = !m.accordion_open;
                Change::View
            }
            (KEY_NAV_TREE, ActionKind::Activate) => NavInputs::Tree.set(m, !m.tree_expanded),
            (KEY_NAV_WIZARD, ActionKind::SetValue(v)) => {
                NavInputs::Step.set(m, v.clamp(0, 2) as u8)
            }
            (KEY_NAV_WIZARD, ActionKind::Activate) => {
                NavInputs::Step.set(m, (m.wizard_step + 1) % 3)
            }
            _ if let Some(idx) = liuli_widgets::softkey_bar_action(SOFTKEY_BASE, 3, act) => {
                NavInputs::Softkey.set(m, idx)
            }
            _ if liuli_widgets::empty_state_action_triggered(EMPTY_BASE, act) => {
                NavInputs::Step.set(m, 0)
            }
            _ if liuli_widgets::banner_action_triggered(BANNER_BASE, act) => {
                // The banner lives in the Nav HMI, where the level only
                // appears in the sheet. The menu and Controls read it during construction.
                if m.page == MonoPage::Nav && m.nav_sub != 0 {
                    Inputs::Progress.set(m, 100)
                } else {
                    m.progress_val = 100;
                    Change::View
                }
            }
            _ => {
                if m.page == MonoPage::Nav && m.nav_sub == 0 {
                    Self::handle_nav_action(m, act, now)
                } else {
                    Change::Unchanged
                }
            }
        }
    }
}

impl App for MonoDemoApp {
    type Model = MonoDemoModel;
    type ViewState = (u8, ());
    type Msg = MonoMsg;

    const ADAPTIVE_LAYOUT: bool = true;
    const NESTED_SCROLL: bool = true;

    fn is_tab_key(key: Key) -> bool {
        (KEY_TAB_CTL.0..=KEY_TAB_NAV.0).contains(&key.0)
    }

    fn resolve_layout(m: &mut Self::Model, layout: &mut LayoutContext<'_>) -> bool {
        let mut need_rebuild = false;
        if let Some(r) = layout.current_rect(KEY_ROOT) {
            let sz = r.size();
            if !r.is_empty() && sz != m.viewport {
                m.sync_viewport(sz);
                need_rebuild = true;
            }
        }
        if let Some(cr) = layout.current_rect(KEY_CTL_CURSOR)
            && !cr.is_empty()
        {
            let mut slots = [(0i16, 0u16); 3];
            let mut all_present = true;
            for (i, slot) in slots.iter_mut().enumerate() {
                if let Some(sr) = layout.current_rect(Key(CTL_CURSOR_SLOT_BASE + i as u32)) {
                    *slot = (
                        (sr.x - cr.x).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
                        sr.w.clamp(2, u32::from(u16::MAX)) as u16,
                    );
                } else {
                    all_present = false;
                }
            }
            if all_present && (!m.cursor_resolved || slots != m.cursor_slots) {
                m.cursor_slots = slots;
                m.cursor_resolved = true;
                let (cx, cw) = m.cursor_slot(m.cursor_idx);
                m.cursor.snap(cx, cw, layout.now);
                need_rebuild = true;
            }
        }
        if let Some(k) = m.pending_focus.take() {
            layout.requested_focus = Some(k);
        }
        if m.page == MonoPage::Nav && m.nav_sub == 0 {
            let t = m.active_theme();
            need_rebuild |= with_nav_menu(m.progress_val, m.variant, |menu| {
                m.menu.resolve_layout(&menu, t, layout)
            });
        }
        need_rebuild
    }

    fn layout_committed(m: &mut Self::Model) {
        m.menu.layout_committed();
    }

    fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
        Some(MonoMsg::Action(action))
    }

    fn on_pointer(_: &Self::Model, key: Key, ev: PointerEvent) -> Option<Self::Msg> {
        Some(MonoMsg::Pointer(key, ev))
    }

    fn on_pre_scroll(
        m: &mut Self::Model,
        key: Key,
        delta: i32,
        _phase: ScrollPhase,
        now: InstantMs,
    ) -> (i32, Change) {
        if key == KEY_SEL_SCROLL {
            let (used_pull, ch_pull) = m.pull.on_pre_scroll(delta, now);
            let rem = delta - used_pull;
            let (used_hdr, ch_hdr) = if rem != 0 {
                m.header.on_pre_scroll(rem, m.sel_scroll_y)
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

    fn on_scroll_update(m: &mut Self::Model, update: ScrollUpdate, _now: InstantMs) -> Change {
        if update.key == KEY_SEL_SCROLL {
            m.sel_scroll_y = update.offset;
        } else if m.page == MonoPage::Nav && m.nav_sub == 0 {
            return with_nav_menu(m.progress_val, m.variant, |menu| {
                m.menu.on_scroll(&menu, update.key, update.offset)
            });
        }
        Change::Unchanged
    }

    fn on_overscroll(
        m: &mut Self::Model,
        key: Key,
        unconsumed: i32,
        at_end: bool,
        phase: ScrollPhase,
        now: InstantMs,
    ) -> Change {
        if key != KEY_SEL_SCROLL {
            return Change::Unchanged;
        }
        let (triggered, c1) = m.pull.on_overscroll(unconsumed, at_end, phase, now);
        if triggered {
            m.refreshes = m.refreshes.saturating_add(1);
            m.pull.finish_refresh(now);
        }
        let c2 = m.glow.on_overscroll(unconsumed, at_end, phase, now);
        if c1 == Change::View || c2 == Change::View || triggered {
            Change::View
        } else {
            Change::Unchanged
        }
    }

    fn on_text(_: &Self::Model, _key: Key, input: TextInput<'_>) -> Option<Self::Msg> {
        let _ = input;
        None
    }

    fn update_text(
        m: &mut Self::Model,
        key: Key,
        input: TextInput<'_>,
        _: InstantMs,
    ) -> Option<Change> {
        if key == KEY_TXT_BOX {
            if m.ime_ctrl.editor.apply(input) {
                let _ = m.ime_ctrl.ime.clear_composing();
                return Some(Self::editor_change(key));
            }
        } else if key == KEY_TXT_MULTI {
            let captures_vertical = m.multi.line_count() > 2;
            if m.multi.apply_text(input) {
                return Some(if captures_vertical == (m.multi.line_count() > 2) {
                    Self::editor_change(key)
                } else {
                    Change::View
                });
            }
        }
        None
    }

    fn accepts_text(m: &Self::Model, key: Key) -> bool {
        m.page == MonoPage::Txt && (key == KEY_TXT_BOX || key == KEY_TXT_MULTI)
    }

    fn local_back(m: &Self::Model, focused: Option<Key>) -> Option<Self::Msg> {
        if m.page == MonoPage::Sel && m.dropdown.open {
            return Some(MonoMsg::CloseSubOverlay);
        }
        if m.page == MonoPage::Txt && m.kbd_open {
            return Some(MonoMsg::CloseSubOverlay);
        }
        if m.page == MonoPage::Nav && (m.sheet.open || m.drawer.open || m.toast.is_open()) {
            return Some(MonoMsg::CloseSubOverlay);
        }
        if m.page == MonoPage::Nav
            && m.nav_sub == 0
            && let Some(act) = with_nav_menu(m.progress_val, m.variant, |menu| {
                m.menu.local_back(&menu, focused)
            })
        {
            return Some(MonoMsg::Action(act));
        }
        if focused.is_some_and(Self::is_tab_key) {
            Some(MonoMsg::CycleTab)
        } else {
            Some(MonoMsg::FocusTab)
        }
    }

    fn update(m: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
        match msg {
            MonoMsg::Action(act) => Self::handle_action(m, act, now),
            MonoMsg::Pointer(key, ev) => Self::handle_pointer(m, key, ev, now),
            MonoMsg::FocusTab => {
                m.pending_focus = Some(m.page.tab_key());
                Change::View
            }
            MonoMsg::CycleTab => {
                let next = m.page.next();
                m.switch_page(next, now);
                m.pending_focus = Some(next.tab_key());
                Change::View
            }
            MonoMsg::CloseSubOverlay => {
                m.dropdown.open = false;
                m.kbd_open = false;
                m.sheet.close(now);
                m.drawer.set_open(false, now);
                m.toast.set_open(false, now);
                Change::View
            }
        }
    }

    fn animations(m: &mut Self::Model, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
        bind(KEY_PAGE_BODY, &mut m.page_slide);
        bind(KEY_CTL_CURSOR, &mut m.cursor);
        bind(KEY_CTL_SPINNER, &mut m.spin_clock);
        bind(KEY_SEL_SWIPE, &mut m.swipe);
        bind(KEY_SEL_SCROLL, &mut m.pull);
        bind(KEY_SEL_GLOW, &mut m.glow);
        bind(KEY_NAV_SHEET_OV, &mut m.sheet);
        bind(KEY_NAV_DRAWER_WRAP, &mut m.drawer);
        bind(KEY_NAV_TOAST_OV, &mut m.toast);
        m.menu.bind_animation(KEY_NAV_MENU, bind);
    }

    fn animation_change(key: Key) -> Change {
        if key == KEY_CTL_SPINNER {
            Change::Sources(Inputs::Spinner.source().mask())
        } else {
            Change::View
        }
    }

    fn animation_paints_only(key: Key) -> bool {
        key == KEY_CTL_CURSOR
    }

    const OUTPUT_VIEW: Option<OutputView<MonoDemoModel, Self::ViewState>> =
        Some(OutputView::pages(read_output, pages::build_view));

    fn custom_view_sources(_model: &Self::Model, _: Key) -> u32 {
        // Every routed editor, chart and control supplies its dependencies on
        // its own leaf. Scroll and overlay geometry is rebuilt on transitions.
        0
    }

    fn paint_model(
        m: &Self::Model,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        pages::paint_model(m, key, props, canvas)
    }
}
