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
use liuli::core::layout::TextMeasurer;
use liuli::prelude::*;
use liuli::render::DisplaySink;
use liuli::text::FontProvider;
use liuli::text::misc_fixed::MEDIUM_6X10;

use crate::clock::ClockController;
use crate::image::rgb565_to_rgb8;
use crate::screen::MemoryScreen;
use crate::session::{AppSession, CompositionRoute};
#[cfg(feature = "demos")]
use crate::sim::{SimScenario, SimSession};
use crate::trace::Trace;
use crate::window_os::{ImeRect, NativeWindow, OsEvent, OsKey, is_text_input_char};

const HUD_HEIGHT_PX: u32 = 28;
const MIN_WINDOW_WIDTH: u32 = 440;
const B1_SHORT_MAX_MS: u64 = SingleButtonConfig::DEFAULT.short_max_ms as u64;
const B1_MID_MAX_MS: u64 = SingleButtonConfig::DEFAULT.mid_max_ms as u64;
const WHITE_LEVEL: u8 = 48;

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
    inner: SingleButton,
}

impl B1Emulator {
    pub const fn new() -> Self {
        Self {
            inner: SingleButton::new(),
        }
    }

    pub const fn is_pressed(&self) -> bool {
        self.inner.is_pressed()
    }

    pub const fn is_debouncing(&self) -> bool {
        self.inner.is_debouncing()
    }

    /// Sample raw button level at `now`. Returns `(debounced_pressed_changed, release_action)`.
    pub fn sample(
        &mut self,
        raw_pressed: bool,
        now: InstantMs,
    ) -> (Option<bool>, Option<RawInput>) {
        self.inner.sample_transition(raw_pressed, now)
    }

    pub fn next_deadline(&self) -> NextWakeup {
        self.inner.next_deadline()
    }

    pub fn hold_duration_ms(&self, now: InstantMs) -> Option<u64> {
        self.inner.hold_duration_ms(now)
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
                    "{}x{} {}x | #{} {}ms | F1:HUD F2:Mode F3:Dmg F4:Insp F6:B1 F8:Trace",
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
                    let clip_x = max_x.min(cw as i32);
                    if xx + s <= 0 || xx >= clip_x {
                        continue;
                    }
                    if glyph.data[row * stride + col / 8] & (0x80 >> (col % 8)) != 0 {
                        if s == 1 {
                            self.buf[yy as usize * cw + xx as usize] = color;
                        } else {
                            let w = s.min(clip_x - xx);
                            self.fill_rect(xx, yy, w, s, cw, ch, color);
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

#[derive(Clone, Eq, PartialEq, Debug)]
enum WindowAction {
    Input(RawInput),
    Text(NativeText),
    B1Raw(bool),
    CancelB1,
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
}

#[derive(Clone, Eq, PartialEq, Debug)]
enum NativeText {
    Compose(String),
    Commit(String),
    Backspace,
    Cancel,
    Left,
    Right,
}

impl NativeText {
    fn dispatch<A: App, F: FontProvider + TextMeasurer>(
        &self,
        session: &mut AppSession<'_, '_, A, F>,
        owner: Option<TextOwner>,
        now: InstantMs,
        trace: &mut Trace,
    ) -> Result<(), String> {
        let Some(owner) = owner else {
            return Ok(());
        };
        let input = match self {
            Self::Compose(s) => TextInput::Compose(s),
            Self::Commit(s) => TextInput::Commit(s),
            Self::Backspace => TextInput::Backspace,
            Self::Cancel => TextInput::Cancel,
            Self::Left => TextInput::Left,
            Self::Right => TextInput::Right,
        };
        session.text_for(now, Some(owner), input, false, Some(trace))
    }
}

fn inspect_engine_rects<A: App, F: FontProvider + TextMeasurer>(
    engine: &Engine<'_, '_, A, F>,
    hover_pos: Option<Point>,
) -> (Option<Rect>, Option<Rect>) {
    let tree = engine.active_tree();
    let focus_rect = engine.focus().focused_slot(tree).and_then(|s| {
        let n = &tree.nodes[s as usize];
        let body = tree
            .focus_outline(n.key)
            .map(|fo| fo.body)
            .unwrap_or(n.layout_rect);
        let projected = tree.projected_rect(s, body);
        (!projected.is_empty()).then_some(projected)
    });
    let hover_rect = hover_pos
        .and_then(|pos| liuli::core::focus::hit_test_interactive(tree, pos))
        .and_then(|s| {
            let projected = tree.projected_screen_rect(s);
            (!projected.is_empty()).then_some(projected)
        });
    (focus_rect, hover_rect)
}

pub struct DesktopWindow;

impl DesktopWindow {
    pub fn run_app<A: App, F: FontProvider + TextMeasurer>(
        session: &mut AppSession<'_, '_, A, F>,
        config: WindowConfig,
    ) -> Result<(), String> {
        run_session(session, config)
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

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum NativeIme {
    #[default]
    Idle,
    Composing(TextOwner),
    // The OS may still emit updates and a terminal event after the editor leaves.
    Retired,
}

impl NativeIme {
    fn start(&mut self, owner: Option<TextOwner>) {
        *self = owner.map_or(Self::Retired, Self::Composing);
    }

    fn observe(&mut self, owner: Option<TextOwner>) {
        if matches!(*self, Self::Composing(original) if Some(original) != owner) {
            *self = Self::Retired;
        }
    }
}

struct InteractionTracker {
    left_down_panel: bool,
    b1_hud_down: bool,
    f6_down: bool,
    enter_down: bool,
    space_down: bool,
    ime: NativeIme,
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
            space_down: false,
            ime: NativeIme::Idle,
            b1: B1Emulator::new(),
            hover_pos: None,
        }
    }

    fn b1_raw_down(&self) -> bool {
        self.b1_hud_down || self.f6_down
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
    owner: Option<TextOwner>,
    tracker: &mut InteractionTracker,
    out: &mut Vec<WindowAction>,
    resized: &mut Option<(u32, u32)>,
    redraw: &mut bool,
) {
    let accepts_text = owner.is_some();
    tracker.ime.observe(owner);
    for ev in os_events {
        match ev {
            OsEvent::Closed => out.push(WindowAction::Close),
            OsEvent::Resized { width, height } => {
                *resized = Some((*width, *height));
                *redraw = true;
            }
            OsEvent::RedrawRequested => *redraw = true,
            OsEvent::PointerCaptureLost => {
                if std::mem::take(&mut tracker.left_down_panel) {
                    out.push(WindowAction::Input(RawInput::PointerCancel {
                        id: PointerId(1),
                    }));
                }
                if std::mem::take(&mut tracker.b1_hud_down) && !tracker.f6_down {
                    out.push(WindowAction::CancelB1);
                }
            }
            OsEvent::FocusLost => {
                tracker.b1_hud_down = false;
                tracker.f6_down = false;
                let cancel_ime = matches!(tracker.ime, NativeIme::Composing(_));
                if cancel_ime {
                    tracker.ime = NativeIme::Retired;
                }
                tracker.enter_down = false;
                tracker.space_down = false;
                tracker.left_down_panel = false;
                tracker.hover_pos = None;
                out.push(WindowAction::Input(RawInput::CancelAll));
                out.push(WindowAction::FocusLostReset);
                if cancel_ime {
                    out.push(WindowAction::Text(NativeText::Cancel));
                }
            }
            OsEvent::PointerDown { x, y } => match layout.hit_test(*x, *y) {
                ClientHit::Panel(pt) => {
                    tracker.left_down_panel = true;
                    tracker.hover_pos = Some(pt);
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
                    let pt = map_to_panel_unclamped(layout, *x, *y);
                    tracker.hover_pos = Some(clamp_to_panel(layout, *x, *y));
                    out.push(WindowAction::Input(RawInput::PointerMove {
                        id: PointerId(1),
                        pos: pt,
                    }));
                } else if let ClientHit::Panel(pt) = layout.hit_test(*x, *y) {
                    tracker.hover_pos = Some(pt);
                    out.push(WindowAction::Input(RawInput::PointerHover {
                        id: PointerId(1),
                        pos: pt,
                    }));
                } else if tracker.hover_pos.take().is_some() {
                    out.push(WindowAction::Input(RawInput::PointerHover {
                        id: PointerId(1),
                        pos: Point::new(-1, -1),
                    }));
                    *redraw = true;
                }
            }
            OsEvent::PointerUp { x, y } => {
                if tracker.b1_hud_down {
                    tracker.b1_hud_down = false;
                    out.push(WindowAction::B1Raw(tracker.b1_raw_down()));
                }
                if tracker.left_down_panel {
                    tracker.left_down_panel = false;
                    let pt = map_to_panel_unclamped(layout, *x, *y);
                    out.push(WindowAction::Input(RawInput::PointerUp {
                        id: PointerId(1),
                        pos: pt,
                    }));
                }
            }
            OsEvent::RightDown | OsEvent::RightUp => {}
            OsEvent::Wheel { x, y, dx, dy } => {
                let pos = if let (Some(cx), Some(cy)) = (x, y) {
                    if let ClientHit::Panel(pt) = layout.hit_test(*cx, *cy) {
                        tracker.hover_pos = Some(pt);
                        pt
                    } else {
                        clamp_to_panel(layout, *cx, *cy)
                    }
                } else {
                    tracker.hover_pos.unwrap_or_else(|| {
                        Point::new((layout.panel_w / 2) as i32, (layout.panel_h / 2) as i32)
                    })
                };
                out.push(WindowAction::Input(RawInput::PointerWheel {
                    pos,
                    delta: Point::new(*dx, *dy),
                }));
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
                        out.push(WindowAction::Text(NativeText::Left));
                    } else {
                        out.push(WindowAction::Input(RawInput::Nav(NavDir::Left)));
                    }
                }
                OsKey::Right => {
                    if accepts_text {
                        out.push(WindowAction::Text(NativeText::Right));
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
                    let was_down = tracker.enter_down || tracker.space_down;
                    tracker.enter_down = true;
                    if !was_down {
                        out.push(WindowAction::Input(RawInput::KeyDown(HoldKey::Activate)));
                    }
                }
                OsKey::Space if !accepts_text && !*repeat => {
                    let was_down = tracker.enter_down || tracker.space_down;
                    tracker.space_down = true;
                    if !was_down {
                        out.push(WindowAction::Input(RawInput::KeyDown(HoldKey::Activate)));
                    }
                }
                OsKey::Escape if !*repeat => {
                    if matches!(tracker.ime, NativeIme::Composing(_)) {
                        tracker.ime = NativeIme::Retired;
                        out.push(WindowAction::Text(NativeText::Cancel));
                    } else {
                        out.push(WindowAction::Input(RawInput::Back));
                    }
                }
                OsKey::Backspace => {
                    if accepts_text {
                        out.push(WindowAction::Text(NativeText::Backspace));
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
                        if !tracker.space_down {
                            out.push(WindowAction::Input(RawInput::KeyUp(HoldKey::Activate)));
                        }
                    }
                }
                OsKey::Space => {
                    if tracker.space_down {
                        tracker.space_down = false;
                        if !tracker.enter_down {
                            out.push(WindowAction::Input(RawInput::KeyUp(HoldKey::Activate)));
                        }
                    }
                }
                _ => {}
            },
            OsEvent::Char(ch) if accepts_text && is_text_input_char(*ch) => {
                out.push(WindowAction::Text(NativeText::Commit(ch.to_string())));
            }
            OsEvent::DirectText(s) if accepts_text => {
                out.push(WindowAction::Text(NativeText::Commit(s.clone())));
            }
            OsEvent::ImeStart => tracker.ime.start(owner),
            OsEvent::ImePreedit(s) => {
                if tracker.ime == NativeIme::Idle {
                    tracker.ime.start(owner);
                }
                if matches!(tracker.ime, NativeIme::Composing(_)) {
                    out.push(WindowAction::Text(NativeText::Compose(sanitize_ime_text(
                        s,
                    ))));
                }
            }
            OsEvent::ImeCommit(s) => {
                if std::mem::take(&mut tracker.ime) != NativeIme::Retired && accepts_text {
                    let clean = sanitize_ime_text(s);
                    if !clean.is_empty() {
                        out.push(WindowAction::Text(NativeText::Commit(clean)));
                    }
                }
            }
            OsEvent::ImeCancel => {
                if matches!(std::mem::take(&mut tracker.ime), NativeIme::Composing(_)) {
                    out.push(WindowAction::Text(NativeText::Cancel));
                }
            }
            OsEvent::Paste(s) if accepts_text => {
                let clean = sanitize_paste_text(s);
                if !clean.is_empty() {
                    out.push(WindowAction::Text(NativeText::Commit(clean)));
                }
            }
            _ => {}
        }
    }
}

fn map_to_panel_unclamped(layout: &ViewportLayout, x: i32, y: i32) -> Point {
    let lx = (i64::from(x - layout.dest.x) * i64::from(layout.panel_w))
        .div_euclid(i64::from(layout.dest.w.max(1)));
    let ly = (i64::from(y - layout.dest.y) * i64::from(layout.panel_h))
        .div_euclid(i64::from(layout.dest.h.max(1)));
    Point::new(
        lx.clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i32,
        ly.clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i32,
    )
}

fn clamp_to_panel(layout: &ViewportLayout, x: i32, y: i32) -> Point {
    let pt = map_to_panel_unclamped(layout, x, y);
    Point::new(
        pt.x.clamp(0, layout.panel_w.saturating_sub(1) as i32),
        pt.y.clamp(0, layout.panel_h.saturating_sub(1) as i32),
    )
}

fn run_session<A: App, F: FontProvider + TextMeasurer>(
    session: &mut AppSession<'_, '_, A, F>,
    mut config: WindowConfig,
) -> Result<(), String> {
    let (panel_w, panel_h) = (session.screen().width(), session.screen().height());
    let (init_w, init_h) = config.initial_client_size(panel_w, panel_h);
    let mut native = NativeWindow::open(&config.title, init_w, init_h)?;
    let (cw, ch) = native.client_size();
    let mut dpi_scale = native.dpi_scale();
    let mut layout =
        ViewportLayout::compute_with_dpi(cw, ch, panel_w, panel_h, config.show_hud, dpi_scale);
    let mut compositor = WindowCompositor::new();
    let wall_start = Instant::now();
    let mut clock = ClockController::new(InstantMs(session.snapshot().now_ms), wall_start);
    let mut tracker = InteractionTracker::new();
    let mut trace = Trace::with_metadata(
        Size::new(panel_w, panel_h),
        session.engine().input_profile(),
    );
    let mut os_events = Vec::new();
    let mut actions = Vec::new();
    let mut dirty_overlay = session.snapshot().damage.clone();
    let mut bands_overlay = session.snapshot().band_rects.clone();
    let mut needs_redraw = true;
    let mut last_b1_tick = wall_start;
    let mut last_text_enabled = false;
    let mut last_ime_area: Option<ImeRect> = None;

    let refresh_overlays =
        |s: &AppSession<'_, '_, A, F>, dirty: &mut Vec<Rect>, bands: &mut Vec<Rect>| {
            let snap = s.snapshot();
            *dirty = snap.damage.clone();
            *bands = snap.band_rects.clone();
        };

    loop {
        if let Some(limit_ms) = config.auto_close_ms
            && wall_start.elapsed() >= Duration::from_millis(limit_ms)
            && !needs_redraw
        {
            return Ok(());
        }

        let owner = session.engine().text_owner();
        tracker.ime.observe(owner);
        let accepts_text = owner.is_some();
        if accepts_text != last_text_enabled {
            last_text_enabled = accepts_text;
            native.set_text_input_enabled(accepts_text);
            if !accepts_text {
                last_ime_area = None;
                native.set_ime_area(None);
            }
        }
        if accepts_text {
            let (focus_rect, _) = inspect_engine_rects(session.engine(), None);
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
        let wall_now = Instant::now();
        let b1_now = InstantMs(wall_now.saturating_duration_since(wall_start).as_millis() as u64);
        let mut now = clock.sample_wall(wall_now);

        for event in &os_events {
            actions.clear();
            let mut resized = None;
            let owner = session.engine().text_owner();
            translate_os_events(
                std::slice::from_ref(event),
                &layout,
                owner,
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

            for action in actions.drain(..) {
                match action {
                    WindowAction::Close => return Ok(()),
                    WindowAction::FocusLostReset | WindowAction::CancelB1 => {
                        tracker.b1 = B1Emulator::new();
                        let prev_frame = session.snapshot().frame_id;
                        session.set_focused_pressed(now, false, false)?;
                        if session.snapshot().frame_id != prev_frame {
                            trace.record_focused_pressed(now, false);
                            refresh_overlays(session, &mut dirty_overlay, &mut bands_overlay);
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
                            let prev_frame = session.snapshot().frame_id;
                            session.step_recorded(now, None, false, Some(&mut trace))?;
                            if session.snapshot().frame_id != prev_frame {
                                refresh_overlays(session, &mut dirty_overlay, &mut bands_overlay);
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
                            session.snapshot().frame_id,
                            now.0
                        ));
                        std::fs::write(&path, trace.as_str()).map_err(|e| e.to_string())?;
                        native.set_title(&format!("{} [Saved {}]", config.title, path.display()));
                    }
                    WindowAction::SaveScreenshot => {
                        let dir = PathBuf::from("target/sim-screenshots");
                        let _ = std::fs::create_dir_all(&dir);
                        let path = dir.join(format!(
                            "liuli-frame-{}-{}ms.png",
                            session.snapshot().frame_id,
                            now.0
                        ));
                        std::fs::write(&path, session.screen().to_png())
                            .map_err(|e| e.to_string())?;
                        native.set_title(&format!("{} [Saved {}]", config.title, path.display()));
                    }
                    WindowAction::B1Raw(raw) => {
                        let (changed, ev) = tracker.b1.sample(raw, b1_now);
                        if let Some(p) = changed {
                            session.set_focused_pressed(now, p, false)?;
                            trace.record_focused_pressed(now, p);
                            refresh_overlays(session, &mut dirty_overlay, &mut bands_overlay);
                            needs_redraw = true;
                        }
                        if let Some(input) = ev {
                            session.step_recorded(now, Some(input), false, Some(&mut trace))?;
                            refresh_overlays(session, &mut dirty_overlay, &mut bands_overlay);
                            needs_redraw = true;
                        }
                    }
                    WindowAction::Input(input) => {
                        if let (RawInput::PointerDown { id, pos }, NativeIme::Composing(editor)) =
                            (input, tracker.ime)
                        {
                            tracker.ime = NativeIme::Retired;
                            session
                                .composition_press(
                                    now,
                                    id,
                                    pos,
                                    CompositionRoute::Owner(Some(editor)),
                                    false,
                                    Some(&mut trace),
                                )
                                .map_err(|error| error.message)?;
                        } else {
                            session.step_recorded(now, Some(input), false, Some(&mut trace))?;
                        }
                        refresh_overlays(session, &mut dirty_overlay, &mut bands_overlay);
                        needs_redraw = true;
                    }
                    WindowAction::Text(text) => {
                        text.dispatch(session, owner, now, &mut trace)?;
                        refresh_overlays(session, &mut dirty_overlay, &mut bands_overlay);
                        needs_redraw = true;
                    }
                }
                tracker.ime.observe(session.engine().text_owner());
            }
        }

        let (b1_changed, b1_ev) = tracker.b1.sample(tracker.b1_raw_down(), b1_now);
        if let Some(p) = b1_changed {
            session.set_focused_pressed(now, p, false)?;
            trace.record_focused_pressed(now, p);
            refresh_overlays(session, &mut dirty_overlay, &mut bands_overlay);
            needs_redraw = true;
        }
        if let Some(input) = b1_ev {
            session.step_recorded(now, Some(input), false, Some(&mut trace))?;
            refresh_overlays(session, &mut dirty_overlay, &mut bands_overlay);
            needs_redraw = true;
        }
        if tracker.b1.is_pressed() && last_b1_tick.elapsed() >= Duration::from_millis(45) {
            last_b1_tick = wall_now;
            needs_redraw = true;
        }

        tracker.ime.observe(session.engine().text_owner());
        let prev_frame = session.snapshot().frame_id;
        session.step_recorded(now, None, false, Some(&mut trace))?;
        if session.snapshot().frame_id != prev_frame {
            refresh_overlays(session, &mut dirty_overlay, &mut bands_overlay);
            needs_redraw = true;
        }

        if needs_redraw {
            let (focus_rect, hover_rect) = if config.show_inspector {
                inspect_engine_rects(session.engine(), tracker.hover_pos)
            } else {
                (None, None)
            };
            let status = HudStatus {
                filter: config.filter,
                frame_id: session.snapshot().frame_id,
                now_ms: now.0,
                paused: clock.is_paused(),
                rate: clock.rate(),
                b1_hold_ms: tracker.b1.hold_duration_ms(b1_now),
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
            let px =
                compositor.compose_with_bands(&layout, session.screen().words(), &status, bands);
            native.present(px, layout.client_w, layout.client_h);
            needs_redraw = false;
        }

        let wake = session.engine().wakeup(now);
        let b1_wake = tracker.b1.next_deadline();
        let b1_wait = match b1_wake {
            NextWakeup::Now => Some(Duration::ZERO),
            NextWakeup::At(t) => Some(Duration::from_millis(t.0.saturating_sub(b1_now.0).max(1))),
            NextWakeup::OnEvent => None,
        };
        let mut wait = if clock.is_paused() {
            b1_wait
        } else {
            let eng_wait = match wake {
                NextWakeup::Now => Some(Duration::ZERO),
                NextWakeup::At(t) => {
                    let virt_delta = t.0.saturating_sub(now.0);
                    let rate = u64::from(clock.rate().max(1));
                    Some(Duration::from_millis(virt_delta.div_ceil(rate).max(1)))
                }
                NextWakeup::OnEvent => None,
            };
            match (eng_wait, b1_wait) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            }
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

    const EDITOR: TextOwner = TextOwner {
        page: 0,
        scope: Key(1),
        key: Key(2),
    };

    #[test]
    fn native_ime_keeps_its_editor_across_timer_page_changes_and_replay() {
        #[derive(Default)]
        struct Editors {
            page: u8,
            edits: Vec<(u8, String)>,
        }
        impl App for Editors {
            type Model = Self;
            type Msg = ();
            fn view(m: &Self) -> impl Scene {
                let color = Rgb565::new(m.page, (m.edits.len() * 4) as u8, 10);
                layout(Key(1), NodeProps::new().bg(color), |ui| {
                    ui.custom(
                        Key(2),
                        NodeProps::new()
                            .focusable(true)
                            .size(Length::Px(8), Length::Px(8)),
                    )
                })
            }
            fn page_id(m: &Self) -> u8 {
                m.page
            }
            fn on_timer(m: &mut Self, now: InstantMs) -> Change {
                let page = u8::from((4..8).contains(&now.0));
                if m.page == page {
                    return Change::Unchanged;
                }
                m.page = page;
                Change::View
            }
            fn accepts_text(_: &Self, key: Key) -> bool {
                key == Key(2)
            }
            fn update_text(
                m: &mut Self,
                _: Key,
                op: TextInput<'_>,
                _: InstantMs,
            ) -> Option<Change> {
                m.edits.push((m.page, format!("{op:?}")));
                Some(Change::View)
            }
            fn update(_: &mut Self, _: (), _: InstantMs) -> Change {
                Change::Unchanged
            }
            fn on_action(_: &Self, _: UiAction) -> Option<()> {
                None
            }
        }
        fn session(storage: &mut Storage) -> AppSession<'_, 'static, Editors, Lf4Font<'static>> {
            let font =
                Lf4Font::from_bytes(include_bytes!("../../../apps/settings/assets/settings.lf4"))
                    .unwrap();
            AppSession::new(
                storage,
                Editors::default(),
                font,
                Size::new(24, 16),
                InstantMs(0),
                true,
            )
            .unwrap()
        }
        let layout = ViewportLayout::compute(440, 200, 24, 16, false);
        for terminal in [OsEvent::ImeCommit("é🙂".into()), OsEvent::ImeCancel] {
            for old_returns in [false, true] {
                let mut storage = Storage::new();
                let mut live = session(&mut storage);
                let mut tracker = InteractionTracker::new();
                let mut trace =
                    Trace::with_metadata(Size::new(24, 16), live.engine().input_profile());
                let mut events = vec![
                    (1, OsEvent::ImeStart),
                    (1, OsEvent::ImePreedit("输入".into())),
                ];
                if old_returns {
                    // The preedit update itself runs the timer and replaces A with B.
                    events.extend([
                        (4, OsEvent::ImePreedit("旧".into())),
                        (4, OsEvent::Char('B')),
                        (5, OsEvent::DirectText("ab".into())),
                        (8, OsEvent::ImePreedit("late".into())),
                    ]);
                }
                let terminal_time = if old_returns { 9 } else { 4 };
                events.extend([
                    (terminal_time, terminal.clone()),
                    (terminal_time, OsEvent::Paste("Z".into())),
                    (terminal_time, OsEvent::ImeStart),
                    (terminal_time, OsEvent::ImePreedit("新".into())),
                    (terminal_time, OsEvent::ImeCommit("新".into())),
                ]);
                for (ms, event) in events {
                    // The native loop samples the owner separately for each event in its OS queue.
                    let owner = live.engine().text_owner();
                    let mut actions = Vec::new();
                    translate_os_events(
                        &[event],
                        &layout,
                        owner,
                        &mut tracker,
                        &mut actions,
                        &mut None,
                        &mut false,
                    );
                    for action in actions {
                        if let WindowAction::Text(text) = action {
                            text.dispatch(&mut live, owner, InstantMs(ms), &mut trace)
                                .unwrap();
                        }
                        tracker.ime.observe(live.engine().text_owner());
                    }
                    // The idle window iteration advances even when a stale update was discarded.
                    live.step_recorded(InstantMs(ms), None, true, Some(&mut trace))
                        .unwrap();
                    tracker.ime.observe(live.engine().text_owner());
                }
                let page = if old_returns { 0 } else { 1 };
                let mut expected = vec![(0, "Compose(\"输入\")".to_owned())];
                if old_returns {
                    expected.push((1, "Commit(\"B\")".to_owned()));
                    expected.push((1, "Commit(\"ab\")".to_owned()));
                }
                for op in ["Commit(\"Z\")", "Compose(\"新\")", "Commit(\"新\")"] {
                    expected.push((page, op.to_owned()));
                }
                assert_eq!(live.engine().model().edits, expected);
                let mut replay_storage = Storage::new();
                let mut replay = session(&mut replay_storage);
                crate::trace::replay_trace(&mut replay, trace.as_str()).unwrap();
                assert_eq!(replay.engine().model().edits, expected);
                assert_eq!(replay.screen().to_png(), live.screen().to_png());
            }
        }
    }

    #[test]
    fn capture_loss_cancels_only_an_unreleased_pointer() {
        let layout = ViewportLayout::compute(440, 200, 128, 64, true);
        let (x, y) = (layout.dest.x + 10, layout.dest.y + 10);
        for released in [false, true] {
            let mut tracker = InteractionTracker::new();
            tracker.ime = NativeIme::Composing(EDITOR);
            tracker.enter_down = true;
            let mut events = vec![OsEvent::PointerDown { x, y }];
            if released {
                events.push(OsEvent::PointerUp { x, y });
            }
            events.push(OsEvent::PointerCaptureLost);
            let mut actions = Vec::new();
            translate_os_events(
                &events,
                &layout,
                Some(EDITOR),
                &mut tracker,
                &mut actions,
                &mut None,
                &mut false,
            );
            let pt = Point::new(5, 5);
            let id = PointerId(1);
            assert_eq!(
                actions,
                [
                    WindowAction::Input(RawInput::PointerDown { id, pos: pt }),
                    WindowAction::Input(if released {
                        RawInput::PointerUp { id, pos: pt }
                    } else {
                        RawInput::PointerCancel { id }
                    }),
                ]
            );
            assert!(tracker.ime == NativeIme::Composing(EDITOR) && tracker.enter_down);
        }
    }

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
            None,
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
                WindowAction::Input(RawInput::KeyDown(HoldKey::Activate)),
                WindowAction::Input(RawInput::PointerDown {
                    id: PointerId(1),
                    pos: Point::new(5, 5),
                }),
                WindowAction::Input(RawInput::CancelAll),
                WindowAction::FocusLostReset,
            ]
        );
        assert!(!tracker.left_down_panel);
        assert!(!tracker.enter_down);
        assert!(!tracker.space_down);

        // 2. Text mode: IME compose/commit/cancel, Escape non-composing Back vs composing Cancel, hover leave clear.
        actions.clear();
        let text_events = vec![
            OsEvent::Char('\u{F700}'),
            OsEvent::Char('\u{007F}'),
            OsEvent::KeyDown {
                key: OsKey::Escape,
                repeat: false,
            },
            OsEvent::ImePreedit("gao\u{0001}".into()),
            OsEvent::KeyDown {
                key: OsKey::Escape,
                repeat: false,
            },
            OsEvent::ImeStart,
            OsEvent::ImeCommit("告\u{F701}警".into()),
            OsEvent::ImeStart,
            OsEvent::ImeCancel,
            OsEvent::Paste("a\r\nb\tc\u{0007}".into()),
            OsEvent::KeyDown {
                key: OsKey::Space,
                repeat: false,
            },
            OsEvent::PointerMove {
                x: layout.dest.x + 2,
                y: layout.dest.y + 2,
            },
            OsEvent::PointerMove { x: 0, y: 0 },
        ];
        translate_os_events(
            &text_events,
            &layout,
            Some(EDITOR),
            &mut tracker,
            &mut actions,
            &mut resized,
            &mut redraw,
        );
        assert_eq!(
            actions,
            vec![
                WindowAction::Input(RawInput::Back),
                WindowAction::Text(NativeText::Compose("gao".into())),
                WindowAction::Text(NativeText::Cancel),
                WindowAction::Text(NativeText::Commit("告警".into())),
                WindowAction::Text(NativeText::Cancel),
                WindowAction::Text(NativeText::Commit("a b c".into())),
                WindowAction::Input(RawInput::PointerHover {
                    id: PointerId(1),
                    pos: Point::new(1, 1),
                }),
                WindowAction::Input(RawInput::PointerHover {
                    id: PointerId(1),
                    pos: Point::new(-1, -1),
                }),
            ]
        );

        // Stale ime_composing must reset when accepts_text turns false so returning to a text field
        // routes Escape as RawInput::Back rather than swallowing it as TextKey::Cancel.
        actions.clear();
        translate_os_events(
            &[OsEvent::ImePreedit("ni".into())],
            &layout,
            Some(EDITOR),
            &mut tracker,
            &mut actions,
            &mut resized,
            &mut redraw,
        );
        assert_eq!(tracker.ime, NativeIme::Composing(EDITOR));
        actions.clear();
        translate_os_events(
            &[],
            &layout,
            None,
            &mut tracker,
            &mut actions,
            &mut resized,
            &mut redraw,
        );
        assert_eq!(tracker.ime, NativeIme::Retired);
        translate_os_events(
            &[OsEvent::KeyDown {
                key: OsKey::Escape,
                repeat: false,
            }],
            &layout,
            Some(EDITOR),
            &mut tracker,
            &mut actions,
            &mut resized,
            &mut redraw,
        );
        assert_eq!(actions, vec![WindowAction::Input(RawInput::Back)]);
    }

    #[test]
    fn unclamped_drag_release_right_click_noop_and_space_hold() {
        let layout = ViewportLayout::compute(440, 200, 128, 64, true);
        let mut tracker = InteractionTracker::new();
        let mut actions = Vec::new();
        let mut resized = None;
        let mut redraw = false;

        let events = vec![
            OsEvent::PointerDown {
                x: layout.dest.x + 10,
                y: layout.dest.y + 10,
            },
            // Dragging and releasing outside the panel stays unclamped for active capture.
            OsEvent::PointerMove {
                x: layout.dest.x - 12,
                y: layout.dest.y + layout.dest.h as i32 + 9,
            },
            OsEvent::PointerUp {
                x: layout.dest.x - 12,
                y: layout.dest.y + layout.dest.h as i32 + 9,
            },
            // Right click must never synthesize B1Raw.
            OsEvent::RightDown,
            OsEvent::RightUp,
            // Space holds/releases HoldKey::Activate cleanly.
            OsEvent::KeyDown {
                key: OsKey::Space,
                repeat: false,
            },
            OsEvent::KeyUp(OsKey::Space),
        ];
        translate_os_events(
            &events,
            &layout,
            None,
            &mut tracker,
            &mut actions,
            &mut resized,
            &mut redraw,
        );
        let drag_move = match actions[1] {
            WindowAction::Input(RawInput::PointerMove { pos, .. }) => pos,
            ref other => panic!("expected PointerMove, got {other:?}"),
        };
        assert!(drag_move.x < 0 && drag_move.y >= 64, "got {drag_move:?}");
        let drag_up = match actions[2] {
            WindowAction::Input(RawInput::PointerUp { pos, .. }) => pos,
            ref other => panic!("expected PointerUp, got {other:?}"),
        };
        assert_eq!(drag_up, drag_move);
        assert!(
            !actions.iter().any(|a| matches!(a, WindowAction::B1Raw(_))),
            "right click must not trigger B1Raw: {actions:?}"
        );
        assert_eq!(
            actions[3..],
            [
                WindowAction::Input(RawInput::KeyDown(HoldKey::Activate)),
                WindowAction::Input(RawInput::KeyUp(HoldKey::Activate)),
            ]
        );
    }

    #[test]
    fn window_trace_formats_nav_text_and_pointer_for_replay() {
        let mut trace = Trace::new();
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
        assert!(trace.as_str().starts_with("liuli-trace 1\n"));
        assert!(trace.as_str().contains("16 kind=nav_down\n"));
        assert!(trace.as_str().contains("32 kind=activate\n"));
        assert!(trace.as_str().contains("48 kind=down&v=1&x=10&y=20\n"));
        assert!(trace.as_str().contains("64 text compose e5918ae8ada6\n"));
        assert!(trace.as_str().contains("80 text commit e5918ae8ada6\n"));
        assert!(trace.as_str().contains("96 tick\n"));
    }

    #[test]
    fn retina_dpi_hud_text_uses_full_client_stride_without_scanline_skew() {
        let layout = ViewportLayout::compute_with_dpi(1600, 1016, 800, 480, true, 2);
        let hud = layout.hud.expect("Retina HUD must be visible");
        assert_eq!(layout.hud_scale, 2);
        let words = vec![0u16; 800 * 480];
        let status = HudStatus {
            filter: DisplayFilter::Rgb565,
            frame_id: 42,
            now_ms: 1280,
            paused: false,
            rate: 1,
            b1_hold_ms: None,
            b1_down: false,
            focus_rect: None,
            hover_rect: None,
            damage: &[],
        };
        let mut comp = WindowCompositor::new();
        let px = comp.compose(&layout, &words, &status);
        let cw = layout.client_w as usize;

        // 1. Panel pixels above HUD must remain pure black (zero bleed from skewed HUD text stride).
        for y in 0..layout.dest.h as usize {
            let row_start = (layout.dest.y as usize + y) * cw + layout.dest.x as usize;
            assert!(
                px[row_start..row_start + layout.dest.w as usize]
                    .iter()
                    .all(|&c| c == 0),
                "Retina HUD text must never bleed into panel row {y}"
            );
        }

        // 2. Every HUD status glyph pixel (`0x009D_B0C9`) at `hud_scale == 2` must form aligned 2x2 blocks.
        let text_col = 0x009D_B0C9u32;
        let mut glyph_pixels = 0usize;
        let y0 = hud.y as usize;
        let y1 = (hud.y + hud.h as i32) as usize;
        let mut y = y0;
        while y + 1 < y1 {
            for x in 0..cw.saturating_sub(1) {
                if px[y * cw + x] == text_col {
                    glyph_pixels += 1;
                    // On the first row of a 2x2 block, the row immediately below at the same `x` must match!
                    if y == y0 || px[(y - 1) * cw + x] != text_col {
                        assert_eq!(
                            px[(y + 1) * cw + x],
                            text_col,
                            "2x Retina HUD glyph pixel at ({x}, {y}) must align vertically without stride skew"
                        );
                    }
                }
            }
            y += 1;
        }
        assert!(
            glyph_pixels > 200,
            "Retina HUD info text must render legibly"
        );
    }
}
