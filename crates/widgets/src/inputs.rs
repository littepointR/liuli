use liuli::prelude::*;

use crate::Theme;

fn checked_progress(props: &StoredProps, state: PaintState) -> i32 {
    if props.has_state_motion() {
        state.anim_progress
    } else {
        i32::from(state.checked) * 1000
    }
}

/// Paint a checkbox box, checkmark stroke, and label onto a `WidgetCanvas`.
pub fn paint_checkbox(
    props: &StoredProps,
    state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let parts = *canvas.parts();
    let accent = parts.indicator_color().unwrap_or(props.accent);
    let box_sz = u32::from(parts.track_thickness().unwrap_or(18))
        .min(sz.height.saturating_sub(4))
        .max(8);
    let by = ((sz.height.saturating_sub(box_sz)) / 2) as i32;
    let bx = i32::from(parts.indicator_inset().unwrap_or(2));
    let progress = checked_progress(props, state);
    let track_bg = parts
        .track_color()
        .or(canvas.background())
        .unwrap_or_else(|| mix_rgb565(props.fg, Rgb565::new(0, 0, 0), 210));
    let is_mono = crate::canvas_ext::is_high_contrast_mono(accent, track_bg);
    let fill = if is_mono {
        if progress >= 500 { accent } else { track_bg }
    } else {
        liuli::core::paint::blend_rgb565_scale(track_bg, accent, progress, 1000)
    };
    let border = if state.focused {
        parts.focused_border().unwrap_or(props.focus_color)
    } else if state.checked {
        accent
    } else {
        canvas.foreground()
    };
    let squeeze = if is_mono && state.pressed && box_sz >= 8 {
        1i32
    } else {
        0
    };
    canvas.rounded_rect(
        Rect::new(
            bx + squeeze,
            by,
            box_sz.saturating_sub((squeeze as u32) * 2).max(4),
            box_sz,
        ),
        fill,
        if is_mono {
            parts.track_radius().unwrap_or(1).min(2)
        } else {
            parts.track_radius().unwrap_or(4)
        },
        Some(parts.track_border_color().unwrap_or(border)),
        parts.track_border_width().unwrap_or(1),
    )?;
    if progress >= 500 {
        let p0 = Point::new(bx + (box_sz as i32) / 4, by + (box_sz as i32) / 2);
        let p1 = Point::new(bx + (box_sz as i32 * 5) / 11, by + (box_sz as i32 * 3) / 4);
        let p2 = Point::new(bx + (box_sz as i32 * 4) / 5, by + (box_sz as i32) / 4);
        let tick = parts
            .icon_color()
            .unwrap_or_else(|| crate::canvas_ext::contrast_text_on(accent, track_bg, props.fg));
        let stroke_w = if box_sz <= 12 { 1 } else { 2 };
        canvas.line(p0, p1, tick, stroke_w, true)?;
        canvas.line(p1, p2, tick, stroke_w, true)?;
    }
    let gap = parts
        .icon_gap()
        .unwrap_or(if sz.height < 20 { 4 } else { 8 });
    let tx = bx + box_sz as i32 + i32::from(gap);
    let tw = sz.width.saturating_sub(tx as u32);
    if tw > 0 {
        let lh = canvas.line_height(props.font()).min(sz.height);
        let ty = sz.height.saturating_sub(lh).div_ceil(2) as i32;
        canvas.node_text(
            Rect::new(tx, ty, tw, lh),
            props,
            if state.enabled || parts.disabled_fg().is_some() || is_mono {
                canvas.foreground()
            } else {
                mix_rgb565(track_bg, canvas.foreground(), 145)
            },
            TextAlign::Start,
        )?;
    }
    Ok(())
}

/// Declare an accessible focusable checkbox row.
#[track_caller]
pub fn checkbox(
    ui: &mut Children<'_, '_>,
    key: Key,
    label: TextRef,
    checked: bool,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let h = theme.control_height.max(16);
    ui.custom(
        key,
        NodeProps {
            focus_color: theme.focus,
            focus_ring: theme.interaction.focus,
            radius: theme.shape.radius_sm.min(4),
            ..NodeProps::new()
                .with_parts(theme.parts.resolve(crate::WidgetClass::CHECKBOX))
                .width(Length::Fill(1))
                .height(Length::Px(u32::from(h)))
                .bg(theme.surface_alt)
                .fg(theme.text)
                .accent(theme.accent)
                .font(theme.font)
                .text(label)
                .state_motion(theme.motion.state(MotionState::Checked, None))
                .checked(checked)
                .focusable(true)
                .clickable(true)
        },
    )
}

/// Paint a circular radio selector indicator and label onto a `WidgetCanvas`.
pub fn paint_radio(
    props: &StoredProps,
    state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let parts = *canvas.parts();
    let accent = parts.indicator_color().unwrap_or(props.accent);
    let track_bg = parts.track_color().or(canvas.background());
    let is_mono = track_bg.is_some_and(|bg| crate::canvas_ext::is_high_contrast_mono(accent, bg));
    let rad = (sz.height.saturating_sub(4) / 2).clamp(4, 10) as u16;
    let cy = (sz.height / 2) as i32;
    let cx = i32::from(rad) + 3;
    let border = if state.focused {
        parts.focused_border().unwrap_or(props.focus_color)
    } else if state.checked {
        accent
    } else {
        canvas.foreground()
    };
    canvas.circle(
        Point::new(cx, cy),
        rad,
        track_bg,
        Some(parts.track_border_color().unwrap_or(border)),
        parts
            .track_border_width()
            .unwrap_or(if is_mono { 1 } else { 2 }),
    )?;
    let dot_r = (i32::from((rad / 2).max(2)) * checked_progress(props, state) / 1000) as u16;
    if dot_r > 0 {
        canvas.circle(Point::new(cx, cy), dot_r, Some(accent), None, 0)?;
    }
    let tx = cx + i32::from(rad) + if sz.height < 20 { 5 } else { 8 };
    let tw = sz.width.saturating_sub(tx as u32);
    if tw > 0 {
        let lh = canvas.line_height(props.font()).min(sz.height);
        let ty = sz.height.saturating_sub(lh).div_ceil(2) as i32;
        canvas.node_text(
            Rect::new(tx, ty, tw, lh),
            props,
            canvas.foreground(),
            TextAlign::Start,
        )?;
    }
    Ok(())
}

/// Declare an accessible focusable radio button row.
#[track_caller]
pub fn radio(
    ui: &mut Children<'_, '_>,
    key: Key,
    label: TextRef,
    selected: bool,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let h = theme.control_height.max(16);
    ui.custom(
        key,
        NodeProps {
            focus_color: theme.focus,
            focus_ring: theme.interaction.focus,
            ..NodeProps::new()
                .with_parts(theme.parts.resolve(crate::WidgetClass::RADIO))
                .width(Length::Fill(1))
                .height(Length::Px(u32::from(h)))
                .bg(theme.surface_alt)
                .fg(theme.text)
                .accent(theme.accent)
                .font(theme.font)
                .text(label)
                .state_motion(theme.motion.state(MotionState::Checked, None))
                .checked(selected)
                .focusable(true)
                .clickable(true)
        },
    )
}

/// Pure value state for a collapsible [`dropdown`] control.
#[derive(Clone, Copy, Eq, PartialEq, Debug, Default)]
pub struct DropdownState {
    pub open: bool,
    pub selected: usize,
}

impl DropdownState {
    #[inline]
    pub const fn new(selected: usize) -> Self {
        Self {
            open: false,
            selected,
        }
    }

    pub fn handle_action(
        &mut self,
        key: Key,
        trigger_key: Key,
        item_base_key: u32,
        option_count: usize,
    ) -> bool {
        if key == trigger_key {
            self.open = !self.open;
            return true;
        }
        if key.0 >= item_base_key {
            let idx = (key.0 - item_base_key) as usize;
            if idx < option_count {
                self.selected = idx;
                self.open = false;
                return true;
            }
        }
        false
    }
}

/// Declare a collapsible dropdown button and expandable option list.
#[track_caller]
#[allow(clippy::too_many_arguments)]
pub fn dropdown(
    ui: &mut Children<'_, '_>,
    wrap_key: Key,
    trigger_key: Key,
    list_key: Key,
    item_base_key: u32,
    options: &[&'static str],
    state: DropdownState,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let current = options
        .get(state.selected)
        .copied()
        .or_else(|| options.first().copied())
        .unwrap_or("");
    let col_props = NodeProps::new()
        .width(Length::Fill(1))
        .height(Length::Content)
        .gap(4);
    ui.column(wrap_key, col_props, |col| {
        col.button(
            trigger_key,
            NodeProps {
                focus_color: theme.focus,
                focus_ring: theme.interaction.focus,
                ..NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Px(u32::from(theme.control_height)))
                    .padding(EdgeInsets::symmetric(
                        theme.density.pad_x,
                        theme.density.pad_y,
                    ))
                    .bg(theme.surface_alt)
                    .fg(theme.text)
                    .accent(theme.accent)
                    .border(theme.border, theme.shape.border_width.max(1))
                    .radius(theme.shape.radius_md)
                    .font(theme.font)
                    .text(TextRef::Static(current))
                    .icon(IconKind::ChevronRight)
                    .focusable(true)
                    .clickable(true)
            },
        )?;
        if col.optional(state.open) && !options.is_empty() {
            let panel = NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Content)
                .padding(EdgeInsets::all(4))
                .gap(2)
                .bg(theme.surface)
                .border(theme.accent, theme.shape.border_width.max(1))
                .radius(theme.shape.radius_md);
            col.column(list_key, panel, |list| {
                for (i, &label) in options.iter().enumerate() {
                    let is_sel = i == state.selected;
                    list.button(
                        Key(item_base_key + i as u32),
                        NodeProps {
                            focus_color: theme.focus,
                            focus_ring: theme.interaction.focus,
                            ..NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(u32::from(
                                    theme.control_height.saturating_sub(2).max(14),
                                )))
                                .padding(EdgeInsets::symmetric(theme.density.pad_x, 0))
                                .bg(if is_sel {
                                    theme.accent
                                } else {
                                    theme.surface_alt
                                })
                                .fg(if is_sel { theme.on_accent } else { theme.text })
                                .radius(theme.shape.radius_sm)
                                .font(theme.font)
                                .text(TextRef::Static(label))
                                .text_align(TextAlign::Start)
                                .checked(is_sel)
                                .focusable(true)
                                .clickable(true)
                        },
                    )?;
                }
                Ok(())
            })?;
        }
        Ok(())
    })
}

/// Pure state for a vertical wheel [`roller`] picker.
#[derive(Clone, Copy, Eq, PartialEq, Debug, Default)]
pub struct RollerState {
    pub selected: usize,
    pub wrap: bool,
}

impl RollerState {
    #[inline]
    pub const fn new(selected: usize, wrap: bool) -> Self {
        Self { selected, wrap }
    }

    pub fn step(&mut self, delta: i32, count: usize) -> bool {
        if count == 0 {
            return false;
        }
        let next = if self.wrap {
            (self.selected as isize + delta as isize).rem_euclid(count as isize) as usize
        } else {
            (self.selected as isize + delta as isize).clamp(0, count as isize - 1) as usize
        };
        if next != self.selected {
            self.selected = next;
            true
        } else {
            false
        }
    }

    pub fn handle_action(&mut self, action: ActionKind, count: usize) -> bool {
        match action {
            ActionKind::Adjust(steps) => self.step(i32::from(steps), count),
            ActionKind::Activate => self.step(1, count),
            _ => false,
        }
    }
}

/// Declare an interactive wheel picker backed by `NodeKind::Custom`.
#[track_caller]
pub fn roller(
    ui: &mut Children<'_, '_>,
    key: Key,
    width: Length,
    height: u16,
    options: &[&'static str],
    state: RollerState,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let max_idx = options.len().saturating_sub(1).min(i16::MAX as usize) as i16;
    let cur = state.selected.min(max_idx.max(0) as usize) as i16;
    let cur_str = options.get(cur as usize).copied().unwrap_or("");
    ui.custom(
        key,
        NodeProps {
            focus_color: theme.focus,
            focus_ring: theme.interaction.focus,
            ..NodeProps::new()
                .width(width)
                .height(Length::Px(u32::from(height)))
                .bg(theme.surface)
                .fg(theme.text)
                .accent(theme.accent)
                .border(theme.border, theme.shape.border_width.max(1))
                .radius(theme.shape.radius_md)
                .font(theme.font)
                .text(TextRef::Static(cur_str))
                .range(0, max_idx, 1)
                .value(cur)
                .editable(true)
                .focusable(true)
                .clickable(true)
                .state_motion(theme.motion.state(MotionState::Value, None))
        },
    )
}

/// Draw a roller's previous/current/next rows and center selection highlight bar.
pub fn paint_roller(
    options: &[&'static str],
    state: RollerState,
    props: &StoredProps,
    paint_state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let lh = canvas.line_height(props.font()).max(8);
    let row_h = (sz.height / 3).max(lh + 2).min(sz.height);
    let mid_y = ((sz.height.saturating_sub(row_h)) / 2) as i32;
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    let is_mono = crate::canvas_ext::is_high_contrast_mono(props.accent, bg);
    let outer_r = if is_mono {
        props.radius.min(2)
    } else {
        props.radius
    };
    let border_col = if paint_state.focused && !props.focus_ring().enabled {
        props.focus_color
    } else {
        props.border_color().unwrap_or(props.fg)
    };
    canvas.rounded_rect(
        Rect::new(0, 0, sz.width, sz.height),
        bg,
        outer_r,
        Some(border_col),
        1,
    )?;
    let squeeze = if is_mono && paint_state.pressed {
        2i32
    } else {
        0
    };
    let bar_w = sz.width.saturating_sub(4 + (squeeze as u32) * 2).max(4);
    let bar_rect = Rect::new(2 + squeeze, mid_y, bar_w, row_h);
    if !is_mono {
        canvas.rounded_rect(bar_rect, props.accent, outer_r.saturating_sub(1), None, 0)?;
    }
    if options.is_empty() {
        if is_mono {
            canvas.invert_rounded_rect(bar_rect, props.radius.min(2))?;
        }
        return Ok(());
    }
    let count = options.len();
    let (center_slot, shift_px) = if props.has_state_motion() && count > 1 {
        let pos_milli =
            paint_state.anim_progress.clamp(0, 1000) * ((count as i32 - 1).min(u16::MAX as i32));
        let nearest = ((pos_milli + 500) / 1000).clamp(0, count as i32 - 1);
        let frac_milli = pos_milli - nearest * 1000;
        let shift = (frac_milli * (row_h.min(u16::MAX as u32) as i32)) / 1000;
        (nearest as isize, shift)
    } else {
        (state.selected.min(count - 1) as isize, 0)
    };
    let center_fg = crate::canvas_ext::contrast_text_on(props.accent, props.fg, bg);
    let dim = if is_mono {
        props.fg
    } else {
        mix_rgb565(bg, props.fg, 160)
    };
    let lh = canvas.line_height(props.font()).min(row_h);
    let text_dy = row_h.saturating_sub(lh).div_ceil(2) as i32;
    let inner_clip = Rect::new(
        1,
        1,
        sz.width.saturating_sub(2),
        sz.height.saturating_sub(2),
    );
    let clipped = !inner_clip.is_empty();
    if clipped {
        canvas.push_clip(inner_clip);
    }
    let range = if shift_px != 0 { -2..=2 } else { -1..=1 };
    let mut res = Ok(());
    for slot_off in range {
        let row_y = mid_y + (slot_off as i32 * row_h as i32) - shift_px;
        if row_y + (row_h as i32) <= 0 || row_y >= sz.height as i32 {
            continue;
        }
        let col = if is_mono {
            props.fg
        } else if slot_off == 0 {
            center_fg
        } else {
            dim
        };
        let target = center_slot + slot_off;
        let idx = if state.wrap {
            Some(target.rem_euclid(count as isize) as usize)
        } else if (0..count as isize).contains(&target) {
            Some(target as usize)
        } else {
            None
        };
        if let Some(i) = idx
            && let Err(e) = canvas.text_ellipsis(
                Rect::new(4, row_y + text_dy, sz.width.saturating_sub(8), lh),
                options[i],
                col,
                props.font(),
                TextAlign::Center,
                EllipsisMode::End,
            )
        {
            res = Err(e);
            break;
        }
    }
    if clipped {
        canvas.pop_clip();
    }
    res?;
    if is_mono {
        canvas.invert_rounded_rect(bar_rect, props.radius.min(2))?;
    }
    Ok(())
}

/// Zero-heap multi-line UTF-8 text buffer with line/column cursor tracking.
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub struct MultiLineState<const CAP: usize> {
    buf: [u8; CAP],
    len: usize,
    cursor: usize,
    scroll_line: usize,
    rev: u32,
}

impl<const CAP: usize> MultiLineState<CAP> {
    pub const fn new() -> Self {
        Self {
            buf: [0; CAP],
            len: 0,
            cursor: 0,
            scroll_line: 0,
            rev: 1,
        }
    }

    pub fn from_text(initial: &str) -> Self {
        let mut s = Self::new();
        let _ = s.insert_str(initial);
        s
    }

    #[inline]
    pub fn text(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }

    #[inline]
    pub const fn cursor(&self) -> usize {
        self.cursor
    }

    #[inline]
    pub const fn revision(&self) -> u32 {
        self.rev
    }

    #[inline]
    pub fn line_count(&self) -> usize {
        self.text()
            .as_bytes()
            .iter()
            .filter(|&&b| b == b'\n')
            .count()
            + 1
    }

    /// Returns `(zero_based_line, zero_based_byte_col_in_line)` at the current cursor.
    pub fn cursor_line_col(&self) -> (usize, usize) {
        let before = &self.buf[..self.cursor.min(self.len)];
        let line = before.iter().filter(|&&b| b == b'\n').count();
        let col = match before.iter().rposition(|&b| b == b'\n') {
            Some(pos) => before.len() - (pos + 1),
            None => before.len(),
        };
        (line, col)
    }

    pub fn insert_str(&mut self, s: &str) -> bool {
        let bytes = s.as_bytes();
        let avail = CAP.saturating_sub(self.len);
        if bytes.is_empty() || avail == 0 {
            return false;
        }
        let mut take = bytes.len().min(avail);
        while take > 0 && !s.is_char_boundary(take) {
            take -= 1;
        }
        if take == 0 {
            return false;
        }
        self.buf
            .copy_within(self.cursor..self.len, self.cursor + take);
        self.buf[self.cursor..self.cursor + take].copy_from_slice(&bytes[..take]);
        self.len += take;
        self.cursor += take;
        self.rev = self.rev.wrapping_add(1).max(1);
        true
    }

    pub fn insert_newline(&mut self) -> bool {
        self.insert_str("\n")
    }

    pub fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        let s = self.text();
        let mut prev = self.cursor - 1;
        while prev > 0 && !s.is_char_boundary(prev) {
            prev -= 1;
        }
        let rem = self.len - self.cursor;
        self.buf.copy_within(self.cursor..self.len, prev);
        self.len = prev + rem;
        self.cursor = prev;
        self.rev = self.rev.wrapping_add(1).max(1);
        true
    }

    pub fn move_horizontal(&mut self, forward: bool) -> bool {
        let s = self.text();
        if forward {
            if self.cursor >= self.len {
                return false;
            }
            let mut next = self.cursor + 1;
            while next < self.len && !s.is_char_boundary(next) {
                next += 1;
            }
            self.cursor = next;
            self.rev = self.rev.wrapping_add(1).max(1);
            true
        } else {
            if self.cursor == 0 {
                return false;
            }
            let mut prev = self.cursor - 1;
            while prev > 0 && !s.is_char_boundary(prev) {
                prev -= 1;
            }
            self.cursor = prev;
            self.rev = self.rev.wrapping_add(1).max(1);
            true
        }
    }

    pub fn move_vertical(&mut self, down: bool) -> bool {
        let (cur_line, cur_col) = self.cursor_line_col();
        let target_line = if down {
            cur_line + 1
        } else if cur_line == 0 {
            return false;
        } else {
            cur_line - 1
        };
        let mut line_idx = 0usize;
        let mut start = 0usize;
        for (i, &b) in self.buf[..self.len].iter().enumerate() {
            if b == b'\n' {
                if line_idx == target_line {
                    let end = i;
                    let mut next = (start + cur_col).min(end);
                    while next > start && !self.text().is_char_boundary(next) {
                        next -= 1;
                    }
                    self.cursor = next;
                    self.rev = self.rev.wrapping_add(1).max(1);
                    return true;
                }
                line_idx += 1;
                start = i + 1;
            }
        }
        if line_idx == target_line {
            let end = self.len;
            let mut next = (start + cur_col).min(end);
            while next > start && !self.text().is_char_boundary(next) {
                next -= 1;
            }
            self.cursor = next;
            self.rev = self.rev.wrapping_add(1).max(1);
            return true;
        }
        false
    }

    pub fn apply_text(&mut self, input: TextInput<'_>) -> bool {
        match input {
            TextInput::Commit(s) => self.insert_str(s),
            TextInput::Backspace => self.backspace(),
            TextInput::Left => self.move_horizontal(false),
            TextInput::Right => self.move_horizontal(true),
            TextInput::Compose(_) | TextInput::Cancel => false,
        }
    }

    pub fn apply_nav(&mut self, dir: NavDir) -> bool {
        match dir {
            NavDir::Left | NavDir::Prev => self.move_horizontal(false),
            NavDir::Right | NavDir::Next => self.move_horizontal(true),
            NavDir::Up => self.move_vertical(false),
            NavDir::Down => self.move_vertical(true),
        }
    }
}

impl<const CAP: usize> Default for MultiLineState<CAP> {
    fn default() -> Self {
        Self::new()
    }
}

/// Declare a focusable multi-line editor container backed by `NodeKind::Custom`.
#[track_caller]
pub fn multi_line_editor<const CAP: usize>(
    ui: &mut Children<'_, '_>,
    key: Key,
    width: Length,
    height: u16,
    state: &MultiLineState<CAP>,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let mut props = NodeProps {
        focus_color: theme.focus,
        focus_ring: theme.interaction.focus,
        ..NodeProps::new()
            .width(width)
            .height(Length::Px(u32::from(height)))
            .bg(theme.surface)
            .fg(theme.text)
            .accent(theme.accent)
            .border(theme.border, theme.shape.border_width.max(1))
            .radius(theme.shape.radius_md)
            .font(theme.font)
            .editable(true)
            .focusable(true)
            .clickable(true)
            .pointer_capture(PointerCaptureMode::Free)
    };
    if !state.text().is_empty()
        && let Some(txt) = ui.try_text_dyn(state.text())
    {
        props = props.text(txt);
    }
    ui.custom(key, props)?;
    ui.set_custom_rev(key, state.revision())
}

/// Paint visible lines and caret indicator for a `MultiLineState` onto `WidgetCanvas`.
pub fn paint_multi_line_editor<const CAP: usize>(
    state: &MultiLineState<CAP>,
    props: &StoredProps,
    paint_state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    let border = if paint_state.focused && !props.focus_ring().enabled {
        props.focus_color
    } else {
        props.border_color().unwrap_or(props.fg)
    };
    canvas.rounded_rect(
        Rect::new(0, 0, sz.width, sz.height),
        bg,
        props.radius,
        Some(border),
        1,
    )?;

    let line_h = (canvas.line_height(props.font()) as i32).max(10);
    let pad = if sz.height <= 36 { 3i32 } else { 6i32 };
    let (cur_line, cur_col) = state.cursor_line_col();
    let max_rows = ((sz.height as i32 - pad * 2) / line_h).max(1) as usize;
    let first_line = state
        .scroll_line
        .max(cur_line.saturating_add(1).saturating_sub(max_rows));
    let inner_w = sz.width.saturating_sub((pad * 2) as u32) as u16;
    let font = props.font();
    let node_text = canvas.node_text_str();
    let can_subtext = !node_text.is_empty() && node_text == state.text();
    let base_ptr = state.text().as_ptr() as usize;

    for (line_idx, line) in state.text().split('\n').enumerate() {
        if line_idx < first_line {
            continue;
        }
        let vis_row = line_idx - first_line;
        if vis_row >= max_rows {
            break;
        }
        let y = pad + vis_row as i32 * line_h;
        let is_active_line = paint_state.focused && line_idx == cur_line;
        let (scroll_x, prefix_w) = if is_active_line {
            let prefix = &line[..cur_col.min(line.len())];
            let pw = canvas
                .measure_text_full(
                    font,
                    prefix,
                    u32::MAX / 4,
                    1,
                    EllipsisMode::None,
                    TextAlign::Start,
                    WrapMode::None,
                    0,
                    0,
                )
                .size
                .width as i32;
            ((pw + 3 - i32::from(inner_w)).max(0), pw)
        } else {
            (0, 0)
        };
        if !line.is_empty() {
            let y_h = line_h as u32;
            let draw_x = pad - scroll_x;
            let max_w = if is_active_line {
                u32::from(inner_w).saturating_add(scroll_x as u32)
            } else {
                u32::from(inner_w)
            };
            let ell = if is_active_line {
                EllipsisMode::None
            } else {
                EllipsisMode::End
            };
            if is_active_line {
                canvas.push_clip(Rect::new(pad, y, u32::from(inner_w), y_h));
            }
            let draw_res = if can_subtext {
                let start_off = (line.as_ptr() as usize).saturating_sub(base_ptr);
                if let (Ok(s), Ok(l)) = (u16::try_from(start_off), u16::try_from(line.len())) {
                    canvas.line_text_styled(
                        Point::new(draw_x, y),
                        s,
                        l,
                        font,
                        props.fg,
                        max_w,
                        TextAlign::Start,
                        ell,
                        props.text_style().with_wrap(WrapMode::None),
                        props.letter_spacing,
                    )
                } else {
                    Ok(())
                }
            } else {
                canvas.text_ellipsis(
                    Rect::new(draw_x, y, max_w, y_h),
                    line,
                    props.fg,
                    font,
                    TextAlign::Start,
                    ell,
                )
            };
            if is_active_line {
                canvas.pop_clip();
            }
            draw_res?;
        }
        if is_active_line {
            let cx = (pad + prefix_w - scroll_x).clamp(pad, (sz.width as i32 - pad - 2).max(pad));
            canvas.fill(
                Rect::new(cx, y, 2, (line_h - 2).max(4) as u32),
                props.accent,
            )?;
        }
    }
    Ok(())
}
