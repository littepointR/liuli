#![no_std]
use liuli::prelude::*;
use liuli_settings::{
    DARK_THEME, SettingsMsg, TerminalApp, TerminalModel, TerminalMsg, pages, terminal_keys as k,
};
use liuli_settings::{
    terminal::{TerminalLayout, read_output},
    view::{PERCENT, SLIDER, SettingsInput, TEMPERATURE},
};

pub const TRACE: &[&[(u8, i16)]] = include!(concat!(env!("OUT_DIR"), "/trace.rs"));
pub struct Model {
    terminal: TerminalModel,
    width: u32,
    scale: u8,
    settings: bool,
    long_unit: bool,
    wrap: bool,
}
output_sources! {
    struct ReplayInput for Model {
        @start liuli_settings::terminal::TerminalInput::END;
        Width: u32 => width,
        Scale: u8 => scale,
        Settings: bool => settings,
        Wrap: bool => wrap,
        LongUnit: bool => long_unit,
    }
}
impl Model {
    pub fn new(width: u32, scale: u8) -> Self {
        let mut terminal = TerminalModel::new(InstantMs(0));
        terminal.settings.temp_deci_c = 230;
        Self {
            terminal,
            width,
            scale,
            settings: false,
            long_unit: false,
            wrap: false,
        }
    }
    fn apply(&mut self, events: &[(u8, i16)], now: InstantMs) -> Change {
        let mut changed = Change::Unchanged;
        for &(kind, v) in events {
            match kind {
                b'T' => {
                    changed = changed
                        .merge(SettingsInput::Temperature.set(&mut self.terminal.settings, v));
                }
                b'B' => {
                    changed = changed.merge(TerminalApp::update(
                        &mut self.terminal,
                        TerminalMsg::Settings(SettingsMsg::SetBrightness(v)),
                        now,
                    ));
                }
                b'P' | b'U' | b'W' => {
                    let flag = match kind {
                        b'P' => &mut self.settings,
                        b'U' => &mut self.long_unit,
                        _ => &mut self.wrap,
                    };
                    if *flag != (v != 0) {
                        changed = Change::View;
                    }
                    *flag = v != 0;
                }
                _ => unreachable!(),
            }
        }
        changed
    }
}
#[derive(Clone, PartialEq)]
pub struct Layout {
    terminal: TerminalLayout,
    width: u32,
    scale: u8,
    settings: bool,
    wrap: bool,
    long_unit: bool,
}
pub struct Bench;
pub const LONG_TEMP: Output = text_output!(
    [t = SettingsInput::Temperature.source()],
    "{}.{} degrees Celsius",
    t / 10,
    (t % 10).abs()
);
fn compact_row(
    m: &Layout,
    values: OutputValues<'_>,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let mut row = NodeProps::new();
    row.width = Length::Fill(1);
    row.height = Length::Content;
    row.gap = 2;
    ui.row(Key(80001), row, |ui| {
        let ink = Rgb565::new(31, 63, 31);
        ui.label(
            Key(80002),
            Props::new()
                .size(Length::Px(28), Length::Content)
                .font(FontId::Small12)
                .fg(ink)
                .text(if m.settings { "%" } else { "温度" }),
        )?;
        let mut l = NodeProps::new().font(FontId::Small12).fg(ink);
        l.height = Length::Content;
        l.text = TextRef::Static("");
        l.max_lines = if m.wrap || m.long_unit { 3 } else { 1 };
        l.width = Length::Px(if m.wrap {
            19
        } else if m.settings {
            34
        } else {
            68
        });
        ui.output(
            if m.settings {
                k::SET_VAL_BRIGHTNESS
            } else {
                k::DASH_TEMP_VAL
            },
            l,
            values,
            if m.settings {
                &PERCENT
            } else if m.long_unit {
                &LONG_TEMP
            } else {
                &TEMPERATURE
            },
        )?;
        if m.settings {
            let mut sl = NodeProps::new();
            sl.width = Length::Fill(1);
            sl.height = Length::Px(16);
            sl.min = 0;
            sl.max = 100;
            sl.step = 5;
            sl.bg = Some(Rgb565::new(3, 6, 3));
            sl.accent = Rgb565::new(31, 63, 31);
            sl.fg = sl.accent;
            ui.output(k::SET_SLIDER_BRIGHTNESS, sl, values, &SLIDER)?;
        }
        Ok(())
    })
}
impl App for Bench {
    type Model = Model;
    type ViewState = Layout;
    type Msg = usize;
    fn update(m: &mut Model, index: usize, now: InstantMs) -> Change {
        m.apply(TRACE[index], now)
    }
    fn on_action(_: &Model, _: UiAction) -> Option<usize> {
        None
    }
    const OUTPUT_VIEW: Option<OutputView<Model, Layout>> = Some(OutputView::tracked(
        layout_inputs!(
            [layout terminal = liuli_settings::terminal::TERMINAL_LAYOUT,
             width = ReplayInput::Width.source(), scale = ReplayInput::Scale.source(),
             settings = ReplayInput::Settings.source(), wrap = ReplayInput::Wrap.source(),
             long_unit = ReplayInput::LongUnit.source()],
            {
                let mut terminal = terminal;
                terminal.replay_wrap = wrap;
                terminal.replay_long_unit = long_unit;
                Layout { terminal, width, scale, settings, wrap, long_unit }
            }
        ),
        |m, s| {
            if s.index() < usize::from(liuli_settings::terminal::TerminalInput::END) {
                read_output(&m.terminal, s)
            } else {
                ReplayInput::read(m, s)
            }
        },
        build_layout,
    ));
}
fn build_layout(
    m: &Layout,
    values: OutputValues<'_>,
    out: &mut ViewBuilder<'_>,
) -> Result<(), BuildError> {
    let root = Props::new().bg(if m.scale == 2 {
        DARK_THEME.bg
    } else {
        Rgb565::new(0, 0, 0)
    });
    layout(Key(80000), root, move |ui| {
        if m.scale == 2 {
            return if m.settings {
                pages::settings::build_settings(&m.terminal, values, ui, &DARK_THEME)
            } else {
                pages::dashboard::build_dashboard(&m.terminal, values, ui, &DARK_THEME)
            };
        }
        let col = Props::new().size(Length::Fill(1), Length::Fill(1)).gap(1);
        ui.column(Key(80003), col, |ui| {
            compact_row(m, values, ui)?;
            let mut bar = NodeProps::new();
            bar.width = Length::Fill(1);
            bar.height = Length::Px(6);
            ui.row(Key(80004), bar, |ui| {
                let count = if m.scale == 0 {
                    10
                } else if m.width == 800 {
                    100
                } else {
                    40
                };
                for i in 0..count - if m.settings { 7 } else { 6 } {
                    let mut p = NodeProps::new();
                    p.width = Length::Fill(1);
                    p.height = Length::Px(if i % 2 == 0 { 3 } else { 6 });
                    p.bg = Some(Rgb565::new(24, 46, 24));
                    ui.stack(Key(81000 + i), p, |_| Ok(()))?;
                }
                Ok(())
            })
        })
    })
    .build(out)
}
pub type Ui<'a> = Engine<'a, 'static, Bench>;
pub struct Binding;
impl Binding {
    pub fn new() -> Self {
        Self
    }
    pub fn frame(
        &mut self,
        ui: &mut Ui<'_>,
        index: usize,
        now: InstantMs,
    ) -> Result<(), BuildError> {
        ui.try_message(index, now, false).map_err(|e| match e {
            TransactionError::Build(b) => b,
            _ => panic!(),
        })
    }
}
pub fn mount(s: &mut Storage, w: u32, h: u32, scale: u8) -> Ui<'_> {
    let mut ui = Ui::new_in_place_with_profile(
        s,
        Model::new(w, scale),
        liuli_settings::app_fonts(),
        Rect::new(0, 0, w, h),
        InstantMs(0),
        InputProfile::TOUCH_ONLY,
    )
    .unwrap();
    ui.set_band_height(8);
    ui
}
