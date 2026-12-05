use liuli::prelude::*;

/// When a [`Marquee`] automatically scrolls overflowing text.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum MarqueeMode {
    /// Stay static with trailing ellipsis until focused or hovered, then scroll after `pause_ms`.
    #[default]
    OnFocus = 0,
    /// Continuously scroll whenever text overflows its viewport.
    Always = 1,
}

/// Deterministic, zero-allocation ping-pong marquee animator implementing [`Animation`].
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct Marquee {
    pub mode: MarqueeMode,
    pub pause_ms: u16,
    pub speed_px_per_sec: u16,
    focused: bool,
    hovered: bool,
    reduced: bool,
    overflow_px: Option<u16>,
    origin_ms: Option<InstantMs>,
    last_sample_ms: Option<InstantMs>,
    elapsed_ms: u32,
    last_offset_px: i32,
    tick: u32,
}

impl Default for Marquee {
    fn default() -> Self {
        Self::new()
    }
}

impl Marquee {
    #[inline]
    pub const fn new() -> Self {
        Self {
            mode: MarqueeMode::OnFocus,
            pause_ms: 600,
            speed_px_per_sec: 36,
            focused: false,
            hovered: false,
            reduced: false,
            overflow_px: None,
            origin_ms: None,
            last_sample_ms: None,
            elapsed_ms: 0,
            last_offset_px: 0,
            tick: 1,
        }
    }

    /// Construct a [`Marquee`] initialized from a theme [`Motion`] policy.
    #[inline]
    pub const fn from_motion(motion: crate::Motion) -> Self {
        Self::new().with_reduced_motion(motion.reduced)
    }

    #[inline]
    pub const fn with_reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced = reduced;
        self
    }

    /// Apply a theme [`Motion`] policy (`reduced_motion`) to this marquee state.
    pub fn apply_motion(&mut self, motion: crate::Motion) {
        self.set_reduced_motion(motion.reduced);
    }

    /// Honor reduced-motion / E-Ink preferences by rendering static ellipsis without timer wakeups.
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        if self.reduced != reduced {
            self.reduced = reduced;
            if reduced {
                self.origin_ms = None;
                self.last_sample_ms = None;
                self.elapsed_ms = 0;
                self.last_offset_px = 0;
            }
            self.bump_tick();
        }
    }

    #[inline]
    pub const fn is_reduced_motion(&self) -> bool {
        self.reduced
    }

    #[inline]
    pub const fn with_mode(mut self, mode: MarqueeMode) -> Self {
        self.mode = mode;
        self
    }

    #[inline]
    pub const fn with_pause_ms(mut self, pause_ms: u16) -> Self {
        self.pause_ms = pause_ms;
        self
    }

    #[inline]
    pub const fn with_speed(mut self, px_per_sec: u16) -> Self {
        self.speed_px_per_sec = if px_per_sec == 0 { 1 } else { px_per_sec };
        self
    }

    #[inline]
    pub const fn is_active(&self) -> bool {
        !self.reduced && (matches!(self.mode, MarqueeMode::Always) || self.focused || self.hovered)
    }

    #[inline]
    pub const fn is_focused(&self) -> bool {
        self.focused
    }

    #[inline]
    pub const fn is_hovered(&self) -> bool {
        self.hovered
    }

    #[inline]
    pub const fn is_scrolling(&self) -> bool {
        self.is_active() && !matches!(self.overflow_px, Some(0))
    }

    #[inline]
    pub const fn revision(&self) -> u32 {
        self.tick
    }

    fn bump_tick(&mut self) {
        self.tick = self.tick.wrapping_add(1).max(1);
    }

    fn reset_phase(&mut self, now: InstantMs) {
        self.origin_ms = self.is_active().then_some(now);
        self.last_sample_ms = None;
        self.elapsed_ms = 0;
        self.last_offset_px = 0;
        self.bump_tick();
    }

    /// Update focus state, restarting the initial hold delay when newly activated.
    pub fn set_focused(&mut self, focused: bool, now: InstantMs) -> bool {
        if self.focused == focused {
            return false;
        }
        let was_active = self.is_active();
        self.focused = focused;
        let now_active = self.is_active();
        if was_active != now_active || focused {
            self.reset_phase(now);
        }
        true
    }

    /// Update hover state, restarting the initial hold delay when newly activated.
    pub fn set_hovered(&mut self, hovered: bool, now: InstantMs) -> bool {
        if self.hovered == hovered {
            return false;
        }
        let was_active = self.is_active();
        self.hovered = hovered;
        let now_active = self.is_active();
        if was_active != now_active || hovered {
            self.reset_phase(now);
        }
        true
    }

    /// Inform the animator of exact overflow pixels so non-overflowing nodes sleep on `OnEvent`.
    pub fn set_overflow(&mut self, overflow_px: u16, now: InstantMs) {
        if self.overflow_px == Some(overflow_px) {
            return;
        }
        self.overflow_px = Some(overflow_px);
        if overflow_px == 0 {
            self.elapsed_ms = 0;
            self.last_offset_px = 0;
            self.origin_ms = None;
            self.last_sample_ms = None;
        } else if self.is_active() && self.origin_ms.is_none() {
            self.origin_ms = Some(now);
            self.last_sample_ms = None;
        }
        self.bump_tick();
    }

    /// Measure `text` against `key`'s layout box inside `App::resolve_layout` to avoid wasted wakeups.
    pub fn sync_layout(
        &mut self,
        key: Key,
        text: &str,
        font: FontId,
        pad_x: u16,
        layout: &LayoutContext<'_>,
    ) {
        let Some(rect) = layout.current_rect(key) else {
            return;
        };
        let letter_spacing = layout
            .tree
            .node_by_key(key)
            .map_or(0, |n| n.props.letter_spacing);
        let inner_w = rect.w.saturating_sub(u32::from(pad_x).saturating_mul(2));
        let full_w = layout
            .fonts
            .measure(
                text,
                TextMeasureSpec::new(font, u32::MAX / 4)
                    .max_lines(1)
                    .ellipsis(EllipsisMode::None)
                    .wrap(WrapMode::None)
                    .letter_spacing(letter_spacing),
            )
            .size
            .width;
        let over = full_w.saturating_sub(inner_w).min(u16::MAX as u32) as u16;
        self.set_overflow(over, layout.now);
    }

    /// Synchronize overflow extent directly from `key`'s committed node properties (`text`, `font`,
    /// `padding`, and `letter_spacing`) without duplicating parameters in `App::resolve_layout`.
    pub fn sync_node(&mut self, key: Key, layout: &LayoutContext<'_>) {
        let Some(node) = layout.tree.node_by_key(key) else {
            return;
        };
        let txt = layout.tree.text_str(node.props.text());
        let pad_x = u16::from(node.props.padding.left.max(node.props.padding.right));
        self.sync_layout(key, txt, node.props.font(), pad_x, layout);
    }

    #[inline]
    pub fn offset_px(&self) -> i32 {
        self.sample_offset(u32::from(self.overflow_px.unwrap_or(0)))
    }

    /// Deterministically compute horizontal pixel offset for an explicit `overflow_px` extent.
    pub fn sample_offset(&self, overflow_px: u32) -> i32 {
        if !self.is_active() || overflow_px == 0 {
            return 0;
        }
        let speed = u64::from(self.speed_px_per_sec.max(1));
        let travel_ms = (u64::from(overflow_px) * 1000).div_ceil(speed).max(1);
        let pause = u64::from(self.pause_ms);
        let end_pause_at = pause + travel_ms;
        let back_at = end_pause_at + pause;
        let period = back_at + travel_ms;
        let t = u64::from(self.elapsed_ms) % period;
        if t < pause {
            0
        } else if t < end_pause_at {
            ((t - pause) * u64::from(overflow_px) / travel_ms) as i32
        } else if t < back_at {
            overflow_px as i32
        } else {
            let rev_t = t - back_at;
            (overflow_px as i32) - ((rev_t * u64::from(overflow_px)) / travel_ms) as i32
        }
    }
}

impl Animation for Marquee {
    fn sync_state(&mut self, focused: bool, hovered: bool, now: InstantMs) -> bool {
        let prev_offset = self.last_offset_px;
        let f_changed = self.set_focused(focused, now);
        let h_changed = self.set_hovered(hovered, now);
        (f_changed || h_changed) && prev_offset != self.last_offset_px
    }

    fn advance(&mut self, now: InstantMs) -> bool {
        if !self.is_active() || self.overflow_px == Some(0) {
            self.origin_ms = None;
            self.last_sample_ms = None;
            self.elapsed_ms = 0;
            let changed = self.last_offset_px != 0;
            self.last_offset_px = 0;
            return changed;
        }
        let origin = *self.origin_ms.get_or_insert(now);
        self.last_sample_ms = Some(now);
        self.elapsed_ms = now.saturating_sub(origin).min(u32::MAX as u64) as u32;
        if let Some(over) = self.overflow_px {
            let next_off = self.sample_offset(u32::from(over));
            let changed = next_off != self.last_offset_px;
            self.last_offset_px = next_off;
            if changed {
                self.bump_tick();
            }
            changed
        } else if self.elapsed_ms >= u32::from(self.pause_ms) {
            self.bump_tick();
            true
        } else {
            false
        }
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        if !self.is_active() || self.overflow_px == Some(0) {
            return NextWakeup::OnEvent;
        }
        let Some(origin) = self.origin_ms else {
            return NextWakeup::At(now.saturating_add(u64::from(self.pause_ms).max(16)));
        };
        let pause = u64::from(self.pause_ms);
        let Some(last) = self.last_sample_ms else {
            return NextWakeup::At(origin.saturating_add(pause));
        };
        if let Some(over) = self.overflow_px {
            let speed = u64::from(self.speed_px_per_sec.max(1));
            let travel_ms = (u64::from(over) * 1000).div_ceil(speed).max(1);
            let period = pause + travel_ms + pause + travel_ms;
            let last_elapsed = last.saturating_sub(origin);
            let cycle_start = (last_elapsed / period) * period;
            let t_last = last_elapsed % period;
            if t_last < pause {
                return NextWakeup::At(origin.saturating_add(cycle_start + pause));
            }
            let end_pause_at = pause + travel_ms;
            if t_last >= end_pause_at
                && t_last < end_pause_at + pause
                && self.last_offset_px == i32::from(over)
            {
                return NextWakeup::At(origin.saturating_add(cycle_start + end_pause_at + pause));
            }
        }
        NextWakeup::At(last.saturating_add(16))
    }

    fn cancel(&mut self, _now: InstantMs) {
        self.origin_ms = None;
        self.last_sample_ms = None;
        self.elapsed_ms = 0;
        self.last_offset_px = 0;
    }
}

#[cfg(feature = "widget-behaviors")]
fn measure_marquee_label(
    props: &StoredProps,
    _metrics: PartMetrics,
    font: FontId,
    available: Size,
    measurer: &dyn liuli::core::layout::TextMeasurer,
) -> Size {
    let lh = measurer.line_height(font).max(1);
    let pad_h = props.padding.horizontal();
    let pad_v = props.padding.vertical();
    let content_w = match props.text() {
        TextRef::Static(s) if !s.is_empty() => {
            let tw = measurer
                .measure_text(font, s, u32::MAX / 4, 1, false, TextAlign::Start)
                .size
                .width;
            tw.saturating_add(pad_h).min(available.width)
        }
        TextRef::Static(_) => pad_h.min(available.width),
        TextRef::Dynamic(_) => available.width,
    };
    Size::new(content_w, lh.saturating_add(pad_v).min(available.height))
}

#[cfg(feature = "widget-behaviors")]
static MARQUEE_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: Some(measure_marquee_label),
    layout: None,
    paint: None,
    on_pointer: None,
};

#[cfg(feature = "widget-behaviors")]
static MARQUEE_GEOMETRY: WidgetGeometry = WidgetGeometry::SURFACE.with_behavior(&MARQUEE_BEHAVIOR);

/// Declare a single-line custom marquee label backed by `NodeKind::Custom`.
#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn marquee_label(
    ui: &mut Children<'_, '_>,
    key: Key,
    mut props: NodeProps,
    marquee: &Marquee,
) -> Result<(), BuildError> {
    props.max_lines = 1;
    if marquee.is_reduced_motion() {
        props = props.reduced_motion(true);
    }
    #[cfg(feature = "widget-behaviors")]
    if props.geometry.is_none() {
        props.geometry = Some(&MARQUEE_GEOMETRY);
    }
    ui.custom(key, props)?;
    ui.set_custom_rev(key, marquee.revision())
}

/// Paint a [`marquee_label`], rendering static ellipsis when idle and smooth scrolling when active.
pub fn paint_marquee_label(
    marquee: &Marquee,
    props: &StoredProps,
    paint_state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    if sz.width == 0 || sz.height == 0 {
        return Ok(());
    }
    canvas.body_surface(
        canvas.background(),
        props.border_color(),
        props.border_width,
    )?;

    let pad = props.padding;
    let inner_w = sz.width.saturating_sub(pad.horizontal());
    let inner_h = sz.height.saturating_sub(pad.vertical());
    if inner_w == 0 || inner_h == 0 {
        return Ok(());
    }
    let font = props.font();
    let lh = canvas.line_height(font).min(inner_h);
    let ty = i32::from(pad.top) + ((inner_h.saturating_sub(lh)) / 2) as i32;
    let inner_rect = Rect::new(i32::from(pad.left), ty, inner_w, lh);

    let txt = canvas.node_text_str();
    if txt.is_empty() {
        return Ok(());
    }
    let full_w = canvas
        .measure_text_full(
            font,
            txt,
            u32::MAX / 4,
            1,
            EllipsisMode::None,
            TextAlign::Start,
            WrapMode::None,
            props.letter_spacing,
            props.line_spacing,
        )
        .size
        .width;
    let overflow = full_w.saturating_sub(inner_w);
    let reduced = marquee.is_reduced_motion() || props.reduced_motion();
    let active = !reduced
        && (marquee.is_active()
            || (matches!(marquee.mode, MarqueeMode::OnFocus)
                && (paint_state.focused || canvas.is_focused() || canvas.is_hovered())));

    if overflow == 0 || !active {
        return canvas.node_text(inner_rect, props, props.fg, props.text_align());
    }

    let off = marquee.sample_offset(overflow);
    let len_u16 = txt.len().min(u16::MAX as usize) as u16;
    let rtl = props.is_rtl();
    let draw_x = if rtl {
        i32::from(pad.left) - (overflow as i32) + off
    } else {
        i32::from(pad.left) - off
    };
    let draw_align = if rtl {
        TextAlign::End
    } else {
        TextAlign::Start
    };
    canvas.push_clip(Rect::new(
        i32::from(pad.left),
        i32::from(pad.top),
        inner_w,
        inner_h,
    ));
    let res = canvas.line_text_styled(
        Point::new(draw_x, ty),
        0,
        len_u16,
        font,
        props.fg,
        full_w.max(inner_w),
        draw_align,
        EllipsisMode::None,
        props.text_style().with_wrap(WrapMode::None),
        props.letter_spacing,
    );
    canvas.pop_clip();
    res
}
