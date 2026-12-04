use liuli::prelude::*;

use crate::model::{SettingsModel, SettingsMsg};
use crate::pages;
use crate::theme::{DARK_THEME, LIGHT_THEME, Theme};

pub const SAMPLE_INTERVAL_MS: u64 = 1000;
pub const TOAST_DURATION_MS: u64 = 1500;

const WAVE_TEMPS_DECI_C: [i16; 16] = [
    226, 230, 236, 244, 252, 256, 248, 238, 232, 224, 234, 246, 254, 242, 230, 228,
];

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum PageId {
    #[default]
    Dashboard = 0,
    Settings = 1,
    Diagnostics = 2,
}

impl PageId {
    #[inline]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Settings,
            2 => Self::Diagnostics,
            _ => Self::Dashboard,
        }
    }

    #[inline]
    pub const fn as_usize(self) -> usize {
        self as usize
    }

    #[inline]
    pub const fn scroll_key(self) -> Key {
        match self {
            Self::Dashboard => terminal_keys::DASH_SCROLL,
            Self::Settings => terminal_keys::SET_SCROLL,
            Self::Diagnostics => terminal_keys::DIAG_SCROLL,
        }
    }

    #[inline]
    pub const fn tab_key(self) -> Key {
        match self {
            Self::Dashboard => terminal_keys::TAB_DASHBOARD,
            Self::Settings => terminal_keys::TAB_SETTINGS,
            Self::Diagnostics => terminal_keys::TAB_DIAGNOSTICS,
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct PageMemory {
    pub focus_key: Option<Key>,
    pub scroll_y: i32,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct DiagnosticsSnapshot {
    pub last_bands: u32,
    pub last_pixels: u32,
    pub last_measured: u32,
    pub last_commands: u32,
    pub total_frames: u32,
    pub captured_at_ms: u64,
}

pub mod terminal_keys {
    use liuli::prelude::Key;

    pub const ROOT: Key = Key(1);
    pub const STACK: Key = Key(2);
    pub const MAIN_COL: Key = Key(3);

    pub const TAB_BAR: Key = Key(10);
    pub const TAB_DASHBOARD: Key = Key(11);
    pub const TAB_SETTINGS: Key = Key(12);
    pub const TAB_DIAGNOSTICS: Key = Key(13);

    pub const FOOTER: Key = Key(20);
    pub const FOOTER_TEXT: Key = Key(21);

    // Dashboard (1000..1099)
    pub const DASH_SCROLL: Key = Key(1000);
    pub const DASH_KPI_ROW: Key = Key(1001);
    pub const DASH_TEMP_CARD: Key = Key(1002);
    pub const DASH_TEMP_LBL: Key = Key(1003);
    pub const DASH_TEMP_VAL: Key = Key(1004);
    pub const DASH_LOAD_CARD: Key = Key(1005);
    pub const DASH_LOAD_HDR: Key = Key(1006);
    pub const DASH_LOAD_LBL: Key = Key(1007);
    pub const DASH_LOAD_VAL: Key = Key(1008);
    pub const DASH_LOAD_BAR: Key = Key(1009);
    pub const DASH_WAVE_CARD: Key = Key(1010);
    pub const DASH_WAVE_HDR: Key = Key(1011);
    pub const DASH_WAVE_TITLE: Key = Key(1012);
    pub const DASH_WAVE_META: Key = Key(1013);
    pub const DASH_SPARKLINE: Key = Key(1014);
    pub const DASH_ACT_ROW: Key = Key(1015);
    pub const DASH_BTN_PAUSE: Key = Key(1016);
    pub const DASH_BTN_DEC: Key = Key(1017);
    pub const DASH_BTN_INC: Key = Key(1018);
    pub const DASH_STATUS_LBL: Key = Key(1019);
    pub const DASH_NOTE_ROW: Key = Key(1020);
    pub const DASH_NOTE_LBL: Key = Key(1021);

    // Settings (2000..2099)
    pub const SET_SCROLL: Key = Key(2000);
    pub const SET_ROW_BRIGHTNESS: Key = Key(2010);
    pub const SET_LBL_BRIGHTNESS: Key = Key(2011);
    pub const SET_VAL_BRIGHTNESS: Key = Key(2012);
    pub const SET_BTN_BRIGHT_DEC: Key = Key(2013);
    pub const SET_SLIDER_BRIGHTNESS: Key = Key(2014);
    pub const SET_BTN_BRIGHT_INC: Key = Key(2015);

    pub const SET_ROW_SOUND: Key = Key(2020);
    pub const SET_LBL_SOUND: Key = Key(2021);
    pub const SET_STATE_SOUND: Key = Key(2022);
    pub const SET_TOGGLE_SOUND: Key = Key(2023);

    pub const SET_ROW_THEME: Key = Key(2030);
    pub const SET_LBL_THEME: Key = Key(2031);
    pub const SET_STATE_THEME: Key = Key(2032);
    pub const SET_TOGGLE_THEME: Key = Key(2033);

    pub const SET_ROW_MONITOR: Key = Key(2040);
    pub const SET_LBL_MONITOR: Key = Key(2041);
    pub const SET_STATE_MONITOR: Key = Key(2042);
    pub const SET_TOGGLE_MONITOR: Key = Key(2043);

    pub const SET_ROW_TEMP: Key = Key(2050);
    pub const SET_LBL_TEMP: Key = Key(2051);
    pub const SET_VAL_TEMP: Key = Key(2052);

    pub const SET_ROW_RESET: Key = Key(2060);
    pub const SET_LBL_RESET: Key = Key(2061);
    pub const SET_BTN_RESET: Key = Key(2062);

    // Diagnostics (3000..3099)
    pub const DIAG_SCROLL: Key = Key(3000);
    pub const DIAG_ROW_SAMPLE: Key = Key(3010);
    pub const DIAG_LBL_SAMPLE: Key = Key(3011);
    pub const DIAG_VAL_SAMPLE: Key = Key(3012);
    pub const DIAG_ROW_XFER: Key = Key(3020);
    pub const DIAG_LBL_XFER: Key = Key(3021);
    pub const DIAG_VAL_XFER: Key = Key(3022);
    pub const DIAG_ROW_FRAMES: Key = Key(3030);
    pub const DIAG_LBL_FRAMES: Key = Key(3031);
    pub const DIAG_VAL_FRAMES: Key = Key(3032);
    pub const DIAG_ROW_STORAGE: Key = Key(3040);
    pub const DIAG_LBL_STORAGE: Key = Key(3041);
    pub const DIAG_VAL_STORAGE: Key = Key(3042);
    pub const DIAG_ROW_TEMP: Key = Key(3050);
    pub const DIAG_LBL_TEMP: Key = Key(3051);
    pub const DIAG_VAL_TEMP: Key = Key(3052);
    pub const DIAG_ROW_TIME: Key = Key(3060);
    pub const DIAG_LBL_TIME: Key = Key(3061);
    pub const DIAG_VAL_TIME: Key = Key(3062);
    pub const DIAG_ACT_ROW: Key = Key(3070);
    pub const DIAG_BTN_REFRESH: Key = Key(3071);
    pub const DIAG_BTN_MONITOR: Key = Key(3072);

    // Modal (4000..4006)
    pub const MODAL: Key = Key(4000);
    pub const MODAL_CARD: Key = Key(4001);
    pub const MODAL_TITLE: Key = Key(4002);
    pub const MODAL_BODY: Key = Key(4003);
    pub const MODAL_BTNS: Key = Key(4004);
    pub const BTN_CANCEL: Key = Key(4005);
    pub const BTN_CONFIRM: Key = Key(4006);

    // Toast (4100..4102)
    pub const TOAST_LAYER: Key = Key(4100);
    pub const TOAST_BOX: Key = Key(4101);
    pub const TOAST_LABEL: Key = Key(4102);
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct TerminalModel {
    pub active_page: PageId,
    pub page_memory: [PageMemory; 3],
    pub settings: SettingsModel,
    pub load_pct: i16,
    pub load_bias: i16,
    pub temp_history: SampleRing<32>,
    pub sample_seq: u64,
    pub toast: liuli_widgets::ToastController<&'static str>,
    pub latest_frame: DiagnosticsSnapshot,
    pub displayed_diag: DiagnosticsSnapshot,
}

const MODAL_DIALOG_KEYS: liuli_widgets::DialogKeys = liuli_widgets::DialogKeys::new([
    terminal_keys::MODAL,
    terminal_keys::MODAL_CARD,
    terminal_keys::BTN_CONFIRM,
    terminal_keys::BTN_CANCEL,
])
.with_text_keys(terminal_keys::MODAL_TITLE, terminal_keys::MODAL_BODY)
.with_actions_row(terminal_keys::MODAL_BTNS);

impl TerminalModel {
    pub fn new(now: InstantMs) -> Self {
        let mut settings = SettingsModel::new(now);
        let temp0 = WAVE_TEMPS_DECI_C[0];
        settings.temp_deci_c = temp0;
        let mut history = SampleRing::new();
        history.push(temp0);
        Self {
            active_page: PageId::Dashboard,
            page_memory: [PageMemory::default(); 3],
            settings,
            load_pct: compute_load_pct(temp0, 0),
            load_bias: 0,
            temp_history: history,
            sample_seq: 0,
            toast: liuli_widgets::ToastController::instant(),
            latest_frame: DiagnosticsSnapshot::default(),
            displayed_diag: DiagnosticsSnapshot::default(),
        }
    }

    pub fn record_completed_frame(&mut self, metrics: FrameMetrics, now: InstantMs) {
        self.latest_frame = DiagnosticsSnapshot {
            last_bands: metrics.bands,
            last_pixels: metrics.pixels_sent,
            last_measured: metrics.measured_nodes,
            last_commands: metrics.commands_replayed,
            total_frames: self.latest_frame.total_frames.saturating_add(1),
            captured_at_ms: now.0,
        };
    }

    pub fn sample_tick(&mut self, now: InstantMs) -> bool {
        if !self.settings.live_monitoring {
            return false;
        }
        let Some(due) = self.settings.next_sample_ms else {
            return false;
        };
        if now < due {
            return false;
        }
        let overdue = 1 + now.saturating_sub(due) / SAMPLE_INTERVAL_MS;
        let target_seq = self.sample_seq.saturating_add(overdue);
        let count = overdue.min(MAX_SPARKLINE_SAMPLES as u64);
        let first_seq = target_seq - (count - 1);
        let mut last_temp = self.settings.temp_deci_c;
        for seq in first_seq..=target_seq {
            last_temp = WAVE_TEMPS_DECI_C[(seq as usize) % WAVE_TEMPS_DECI_C.len()];
            self.temp_history.push(last_temp);
        }
        self.sample_seq = target_seq;
        self.settings.temp_deci_c = last_temp;
        self.load_pct = compute_load_pct(last_temp, self.load_bias);
        self.settings.next_sample_ms =
            Some(due.saturating_add(overdue.saturating_mul(SAMPLE_INTERVAL_MS)));
        true
    }

    pub fn show_toast(&mut self, text: &'static str, now: InstantMs) {
        self.toast.show(text, TOAST_DURATION_MS, now);
    }
}

impl Default for TerminalModel {
    fn default() -> Self {
        Self::new(InstantMs(0))
    }
}

#[inline]
const fn compute_load_pct(temp_deci_c: i16, bias: i16) -> i16 {
    let base = 35 + (((temp_deci_c - 220) * 3) / 2) + bias;
    if base < 5 {
        5
    } else if base > 100 {
        100
    } else {
        base
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum TerminalMsg {
    SelectPage(PageId),
    Settings(SettingsMsg),
    AdjustBrightnessDelta(i16),
    AdjustLoadBias(i16),
    ToggleMonitoring,
    RefreshDiagnostics,
    ShowToast(&'static str),
    BackToDashboard,
}

#[derive(Clone, Copy, PartialEq)]
pub struct TerminalLayout {
    pub active_page: PageId,
    pub settings: crate::view::SettingsLayout,
    pub displayed_diag: DiagnosticsSnapshot,
    pub toast: Option<&'static str>,
}
output_sources! {
    pub struct TerminalInput for TerminalModel {
        @start crate::view::SettingsInput::END;
        Load: i16 => load_pct,
        Page: [PageId] => active_page,
        History: [SampleRing<32>] => temp_history,
        Diagnostics: [DiagnosticsSnapshot] => displayed_diag,
        Toast: [liuli_widgets::ToastController<&'static str>] => toast,
    }
}
pub const TERMINAL_LAYOUT: LayoutInputs<TerminalLayout> = layout_inputs!(
    [layout settings = crate::view::SETTINGS_LAYOUT,
     active_page = TerminalInput::Page.source(),
     ref diagnostics = TerminalInput::Diagnostics.source(),
     ref toast = TerminalInput::Toast.source()],
    TerminalLayout {
        active_page,
        settings,
        displayed_diag: if active_page == PageId::Diagnostics { *diagnostics } else { DiagnosticsSnapshot::default() },
        toast: toast.current(),
    }
);

pub const LOAD: Source = TerminalInput::Load.source();
pub fn read_output(model: &TerminalModel, source: Source) -> Option<SourceValue<'_>> {
    if source.index() < usize::from(crate::view::SettingsInput::END) {
        crate::view::SettingsInput::read(&model.settings, source)
    } else {
        TerminalInput::read(model, source)
    }
}

pub struct TerminalApp;

impl TerminalApp {
    pub fn theme(model: &TerminalModel) -> &'static Theme {
        if model.settings.dark_theme {
            &DARK_THEME
        } else {
            &LIGHT_THEME
        }
    }
}

impl App for TerminalApp {
    type Model = TerminalModel;
    type ViewState = TerminalLayout;
    type Msg = TerminalMsg;

    fn page_id(model: &Self::Model) -> u8 {
        model.active_page as u8
    }

    fn is_tab_key(key: Key) -> bool {
        matches!(
            key,
            terminal_keys::TAB_DASHBOARD
                | terminal_keys::TAB_SETTINGS
                | terminal_keys::TAB_DIAGNOSTICS
        )
    }

    fn page_restore(model: &Self::Model, page: u8) -> PageRestore {
        let p = PageId::from_u8(page);
        let mem = model.page_memory[p.as_usize()];
        PageRestore {
            scroll_key: Some(p.scroll_key()),
            scroll_y: mem.scroll_y,
            focus_key: mem.focus_key,
        }
    }

    fn on_page_committed(
        model: &mut Self::Model,
        old_page: u8,
        saved_focus: Option<Key>,
        _saved_scroll_key: Option<Key>,
        saved_scroll_y: i32,
    ) {
        let idx = PageId::from_u8(old_page).as_usize();
        model.page_memory[idx] = PageMemory {
            focus_key: saved_focus,
            scroll_y: saved_scroll_y,
        };
    }

    fn update(model: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
        match msg {
            TerminalMsg::SelectPage(page) => {
                if model.settings.reset_modal_open {
                    return Change::Unchanged;
                }
                if model.active_page != page {
                    model.active_page = page;
                    if page == PageId::Diagnostics {
                        model.displayed_diag = model.latest_frame;
                    }
                    Change::View
                } else {
                    Change::Unchanged
                }
            }
            TerminalMsg::Settings(smsg) => match smsg {
                SettingsMsg::SetBrightness(v) => {
                    let clamped = (v.clamp(0, 100) + 2) / 5 * 5;
                    crate::view::SettingsInput::Brightness.set(&mut model.settings, clamped)
                }
                SettingsMsg::ToggleSound => {
                    let next = !model.settings.sound_enabled;
                    crate::view::SettingsInput::Sound.set(&mut model.settings, next)
                }
                SettingsMsg::ToggleTheme => {
                    model.settings.dark_theme = !model.settings.dark_theme;
                    Change::View
                }
                SettingsMsg::ToggleMonitoring => {
                    Self::update(model, TerminalMsg::ToggleMonitoring, now)
                }
                SettingsMsg::OpenResetModal => {
                    if !model.settings.reset_modal_open {
                        model.settings.reset_modal_open = true;
                        Change::View
                    } else {
                        Change::Unchanged
                    }
                }
                SettingsMsg::CancelReset => {
                    if model.settings.reset_modal_open {
                        model.settings.reset_modal_open = false;
                        Change::View
                    } else {
                        Change::Unchanged
                    }
                }
                SettingsMsg::ConfirmReset => {
                    let cur_temp = model.settings.temp_deci_c;
                    model.settings.restore_defaults(now);
                    model.settings.temp_deci_c = cur_temp;
                    model.settings.next_sample_ms = Some(now.saturating_add(SAMPLE_INTERVAL_MS));
                    model.load_bias = 0;
                    model.load_pct = compute_load_pct(cur_temp, 0);
                    model.show_toast("已恢复默认", now);
                    Change::View
                }
            },
            TerminalMsg::AdjustBrightnessDelta(delta) => {
                let target = model
                    .settings
                    .brightness
                    .saturating_add(delta)
                    .clamp(0, 100);
                crate::view::SettingsInput::Brightness.set(&mut model.settings, target)
            }
            TerminalMsg::AdjustLoadBias(delta) => {
                let next_bias = model.load_bias.saturating_add(delta).clamp(-20, 20);
                let next_pct = compute_load_pct(model.settings.temp_deci_c, next_bias);
                if next_bias != model.load_bias || next_pct != model.load_pct {
                    model.load_bias = next_bias;
                    model.load_pct = next_pct;
                    Change::Sources(LOAD.mask())
                } else {
                    Change::Unchanged
                }
            }
            TerminalMsg::ToggleMonitoring => {
                let enabled = !model.settings.live_monitoring;
                let changed =
                    crate::view::SettingsInput::Monitoring.set(&mut model.settings, enabled);
                if model.settings.live_monitoring {
                    model.settings.next_sample_ms = Some(now.saturating_add(SAMPLE_INTERVAL_MS));
                } else {
                    model.settings.next_sample_ms = None;
                }
                changed
            }
            TerminalMsg::RefreshDiagnostics => {
                model.displayed_diag = model.latest_frame;
                model.show_toast("诊断已刷新", now);
                Change::View
            }
            TerminalMsg::ShowToast(text) => {
                model.show_toast(text, now);
                Change::View
            }
            TerminalMsg::BackToDashboard => {
                if model.settings.reset_modal_open {
                    model.settings.reset_modal_open = false;
                    return Change::View;
                }
                if model.active_page != PageId::Dashboard {
                    model.active_page = PageId::Dashboard;
                    Change::View
                } else {
                    Change::Unchanged
                }
            }
        }
    }

    fn on_action(model: &Self::Model, event: UiAction) -> Option<Self::Msg> {
        use terminal_keys as tk;

        match (event.key, event.kind) {
            (tk::ROOT, ActionKind::Dismiss) => {
                if model.settings.reset_modal_open || model.active_page != PageId::Dashboard {
                    Some(TerminalMsg::BackToDashboard)
                } else {
                    None
                }
            }
            (tk::MODAL, ActionKind::Dismiss) => {
                Some(TerminalMsg::Settings(SettingsMsg::CancelReset))
            }
            _ if model.settings.reset_modal_open => {
                MODAL_DIALOG_KEYS.resolve(event).map(|out| match out {
                    liuli_widgets::DialogOutcome::Confirm => {
                        TerminalMsg::Settings(SettingsMsg::ConfirmReset)
                    }
                    liuli_widgets::DialogOutcome::Cancel => {
                        TerminalMsg::Settings(SettingsMsg::CancelReset)
                    }
                })
            }
            (tk::TAB_DASHBOARD, ActionKind::Activate) => {
                Some(TerminalMsg::SelectPage(PageId::Dashboard))
            }
            (tk::TAB_SETTINGS, ActionKind::Activate) => {
                Some(TerminalMsg::SelectPage(PageId::Settings))
            }
            (tk::TAB_DIAGNOSTICS, ActionKind::Activate) => {
                Some(TerminalMsg::SelectPage(PageId::Diagnostics))
            }
            (tk::DASH_BTN_PAUSE, ActionKind::Activate) => Some(TerminalMsg::ToggleMonitoring),
            (tk::DASH_BTN_DEC, ActionKind::Activate) => Some(TerminalMsg::AdjustLoadBias(-5)),
            (tk::DASH_BTN_INC, ActionKind::Activate) => Some(TerminalMsg::AdjustLoadBias(5)),
            (tk::SET_BTN_BRIGHT_DEC, ActionKind::Activate) => {
                Some(TerminalMsg::AdjustBrightnessDelta(-5))
            }
            (tk::SET_BTN_BRIGHT_INC, ActionKind::Activate) => {
                Some(TerminalMsg::AdjustBrightnessDelta(5))
            }
            (tk::SET_SLIDER_BRIGHTNESS, ActionKind::SetValue(v)) => {
                Some(TerminalMsg::Settings(SettingsMsg::SetBrightness(v)))
            }
            (
                tk::SET_TOGGLE_SOUND | tk::SET_ROW_SOUND,
                ActionKind::Toggle | ActionKind::Activate,
            ) => Some(TerminalMsg::Settings(SettingsMsg::ToggleSound)),
            (
                tk::SET_TOGGLE_THEME | tk::SET_ROW_THEME,
                ActionKind::Toggle | ActionKind::Activate,
            ) => Some(TerminalMsg::Settings(SettingsMsg::ToggleTheme)),
            (
                tk::SET_TOGGLE_MONITOR | tk::SET_ROW_MONITOR,
                ActionKind::Toggle | ActionKind::Activate,
            ) => Some(TerminalMsg::ToggleMonitoring),
            (tk::SET_BTN_RESET | tk::SET_ROW_RESET, ActionKind::Activate) => {
                Some(TerminalMsg::Settings(SettingsMsg::OpenResetModal))
            }
            (tk::DIAG_BTN_REFRESH, ActionKind::Activate) => Some(TerminalMsg::RefreshDiagnostics),
            (tk::DIAG_BTN_MONITOR, ActionKind::Activate) => Some(TerminalMsg::ToggleMonitoring),
            _ => None,
        }
    }

    fn next_deadline(model: &Self::Model, _now: InstantMs) -> Option<InstantMs> {
        let sample_due = if model.settings.live_monitoring {
            model.settings.next_sample_ms
        } else {
            None
        };
        let toast_due = model.toast.deadline();
        match (sample_due, toast_due) {
            (Some(a), Some(b)) => Some(if a <= b { a } else { b }),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        }
    }

    fn on_timer(model: &mut Self::Model, now: InstantMs) -> Change {
        let toast_changed = model.toast.tick(now);
        let sampled = model.sample_tick(now);
        let mut change = Change::Unchanged;
        if toast_changed {
            change = Change::Sources(TerminalInput::Toast.source().mask());
        }
        if sampled {
            change = change.merge(Change::Sources(
                crate::view::SettingsInput::Temperature.source().mask()
                    | TerminalInput::History.source().mask()
                    | LOAD.mask(),
            ));
        }
        change
    }

    const OUTPUT_VIEW: Option<OutputView<TerminalModel, TerminalLayout>> = Some(
        OutputView::tracked(TERMINAL_LAYOUT, read_output, terminal_layout),
    );
}

fn terminal_layout(
    model: &TerminalLayout,
    values: OutputValues<'_>,
    out: &mut ViewBuilder<'_>,
) -> Result<(), BuildError> {
    use terminal_keys as tk;

    let t = if model.settings.dark_theme {
        &DARK_THEME
    } else {
        &LIGHT_THEME
    };

    let root_p = Props::new()
        .size(Length::Fill(1), Length::Fill(1))
        .bg(t.bg)
        .theme_id(t.id);

    layout(tk::ROOT, root_p, move |ui| {
        let mut stack_p = NodeProps::new();
        stack_p.width = Length::Fill(1);
        stack_p.height = Length::Fill(1);

        ui.stack(tk::STACK, stack_p, |ui| {
            let col_p = Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .align_cross(Align::Stretch);

            ui.column(tk::MAIN_COL, col_p, |ui| {
                // 1. Tab Bar (34 px)
                build_tab_bar(ui, model.active_page, t)?;

                // 2. Active page content (186 px via Fill(1))
                match ui.variant(
                    model.active_page,
                    &[PageId::Dashboard, PageId::Settings, PageId::Diagnostics],
                ) {
                    PageId::Dashboard => pages::dashboard::build_dashboard(model, values, ui, t)?,
                    PageId::Settings => pages::settings::build_settings(model, values, ui, t)?,
                    PageId::Diagnostics => {
                        pages::diagnostics::build_diagnostics(model, values, ui, t)?
                    }
                }

                // 3. Footer (20 px, Small12)
                build_footer(ui, t)
            })?;

            // 4. Optional non-focusable Modeless Toast overlay
            if ui.optional(model.toast.is_some()) {
                build_toast_overlay(ui, model.toast.unwrap_or(""), t)?;
            }

            // 5. Optional Confirm Reset Modal
            if ui.optional(model.settings.reset_modal_open) {
                build_reset_modal(ui, t)?;
            }

            Ok(())
        })
    })
    .build(out)
}

#[inline(never)]
fn build_tab_bar(
    ui: &mut Children<'_, '_>,
    active_page: PageId,
    t: &Theme,
) -> Result<(), BuildError> {
    use terminal_keys as tk;
    let mut tab_bar_p = NodeProps::new();
    tab_bar_p.width = Length::Fill(1);
    tab_bar_p.height = Length::Px(34);
    tab_bar_p.padding = EdgeInsets::symmetric(8, 4);
    tab_bar_p.gap = 6;
    tab_bar_p.bg = Some(t.header_bg);
    tab_bar_p.border_color = Some(t.border);
    tab_bar_p.border_width = 1;
    tab_bar_p.align_cross = Align::Center;
    tab_bar_p.focus_scope = FocusScope::GroupDeferredWrap;
    ui.tab_bar(
        tk::TAB_BAR,
        liuli::core::view::TabLayout::Columns(3),
        tab_bar_p,
        |ui| {
            build_tab_btn(
                ui,
                tk::TAB_DASHBOARD,
                "仪表盘",
                IconKind::Gauge,
                active_page == PageId::Dashboard,
                t,
            )?;
            build_tab_btn(
                ui,
                tk::TAB_SETTINGS,
                "设置",
                IconKind::Sliders,
                active_page == PageId::Settings,
                t,
            )?;
            build_tab_btn(
                ui,
                tk::TAB_DIAGNOSTICS,
                "诊断",
                IconKind::Diagnostics,
                active_page == PageId::Diagnostics,
                t,
            )
        },
    )
}

#[inline(never)]
fn build_footer(ui: &mut Children<'_, '_>, t: &Theme) -> Result<(), BuildError> {
    use terminal_keys as tk;
    let mut footer_p = NodeProps::new();
    footer_p.width = Length::Fill(1);
    footer_p.height = Length::Px(20);
    footer_p.padding = EdgeInsets::symmetric(8, 2);
    footer_p.bg = Some(t.header_bg);
    footer_p.border_color = Some(t.border);
    footer_p.border_width = 1;
    footer_p.align_cross = Align::Center;
    ui.row(tk::FOOTER, footer_p, |ui| {
        let f_lbl = Props::new()
            .size(Length::Fill(1), Length::Content)
            .fg(t.text_muted)
            .font(FontId::Small12)
            .text(TextRef::Static("页签 · 监测设置诊断 · 状态正常"))
            .max_lines(1);
        ui.label(tk::FOOTER_TEXT, f_lbl)
    })
}

#[inline(never)]
fn build_toast_overlay(
    ui: &mut Children<'_, '_>,
    text: &'static str,
    t: &Theme,
) -> Result<(), BuildError> {
    use terminal_keys as tk;
    let wt = t.widget_theme();
    let mut layer_p = NodeProps::new();
    layer_p.width = Length::Fill(1);
    layer_p.height = Length::Fill(1);
    layer_p.padding = EdgeInsets {
        top: 0,
        right: 0,
        bottom: 32,
        left: 0,
    };
    layer_p.stack_align = StackAlign::BottomCenter;
    ui.overlay(tk::TOAST_LAYER, OverlayPolicy::Modeless, layer_p, |ui| {
        let box_p = Props::new()
            .size(Length::Px(156), Length::Content)
            .align_cross(Align::Stretch);
        ui.column(tk::TOAST_BOX, box_p, |ui| {
            liuli_widgets::toast(ui, tk::TOAST_LABEL, TextRef::Static(text), &wt)
        })
    })
}

#[inline(never)]
fn build_reset_modal(ui: &mut Children<'_, '_>, t: &Theme) -> Result<(), BuildError> {
    let wt = t.widget_theme();
    liuli_widgets::dialog(
        ui,
        MODAL_DIALOG_KEYS,
        liuli_widgets::DialogSpec::confirm("恢复", "取消")
            .with_title("恢复默认设置？")
            .with_body("将恢复出厂默认值。")
            .destructive(true),
        &wt,
    )
}

fn build_tab_btn(
    ui: &mut Children<'_, '_>,
    key: Key,
    label: &'static str,
    icon: IconKind,
    active: bool,
    t: &Theme,
) -> Result<(), BuildError> {
    let mut bp = t.control();
    bp.width = Length::Fill(1);
    bp.height = Length::Px(26);
    bp.padding = EdgeInsets::symmetric(6, 3);
    bp.bg = Some(if active { t.accent } else { t.surface_alt });
    bp.border_color = Some(if active { t.accent } else { t.border });
    bp.border_width = 1;
    bp.radius = 6;
    bp.fg = if active { t.on_accent } else { t.text };
    bp.accent = if active { t.accent } else { t.surface_alt };
    bp.icon = icon;
    bp.text = TextRef::Static(label);
    bp.max_lines = 1;
    bp.focusable = true;
    bp.clickable = true;
    bp.checked = active;
    ui.leaf(key, NodeKind::Tab, bp)
}
