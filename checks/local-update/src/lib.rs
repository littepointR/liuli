#![no_std]
use core::fmt::{self, Write};
use liuli::prelude::*;
use liuli_settings::{
    DARK_THEME, SettingsMsg, TerminalApp, TerminalModel, TerminalMsg, pages, terminal_keys as k,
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
    fn native(&self) -> bool {
        self.scale == 2
    }
    fn label(&self) -> Key {
        if self.settings {
            k::SET_VAL_BRIGHTNESS
        } else {
            k::DASH_TEMP_VAL
        }
    }
    fn temperature(&self, out: &mut impl Write) -> fmt::Result {
        let t = self.terminal.settings.temp_deci_c;
        write!(
            out,
            "{}.{:01} {}",
            t / 10,
            (t % 10).abs(),
            if self.long_unit {
                "degrees Celsius"
            } else {
                "°C"
            }
        )
    }
    fn properties(&self, out: &mut impl Write) -> fmt::Result {
        if self.settings {
            write!(out, "{:>3}%", self.terminal.settings.brightness)
        } else {
            self.temperature(out)
        }
    }
    fn apply(&mut self, events: &[(u8, i16)], now: InstantMs) -> (bool, bool) {
        let mut dirty = false;
        let mut shape = false;
        for &(kind, v) in events {
            match kind {
                b'T' => {
                    dirty |= self.terminal.settings.temp_deci_c != v;
                    self.terminal.settings.temp_deci_c = v;
                }
                b'B' => {
                    dirty |= TerminalApp::update(
                        &mut self.terminal,
                        TerminalMsg::Settings(SettingsMsg::SetBrightness(v)),
                        now,
                    ) == Change::View;
                }
                b'P' | b'U' | b'W' => {
                    let flag = match kind {
                        b'P' => &mut self.settings,
                        b'U' => &mut self.long_unit,
                        _ => &mut self.wrap,
                    };
                    shape |= *flag != (v != 0);
                    *flag = v != 0;
                    self.terminal.abc_long_unit = self.long_unit;
                    self.terminal.abc_wrap = self.wrap;
                }
                _ => unreachable!(),
            }
        }
        (dirty || shape, shape)
    }
}
#[derive(Default)]
struct Buf {
    bytes: [u8; 32],
    len: usize,
}
impl Write for Buf {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let end = self.len + s.len();
        self.bytes
            .get_mut(self.len..end)
            .ok_or(fmt::Error)?
            .copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}
impl Buf {
    fn text(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap()
    }
}
pub struct Bench;
fn compact_row(m: &Model, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
    let mut row = NodeProps::new();
    row.width = Length::Fill(1);
    row.height = Length::Content;
    row.gap = 2;
    ui.row(Key(80001), row, |ui| {
        let mut l = NodeProps::new();
        l.font = FontId::Small12;
        l.fg = Rgb565::new(31, 63, 31);
        l.text = TextRef::Static(if m.settings { "%" } else { "温度" });
        l.width = Length::Px(28);
        l.height = Length::Content;
        ui.label(Key(80002), l)?;
        let mut buf = Buf::default();
        m.properties(&mut buf).unwrap();
        l.text = ui.text_dyn(buf.text())?;
        l.max_lines = if m.wrap || m.long_unit { 3 } else { 1 };
        l.width = Length::Px(if m.wrap {
            19
        } else if m.settings {
            34
        } else {
            68
        });
        ui.label(m.label(), l)?;
        if m.settings {
            let mut sl = NodeProps::new();
            sl.width = Length::Fill(1);
            sl.height = Length::Px(16);
            sl.min = 0;
            sl.max = 100;
            sl.step = 5;
            sl.value = m.terminal.settings.brightness;
            sl.bg = Some(Rgb565::new(3, 6, 3));
            sl.accent = Rgb565::new(31, 63, 31);
            sl.fg = sl.accent;
            ui.slider(k::SET_SLIDER_BRIGHTNESS, sl)?;
        }
        Ok(())
    })
}
fn subtree(m: &Model, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
    if !m.native() {
        return compact_row(m, ui);
    }
    if m.settings {
        return pages::settings::brightness_row(&m.terminal, ui, &DARK_THEME);
    }
    let mut card = NodeProps::new();
    card.width = Length::Fill(1);
    card.height = Length::Fill(1);
    card.padding = EdgeInsets::symmetric(8, 4);
    card.gap = 2;
    card.bg = Some(DARK_THEME.surface);
    card.border_color = Some(DARK_THEME.border);
    card.border_width = 1;
    card.radius = 6;
    pages::dashboard::temperature_card(&m.terminal, ui, &DARK_THEME, card)
}
impl App for Bench {
    type Model = Model;
    type Msg = ();
    fn update(_: &mut Model, _: (), _: InstantMs) -> Change {
        Change::Unchanged
    }
    fn on_action(_: &Model, _: UiAction) -> Option<()> {
        None
    }
    fn view(m: &Model) -> impl Scene {
        let root = NodeProps::new().bg(if m.native() {
            DARK_THEME.bg
        } else {
            Rgb565::new(0, 0, 0)
        });
        layout(Key(80000), root, move |ui| {
            if m.native() {
                return if m.settings {
                    pages::settings::build_settings(&m.terminal, ui, &DARK_THEME)
                } else {
                    pages::dashboard::build_dashboard(&m.terminal, ui, &DARK_THEME)
                };
            }
            let mut col = NodeProps::new();
            col.width = Length::Fill(1);
            col.height = Length::Fill(1);
            col.gap = 1;
            ui.column(Key(80003), col, |ui| {
                compact_row(m, ui)?;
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
    }
}
pub type Ui<'a> = Engine<'a, 'static, Bench>;
pub struct Binding {
    #[cfg(any(update_b, update_c))]
    slots: (u32, usize, Option<usize>),
}
impl Binding {
    pub fn new() -> Self {
        Self {
            #[cfg(any(update_b, update_c))]
            slots: (u32::MAX, 0, None),
        }
    }
    pub fn frame(
        &mut self,
        ui: &mut Ui<'_>,
        index: usize,
        now: InstantMs,
    ) -> Result<(), BuildError> {
        let (dirty, shape) = ui.try_model_mut().unwrap().apply(TRACE[index], now);
        if !dirty {
            return Ok(());
        }
        #[cfg(any(update_b, update_c))]
        if !shape {
            if self.slots.0 != ui.scene_version() {
                let t = ui.active_tree();
                self.slots = (
                    ui.scene_version(),
                    t.find_slot_by_key(ui.model().label()).unwrap() as usize,
                    t.find_slot_by_key(k::SET_SLIDER_BRIGHTNESS)
                        .map(usize::from),
                );
            }
            #[cfg(update_b)]
            {
                ui.abc_subtree(|m, vb| vb.root(Key(82000), NodeProps::new(), |ui| subtree(m, ui)))?;
                return ui.abc_apply(self.slots.1, self.slots.2, "", 0, now);
            }
            #[cfg(update_c)]
            {
                let mut buf = Buf::default();
                ui.model().properties(&mut buf).unwrap();
                return ui.abc_apply(
                    self.slots.1,
                    self.slots.2,
                    buf.text(),
                    ui.model().terminal.settings.brightness,
                    now,
                );
            }
        }
        ui.commit_view(now).map_err(|e| match e {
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
