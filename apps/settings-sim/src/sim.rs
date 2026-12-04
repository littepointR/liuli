use liuli::core::focus::{FocusState, PointerState};
use liuli::core::node::RetainedTree;
use liuli::core::paint::CommandList;
use liuli::prelude::*;

use liuli_settings::{
    PREVIEW_SIZE, PageId, SettingsApp, SettingsModel, TerminalApp, TerminalModel, TerminalMsg,
    app_fonts,
};

use liuli_sim::screen::MemoryScreen;
use liuli_sim::session::SessionOptions;
use liuli_sim::trace::TraceOp;

pub use liuli_sim::session::{AppSession, FrameLookupError, FrameSnapshot, MAX_PNG_HISTORY};
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum SimScenario {
    Settings,
    Terminal,
}

pub enum SimEngine<'a, 's> {
    Settings(&'a Engine<'s, 'static, SettingsApp>),
    Terminal(&'a Engine<'s, 'static, TerminalApp>),
}
#[allow(clippy::large_enum_variant)]
pub enum SimSession<'s> {
    Settings(AppSession<'s, 'static, SettingsApp>),
    Terminal(AppSession<'s, 'static, TerminalApp>),
}
impl<'s> SimSession<'s> {
    pub fn new(
        scenario: SimScenario,
        storage: &'s mut Storage,
        now: InstantMs,
        verify: bool,
    ) -> Result<Self, String> {
        Self::with_initial_focus(scenario, storage, now, verify, InitialFocusRing::default())
    }
    pub(crate) fn with_initial_focus(
        scenario: SimScenario,
        storage: &'s mut Storage,
        now: InstantMs,
        verify_ref: bool,
        initial_focus: InitialFocusRing,
    ) -> Result<Self, String> {
        let size = PREVIEW_SIZE;
        match scenario {
            SimScenario::Settings => Ok(Self::Settings(AppSession::with_options(
                storage,
                SettingsModel::new(now),
                app_fonts(),
                size,
                now,
                SessionOptions {
                    initial_focus,
                    verify_ref,
                    on_frame: None,
                },
            )?)),
            SimScenario::Terminal => Ok(Self::Terminal(AppSession::with_options(
                storage,
                TerminalModel::new(now),
                app_fonts(),
                size,
                now,
                SessionOptions {
                    initial_focus,
                    verify_ref,
                    on_frame: Some(TerminalModel::record_completed_frame),
                },
            )?)),
        }
    }
    pub fn scenario(&self) -> SimScenario {
        match self {
            Self::Settings(_) => SimScenario::Settings,
            Self::Terminal(_) => SimScenario::Terminal,
        }
    }
    pub fn engine(&self) -> SimEngine<'_, 's> {
        match self {
            Self::Settings(s) => SimEngine::Settings(s.engine()),
            Self::Terminal(s) => SimEngine::Terminal(s.engine()),
        }
    }
    pub fn screen(&self) -> &MemoryScreen {
        match self {
            Self::Settings(s) => s.screen(),
            Self::Terminal(s) => s.screen(),
        }
    }
    pub fn snapshot(&self) -> &FrameSnapshot {
        match self {
            Self::Settings(s) => s.snapshot(),
            Self::Terminal(s) => s.snapshot(),
        }
    }
    pub fn png_for_frame(&self, id: Option<u64>) -> Result<(u64, &[u8]), FrameLookupError> {
        match self {
            Self::Settings(s) => s.png_for_frame(id),
            Self::Terminal(s) => s.png_for_frame(id),
        }
    }
    pub fn profile_json(&self) -> String {
        match self {
            Self::Settings(s) => s.profile_json(),
            Self::Terminal(s) => s.profile_json(),
        }
    }
    pub fn step(
        &mut self,
        now: InstantMs,
        input: Option<RawInput>,
        verify: bool,
    ) -> Result<&FrameSnapshot, String> {
        match self {
            Self::Settings(s) => s.step(now, input, verify),
            Self::Terminal(s) => s.step(now, input, verify),
        }
    }
    pub fn text(
        &mut self,
        now: InstantMs,
        input: TextInput<'_>,
        verify: bool,
    ) -> Result<&FrameSnapshot, String> {
        match self {
            Self::Settings(s) => s.text(now, input, verify),
            Self::Terminal(s) => s.text(now, input, verify),
        }
    }
    pub fn set_focused_pressed(
        &mut self,
        now: InstantMs,
        pressed: bool,
        verify: bool,
    ) -> Result<&FrameSnapshot, String> {
        match self {
            Self::Settings(s) => s.set_focused_pressed(now, pressed, verify),
            Self::Terminal(s) => s.set_focused_pressed(now, pressed, verify),
        }
    }
    pub fn apply_trace_op(
        &mut self,
        now: InstantMs,
        op: &TraceOp,
        verify: bool,
    ) -> Result<&FrameSnapshot, String> {
        match self {
            Self::Settings(s) => liuli_sim::trace::apply_trace_op(s, now, op.clone(), verify),
            Self::Terminal(s) => liuli_sim::trace::apply_trace_op(s, now, op.clone(), verify),
        }
    }
    pub fn active_tree(&self) -> &RetainedTree {
        match self.engine() {
            SimEngine::Settings(e) => e.active_tree(),
            SimEngine::Terminal(e) => e.active_tree(),
        }
    }

    pub fn active_commands(&self) -> &CommandList {
        match self.engine() {
            SimEngine::Settings(e) => e.active_commands(),
            SimEngine::Terminal(e) => e.active_commands(),
        }
    }

    pub fn focus(&self) -> &FocusState {
        match self.engine() {
            SimEngine::Settings(e) => e.focus(),
            SimEngine::Terminal(e) => e.focus(),
        }
    }

    pub fn pointer(&self) -> &PointerState {
        match self.engine() {
            SimEngine::Settings(e) => e.pointer(),
            SimEngine::Terminal(e) => e.pointer(),
        }
    }

    pub fn damage(&self) -> &DamageSet {
        match self.engine() {
            SimEngine::Settings(e) => e.damage(),
            SimEngine::Terminal(e) => e.damage(),
        }
    }

    pub fn fonts(&self) -> &FontSet<'static> {
        match self.engine() {
            SimEngine::Settings(e) => e.fonts(),
            SimEngine::Terminal(e) => e.fonts(),
        }
    }

    pub fn band_height(&self) -> u32 {
        match self.engine() {
            SimEngine::Settings(e) => e.band_height(),
            SimEngine::Terminal(e) => e.band_height(),
        }
    }

    pub fn last_metrics(&self) -> FrameMetrics {
        match self.engine() {
            SimEngine::Settings(e) => e.last_metrics(),
            SimEngine::Terminal(e) => e.last_metrics(),
        }
    }

    pub fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        match self.engine() {
            SimEngine::Settings(e) => e.next_wakeup(now, false),
            SimEngine::Terminal(e) => e.next_wakeup(now, false),
        }
    }

    pub fn select_terminal_page(
        &mut self,
        page: PageId,
        now: InstantMs,
        verify: bool,
    ) -> Result<&FrameSnapshot, String> {
        match self {
            Self::Terminal(s) => s.message(now, TerminalMsg::SelectPage(page), verify),
            Self::Settings(_) => Err("'page' op requires 'scenario terminal'".into()),
        }
    }
}

fn preview_state<A: App>(
    session: &AppSession<'_, '_, A>,
    paused: bool,
    rate: u32,
    fields: String,
) -> String {
    let s = session.snapshot();
    let focus = session.engine().focus();
    let status = match s.status {
        PresentStatus::Idle => "idle",
        PresentStatus::Pending => "pending",
        PresentStatus::Presented => "presented",
    };
    let wakeup = match s.wakeup {
        NextWakeup::Now => "now".to_string(),
        NextWakeup::OnEvent => "on_event".to_string(),
        NextWakeup::At(t) => format!("at:{}", t.0),
    };
    format!(
        r#"{{{fields},"frame_id":{},"last_completed_frame_id":{},"now_ms":{},"paused":{paused},"rate_x":{rate},"status":"{status}","focus_key":{},"editing":{},"wakeup":"{wakeup}","measured_nodes":{},"bands":{},"pixels_sent":{},"commands_replayed":{},"last_bands":{},"last_pixels":{},"damage":{},"band_rects":{}}}"#,
        s.frame_id,
        s.last_completed_frame_id,
        s.now_ms,
        focus.focused_key().map_or(0, |k| k.0),
        focus.editing,
        s.measured_nodes,
        s.bands,
        s.pixels_sent,
        s.commands_replayed,
        s.last_completed_metrics.bands,
        s.last_completed_metrics.pixels_sent,
        s.damage_json(),
        s.band_rects_json(),
    )
}

fn settings_state_json(
    session: &AppSession<'_, '_, SettingsApp>,
    paused: bool,
    rate: u32,
) -> String {
    let engine = session.engine();
    let m = engine.model();
    let scroll_y = engine
        .active_tree()
        .node_by_key(liuli_settings::keys::SCROLL)
        .map_or(0, |n| n.scroll_y);
    preview_state(
        session,
        paused,
        rate,
        format!(
            r#""scenario":"settings","page":"settings","brightness":{},"sound":{},"dark_theme":{},"live_monitoring":{},"temp_deci_c":{},"load_pct":0,"samples":0,"toast":"","modal_open":{},"scroll_y":{scroll_y}"#,
            m.brightness,
            m.sound_enabled,
            m.dark_theme,
            m.live_monitoring,
            m.temp_deci_c,
            m.reset_modal_open,
        ),
    )
}

fn terminal_state_json(
    session: &AppSession<'_, '_, TerminalApp>,
    paused: bool,
    rate: u32,
) -> String {
    let engine = session.engine();
    let m = engine.model();
    let page = match m.active_page {
        PageId::Dashboard => "dashboard",
        PageId::Settings => "settings",
        PageId::Diagnostics => "diagnostics",
    };
    let scroll_y = engine
        .active_tree()
        .node_by_key(m.active_page.scroll_key())
        .map_or(0, |n| n.scroll_y);
    let toast = m.toast.current().unwrap_or("");
    preview_state(
        session,
        paused,
        rate,
        format!(
            r#""scenario":"terminal","page":"{page}","brightness":{},"sound":{},"dark_theme":{},"live_monitoring":{},"temp_deci_c":{},"load_pct":{},"samples":{},"toast":"{toast}","modal_open":{},"scroll_y":{scroll_y}"#,
            m.settings.brightness,
            m.settings.sound_enabled,
            m.settings.dark_theme,
            m.settings.live_monitoring,
            m.settings.temp_deci_c,
            m.load_pct,
            m.temp_history.len(),
            m.settings.reset_modal_open,
        ),
    )
}

pub fn serve_scenario(
    server: &liuli_sim::preview::PreviewServer,
    scenario: SimScenario,
) -> Result<(), String> {
    let mut storage = Box::new(Storage::new());
    match SimSession::new(scenario, &mut storage, InstantMs(0), false)? {
        SimSession::Settings(mut session) => {
            server.serve_app_with_state(&mut session, settings_state_json)
        }
        SimSession::Terminal(mut session) => {
            server.serve_app_with_state(&mut session, terminal_state_json)
        }
    }
}

pub fn run_window(
    scenario: SimScenario,
    config: liuli_sim::window::WindowConfig,
) -> Result<(), String> {
    use liuli_sim::window::DesktopWindow;
    let mut storage = Box::new(Storage::new());
    match SimSession::new(scenario, &mut storage, InstantMs(0), false)? {
        SimSession::Settings(mut session) => DesktopWindow::run_app(&mut session, config),
        SimSession::Terminal(mut session) => DesktopWindow::run_app(&mut session, config),
    }
}
