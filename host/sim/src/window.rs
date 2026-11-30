use core::convert::Infallible;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use embedded_graphics::Pixel;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::{OriginDimensions, Size as EgSize};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::pixelcolor::raw::RawU16;
use embedded_graphics::primitives::Rectangle;
use liuli::core::color::rgb565_to_gray8;
use liuli::core::focus::{active_scope_root, hit_test_in_scope};
use liuli::core::layout::TextMeasurer;
use liuli::prelude::*;
use liuli::render::DisplaySink;
use liuli::text::FontProvider;
use liuli::text::misc_fixed::MEDIUM_6X10;

use crate::clock::ClockController;
use crate::image::rgb565_to_rgb8;
use crate::screen::MemoryScreen;
use crate::session::AppSession;
#[cfg(feature = "demos")]
use crate::sim::{SimScenario, SimSession};
use crate::window_os::{ImeRect, NativeWindow, OsEvent, OsKey, is_text_input_char};

const HUD_HEIGHT_PX: u32 = 28;
const MIN_WINDOW_WIDTH: u32 = 440;
const B1_DEBOUNCE_MS: u64 = 30;
const B1_SHORT_MAX_MS: u64 = 600;
const B1_MID_MAX_MS: u64 = 2000;
const WHITE_LEVEL: u8 = 48;
const MAX_TRACE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub enum DisplayFilter {
    #[default]
    Rgb565,
    OledWhite,
    OledCyan,
    OledAmber,
    LcdReflective,
    EInkPaper,
}

impl DisplayFilter {
    pub const ALL: [Self; 6] = [
        Self::Rgb565,
        Self::OledWhite,
        Self::OledCyan,
        Self::OledAmber,
        Self::LcdReflective,
        Self::EInkPaper,
    ];

    pub fn from_name(name: &str) -> Result<Self, String> {
        match name.trim().to_ascii_lowercase().as_str() {
            "rgb565" | "rgb" | "color" => Ok(Self::Rgb565),
            "oled" | "oled-white" | "white" | "mono" => Ok(Self::OledWhite),
            "oled-cyan" | "cyan" => Ok(Self::OledCyan),
            "oled-amber" | "amber" | "yellow" => Ok(Self::OledAmber),
            "lcd" | "lcd-reflective" | "st7565" => Ok(Self::LcdReflective),
            "eink" | "eink-paper" | "paper" => Ok(Self::EInkPaper),
            other => Err(format!(
                "unknown filter '{other}'; expected rgb565, oled, oled-cyan, oled-amber, lcd, or eink"
            )),
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Rgb565 => Self::OledWhite,
            Self::OledWhite => Self::OledCyan,
            Self::OledCyan => Self::OledAmber,
            Self::OledAmber => Self::LcdReflective,
            Self::LcdReflective => Self::EInkPaper,
            Self::EInkPaper => Self::Rgb565,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Rgb565 => "RGB",
            Self::OledWhite => "OLED",
            Self::OledCyan => "CYAN",
            Self::OledAmber => "AMBR",
            Self::LcdReflective => "LCD",
            Self::EInkPaper => "EINK",
        }
    }

    pub const fn is_emissive_oled(self) -> bool {
        matches!(self, Self::OledWhite | Self::OledCyan | Self::OledAmber)
    }

    #[inline]
    pub fn map_word(self, raw: u16) -> u32 {
        let (on, off) = match self {
            Self::Rgb565 => {
                let [r, g, b] = rgb565_to_rgb8(raw);
                return ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
            }
            Self::OledWhite => (0x00F4_F7FA, 0x0005_070A),
            Self::OledCyan => (0x002F_E8FF, 0x0004_0B0E),
            Self::OledAmber => (0x00FF_B830, 0x000E_0903),
            Self::LcdReflective => (0x00D5_E2C8, 0x0018_261B),
            Self::EInkPaper => (0x00EC_E9E0, 0x0016_1616),
        };
        if rgb565_to_gray8(Rgb565::from(RawU16::new(raw))).0 >= WHITE_LEVEL {
            on
        } else {
            off
        }
    }
}

#[derive(Clone, Eq, PartialEq, Debug)]
pub struct WindowConfig {
    pub title: String,
    pub scale: u32,
    pub filter: DisplayFilter,
    pub show_hud: bool,
    pub show_damage: bool,
    pub show_inspector: bool,
    pub auto_close_ms: Option<u64>,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self::new("liuli Simulator")
    }
}

impl WindowConfig {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            scale: 0,
            filter: DisplayFilter::Rgb565,
            show_hud: true,
            show_damage: false,
            show_inspector: false,
            auto_close_ms: None,
        }
    }

    pub fn with_scale(mut self, scale: u32) -> Self {
        self.scale = scale;
        self
    }

    pub const fn with_filter(mut self, filter: DisplayFilter) -> Self {
        self.filter = filter;
        self
    }

    pub const fn with_hud(mut self, show_hud: bool) -> Self {
        self.show_hud = show_hud;
        self
    }

    pub const fn with_damage(mut self, show_damage: bool) -> Self {
        self.show_damage = show_damage;
        self
    }

    pub const fn with_inspector(mut self, show_inspector: bool) -> Self {
        self.show_inspector = show_inspector;
        self
    }

    pub const fn with_auto_close_ms(mut self, ms: Option<u64>) -> Self {
        self.auto_close_ms = ms;
        self
    }

    pub fn recommended_scale(panel_w: u32, panel_h: u32) -> u32 {
        let pw = panel_w.max(1);
        let ph = panel_h.max(1);
        let max_fit = (780 / pw).min(680 / ph);
        let min_legible = if ph * 2 <= 960 {
            440u32.div_ceil(pw)
        } else {
            1
        };
        max_fit.max(min_legible).clamp(1, 6)
    }

    pub fn initial_client_size(&self, panel_w: u32, panel_h: u32) -> (u32, u32) {
        let scale = if self.scale == 0 {
            Self::recommended_scale(panel_w, panel_h)
        } else {
            self.scale.clamp(1, 16)
        };
        let min_w = if self.show_hud { MIN_WINDOW_WIDTH } else { 1 };
        let w = (panel_w.max(1) * scale).max(min_w);
        let h = panel_h.max(1) * scale + if self.show_hud { HUD_HEIGHT_PX } else { 0 };
        (w, h)
    }
}

/// Hardware-faithful emulator of a single momentary button (matching STM32U545 PC13 B1).
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct B1Emulator {
    raw_down: bool,
    pressed_debounced: bool,
    edge_at: Option<InstantMs>,
    down_at: Option<InstantMs>,
    released_at: Option<InstantMs>,
}

impl B1Emulator {
    pub const fn new() -> Self {
        Self {
            raw_down: false,
            pressed_debounced: false,
            edge_at: None,
            down_at: None,
            released_at: None,
        }
    }

    pub const fn is_pressed(&self) -> bool {
        self.pressed_debounced
    }

    pub const fn is_debouncing(&self) -> bool {
        self.edge_at.is_some()
    }

    /// Sample raw button level at `now`. Returns `(debounced_pressed_changed, release_action)`.
    pub fn sample(
        &mut self,
        raw_pressed: bool,
        now: InstantMs,
    ) -> (Option<bool>, Option<RawInput>) {
        if raw_pressed != self.raw_down {
            self.raw_down = raw_pressed;
            self.edge_at = Some(now);
        }
        let mut press_changed = None;
        let mut action = None;
        if let Some(edge) = self.edge_at
            && now.0.saturating_sub(edge.0) >= B1_DEBOUNCE_MS
        {
            self.edge_at = None;
            if self.raw_down && !self.pressed_debounced {
                self.pressed_debounced = true;
                self.down_at = Some(now);
                self.released_at = None;
                press_changed = Some(true);
            } else if !self.raw_down && self.pressed_debounced {
                self.pressed_debounced = false;
                self.released_at = Some(now);
                press_changed = Some(false);
                if let Some(down) = self.down_at.take() {
                    let held = now.0.saturating_sub(down.0);
                    action = Some(if held < B1_SHORT_MAX_MS {
                        RawInput::Nav(NavDir::Next)
                    } else if held < B1_MID_MAX_MS {
                        RawInput::Activate
                    } else {
                        RawInput::Back
                    });
                }
            }
        }
        (press_changed, action)
    }

    pub fn next_deadline(&self) -> NextWakeup {
        match self.edge_at {
            Some(edge) => NextWakeup::At(edge.saturating_add(B1_DEBOUNCE_MS)),
            None => NextWakeup::OnEvent,
        }
    }

    pub fn hold_duration_ms(&self, now: InstantMs) -> Option<u64> {
        if self.pressed_debounced {
            self.down_at.map(|d| now.0.saturating_sub(d.0))
        } else {
            None
        }
    }
}

/// `DisplaySink` + `DrawTarget` backing native window presentation.
pub struct WindowFramebuffer {
    screen: MemoryScreen,
    dirty_bands: Vec<Rect>,
    frames: u64,
}

impl WindowFramebuffer {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            screen: MemoryScreen::new(width.max(1), height.max(1)),
            dirty_bands: Vec::new(),
            frames: 0,
        }
    }

    pub fn screen(&self) -> &MemoryScreen {
        &self.screen
    }

    pub fn width(&self) -> u32 {
        self.screen.width()
    }

    pub fn height(&self) -> u32 {
        self.screen.height()
    }

    pub fn frames(&self) -> u64 {
        self.frames
    }

    pub fn take_dirty_bands(&mut self) -> Vec<Rect> {
        core::mem::take(&mut self.dirty_bands)
    }
}

impl OriginDimensions for WindowFramebuffer {
    fn size(&self) -> EgSize {
        EgSize::new(self.screen.width(), self.screen.height())
    }
}

impl DrawTarget for WindowFramebuffer {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        self.screen.draw_iter(pixels)
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        self.screen.fill_solid(area, color)
    }
}

impl DisplaySink for WindowFramebuffer {
    type Error = Infallible;

    fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), Self::Error> {
        self.screen.flush_rect(rect, pixels)?;
        if !rect.is_empty() {
            self.dirty_bands.push(rect);
        }
        Ok(())
    }

    fn finish_frame(&mut self) -> Result<(), Self::Error> {
        self.frames = self.frames.saturating_add(1);
        Ok(())
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum HudButton {
    B1,
    Prev,
    Ok,
    Next,
    Back,
    Filter,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum ClientHit {
    Panel(Point),
    Hud(HudButton),
    None,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct ViewportLayout {
    pub client_w: u32,
    pub client_h: u32,
    pub panel_w: u32,
    pub panel_h: u32,
    pub dest: Rect,
    pub hud: Option<Rect>,
    pub scale: u32,
    pub hud_scale: u32,
}

impl ViewportLayout {
    pub fn compute(
        client_w: u32,
        client_h: u32,
        panel_w: u32,
        panel_h: u32,
        show_hud: bool,
    ) -> Self {
        Self::compute_with_dpi(client_w, client_h, panel_w, panel_h, show_hud, 1)
    }

    pub fn compute_with_dpi(
        client_w: u32,
        client_h: u32,
        panel_w: u32,
        panel_h: u32,
        show_hud: bool,
        dpi_scale: u32,
    ) -> Self {
        let cw = client_w.max(1);
        let ch = client_h.max(1);
        let pw = panel_w.max(1);
        let ph = panel_h.max(1);
        let hs = dpi_scale.clamp(1, 4);
        let hud_h = if show_hud && ch > (HUD_HEIGHT_PX + 16) * hs {
            HUD_HEIGHT_PX * hs
        } else {
            0
        };
        let avail_h = ch.saturating_sub(hud_h).max(1);
        let scale = (cw / pw).min(avail_h / ph);
        let (dest_w, dest_h, int_scale) = if scale >= 1 {
            (pw * scale, ph * scale, scale)
        } else {
            // Fit proportionally while keeping aspect ratio inside reduced windows.
            if cw * ph <= avail_h * pw {
                (cw, ((cw * ph) / pw).max(1), 0)
            } else {
                (((avail_h * pw) / ph).max(1), avail_h, 0)
            }
        };
        let x = ((cw - dest_w) / 2) as i32;
        let y = ((avail_h - dest_h) / 2) as i32;
        let hud = (hud_h > 0).then(|| Rect::new(0, avail_h as i32, cw, hud_h));
        Self {
            client_w: cw,
            client_h: ch,
            panel_w: pw,
            panel_h: ph,
            dest: Rect::new(x, y, dest_w, dest_h),
            hud,
            scale: int_scale,
            hud_scale: hs,
        }
    }

    pub fn hud_buttons(&self) -> [(HudButton, Rect, &'static str); 6] {
        let Some(hud) = self.hud else {
            return [(HudButton::B1, Rect::ZERO, ""); 6];
        };
        let hs = self.hud_scale.max(1);
        let y = hud.y + (4 * hs) as i32;
        let h = hud.h.saturating_sub(8 * hs);
        let defs = [
            (HudButton::B1, 34u32, "B1"),
            (HudButton::Prev, 22, "<"),
            (HudButton::Ok, 26, "OK"),
            (HudButton::Next, 22, ">"),
            (HudButton::Back, 28, "Bk"),
            (HudButton::Filter, 46, "Mode"),
        ];
        let mut out = [(HudButton::B1, Rect::ZERO, ""); 6];
        let mut x = (6 * hs) as i32;
        for (i, (id, w, label)) in defs.into_iter().enumerate() {
            let bw = w * hs;
            out[i] = (id, Rect::new(x, y, bw, h), label);
            x += (bw + 4 * hs) as i32;
        }
        out
    }

    pub fn hit_test(&self, x: i32, y: i32) -> ClientHit {
        if self.hud.is_some() {
            for (btn, rect, _) in self.hud_buttons() {
                if rect.contains_point(Point::new(x, y)) {
                    return ClientHit::Hud(btn);
                }
            }
        }
        if self.dest.w > 0 && self.dest.h > 0 && self.dest.contains_point(Point::new(x, y)) {
            let lx =
                (((x - self.dest.x) as i64) * i64::from(self.panel_w)) / i64::from(self.dest.w);
            let ly =
                (((y - self.dest.y) as i64) * i64::from(self.panel_h)) / i64::from(self.dest.h);
            return ClientHit::Panel(Point::new(
                lx.clamp(0, i64::from(self.panel_w - 1)) as i32,
                ly.clamp(0, i64::from(self.panel_h - 1)) as i32,
            ));
        }
        ClientHit::None
    }
}

pub struct HudStatus<'a> {
    pub filter: DisplayFilter,
    pub frame_id: u64,
    pub now_ms: u64,
    pub paused: bool,
    pub rate: u32,
    pub b1_hold_ms: Option<u64>,
    pub b1_down: bool,
    pub focus_rect: Option<Rect>,
    pub hover_rect: Option<Rect>,
    pub damage: &'a [Rect],
}

pub struct WindowCompositor {
    buf: Vec<u32>,
    mapped: Vec<u32>,
}

impl Default for WindowCompositor {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowCompositor {
    pub const fn new() -> Self {
        Self {
            buf: Vec::new(),
            mapped: Vec::new(),
        }
    }

    pub fn pixels(&self) -> &[u32] {
        &self.buf
    }

    pub fn compose(
        &mut self,
        layout: &ViewportLayout,
        words: &[u16],
        status: &HudStatus<'_>,
    ) -> &[u32] {
        self.compose_with_bands(layout, words, status, &[])
    }

    pub fn compose_with_bands(
        &mut self,
        layout: &ViewportLayout,
        words: &[u16],
        status: &HudStatus<'_>,
        bands: &[Rect],
    ) -> &[u32] {
        let cw = layout.client_w as usize;
        let ch = layout.client_h as usize;
        let pw = layout.panel_w as usize;
        let ph = layout.panel_h as usize;
        let hs = layout.hud_scale.max(1) as i32;
        self.buf.resize(cw * ch, 0x0010_1318);
        self.buf.fill(0x0010_1318);

        self.mapped.resize(pw * ph, 0);
        for (dst, &w) in self.mapped.iter_mut().zip(words.iter()) {
            *dst = status.filter.map_word(w);
        }

        // Crisp bezel around the emulated physical panel.
        self.draw_rect_outline_thick(
            layout.dest.x - 1,
            layout.dest.y - 1,
            layout.dest.w as i32 + 2,
            layout.dest.h as i32 + 2,
            cw,
            ch,
            1,
            0x0033_3E4F,
        );

        let grid = status.filter.is_emissive_oled() && layout.scale >= 4;
        for dy in 0..layout.dest.h as i32 {
            let py = ((i64::from(dy) * ph as i64) / i64::from(layout.dest.h)) as usize;
            let row_border = grid && ((dy + 1) % layout.scale as i32 == 0);
            let dst_y = (layout.dest.y + dy) as usize;
            if dst_y >= ch {
                continue;
            }
            let dst_row = &mut self.buf[dst_y * cw..dst_y * cw + cw];
            let src_row = &self.mapped[py * pw..(py + 1) * pw];
            if layout.scale >= 1 {
                let s = layout.scale as usize;
                for (px, &color) in src_row.iter().enumerate() {
                    let dimmed = dim_rgb32(color);
                    let row_col = if row_border { dimmed } else { color };
                    let x0 = layout.dest.x as usize + px * s;
                    for sub in 0..s {
                        let gx = x0 + sub;
                        if gx < cw {
                            dst_row[gx] = if grid && sub + 1 == s {
                                dimmed
                            } else {
                                row_col
                            };
                        }
                    }
                }
            } else {
                for dx in 0..layout.dest.w as i32 {
                    let px = ((i64::from(dx) * pw as i64) / i64::from(layout.dest.w)) as usize;
                    let gx = (layout.dest.x + dx) as usize;
                    if gx < cw {
                        dst_row[gx] = src_row[px];
                    }
                }
            }
        }

        for &r in bands {
            let mapped = scale_panel_rect(layout, r);
            self.draw_rect_outline_thick(
                mapped.x,
                mapped.y,
                mapped.w as i32,
                mapped.h as i32,
                cw,
                ch,
                hs,
                0x0000_DCFF,
            );
        }
        for &r in status.damage {
            let mapped = scale_panel_rect(layout, r);
            self.draw_rect_outline_thick(
                mapped.x,
                mapped.y,
                mapped.w as i32,
                mapped.h as i32,
                cw,
                ch,
                hs,
                0x00FF_38B8,
            );
        }
        if let Some(r) = status.hover_rect {
            let mapped = scale_panel_rect(layout, r);
            self.draw_rect_outline_thick(
                mapped.x,
                mapped.y,
                mapped.w as i32,
                mapped.h as i32,
                cw,
                ch,
                hs,
                0x00FF_D838,
            );
        }
        if let Some(r) = status.focus_rect {
            let mapped = scale_panel_rect(layout, r);
            self.draw_rect_outline_thick(
                mapped.x,
                mapped.y,
                mapped.w as i32,
                mapped.h as i32,
                cw,
                ch,
                hs,
                0x0028_E0FF,
            );
        }

        if let Some(hud) = layout.hud {
            self.fill_rect(
                hud.x,
                hud.y,
                hud.w as i32,
                hud.h as i32,
                cw,
                ch,
                0x001B_222C,
            );
            self.fill_rect(hud.x, hud.y, hud.w as i32, hs, cw, ch, 0x002D_3848);
            let mut right_edge = 6 * hs;
            for (btn, rect, text) in layout.hud_buttons() {
                right_edge = rect.x + rect.w as i32;
                let active = btn == HudButton::B1 && status.b1_down;
                let bg = if active {
                    0x003B_82F6
                } else if btn == HudButton::Filter {
                    0x0028_3445
                } else {
                    0x0024_2D3A
                };
                let border = if active { 0x0093_C5FD } else { 0x003A_485C };
                let label = if btn == HudButton::Filter {
                    status.filter.label()
                } else {
                    text
                };
                self.fill_rect(rect.x, rect.y, rect.w as i32, rect.h as i32, cw, ch, bg);
                self.draw_rect_outline_thick(
                    rect.x,
                    rect.y,
                    rect.w as i32,
                    rect.h as i32,
                    cw,
                    ch,
                    hs,
                    border,
                );
                let tw = (label.len() as i32) * 6 * hs;
                let tx = rect.x + ((rect.w as i32 - tw) / 2).max(2 * hs);
                let ty = rect.y + ((rect.h as i32 - 10 * hs) / 2).max(hs);
                self.draw_text_clipped_scaled(tx, ty, label, cw, ch, cw as i32, hs, 0x00E6_EDF5);
            }

            let info = if let Some(held) = status.b1_hold_ms {
                let kind = if held < B1_SHORT_MAX_MS {
                    "Next"
                } else if held < B1_MID_MAX_MS {
                    "Act"
                } else {
                    "Back"
                };
                format!(
                    "B1 {held}ms->{kind} | #{} {}x",
                    status.frame_id, status.rate
                )
            } else if status.paused {
                format!(
                    "{}x{} | PAUSE {}x | #{}",
                    layout.panel_w, layout.panel_h, status.rate, status.frame_id
                )
            } else {
                format!(
                    "{}x{} {}x | #{} {}ms | F1:HUD F2:Mode F6:B1 F8:Trace",
                    layout.panel_w,
                    layout.panel_h,
                    layout.scale.max(1),
                    status.frame_id,
                    status.now_ms
                )
            };
            let tx = right_edge + 10 * hs;
            if tx + 24 * hs < cw as i32 {
                self.draw_text_clipped_scaled(
                    tx,
                    hud.y + 9 * hs,
                    &info,
                    cw,
                    ch,
                    cw as i32 - 6 * hs,
                    hs,
                    0x009D_B0C9,
                );
            }
        }

        &self.buf
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, cw: usize, ch: usize, color: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let x1 = (x + w).clamp(0, cw as i32) as usize;
        let y1 = (y + h).clamp(0, ch as i32) as usize;
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        for yy in y0..y1 {
            self.buf[yy * cw + x0..yy * cw + x1].fill(color);
        }
    }

    fn draw_rect_outline_thick(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        cw: usize,
        ch: usize,
        thickness: i32,
        color: u32,
    ) {
        if w <= 0 || h <= 0 {
            return;
        }
        let t = thickness.max(1).min(w).min(h);
        self.fill_rect(x, y, w, t, cw, ch, color);
        self.fill_rect(x, y + h - t, w, t, cw, ch, color);
        self.fill_rect(x, y, t, h, cw, ch, color);
        self.fill_rect(x + w - t, y, t, h, cw, ch, color);
    }

    fn draw_text_clipped_scaled(
        &mut self,
        x: i32,
        y: i32,
        text: &str,
        cw: usize,
        ch: usize,
        max_x: i32,
        scale: i32,
        color: u32,
    ) {
        let font = MEDIUM_6X10;
        let s = scale.max(1);
        let mut pen_x = x;
        for c in text.chars() {
            if pen_x + 6 * s > max_x {
                break;
            }
            let (glyph, _) = font.lookup_or_fallback(c);
            let m = glyph.metrics;
            let gx = pen_x + i32::from(m.bearing_x) * s;
            let gy = y + (i32::from(font.ascent()) - i32::from(m.bearing_y)) * s;
            let stride = usize::from(m.width).div_ceil(8);
            for row in 0..usize::from(m.height) {
                let yy = gy + (row as i32) * s;
                if yy + s <= 0 || yy >= ch as i32 {
                    continue;
                }
                for col in 0..usize::from(m.width) {
                    let xx = gx + (col as i32) * s;
                    if xx + s <= 0 || xx >= max_x.min(cw as i32) {
                        continue;
                    }
                    if glyph.data[row * stride + col / 8] & (0x80 >> (col % 8)) != 0 {
                        if s == 1 {
                            self.buf[yy as usize * cw + xx as usize] = color;
                        } else {
                            self.fill_rect(xx, yy, s, s, cw.min(max_x.max(0) as usize), ch, color);
                        }
                    }
                }
            }
            let adv = if font.advance_is_q2() {
                i32::from(m.advance) / 4
            } else {
                i32::from(m.advance)
            };
            pen_x += adv.max(1) * s;
        }
    }
}

#[inline]
fn dim_rgb32(c: u32) -> u32 {
    let r = (((c >> 16) & 0xFF) * 3) / 4;
    let g = (((c >> 8) & 0xFF) * 3) / 4;
    let b = ((c & 0xFF) * 3) / 4;
    (r << 16) | (g << 8) | b
}

fn scale_panel_rect(layout: &ViewportLayout, r: Rect) -> Rect {
    let pw = i64::from(layout.panel_w);
    let ph = i64::from(layout.panel_h);
    let dw = i64::from(layout.dest.w);
    let dh = i64::from(layout.dest.h);
    let x0 = layout.dest.x + ((i64::from(r.x) * dw) / pw) as i32;
    let y0 = layout.dest.y + ((i64::from(r.y) * dh) / ph) as i32;
    let x1 = layout.dest.x + (((r.right64() * dw) + pw - 1) / pw) as i32;
    let y1 = layout.dest.y + (((r.bottom64() * dh) + ph - 1) / ph) as i32;
    Rect::new(x0, y0, (x1 - x0).max(1) as u32, (y1 - y0).max(1) as u32)
}

/// Board-compatible native window `DisplaySink` backend for bare `Engine` loops.
pub struct DesktopBackend {
    native: NativeWindow,
    fb: WindowFramebuffer,
    compositor: WindowCompositor,
    config: WindowConfig,
    layout: ViewportLayout,
    events: Vec<OsEvent>,
    needs_compose: bool,
    filter_hud_damage: Vec<Rect>,
    last_bands: Vec<Rect>,
    dpi_scale: u32,
    status_focus: Option<Rect>,
    status_hover: Option<Rect>,
    status_b1_hold_ms: Option<u64>,
    status_b1_down: bool,
    status_paused: bool,
    status_rate: u32,
    status_now_ms: u64,
}

impl DesktopBackend {
    pub fn open(panel_w: u32, panel_h: u32, config: WindowConfig) -> Result<Self, String> {
        let (cw, ch) = config.initial_client_size(panel_w, panel_h);
        let native = NativeWindow::open(&config.title, cw, ch)?;
        let (actual_w, actual_h) = native.client_size();
        let dpi_scale = native.dpi_scale();
        let layout = ViewportLayout::compute_with_dpi(
            actual_w,
            actual_h,
            panel_w,
            panel_h,
            config.show_hud,
            dpi_scale,
        );
        Ok(Self {
            native,
            fb: WindowFramebuffer::new(panel_w, panel_h),
            compositor: WindowCompositor::new(),
            config,
            layout,
            events: Vec::new(),
            needs_compose: true,
            filter_hud_damage: Vec::new(),
            last_bands: Vec::new(),
            dpi_scale,
            status_focus: None,
            status_hover: None,
            status_b1_hold_ms: None,
            status_b1_down: false,
            status_paused: false,
            status_rate: 1,
            status_now_ms: 0,
        })
    }

    pub fn config(&self) -> &WindowConfig {
        &self.config
    }

    pub fn framebuffer(&self) -> &WindowFramebuffer {
        &self.fb
    }

    pub fn layout(&self) -> &ViewportLayout {
        &self.layout
    }

    pub fn present_now(&mut self) {
        let (damage_slice, bands_slice) = if self.config.show_damage {
            (
                self.filter_hud_damage.as_slice(),
                self.last_bands.as_slice(),
            )
        } else {
            (&[][..], &[][..])
        };
        let status = HudStatus {
            filter: self.config.filter,
            frame_id: self.fb.frames(),
            now_ms: self.status_now_ms,
            paused: self.status_paused,
            rate: self.status_rate,
            b1_hold_ms: self.status_b1_hold_ms,
            b1_down: self.status_b1_down,
            focus_rect: self.status_focus,
            hover_rect: self.status_hover,
            damage: damage_slice,
        };
        let words = self.fb.screen().words();
        let px = self
            .compositor
            .compose_with_bands(&self.layout, words, &status, bands_slice);
        self.native
            .present(px, self.layout.client_w, self.layout.client_h);
        self.needs_compose = false;
    }

    pub fn poll_window(&mut self, timeout: Option<Duration>) -> bool {
        self.events.clear();
        self.native.poll_events(&mut self.events);
        if self.events.is_empty() && timeout.is_some() {
            self.native.wait_timeout(timeout);
            self.native.poll_events(&mut self.events);
        }
        let mut open = true;
        let mut idx = 0usize;
        while idx < self.events.len() {
            match &self.events[idx] {
                OsEvent::Resized { width, height } => {
                    self.dpi_scale = self.native.dpi_scale();
                    self.update_layout(*width, *height);
                }
                OsEvent::RedrawRequested => self.needs_compose = true,
                OsEvent::KeyDown {
                    key: OsKey::F(1),
                    repeat: false,
                } => {
                    self.config.show_hud = !self.config.show_hud;
                    let (w, h) = self.native.client_size();
                    self.update_layout(w, h);
                }
                OsEvent::KeyDown {
                    key: OsKey::F(2),
                    repeat: false,
                } => {
                    self.config.filter = self.config.filter.next();
                    self.needs_compose = true;
                }
                OsEvent::KeyDown {
                    key: OsKey::F(3),
                    repeat: false,
                } => {
                    self.config.show_damage = !self.config.show_damage;
                    self.needs_compose = true;
                }
                OsEvent::KeyDown {
                    key: OsKey::F(12),
                    repeat: false,
                } => {
                    let dir = PathBuf::from("target/sim-screenshots");
                    if std::fs::create_dir_all(&dir).is_ok() {
                        let path = dir.join(format!("liuli-backend-{}.png", self.fb.frames()));
                        if std::fs::write(&path, self.fb.screen().to_png()).is_ok() {
                            self.native.set_title(&format!(
                                "{} [Saved {}]",
                                self.config.title,
                                path.display()
                            ));
                        }
                    }
                }
                OsEvent::Closed
                | OsEvent::KeyDown {
                    key: OsKey::Escape,
                    repeat: false,
                } => open = false,
                _ => {}
            }
            idx += 1;
        }
        if self.needs_compose {
            self.present_now();
        }
        open
    }

    fn update_layout(&mut self, client_w: u32, client_h: u32) {
        self.layout = ViewportLayout::compute_with_dpi(
            client_w,
            client_h,
            self.fb.width(),
            self.fb.height(),
            self.config.show_hud,
            self.dpi_scale,
        );
        self.needs_compose = true;
    }
}

impl OriginDimensions for DesktopBackend {
    fn size(&self) -> EgSize {
        self.fb.size()
    }
}

impl DrawTarget for DesktopBackend {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        self.fb.draw_iter(pixels)
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        self.fb.fill_solid(area, color)
    }
}

impl DisplaySink for DesktopBackend {
    type Error = Infallible;

    fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), Self::Error> {
        self.fb.flush_rect(rect, pixels)
    }

    fn finish_frame(&mut self) -> Result<(), Self::Error> {
        self.fb.finish_frame()?;
        let bands = self.fb.take_dirty_bands();
        if !bands.is_empty() {
            self.last_bands = bands.clone();
            self.filter_hud_damage = bands;
        }
        self.present_now();
        Ok(())
    }
}

#[derive(Clone, Eq, PartialEq, Debug)]
enum WindowAction {
    Input(RawInput),
    TextCompose(String),
    TextCommit(String),
    TextKey(TextKey),
    B1Raw(bool),
    FocusLostReset,
    ToggleHud,
    CycleFilter,
    ToggleDamage,
    ToggleInspector,
    TogglePause,
    StepFrame,
    CycleRate,
    SaveTrace,
    SaveScreenshot,
    Close,
    Hover(Point),
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum TextKey {
    Backspace,
    Cancel,
    Left,
    Right,
}

trait WindowTarget {
    fn screen_size(&self) -> (u32, u32);
    fn words(&self) -> &[u16];
    fn now_ms(&self) -> u64;
    fn frame_id(&self) -> u64;
    fn accepts_text(&self) -> bool;
    fn wakeup(&self, now: InstantMs) -> NextWakeup;
    fn inspect_rects(&self, hover_pos: Option<Point>) -> (Option<Rect>, Option<Rect>);
    fn advance(&mut self, now: InstantMs) -> Result<bool, String>;
    fn dispatch_raw(&mut self, now: InstantMs, input: RawInput) -> Result<(), String>;
    fn dispatch_text(&mut self, now: InstantMs, input: TextInput<'_>) -> Result<(), String>;
    fn set_focused_pressed(&mut self, pressed: bool, now: InstantMs) -> bool;
    fn damage_rects(&self) -> Vec<Rect>;
    fn band_rects(&self) -> Vec<Rect>;
    fn save_png(&self, path: &std::path::Path) -> Result<(), String>;
}

struct SessionTarget<'a, 's, 'f, A: App> {
    session: &'a mut AppSession<'s, 'f, A>,
}

impl<A: App> WindowTarget for SessionTarget<'_, '_, '_, A> {
    fn screen_size(&self) -> (u32, u32) {
        (
            self.session.screen().width(),
            self.session.screen().height(),
        )
    }
    fn words(&self) -> &[u16] {
        self.session.screen().words()
    }
    fn now_ms(&self) -> u64 {
        self.session.snapshot().now_ms
    }
    fn frame_id(&self) -> u64 {
        self.session.snapshot().frame_id
    }
    fn accepts_text(&self) -> bool {
        self.session.engine().text_target().is_some()
    }
    fn wakeup(&self, now: InstantMs) -> NextWakeup {
        self.session.engine().wakeup(now)
    }
    fn inspect_rects(&self, hover_pos: Option<Point>) -> (Option<Rect>, Option<Rect>) {
        inspect_engine_rects(self.session.engine(), hover_pos)
    }
    fn advance(&mut self, now: InstantMs) -> Result<bool, String> {
        let prev_frame = self.session.snapshot().frame_id;
        self.session.step(now, None, false)?;
        Ok(self.session.snapshot().frame_id != prev_frame)
    }
    fn dispatch_raw(&mut self, now: InstantMs, input: RawInput) -> Result<(), String> {
        self.session.step(now, Some(input), false).map(|_| ())
    }
    fn dispatch_text(&mut self, now: InstantMs, input: TextInput<'_>) -> Result<(), String> {
        self.session.text(now, input, false).map(|_| ())
    }
    fn set_focused_pressed(&mut self, pressed: bool, now: InstantMs) -> bool {
        self.session.engine_mut().set_focused_pressed(pressed, now)
    }
    fn damage_rects(&self) -> Vec<Rect> {
        self.session.snapshot().damage.clone()
    }
    fn band_rects(&self) -> Vec<Rect> {
        self.session.snapshot().band_rects.clone()
    }
    fn save_png(&self, path: &std::path::Path) -> Result<(), String> {
        std::fs::write(path, self.session.screen().to_png()).map_err(|e| e.to_string())
    }
}

struct EngineTarget<'a, 's, 'f, A: App, F: FontProvider + TextMeasurer> {
    engine: &'a mut Engine<'s, 'f, A, F>,
    fb: WindowFramebuffer,
    scratch: Vec<u16>,
    now_ms: u64,
    last_damage: Vec<Rect>,
    last_bands: Vec<Rect>,
}

impl<A: App, F: FontProvider + TextMeasurer> WindowTarget for EngineTarget<'_, '_, '_, A, F> {
    fn screen_size(&self) -> (u32, u32) {
        (self.fb.width(), self.fb.height())
    }
    fn words(&self) -> &[u16] {
        self.fb.screen().words()
    }
    fn now_ms(&self) -> u64 {
        self.now_ms
    }
    fn frame_id(&self) -> u64 {
        self.fb.frames()
    }
    fn accepts_text(&self) -> bool {
        self.engine.text_target().is_some()
    }
    fn wakeup(&self, now: InstantMs) -> NextWakeup {
        self.engine.wakeup(now)
    }
    fn inspect_rects(&self, hover_pos: Option<Point>) -> (Option<Rect>, Option<Rect>) {
        inspect_engine_rects(self.engine, hover_pos)
    }
    fn advance(&mut self, now: InstantMs) -> Result<bool, String> {
        self.now_ms = now.0;
        let _ = self
            .engine
            .try_advance(now, false)
            .map_err(|e| format!("advance: {e:?}"))?;
        let dmg = self.engine.damage().as_slice().to_vec();
        let st = self
            .engine
            .present(&mut self.fb, &mut self.scratch)
            .map_err(|_| String::from("present failed"))?;
        if st == PresentStatus::Presented {
            self.last_damage = dmg;
            self.last_bands = self.fb.take_dirty_bands();
            Ok(true)
        } else {
            Ok(false)
        }
    }
    fn dispatch_raw(&mut self, now: InstantMs, input: RawInput) -> Result<(), String> {
        self.now_ms = now.0;
        let _ = self
            .engine
            .try_advance(now, false)
            .map_err(|e| format!("advance: {e:?}"))?;
        let _ = self
            .engine
            .try_dispatch(input, now, false)
            .map_err(|e| format!("dispatch: {e:?}"))?;
        let dmg = self.engine.damage().as_slice().to_vec();
        let st = self
            .engine
            .present(&mut self.fb, &mut self.scratch)
            .map_err(|_| String::from("present failed"))?;
        if st == PresentStatus::Presented {
            self.last_damage = dmg;
            self.last_bands = self.fb.take_dirty_bands();
        }
        Ok(())
    }
    fn dispatch_text(&mut self, now: InstantMs, input: TextInput<'_>) -> Result<(), String> {
        self.now_ms = now.0;
        let _ = self
            .engine
            .try_advance(now, false)
            .map_err(|e| format!("advance: {e:?}"))?;
        let _ = self
            .engine
            .try_text(input, now)
            .map_err(|e| format!("text: {e:?}"))?;
        let dmg = self.engine.damage().as_slice().to_vec();
        let st = self
            .engine
            .present(&mut self.fb, &mut self.scratch)
            .map_err(|_| String::from("present failed"))?;
        if st == PresentStatus::Presented {
            self.last_damage = dmg;
            self.last_bands = self.fb.take_dirty_bands();
        }
        Ok(())
    }
    fn set_focused_pressed(&mut self, pressed: bool, now: InstantMs) -> bool {
        self.engine.set_focused_pressed(pressed, now)
    }
    fn damage_rects(&self) -> Vec<Rect> {
        self.last_damage.clone()
    }
    fn band_rects(&self) -> Vec<Rect> {
        self.last_bands.clone()
    }
    fn save_png(&self, path: &std::path::Path) -> Result<(), String> {
        std::fs::write(path, self.fb.screen().to_png()).map_err(|e| e.to_string())
    }
}

fn inspect_engine_rects<A: App, F: FontProvider + TextMeasurer>(
    engine: &Engine<'_, '_, A, F>,
    hover_pos: Option<Point>,
) -> (Option<Rect>, Option<Rect>) {
    let tree = engine.active_tree();
    let focus_rect = engine
        .focus()
        .focused_slot(tree)
        .map(|s| tree.nodes[s as usize].layout_rect);
    let hover_rect = hover_pos
        .and_then(|pos| active_scope_root(tree).and_then(|r| hit_test_in_scope(tree, r, pos)))
        .map(|s| tree.nodes[s as usize].layout_rect);
    (focus_rect, hover_rect)
}

pub struct DesktopWindow;

impl DesktopWindow {
    pub fn run_app<A: App>(
        session: &mut AppSession<'_, '_, A>,
        config: WindowConfig,
    ) -> Result<(), String> {
        let mut target = SessionTarget { session };
        run_target(&mut target, config)
    }

    pub fn run_engine<A: App, F: FontProvider + TextMeasurer>(
        engine: &mut Engine<'_, '_, A, F>,
        config: WindowConfig,
    ) -> Result<(), String> {
        let rect = engine.screen();
        let mut fb = WindowFramebuffer::new(rect.w, rect.h);
        let mut scratch = vec![0u16; rect.w as usize * liuli::core::capacity::DEFAULT_BAND_HEIGHT];
        let _ = engine
            .present(&mut fb, &mut scratch)
            .map_err(|_| String::from("initial present failed"))?;
        let last_bands = fb.take_dirty_bands();
        let mut target = EngineTarget {
            engine,
            fb,
            scratch,
            now_ms: 0,
            last_damage: Vec::new(),
            last_bands,
        };
        run_target(&mut target, config)
    }

    #[cfg(feature = "demos")]
    pub fn run_scenario(scenario: SimScenario, config: WindowConfig) -> Result<(), String> {
        let mut storage = Box::new(Storage::new());
        let mut session = SimSession::new(scenario, &mut storage, InstantMs(0), false)?;
        match &mut session {
            SimSession::Settings(s) => Self::run_app(s, config),
            SimSession::Terminal(s) => Self::run_app(s, config),
        }
    }
}

struct InteractionTracker {
    left_down_panel: bool,
    b1_hud_down: bool,
    f6_down: bool,
    enter_down: bool,
    b1: B1Emulator,
    hover_pos: Option<Point>,
}

impl InteractionTracker {
    const fn new() -> Self {
        Self {
            left_down_panel: false,
            b1_hud_down: false,
            f6_down: false,
            enter_down: false,
            b1: B1Emulator::new(),
            hover_pos: None,
        }
    }

    fn b1_raw_down(&self) -> bool {
        self.b1_hud_down || self.f6_down
    }
}

struct WindowTrace {
    data: String,
    overflow: bool,
}

impl WindowTrace {
    fn new() -> Self {
        Self {
            data: "liuli-trace 1\n".into(),
            overflow: false,
        }
    }

    fn append_line(&mut self, now: InstantMs, entry: &str) {
        use std::fmt::Write;
        if self.data.len() + entry.len() + 32 > MAX_TRACE_BYTES {
            self.overflow = true;
        }
        if !self.overflow {
            let _ = writeln!(self.data, "{} {entry}", now.0);
        }
    }

    fn record_raw(&mut self, now: InstantMs, input: RawInput) {
        let entry = match input {
            RawInput::Nav(NavDir::Next) => String::from("kind=next"),
            RawInput::Nav(NavDir::Prev) => String::from("kind=prev"),
            RawInput::Nav(NavDir::Up) => String::from("kind=nav_up"),
            RawInput::Nav(NavDir::Down) => String::from("kind=nav_down"),
            RawInput::Nav(NavDir::Left) => String::from("kind=nav_left"),
            RawInput::Nav(NavDir::Right) => String::from("kind=nav_right"),
            RawInput::Activate => String::from("kind=activate"),
            RawInput::Back => String::from("kind=back"),
            RawInput::Adjust(v) => format!("kind=adjust&v={v}"),
            RawInput::KeyDown(HoldKey::Activate) => String::from("kind=key_down&key=activate"),
            RawInput::KeyDown(HoldKey::AdjustPrev) => String::from("kind=key_down&key=adjust_prev"),
            RawInput::KeyDown(HoldKey::AdjustNext) => String::from("kind=key_down&key=adjust_next"),
            RawInput::KeyUp(HoldKey::Activate) => String::from("kind=key_up&key=activate"),
            RawInput::KeyUp(HoldKey::AdjustPrev) => String::from("kind=key_up&key=adjust_prev"),
            RawInput::KeyUp(HoldKey::AdjustNext) => String::from("kind=key_up&key=adjust_next"),
            RawInput::PointerDown { id, pos } => {
                format!("kind=down&v={}&x={}&y={}", id.0, pos.x, pos.y)
            }
            RawInput::PointerMove { id, pos } => {
                format!("kind=move&v={}&x={}&y={}", id.0, pos.x, pos.y)
            }
            RawInput::PointerHover { id, pos } => {
                format!("kind=hover&v={}&x={}&y={}", id.0, pos.x, pos.y)
            }
            RawInput::PointerUp { id, pos } => {
                format!("kind=up&v={}&x={}&y={}", id.0, pos.x, pos.y)
            }
            RawInput::PointerCancel { id } => format!("kind=cancel&v={}", id.0),
        };
        self.append_line(now, &entry);
    }

    fn record_text(&mut self, now: InstantMs, input: TextInput<'_>) {
        use std::fmt::Write;
        let encode_hex = |s: &str| {
            let mut hex = String::with_capacity(s.len() * 2);
            for b in s.bytes() {
                let _ = write!(hex, "{b:02x}");
            }
            hex
        };
        match input {
            TextInput::Compose(s) => {
                let hex = encode_hex(s);
                self.append_line(now, &format!("text compose {hex}"));
            }
            TextInput::Commit(s) => {
                let hex = encode_hex(s);
                self.append_line(now, &format!("text commit {hex}"));
            }
            TextInput::Cancel => self.append_line(now, "text cancel"),
            TextInput::Backspace => self.append_line(now, "text backspace"),
            TextInput::Left => self.append_line(now, "text left"),
            TextInput::Right => self.append_line(now, "text right"),
        }
    }

    fn record_tick(&mut self, now: InstantMs) {
        self.append_line(now, "tick");
    }
}

fn sanitize_paste_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_cr = false;
    for ch in raw.chars() {
        if ch == '\r' {
            out.push(' ');
            prev_cr = true;
            continue;
        }
        if ch == '\n' {
            if !prev_cr {
                out.push(' ');
            }
            prev_cr = false;
            continue;
        }
        prev_cr = false;
        if ch == '\t' {
            out.push(' ');
        } else if is_text_input_char(ch) {
            out.push(ch);
        }
    }
    out
}

fn sanitize_ime_text(raw: &str) -> String {
    raw.chars().filter(|&c| is_text_input_char(c)).collect()
}

fn translate_os_events(
    os_events: &[OsEvent],
    layout: &ViewportLayout,
    accepts_text: bool,
    tracker: &mut InteractionTracker,
    out: &mut Vec<WindowAction>,
    resized: &mut Option<(u32, u32)>,
    redraw: &mut bool,
) {
    for ev in os_events {
        match ev {
            OsEvent::Closed => out.push(WindowAction::Close),
            OsEvent::Resized { width, height } => {
                *resized = Some((*width, *height));
                *redraw = true;
            }
            OsEvent::RedrawRequested => *redraw = true,
            OsEvent::FocusLost => {
                if tracker.left_down_panel {
                    tracker.left_down_panel = false;
                    out.push(WindowAction::Input(RawInput::PointerCancel {
                        id: PointerId(1),
                    }));
                }
                if tracker.enter_down {
                    tracker.enter_down = false;
                    out.push(WindowAction::Input(RawInput::KeyUp(HoldKey::Activate)));
                }
                out.push(WindowAction::FocusLostReset);
            }
            OsEvent::PointerDown { x, y } => match layout.hit_test(*x, *y) {
                ClientHit::Panel(pt) => {
                    tracker.left_down_panel = true;
                    tracker.hover_pos = Some(pt);
                    out.push(WindowAction::Hover(pt));
                    out.push(WindowAction::Input(RawInput::PointerDown {
                        id: PointerId(1),
                        pos: pt,
                    }));
                }
                ClientHit::Hud(btn) => match btn {
                    HudButton::B1 => {
                        tracker.b1_hud_down = true;
                        out.push(WindowAction::B1Raw(tracker.b1_raw_down()));
                    }
                    HudButton::Prev => out.push(WindowAction::Input(RawInput::Nav(NavDir::Prev))),
                    HudButton::Ok => out.push(WindowAction::Input(RawInput::Activate)),
                    HudButton::Next => out.push(WindowAction::Input(RawInput::Nav(NavDir::Next))),
                    HudButton::Back => out.push(WindowAction::Input(RawInput::Back)),
                    HudButton::Filter => out.push(WindowAction::CycleFilter),
                },
                ClientHit::None => {}
            },
            OsEvent::PointerMove { x, y } => {
                if tracker.left_down_panel {
                    let pt = clamp_to_panel(layout, *x, *y);
                    tracker.hover_pos = Some(pt);
                    out.push(WindowAction::Input(RawInput::PointerMove {
                        id: PointerId(1),
                        pos: pt,
                    }));
                } else if let ClientHit::Panel(pt) = layout.hit_test(*x, *y) {
                    tracker.hover_pos = Some(pt);
                    out.push(WindowAction::Hover(pt));
                    out.push(WindowAction::Input(RawInput::PointerHover {
                        id: PointerId(1),
                        pos: pt,
                    }));
                }
            }
            OsEvent::PointerUp { x, y } => {
                if tracker.b1_hud_down {
                    tracker.b1_hud_down = false;
                    out.push(WindowAction::B1Raw(tracker.b1_raw_down()));
                }
                if tracker.left_down_panel {
                    tracker.left_down_panel = false;
                    let pt = clamp_to_panel(layout, *x, *y);
                    out.push(WindowAction::Input(RawInput::PointerUp {
                        id: PointerId(1),
                        pos: pt,
                    }));
                }
            }
            OsEvent::RightDown => {
                tracker.f6_down = true;
                out.push(WindowAction::B1Raw(tracker.b1_raw_down()));
            }
            OsEvent::RightUp => {
                tracker.f6_down = false;
                out.push(WindowAction::B1Raw(tracker.b1_raw_down()));
            }
            OsEvent::Wheel { detents } => {
                out.push(WindowAction::Input(RawInput::Adjust(*detents)));
            }
            OsEvent::KeyDown { key, repeat } => match key {
                OsKey::F(1) if !*repeat => out.push(WindowAction::ToggleHud),
                OsKey::F(2) if !*repeat => out.push(WindowAction::CycleFilter),
                OsKey::F(3) if !*repeat => out.push(WindowAction::ToggleDamage),
                OsKey::F(4) if !*repeat => out.push(WindowAction::ToggleInspector),
                OsKey::F(5) if !*repeat => out.push(WindowAction::TogglePause),
                OsKey::F(6) if !*repeat => {
                    tracker.f6_down = true;
                    out.push(WindowAction::B1Raw(tracker.b1_raw_down()));
                }
                OsKey::F(8) if !*repeat => out.push(WindowAction::SaveTrace),
                OsKey::F(9) => out.push(WindowAction::StepFrame),
                OsKey::F(10) if !*repeat => out.push(WindowAction::CycleRate),
                OsKey::F(12) if !*repeat => out.push(WindowAction::SaveScreenshot),
                OsKey::Up => out.push(WindowAction::Input(RawInput::Nav(NavDir::Up))),
                OsKey::Down => out.push(WindowAction::Input(RawInput::Nav(NavDir::Down))),
                OsKey::Left => {
                    if accepts_text {
                        out.push(WindowAction::TextKey(TextKey::Left));
                    } else {
                        out.push(WindowAction::Input(RawInput::Nav(NavDir::Left)));
                    }
                }
                OsKey::Right => {
                    if accepts_text {
                        out.push(WindowAction::TextKey(TextKey::Right));
                    } else {
                        out.push(WindowAction::Input(RawInput::Nav(NavDir::Right)));
                    }
                }
                OsKey::Tab { shift } => {
                    out.push(WindowAction::Input(RawInput::Nav(if *shift {
                        NavDir::Prev
                    } else {
                        NavDir::Next
                    })));
                }
                OsKey::Enter if !*repeat => {
                    if !tracker.enter_down {
                        tracker.enter_down = true;
                        out.push(WindowAction::Input(RawInput::KeyDown(HoldKey::Activate)));
                    }
                }
                OsKey::Space if !accepts_text && !*repeat => {
                    out.push(WindowAction::Input(RawInput::Activate));
                }
                OsKey::Escape if !*repeat => {
                    if accepts_text {
                        out.push(WindowAction::TextKey(TextKey::Cancel));
                    } else {
                        out.push(WindowAction::Input(RawInput::Back));
                    }
                }
                OsKey::Backspace => {
                    if accepts_text {
                        out.push(WindowAction::TextKey(TextKey::Backspace));
                    } else {
                        out.push(WindowAction::Input(RawInput::Back));
                    }
                }
                OsKey::Minus if !accepts_text => {
                    out.push(WindowAction::Input(RawInput::Adjust(-1)));
                }
                OsKey::Equals if !accepts_text => {
                    out.push(WindowAction::Input(RawInput::Adjust(1)));
                }
                OsKey::BracketLeft if !accepts_text && !*repeat => {
                    out.push(WindowAction::Input(RawInput::Back));
                }
                OsKey::BracketRight if !accepts_text && !*repeat => {
                    out.push(WindowAction::Input(RawInput::Activate));
                }
                _ => {}
            },
            OsEvent::KeyUp(key) => match key {
                OsKey::F(6) => {
                    if tracker.f6_down {
                        tracker.f6_down = false;
                        out.push(WindowAction::B1Raw(tracker.b1_raw_down()));
                    }
                }
                OsKey::Enter => {
                    if tracker.enter_down {
                        tracker.enter_down = false;
                        out.push(WindowAction::Input(RawInput::KeyUp(HoldKey::Activate)));
                    }
                }
                _ => {}
            },
            OsEvent::Char(ch) if accepts_text && is_text_input_char(*ch) => {
                out.push(WindowAction::TextCommit(ch.to_string()));
            }
            OsEvent::ImePreedit(s) if accepts_text => {
                out.push(WindowAction::TextCompose(sanitize_ime_text(s)));
            }
            OsEvent::ImeCommit(s) if accepts_text => {
                let clean = sanitize_ime_text(s);
                if !clean.is_empty() {
                    out.push(WindowAction::TextCommit(clean));
                }
            }
            OsEvent::ImeCancel if accepts_text => {
                out.push(WindowAction::TextKey(TextKey::Cancel));
            }
            OsEvent::Paste(s) if accepts_text => {
                let clean = sanitize_paste_text(s);
                if !clean.is_empty() {
                    out.push(WindowAction::TextCommit(clean));
                }
            }
            _ => {}
        }
    }
}

fn clamp_to_panel(layout: &ViewportLayout, x: i32, y: i32) -> Point {
    let lx = (((x - layout.dest.x) as i64) * i64::from(layout.panel_w))
        / i64::from(layout.dest.w.max(1));
    let ly = (((y - layout.dest.y) as i64) * i64::from(layout.panel_h))
        / i64::from(layout.dest.h.max(1));
    Point::new(
        lx.clamp(0, i64::from(layout.panel_w.saturating_sub(1))) as i32,
        ly.clamp(0, i64::from(layout.panel_h.saturating_sub(1))) as i32,
    )
}

fn run_target(target: &mut impl WindowTarget, mut config: WindowConfig) -> Result<(), String> {
    let (panel_w, panel_h) = target.screen_size();
    let (init_w, init_h) = config.initial_client_size(panel_w, panel_h);
    let mut native = NativeWindow::open(&config.title, init_w, init_h)?;
    let (cw, ch) = native.client_size();
    let mut dpi_scale = native.dpi_scale();
    let mut layout =
        ViewportLayout::compute_with_dpi(cw, ch, panel_w, panel_h, config.show_hud, dpi_scale);
    let mut compositor = WindowCompositor::new();
    let wall_start = Instant::now();
    let mut clock = ClockController::new(InstantMs(target.now_ms()), wall_start);
    let mut tracker = InteractionTracker::new();
    let mut trace = WindowTrace::new();
    let mut os_events = Vec::new();
    let mut actions = Vec::new();
    let mut dirty_overlay = target.damage_rects();
    let mut bands_overlay = target.band_rects();
    let mut needs_redraw = true;
    let mut last_b1_tick = wall_start;
    let mut last_text_enabled = false;
    let mut last_ime_area: Option<ImeRect> = None;

    loop {
        if let Some(limit_ms) = config.auto_close_ms
            && wall_start.elapsed() >= Duration::from_millis(limit_ms)
            && !needs_redraw
        {
            return Ok(());
        }

        let accepts_text = target.accepts_text();
        if accepts_text != last_text_enabled {
            last_text_enabled = accepts_text;
            native.set_text_input_enabled(accepts_text);
            if !accepts_text {
                last_ime_area = None;
                native.set_ime_area(None);
            }
        }
        if accepts_text {
            let (focus_rect, _) = target.inspect_rects(None);
            let ime_area = focus_rect.map(|r| {
                let mapped = scale_panel_rect(&layout, r);
                ImeRect {
                    x: mapped.x,
                    y: mapped.y,
                    w: mapped.w,
                    h: mapped.h,
                }
            });
            if ime_area != last_ime_area {
                last_ime_area = ime_area;
                native.set_ime_area(ime_area);
            }
        }

        os_events.clear();
        native.poll_events(&mut os_events);
        actions.clear();
        let mut resized = None;
        translate_os_events(
            &os_events,
            &layout,
            accepts_text,
            &mut tracker,
            &mut actions,
            &mut resized,
            &mut needs_redraw,
        );
        if let Some((nw, nh)) = resized {
            dpi_scale = native.dpi_scale();
            layout = ViewportLayout::compute_with_dpi(
                nw,
                nh,
                panel_w,
                panel_h,
                config.show_hud,
                dpi_scale,
            );
            needs_redraw = true;
        }

        let wall_now = Instant::now();
        let mut now = clock.sample_wall(wall_now);

        for action in actions.drain(..) {
            match action {
                WindowAction::Close => return Ok(()),
                WindowAction::Hover(pt) => {
                    tracker.hover_pos = Some(pt);
                    if config.show_inspector {
                        needs_redraw = true;
                    }
                }
                WindowAction::FocusLostReset => {
                    tracker.b1_hud_down = false;
                    tracker.f6_down = false;
                    tracker.b1 = B1Emulator::new();
                    if target.set_focused_pressed(false, now) {
                        needs_redraw = true;
                    }
                    if target.accepts_text() {
                        trace.record_text(now, TextInput::Cancel);
                        target.dispatch_text(now, TextInput::Cancel)?;
                        dirty_overlay = target.damage_rects();
                        bands_overlay = target.band_rects();
                        needs_redraw = true;
                    }
                }
                WindowAction::ToggleHud => {
                    config.show_hud = !config.show_hud;
                    let (cw, ch) = native.client_size();
                    dpi_scale = native.dpi_scale();
                    layout = ViewportLayout::compute_with_dpi(
                        cw,
                        ch,
                        panel_w,
                        panel_h,
                        config.show_hud,
                        dpi_scale,
                    );
                    needs_redraw = true;
                }
                WindowAction::CycleFilter => {
                    config.filter = config.filter.next();
                    needs_redraw = true;
                }
                WindowAction::ToggleDamage => {
                    config.show_damage = !config.show_damage;
                    needs_redraw = true;
                }
                WindowAction::ToggleInspector => {
                    config.show_inspector = !config.show_inspector;
                    needs_redraw = true;
                }
                WindowAction::TogglePause => {
                    if clock.is_paused() {
                        clock.resume(wall_now);
                    } else {
                        clock.pause(wall_now);
                    }
                    needs_redraw = true;
                }
                WindowAction::StepFrame => {
                    if clock.is_paused() {
                        now = clock.step_ms(16, wall_now);
                        if target.advance(now)? {
                            trace.record_tick(now);
                            dirty_overlay = target.damage_rects();
                            bands_overlay = target.band_rects();
                        }
                        needs_redraw = true;
                    }
                }
                WindowAction::CycleRate => {
                    let next = match clock.rate() {
                        1 => 4,
                        4 => 16,
                        _ => 1,
                    };
                    clock.set_rate(next, wall_now)?;
                    needs_redraw = true;
                }
                WindowAction::SaveTrace => {
                    let dir = PathBuf::from("target/sim-traces");
                    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                    let path = dir.join(format!(
                        "liuli-trace-{}-{}ms.trace",
                        target.frame_id(),
                        now.0
                    ));
                    std::fs::write(&path, &trace.data).map_err(|e| e.to_string())?;
                    native.set_title(&format!("{} [Saved {}]", config.title, path.display()));
                }
                WindowAction::SaveScreenshot => {
                    let dir = PathBuf::from("target/sim-screenshots");
                    let _ = std::fs::create_dir_all(&dir);
                    let path =
                        dir.join(format!("liuli-frame-{}-{}ms.png", target.frame_id(), now.0));
                    target.save_png(&path)?;
                    native.set_title(&format!("{} [Saved {}]", config.title, path.display()));
                }
                WindowAction::B1Raw(raw) => {
                    let (changed, ev) = tracker.b1.sample(raw, now);
                    if let Some(p) = changed {
                        let _ = target.set_focused_pressed(p, now);
                        needs_redraw = true;
                    }
                    if let Some(input) = ev {
                        trace.record_raw(now, input);
                        target.dispatch_raw(now, input)?;
                        dirty_overlay = target.damage_rects();
                        bands_overlay = target.band_rects();
                        needs_redraw = true;
                    }
                }
                WindowAction::Input(input) => {
                    trace.record_raw(now, input);
                    target.dispatch_raw(now, input)?;
                    dirty_overlay = target.damage_rects();
                    bands_overlay = target.band_rects();
                    needs_redraw = true;
                }
                WindowAction::TextCompose(s) => {
                    let ti = TextInput::Compose(&s);
                    trace.record_text(now, ti);
                    target.dispatch_text(now, ti)?;
                    dirty_overlay = target.damage_rects();
                    bands_overlay = target.band_rects();
                    needs_redraw = true;
                }
                WindowAction::TextCommit(s) => {
                    let ti = TextInput::Commit(&s);
                    trace.record_text(now, ti);
                    target.dispatch_text(now, ti)?;
                    dirty_overlay = target.damage_rects();
                    bands_overlay = target.band_rects();
                    needs_redraw = true;
                }
                WindowAction::TextKey(tk) => {
                    let ti = match tk {
                        TextKey::Backspace => TextInput::Backspace,
                        TextKey::Cancel => TextInput::Cancel,
                        TextKey::Left => TextInput::Left,
                        TextKey::Right => TextInput::Right,
                    };
                    trace.record_text(now, ti);
                    target.dispatch_text(now, ti)?;
                    dirty_overlay = target.damage_rects();
                    bands_overlay = target.band_rects();
                    needs_redraw = true;
                }
            }
        }

        let (b1_changed, b1_ev) = tracker.b1.sample(tracker.b1_raw_down(), now);
        if let Some(p) = b1_changed {
            let _ = target.set_focused_pressed(p, now);
            needs_redraw = true;
        }
        if let Some(input) = b1_ev {
            trace.record_raw(now, input);
            target.dispatch_raw(now, input)?;
            dirty_overlay = target.damage_rects();
            bands_overlay = target.band_rects();
            needs_redraw = true;
        }
        if tracker.b1.is_pressed() && last_b1_tick.elapsed() >= Duration::from_millis(45) {
            last_b1_tick = wall_now;
            needs_redraw = true;
        }

        if target.advance(now)? {
            trace.record_tick(now);
            dirty_overlay = target.damage_rects();
            bands_overlay = target.band_rects();
            needs_redraw = true;
        }

        if needs_redraw {
            let (focus_rect, hover_rect) = if config.show_inspector {
                target.inspect_rects(tracker.hover_pos)
            } else {
                (None, None)
            };
            let status = HudStatus {
                filter: config.filter,
                frame_id: target.frame_id(),
                now_ms: now.0,
                paused: clock.is_paused(),
                rate: clock.rate(),
                b1_hold_ms: tracker.b1.hold_duration_ms(now),
                b1_down: tracker.b1.is_pressed() || tracker.b1.is_debouncing(),
                focus_rect,
                hover_rect,
                damage: if config.show_damage {
                    &dirty_overlay
                } else {
                    &[]
                },
            };
            let bands = if config.show_damage {
                bands_overlay.as_slice()
            } else {
                &[]
            };
            let px = compositor.compose_with_bands(&layout, target.words(), &status, bands);
            native.present(px, layout.client_w, layout.client_h);
            needs_redraw = false;
        }

        let wake = target.wakeup(now);
        let b1_wake = tracker.b1.next_deadline();
        let next_ms = match (wake, b1_wake) {
            (NextWakeup::Now, _) | (_, NextWakeup::Now) => Some(now.0),
            (NextWakeup::At(a), NextWakeup::At(b)) => Some(a.0.min(b.0)),
            (NextWakeup::At(a), NextWakeup::OnEvent) => Some(a.0),
            (NextWakeup::OnEvent, NextWakeup::At(b)) => Some(b.0),
            (NextWakeup::OnEvent, NextWakeup::OnEvent) => None,
        };
        let mut wait = if clock.is_paused() {
            match b1_wake {
                NextWakeup::Now => Some(Duration::ZERO),
                NextWakeup::At(t) => Some(Duration::from_millis(t.0.saturating_sub(now.0).max(1))),
                NextWakeup::OnEvent => None,
            }
        } else {
            next_ms.map(|target_ms| {
                let virt_delta = target_ms.saturating_sub(now.0);
                let rate = u64::from(clock.rate().max(1));
                Duration::from_millis(virt_delta.div_ceil(rate).clamp(1, 33))
            })
        };
        if tracker.b1.is_pressed() {
            wait = Some(wait.map_or(Duration::from_millis(40), |d| {
                d.min(Duration::from_millis(40))
            }));
        }
        if let Some(limit_ms) = config.auto_close_ms {
            let rem = Duration::from_millis(limit_ms).saturating_sub(wall_start.elapsed());
            wait = Some(wait.map_or(rem, |d| d.min(rem)));
        }
        native.wait_timeout(wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_repeat_filtering_focus_lost_ime_and_paste_translation() {
        let layout = ViewportLayout::compute(440, 200, 128, 64, true);
        let mut tracker = InteractionTracker::new();
        let mut actions = Vec::new();
        let mut resized = None;
        let mut redraw = false;

        // 1. Repeat F1/F2/F8/Enter/Space are ignored; initial presses work.
        let events = vec![
            OsEvent::KeyDown {
                key: OsKey::F(1),
                repeat: false,
            },
            OsEvent::KeyDown {
                key: OsKey::F(1),
                repeat: true,
            },
            OsEvent::KeyDown {
                key: OsKey::F(8),
                repeat: false,
            },
            OsEvent::KeyDown {
                key: OsKey::F(8),
                repeat: true,
            },
            OsEvent::KeyDown {
                key: OsKey::Space,
                repeat: false,
            },
            OsEvent::KeyDown {
                key: OsKey::Space,
                repeat: true,
            },
            OsEvent::KeyDown {
                key: OsKey::Enter,
                repeat: false,
            },
            OsEvent::KeyDown {
                key: OsKey::Enter,
                repeat: true,
            },
            OsEvent::PointerDown {
                x: layout.dest.x + 10,
                y: layout.dest.y + 10,
            },
            OsEvent::FocusLost,
        ];
        translate_os_events(
            &events,
            &layout,
            false,
            &mut tracker,
            &mut actions,
            &mut resized,
            &mut redraw,
        );
        assert_eq!(
            actions,
            vec![
                WindowAction::ToggleHud,
                WindowAction::SaveTrace,
                WindowAction::Input(RawInput::Activate),
                WindowAction::Input(RawInput::KeyDown(HoldKey::Activate)),
                WindowAction::Hover(Point::new(5, 5)),
                WindowAction::Input(RawInput::PointerDown {
                    id: PointerId(1),
                    pos: Point::new(5, 5),
                }),
                WindowAction::Input(RawInput::PointerCancel { id: PointerId(1) }),
                WindowAction::Input(RawInput::KeyUp(HoldKey::Activate)),
                WindowAction::FocusLostReset,
            ]
        );
        assert!(!tracker.left_down_panel);
        assert!(!tracker.enter_down);

        // 2. Text mode: IME compose/commit/cancel, paste normalization, PUA rejection.
        actions.clear();
        let text_events = vec![
            OsEvent::Char('\u{F700}'),
            OsEvent::Char('\u{007F}'),
            OsEvent::ImePreedit("gao\u{0001}".into()),
            OsEvent::ImeCommit("告\u{F701}警".into()),
            OsEvent::ImeCancel,
            OsEvent::Paste("a\r\nb\tc\u{0007}".into()),
            OsEvent::KeyDown {
                key: OsKey::Space,
                repeat: false,
            },
        ];
        translate_os_events(
            &text_events,
            &layout,
            true,
            &mut tracker,
            &mut actions,
            &mut resized,
            &mut redraw,
        );
        assert_eq!(
            actions,
            vec![
                WindowAction::TextCompose("gao".into()),
                WindowAction::TextCommit("告警".into()),
                WindowAction::TextKey(TextKey::Cancel),
                WindowAction::TextCommit("a b c".into()),
            ]
        );
    }

    #[test]
    fn window_trace_formats_nav_text_and_pointer_for_replay() {
        let mut trace = WindowTrace::new();
        trace.record_raw(InstantMs(16), RawInput::Nav(NavDir::Down));
        trace.record_raw(InstantMs(32), RawInput::Activate);
        trace.record_raw(
            InstantMs(48),
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(10, 20),
            },
        );
        trace.record_text(InstantMs(64), TextInput::Compose("告警"));
        trace.record_text(InstantMs(80), TextInput::Commit("告警"));
        trace.record_tick(InstantMs(96));
        assert!(trace.data.starts_with("liuli-trace 1\n"));
        assert!(trace.data.contains("16 kind=nav_down\n"));
        assert!(trace.data.contains("32 kind=activate\n"));
        assert!(trace.data.contains("48 kind=down&v=1&x=10&y=20\n"));
        assert!(trace.data.contains("64 text compose e5918ae8ada6\n"));
        assert!(trace.data.contains("80 text commit e5918ae8ada6\n"));
        assert!(trace.data.contains("96 tick\n"));
    }
}
