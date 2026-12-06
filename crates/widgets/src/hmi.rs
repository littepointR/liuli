use liuli::prelude::*;

use crate::Theme;
use crate::canvas_ext::{FillPattern, contrast_text_on, fill_pattern_rect};

/// Responsive labeled form/property row (`icon + title/subtitle/error + trailing control`).
#[derive(Clone, Copy, Debug)]
pub struct FormRow<'a> {
    pub icon: IconKind,
    pub title: TextRef,
    pub subtitle: Option<TextRef>,
    pub error: Option<TextRef>,
    pub value_text: Option<&'a str>,
    pub compact: bool,
    pub compact_below: Option<u16>,
}

impl<'a> FormRow<'a> {
    #[inline]
    pub fn new(title: impl Into<TextRef>) -> Self {
        Self {
            icon: IconKind::None,
            title: title.into(),
            subtitle: None,
            error: None,
            value_text: None,
            compact: false,
            compact_below: None,
        }
    }

    #[inline]
    pub const fn icon(mut self, icon: IconKind) -> Self {
        self.icon = icon;
        self
    }

    #[inline]
    pub fn subtitle(mut self, subtitle: impl Into<TextRef>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    #[inline]
    pub fn error(mut self, error: impl Into<TextRef>) -> Self {
        self.error = Some(error.into());
        self
    }

    #[inline]
    pub const fn value_text(mut self, value_text: &'a str) -> Self {
        self.value_text = Some(value_text);
        self
    }

    #[inline]
    pub const fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Automatically switch to compact stacked layout when `ui.viewport_size().width` is below `width_px`.
    #[inline]
    pub const fn compact_below(mut self, width_px: u16) -> Self {
        self.compact_below = Some(width_px);
        self
    }

    /// Automatically switch to compact stacked layout on narrow viewports (`< 260 px`).
    #[inline]
    pub const fn auto_compact(mut self) -> Self {
        self.compact_below = Some(260);
        self
    }

    /// Mount this responsive form row (`icon + title/subtitle/error + trailing control`).
    #[track_caller]
    pub fn show(
        self,
        ui: &mut Children<'_, '_>,
        base_key: u32,
        theme: impl core::borrow::Borrow<Theme>,
        trailing: impl FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
    ) -> Result<(), BuildError> {
        let spec = self;
        let theme = theme.borrow();
        let has_err = spec.error.is_some();
        let border_col = if has_err { theme.danger } else { theme.border };
        let border_w = if has_err && theme.is_monochrome() {
            2
        } else {
            theme.shape.border_width.max(1)
        };
        let root_props = NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Content)
            .padding(EdgeInsets::symmetric(
                theme.density.pad_x,
                theme.density.pad_y,
            ))
            .gap(theme.density.spacing.min(4))
            .bg(theme.surface)
            .border(border_col, border_w)
            .radius(theme.shape.radius_md)
            .align_cross(Align::Stretch);

        let vp_w = ui.viewport_size().width;
        let compact = spec.compact
            || spec
                .compact_below
                .is_some_and(|bp| vp_w > 0 && vp_w < u32::from(bp));
        ui.container(Key(base_key), NodeKind::Column, root_props, |col| {
            if compact {
                col.row(
                    Key(base_key + 1),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .gap(4)
                        .align_cross(Align::Center),
                    |hdr| {
                        if spec.icon != IconKind::None {
                            hdr.label(
                                Key(base_key + 2),
                                Props::new()
                                    .width(Length::Px(14))
                                    .height(Length::Px(14))
                                    .icon(spec.icon)
                                    .fg(if has_err { theme.danger } else { theme.accent }),
                            )?;
                        }
                        hdr.label(
                            Key(base_key + 3),
                            Props::new()
                                .width(Length::Fill(1))
                                .height(Length::Content)
                                .fg(theme.text)
                                .font(theme.font())
                                .max_lines(1)
                                .ellipsis(EllipsisMode::End)
                                .text(spec.title),
                        )?;
                        if let Some(val) = spec.value_text {
                            let val_ref = hdr.text_dyn(val)?;
                            hdr.label(
                                Key(base_key + 7),
                                Props::new()
                                    .width(Length::Content)
                                    .height(Length::Content)
                                    .fg(theme.text_muted)
                                    .font(theme.typography.caption)
                                    .max_lines(1)
                                    .ellipsis(EllipsisMode::End)
                                    .text(val_ref),
                            )?;
                        }
                        Ok(())
                    },
                )?;
                col.row(
                    Key(base_key + 4),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .align_cross(Align::Center),
                    trailing,
                )?;
            } else {
                col.row(
                    Key(base_key + 1),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .gap(theme.density.spacing)
                        .align_cross(Align::Center),
                    |r| {
                        if spec.icon != IconKind::None {
                            r.label(
                                Key(base_key + 2),
                                Props::new()
                                    .width(Length::Px(16))
                                    .height(Length::Px(16))
                                    .icon(spec.icon)
                                    .fg(if has_err { theme.danger } else { theme.accent }),
                            )?;
                        }
                        r.column(
                            Key(base_key + 3),
                            Props::new()
                                .width(Length::Fill(1))
                                .height(Length::Content)
                                .gap(1),
                            |meta| {
                                meta.label(
                                    Key(base_key + 4),
                                    Props::new()
                                        .width(Length::Fill(1))
                                        .height(Length::Content)
                                        .fg(theme.text)
                                        .font(theme.font())
                                        .max_lines(1)
                                        .ellipsis(EllipsisMode::End)
                                        .text(spec.title),
                                )?;
                                if let Some(sub) = spec.subtitle {
                                    meta.label(
                                        Key(base_key + 5),
                                        Props::new()
                                            .width(Length::Fill(1))
                                            .height(Length::Content)
                                            .fg(theme.text_muted)
                                            .font(theme.typography.caption)
                                            .max_lines(1)
                                            .ellipsis(EllipsisMode::End)
                                            .text(sub),
                                    )?;
                                }
                                Ok(())
                            },
                        )?;
                        if let Some(val) = spec.value_text {
                            let val_ref = r.text_dyn(val)?;
                            r.label(
                                Key(base_key + 7),
                                Props::new()
                                    .width(Length::Content)
                                    .height(Length::Content)
                                    .fg(theme.text_muted)
                                    .font(theme.typography.caption)
                                    .max_lines(1)
                                    .ellipsis(EllipsisMode::End)
                                    .text(val_ref),
                            )?;
                        }
                        trailing(r)
                    },
                )?;
            }

            if let Some(err) = spec.error {
                col.label(
                    Key(base_key + 6),
                    Props::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .fg(theme.danger)
                        .font(theme.typography.caption)
                        .max_lines(1)
                        .ellipsis(EllipsisMode::End)
                        .text(err),
                )?;
            }
            Ok(())
        })
    }
}

/// Declare a collapsible [`accordion_header`] trigger row (`ChevronDown` vs `ChevronRight`).
#[track_caller]
#[cfg_attr(
    feature = "output-routing",
    liuli::core::output::page_widget(explicit_key)
)]
pub fn accordion_header(
    ui: &mut Children<'_, '_>,
    key: Key,
    title: TextRef,
    summary: Option<TextRef>,
    expanded: bool,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let icon = if expanded {
        IconKind::ChevronDown
    } else {
        IconKind::ChevronRight
    };
    let h = theme
        .control_height()
        .max(16)
        .max(if theme.font() == FontId::Display28 {
            crate::font_min_line_height(FontId::Display28).saturating_add(4)
        } else {
            0
        });
    ui.row(
        key,
        NodeProps {
            focus_color: theme.focus,
            focus_ring: theme.interaction.focus,
            ..NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Px(u32::from(h)))
                .padding(EdgeInsets::symmetric(theme.density.pad_x, 2))
                .gap(theme.density.spacing)
                .bg(if expanded {
                    theme.surface_alt
                } else {
                    theme.surface
                })
                .border(theme.border, theme.shape.border_width.max(1))
                .radius(theme.shape.radius_md)
                .fg(theme.text)
                .align_cross(Align::Center)
                .checked(expanded)
                .focusable(true)
                .clickable(true)
        },
        |r| {
            r.label(
                key.sub(1),
                Props::new()
                    .size(Length::Px(14), Length::Px(14))
                    .icon(icon)
                    .fg(if expanded {
                        theme.accent
                    } else {
                        theme.text_muted
                    }),
            )?;
            let title_key = Key(key.0.wrapping_add(2));
            r.label(
                title_key,
                Props::new()
                    .width(Length::Fill(if summary.is_some() { 3 } else { 1 }))
                    .height(Length::Content)
                    .fg(theme.text)
                    .font(theme.font())
                    .max_lines(1)
                    .ellipsis(EllipsisMode::End)
                    .text(title),
            )?;
            if let Some(sum) = summary {
                r.label(
                    Key(key.0.wrapping_add(3)),
                    Props::new()
                        .width(Length::Fill(2))
                        .height(Length::Content)
                        .fg(theme.text_muted)
                        .font(theme.typography.caption)
                        .text_align(TextAlign::End)
                        .max_lines(1)
                        .ellipsis(EllipsisMode::End)
                        .text(sum),
                )?;
            }
            Ok(())
        },
    )
}

/// Clickable/focusable row in a flat-array `no_std` hierarchy, rendered with [`paint_tree_row`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeRow {
    pub label: TextRef,
    pub depth: u8,
    pub has_children: bool,
    pub expanded: bool,
    pub selected: bool,
    pub is_last_sibling: bool,
    pub icon: IconKind,
}

impl TreeRow {
    /// Packed disclosure state consumed by the tree row's retained painter.
    pub const fn series(self) -> u8 {
        (self.depth & 0x0F)
            | ((self.has_children as u8) << 4)
            | ((self.expanded as u8) << 5)
            | ((self.selected as u8) << 6)
            | ((self.is_last_sibling as u8) << 7)
    }

    #[inline]
    pub fn new(label: impl Into<TextRef>) -> Self {
        Self {
            label: label.into(),
            depth: 0,
            has_children: false,
            expanded: false,
            selected: false,
            is_last_sibling: false,
            icon: IconKind::None,
        }
    }

    #[inline]
    pub const fn depth(mut self, depth: u8) -> Self {
        self.depth = depth;
        self
    }

    #[inline]
    pub const fn has_children(mut self, has_children: bool) -> Self {
        self.has_children = has_children;
        self
    }

    #[inline]
    pub const fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    #[inline]
    pub const fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    #[inline]
    pub const fn is_last_sibling(mut self, is_last_sibling: bool) -> Self {
        self.is_last_sibling = is_last_sibling;
        self
    }

    #[inline]
    pub const fn icon(mut self, icon: IconKind) -> Self {
        self.icon = icon;
        self
    }

    /// Mount this clickable/focusable tree node row rendered with [`paint_tree_row`].
    #[track_caller]
    pub fn show(
        self,
        ui: &mut Children<'_, '_>,
        key: Key,
        theme: impl core::borrow::Borrow<Theme>,
    ) -> Result<(), BuildError> {
        let theme = theme.borrow();
        let h = theme.control_height().clamp(
            18,
            if theme.font() == FontId::Display28 {
                36
            } else {
                34
            },
        );
        let packed = self.series();
        ui.custom(
            key,
            NodeProps {
                focus_color: theme.focus,
                focus_ring: theme.interaction.focus,
                #[cfg(feature = "widget-behaviors")]
                geometry: Some(&TREE_ROW_GEOMETRY),
                #[cfg(not(feature = "widget-behaviors"))]
                geometry: None,
                monochrome: Some(theme.is_monochrome()),
                icon: self.icon,
                series: packed,
                ..NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Px(u32::from(h)))
                    .bg(if self.selected {
                        theme.accent
                    } else {
                        theme.surface
                    })
                    .fg(theme.text)
                    .accent(theme.accent)
                    .border(theme.border, 1)
                    .radius(theme.shape.radius_sm)
                    .font(theme.font())
                    .max_lines(1)
                    .text(self.label)
                    .checked(self.selected)
                    .focusable(true)
                    .clickable(true)
            },
        )
    }
}

#[cfg(feature = "widget-behaviors")]
fn paint_tree_row_behavior(
    props: &StoredProps,
    paint_state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    let bits = props.series;
    let row = TreeRow {
        label: props.text(),
        depth: bits & 0x0F,
        has_children: (bits & (1 << 4)) != 0,
        expanded: (bits & (1 << 5)) != 0,
        selected: (bits & (1 << 6)) != 0 || props.checked(),
        is_last_sibling: (bits & (1 << 7)) != 0,
        icon: props.icon,
    };
    paint_tree_row(row, props, paint_state, canvas)?;
    Ok(PaintOverride::Handled)
}

#[cfg(feature = "widget-behaviors")]
static TREE_ROW_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: None,
    layout: None,
    paint: Some(paint_tree_row_behavior),
    on_pointer: None,
};

#[cfg(feature = "widget-behaviors")]
static TREE_ROW_GEOMETRY: WidgetGeometry =
    WidgetGeometry::SURFACE.with_behavior(&TREE_ROW_BEHAVIOR);

/// Paint indentation guide lines, caret icon, optional node icon, and label for [`TreeRow`].
pub fn paint_tree_row(
    spec: TreeRow,
    props: &StoredProps,
    paint_state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let bg = canvas
        .background()
        .or_else(|| props.bg())
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    let inner_focus = paint_state.focused && !props.focus_ring().enabled;
    let border_col = if inner_focus {
        Some(props.focus_color)
    } else {
        props.border_color()
    };
    let bw = if inner_focus {
        props.border_width.max(1)
    } else {
        props.border_width
    };
    canvas.body_surface(Some(bg), border_col, bw)?;

    let ink = contrast_text_on(bg, props.fg, liuli::core::color::invert_rgb565(bg));
    let rtl = props.is_rtl();
    let indent_step = 14i32;
    let cy = (sz.height / 2) as i32;
    let depth = i32::from(spec.depth.min(6));
    let guide_col = if canvas.is_monochrome() {
        ink
    } else {
        mix_rgb565(bg, ink, 110)
    };
    let guide_top = i32::from(bw);
    let guide_bot_full = (sz.height as i32 - i32::from(bw)).max(guide_top);

    for d in 0..depth {
        let gx = if rtl {
            sz.width as i32 - (6 + d * indent_step + 5)
        } else {
            6 + d * indent_step + 5
        };
        if d + 1 == i32::from(spec.depth) {
            let bot = if spec.is_last_sibling {
                cy
            } else {
                guide_bot_full
            };
            canvas.line(
                Point::new(gx, guide_top),
                Point::new(gx, bot),
                guide_col,
                1,
                false,
            )?;
            canvas.line(
                Point::new(gx, cy),
                Point::new(if rtl { gx - 7 } else { gx + 7 }, cy),
                guide_col,
                1,
                false,
            )?;
        } else {
            canvas.line(
                Point::new(gx, guide_top),
                Point::new(gx, guide_bot_full),
                guide_col,
                1,
                false,
            )?;
        }
    }

    if rtl {
        let mut cur_right = sz.width as i32 - (6 + depth * indent_step);
        if spec.has_children {
            let caret = if spec.expanded {
                IconKind::ChevronDown
            } else {
                IconKind::ChevronLeft
            };
            canvas.icon(Rect::new(cur_right - 12, cy - 6, 12, 12), caret, ink)?;
        }
        cur_right -= 14;
        if spec.icon != IconKind::None {
            canvas.icon(Rect::new(cur_right - 12, cy - 6, 12, 12), spec.icon, ink)?;
            cur_right -= 16;
        }
        let tw = (cur_right - 4).max(0) as u32;
        if tw > 0 {
            let lh = canvas.line_height(props.font()).min(sz.height);
            let ty = sz.height.saturating_sub(lh).div_ceil(2) as i32;
            canvas.node_text(Rect::new(4, ty, tw, lh), props, ink, TextAlign::Start)?;
        }
    } else {
        let mut cur_x = 6 + depth * indent_step;
        if spec.has_children {
            let caret = if spec.expanded {
                IconKind::ChevronDown
            } else {
                IconKind::ChevronRight
            };
            canvas.icon(Rect::new(cur_x, cy - 6, 12, 12), caret, ink)?;
        }
        cur_x += 14;
        if spec.icon != IconKind::None {
            canvas.icon(Rect::new(cur_x, cy - 6, 12, 12), spec.icon, ink)?;
            cur_x += 16;
        }
        let tw = sz.width.saturating_sub(cur_x as u32 + 4);
        if tw > 0 {
            let lh = canvas.line_height(props.font()).min(sz.height);
            let ty = sz.height.saturating_sub(lh).div_ceil(2) as i32;
            canvas.node_text(Rect::new(cur_x, ty, tw, lh), props, ink, TextAlign::Start)?;
        }
    }
    Ok(())
}

#[cfg(feature = "widget-behaviors")]
fn paint_wizard_steps_behavior(
    props: &StoredProps,
    _state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    let mut step_buf = [""; 6];
    let mut count = 0usize;
    let limit = usize::from(props.series).clamp(1, 6);
    let current = props.value.max(0) as u8;
    let error_mask = props.min.max(0) as u8;
    // Copy step slices onto stack via node_text_str isn't borrow-conflicting because paint uses immutable StoredProps + split.
    let mut text_copy = [0u8; 128];
    let text_len = {
        let raw = canvas.node_text_str();
        let take = raw.len().min(text_copy.len());
        let mut end = take;
        while end > 0 && !raw.is_char_boundary(end) {
            end -= 1;
        }
        text_copy[..end].copy_from_slice(&raw.as_bytes()[..end]);
        end
    };
    let raw = core::str::from_utf8(&text_copy[..text_len]).unwrap_or("");
    if raw.is_empty() {
        const FALLBACK: [&str; 6] = ["1", "2", "3", "4", "5", "6"];
        paint_wizard_steps(&FALLBACK[..limit], current, error_mask, props, canvas)?;
    } else {
        for part in raw.split('\n') {
            if count < limit {
                step_buf[count] = part;
                count += 1;
            }
        }
        if count > 0 {
            paint_wizard_steps(&step_buf[..count], current, error_mask, props, canvas)?;
        }
    }
    Ok(PaintOverride::Handled)
}

/// Shared [`WidgetParts`] layout for [`wizard_steps`], [`paint_wizard_steps`], and pointer hit-testing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WizardStepParts {
    pub count: u8,
}

impl WizardStepParts {
    #[inline]
    pub const fn new(count: u8) -> Self {
        Self { count }
    }

    #[inline]
    pub const fn step(index: u8) -> PartId {
        PartId(index as u16)
    }

    #[inline]
    pub const fn step_index(id: PartId) -> Option<u8> {
        if id.0 < 6 { Some(id.0 as u8) } else { None }
    }
}

impl WidgetParts for WizardStepParts {
    fn resolve_parts(&self, size: Size, rtl: bool, out: &mut PartSlots<'_>) {
        let count = usize::from(self.count).clamp(1, 6);
        if size.width == 0 || size.height == 0 {
            return;
        }
        let slot_w = (size.width / count as u32).max(1);
        for i in 0..count {
            let sx = if rtl { count - 1 - i } else { i };
            let x = (sx as u32 * slot_w).min(i32::MAX as u32) as i32;
            let w = if sx + 1 == count {
                size.width.saturating_sub(sx as u32 * slot_w).max(1)
            } else {
                slot_w
            };
            let _ = out.push(Self::step(i as u8), Rect::new(x, 0, w, size.height));
        }
    }
}

#[cfg(feature = "widget-behaviors")]
fn measure_wizard_steps_behavior(
    _props: &StoredProps,
    _metrics: PartMetrics,
    font: FontId,
    avail: Size,
    measurer: &dyn liuli::core::layout::TextMeasurer,
) -> Size {
    let h = if avail.width < 160 {
        18u32
    } else {
        intrinsic_text_height(measurer, font, 1, 24)
    };
    Size::new(avail.width, h)
}

#[cfg(feature = "widget-behaviors")]
fn wizard_steps_on_pointer_behavior(props: &StoredProps, ev: PointerEvent) -> Option<ActionKind> {
    if !matches!(
        ev.phase,
        PointerPhase::Down | PointerPhase::Move | PointerPhase::Up
    ) || ev.size.width == 0
        || ev.size.height == 0
    {
        return None;
    }
    let count = props.series.clamp(1, 6);
    let probe = Point::new(ev.local.x.clamp(0, ev.size.width as i32 - 1), 0);
    let part = WizardStepParts::new(count).hit_part(ev.size, props.is_rtl(), probe)?;
    let idx = WizardStepParts::step_index(part)?;
    Some(ActionKind::SetValue(i16::from(idx)))
}

#[cfg(feature = "widget-behaviors")]
static WIZARD_STEPS_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: Some(measure_wizard_steps_behavior),
    layout: None,
    paint: Some(paint_wizard_steps_behavior),
    on_pointer: Some(wizard_steps_on_pointer_behavior),
};

#[cfg(feature = "widget-behaviors")]
static WIZARD_STEPS_GEOMETRY: WidgetGeometry =
    WidgetGeometry::SURFACE.with_behavior(&WIZARD_STEPS_BEHAVIOR);

/// Declare a multi-step wizard / pipeline progress bar rendered with [`paint_wizard_steps`].
#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn wizard_steps(
    ui: &mut Children<'_, '_>,
    key: Key,
    steps: &[&str],
    current: u8,
    height: u16,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let count = steps.len().min(6);
    let mut buf = [0u8; 128];
    let mut len = 0usize;
    for (i, step) in steps.iter().take(count).enumerate() {
        if i > 0 && len < buf.len() {
            buf[len] = b'\n';
            len += 1;
        }
        let s = step.as_bytes();
        let take = s.len().min(buf.len() - len);
        let mut end = take;
        while end > 0 && !step.is_char_boundary(end) {
            end -= 1;
        }
        buf[len..len + end].copy_from_slice(&s[..end]);
        len += end;
    }
    let joined = core::str::from_utf8(&buf[..len]).unwrap_or("");
    let text_ref = ui.text_dyn(joined)?;
    let h = if height == 0 {
        Length::Content
    } else {
        Length::Px(u32::from(height.max(18)))
    };
    ui.custom(
        key,
        NodeProps {
            focus_color: theme.focus,
            focus_ring: theme.interaction.focus,
            #[cfg(feature = "widget-behaviors")]
            geometry: Some(&WIZARD_STEPS_GEOMETRY),
            #[cfg(not(feature = "widget-behaviors"))]
            geometry: None,
            monochrome: Some(theme.is_monochrome()),
            value: i16::from(current),
            min: 0,
            max: (count as i16).saturating_sub(1),
            step: 1,
            series: count as u8,
            ranged_value: true,
            ..NodeProps::new()
                .width(Length::Fill(1))
                .height(h)
                .bg(theme.surface)
                .fg(theme.text)
                .accent(theme.accent)
                .border(theme.border, 1)
                .font(theme.typography.caption)
                .text(text_ref)
                .input(InputSpec::SCRUB_X.with_clickable(true))
        },
    )
}

/// Build a real-child-node multi-step wizard bar (`Row` + native step `Button` children)
/// supporting arbitrary step counts and full UTF-8 / CJK labels without 128-byte buffer truncation.
///
/// Key allocation starting from `base_key`:
/// - `base_key`: root `Row` (`FocusScope::ScopeDirectionalExit`)
/// - `base_key.sub(1 + i)`: step `i` `Button` (`0..steps.len()`)
#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn wizard_steps_row(
    ui: &mut Children<'_, '_>,
    base_key: Key,
    steps: &[&str],
    current: u8,
    error_mask: u8,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let mono = theme.is_monochrome();
    ui.container(
        base_key,
        NodeKind::Row,
        NodeProps {
            bg: Some(theme.surface),
            fg: theme.text,
            accent: theme.accent,
            focus_color: theme.focus,
            focus_ring: theme.interaction.focus,
            focus_scope: FocusScope::ScopeDirectionalExit,
            border_color: Some(theme.border),
            border_width: theme.shape.border_width,
            radius: theme.shape.radius_md,
            padding: EdgeInsets::all(2),
            gap: 2,
            width: Length::Fill(1),
            height: Length::Content,
            align_cross: Align::Stretch,
            monochrome: Some(mono),
            ..NodeProps::new()
        },
        |row| {
            for (i, &step) in steps.iter().enumerate() {
                let is_done = i < usize::from(current);
                let is_cur = i == usize::from(current);
                let is_err = i < 8 && (error_mask & (1 << i)) != 0;
                let icon = if is_err {
                    IconKind::Warning
                } else if is_done {
                    IconKind::Check
                } else {
                    IconKind::None
                };
                let (bg, fg, border, bw) = if is_err {
                    (
                        theme.danger,
                        theme.colors.on_danger,
                        Some(theme.danger),
                        1u8,
                    )
                } else if is_cur {
                    (theme.accent, theme.on_accent, Some(theme.focus), 2u8)
                } else if is_done {
                    (theme.surface_alt, theme.accent, Some(theme.accent), 1u8)
                } else {
                    (theme.surface, theme.text, Some(theme.border), 1u8)
                };
                let text = row.text_dyn(step)?;
                row.leaf(
                    base_key.sub(1 + i as u32),
                    NodeKind::Button,
                    NodeProps {
                        bg: Some(bg),
                        fg,
                        accent: theme.accent,
                        focus_color: theme.focus,
                        focus_ring: theme.interaction.focus,
                        border_color: border,
                        border_width: bw,
                        radius: theme.shape.radius_sm,
                        font: theme.typography.caption,
                        text,
                        icon,
                        text_align: TextAlign::Center,
                        max_lines: 1,
                        ellipsis: EllipsisMode::End,
                        padding: EdgeInsets::symmetric(4, 4),
                        width: Length::Fill(1),
                        height: Length::Content,
                        monochrome: Some(mono),
                        checked: is_cur,
                        ..NodeProps::new().input(InputSpec::TRIGGER)
                    },
                )?;
            }
            Ok(())
        },
    )
}

/// Decode a `UiAction` emitted by a step button inside [`wizard_steps_row`].
/// Returns `Some(step_index)` when `action` activates a step child of `base_key`.
pub fn wizard_steps_row_action(
    base_key: Key,
    step_count: usize,
    action: UiAction,
) -> Option<usize> {
    if action.kind != ActionKind::Activate {
        return None;
    }
    let offset = action.key.0.checked_sub(base_key.sub(1).0)? as usize;
    (offset < step_count).then_some(offset)
}

/// Handle `SetValue` (scrub/tap segment), `Adjust` (rotary step), `SwipeLeft`/`SwipeRight` (keypad), or `Activate` actions for [`wizard_steps`].
pub fn wizard_steps_on_action(action: UiAction, step_count: u8, current: &mut u8) -> bool {
    let count = step_count.clamp(1, 6);
    let next = match action.kind {
        ActionKind::Adjust(steps) => {
            (i32::from(*current) + i32::from(steps)).clamp(0, i32::from(count - 1)) as u8
        }
        ActionKind::SwipeLeft => (*current).saturating_sub(1),
        ActionKind::SwipeRight => (i32::from(*current) + 1).min(i32::from(count - 1)) as u8,
        ActionKind::SetValue(v) => v.clamp(0, i16::from(count - 1)) as u8,
        ActionKind::Activate => (*current + 1) % count,
        _ => return false,
    };
    if next != *current {
        *current = next;
        true
    } else {
        false
    }
}

/// Paint multi-step progress circles, checks, connecting lines, and labels (micro-compacts on `<160px`).
pub fn paint_wizard_steps(
    steps: &[&str],
    current: u8,
    error_mask: u8,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let count = steps.len().min(6);
    if count == 0 || sz.width < 32 || sz.height < 16 {
        return Ok(());
    }
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    let focus_active =
        canvas.state.editing || (canvas.state.focused && !props.focus_ring().enabled);
    let surface_border = if focus_active {
        Some(props.focus_color)
    } else {
        props.border_color()
    };
    let surface_bw = if canvas.state.editing {
        props.border_width.max(2)
    } else if focus_active {
        props.border_width.max(1)
    } else {
        props.border_width
    };
    canvas.body_surface(props.bg(), surface_border, surface_bw)?;
    let mono = canvas.is_monochrome();
    let compact = sz.width < 160 || sz.height < 32;
    let node_r = if compact { 5u16 } else { 9u16 };
    let cy = if compact {
        (sz.height / 2) as i32
    } else {
        i32::from(node_r) + 4
    };
    let parts = PartMap::<6>::resolve(&WizardStepParts::new(count as u8), sz, props.is_rtl());
    let center_x = |i: usize| -> i32 {
        parts
            .rect(WizardStepParts::step(i as u8))
            .map_or(0, |r| r.x + (r.w as i32) / 2)
    };

    let caption_font = props.font();
    let caption_lh = canvas.line_height(caption_font).max(12);
    for i in 0..count {
        let slot_rect = parts
            .rect(WizardStepParts::step(i as u8))
            .unwrap_or(Rect::ZERO);
        let cx = center_x(i);
        if i + 1 < count {
            let next_cx = center_x(i + 1);
            let done = (i as u8) < current;
            let line_col = if done {
                props.accent
            } else if mono {
                props.fg
            } else {
                props.border_color().unwrap_or(mix_rgb565(bg, props.fg, 96))
            };
            let (p0, p1) = if cx <= next_cx {
                (cx + i32::from(node_r) + 2, next_cx - i32::from(node_r) - 2)
            } else {
                (next_cx + i32::from(node_r) + 2, cx - i32::from(node_r) - 2)
            };
            if p1 > p0 {
                canvas.line(
                    Point::new(p0, cy),
                    Point::new(p1, cy),
                    line_col,
                    if done { 2 } else { 1 },
                    false,
                )?;
            }
        }

        let is_done = (i as u8) < current;
        let is_cur = (i as u8) == current;
        let is_err = (error_mask & (1 << i)) != 0;
        let fill = if is_done || is_cur { props.accent } else { bg };
        let border = if is_err || (is_cur && canvas.state.focused) {
            props.focus_color
        } else if is_cur || is_done {
            props.accent
        } else {
            props.border_color().unwrap_or(props.fg)
        };
        canvas.circle(
            Point::new(cx, cy),
            node_r,
            Some(fill),
            Some(border),
            if is_cur { 2 } else { 1 },
        )?;
        let inner_fg = contrast_text_on(fill, props.fg, bg);
        if is_done {
            canvas.icon(Rect::new(cx - 5, cy - 5, 10, 10), IconKind::Check, inner_fg)?;
        } else if is_err {
            canvas.icon(
                Rect::new(cx - 5, cy - 5, 10, 10),
                IconKind::Warning,
                inner_fg,
            )?;
        } else if !compact || !mono {
            let d = [b'1' + (i as u8)];
            let ds = core::str::from_utf8(&d).unwrap_or("1");
            let num_box = caption_lh.min(u32::from(node_r) * 2);
            let half = (num_box / 2) as i32;
            canvas.text(
                Rect::new(cx - half, cy - half, num_box, num_box),
                ds,
                inner_fg,
                caption_font,
                TextAlign::Center,
            )?;
        }

        if !compact && sz.height >= 34 {
            canvas.text(
                Rect::new(
                    slot_rect.x,
                    cy + i32::from(node_r) + 2,
                    slot_rect.w,
                    caption_lh.max(14),
                ),
                steps[i],
                if is_cur || mono {
                    props.fg
                } else {
                    mix_rgb565(bg, props.fg, 165)
                },
                caption_font,
                TextAlign::Center,
            )?;
        }
    }
    Ok(())
}

/// Semantic alert severity level for [`banner`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum BannerKind {
    #[default]
    Info = 0,
    Success = 1,
    Warning = 2,
    Danger = 3,
}

impl BannerKind {
    #[inline]
    pub const fn icon(self) -> IconKind {
        match self {
            Self::Info => IconKind::Info,
            Self::Success => IconKind::Check,
            Self::Warning => IconKind::Warning,
            Self::Danger => IconKind::Error,
        }
    }

    #[inline]
    pub const fn accent_color(self, theme: Theme) -> Rgb565 {
        match self {
            Self::Info => theme.colors.accent,
            Self::Success => theme.colors.success,
            Self::Warning => theme.colors.warning,
            Self::Danger => theme.colors.danger,
        }
    }
}

/// Declare an inline status alert [`banner`] with optional action button.
#[track_caller]
#[allow(clippy::too_many_arguments)]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn banner(
    ui: &mut Children<'_, '_>,
    base_key: u32,
    kind: BannerKind,
    message: TextRef,
    action_label: Option<TextRef>,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let tone = kind.accent_color(*theme);
    let mono = theme.is_monochrome();
    let row_bg = if mono {
        theme.surface
    } else {
        mix_rgb565(theme.surface, tone, 36)
    };
    let bw = if mono && matches!(kind, BannerKind::Warning | BannerKind::Danger) {
        2
    } else {
        theme.shape.border_width.max(1)
    };
    ui.row(
        Key(base_key),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Content)
            .padding(EdgeInsets::symmetric(
                theme.density.pad_x,
                theme.density.pad_y,
            ))
            .gap(theme.density.spacing)
            .bg(row_bg)
            .border(if mono { theme.border } else { tone }, bw)
            .radius(theme.shape.radius_md)
            .align_cross(Align::Center),
        |r| {
            r.label(
                Key(base_key + 1),
                Props::new()
                    .width(Length::Px(14))
                    .height(Length::Px(14))
                    .icon(kind.icon())
                    .fg(tone),
            )?;
            r.label(
                Key(base_key + 2),
                Props::new()
                    .size(Length::Fill(1), Length::Content)
                    .fg(theme.text)
                    .font(theme.font())
                    .wrap(WrapMode::Word)
                    .max_lines(2)
                    .ellipsis(EllipsisMode::End)
                    .text(message),
            )?;
            if let Some(act) = action_label {
                let act_key = Key(base_key + 3);
                let act_h = theme.density.control_height.clamp(
                    18,
                    if theme.typography.caption == FontId::Display28 {
                        36
                    } else {
                        28
                    },
                );
                r.button(
                    act_key,
                    theme
                        .outline_button()
                        .width(Length::Content)
                        .height(Length::Px(u32::from(act_h)))
                        .padding(EdgeInsets::symmetric(6, 0))
                        .font(theme.typography.caption)
                        .max_lines(1)
                        .ellipsis(EllipsisMode::End)
                        .text(act),
                )?;
                let max_act_w = (r.viewport_size().width * 3 / 8).clamp(16, 140) as u16;
                let _ = r.set_layout_constraints(act_key, None, Some(max_act_w), None, None);
            }
            Ok(())
        },
    )
}

/// Centered placeholder card for empty lists, disconnected devices, or idle standby views.
#[track_caller]
#[allow(clippy::too_many_arguments)]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn empty_state(
    ui: &mut Children<'_, '_>,
    base_key: u32,
    icon: IconKind,
    title: TextRef,
    subtitle: TextRef,
    action_label: Option<TextRef>,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    ui.column(
        Key(base_key),
        Props::new()
            .width(Length::Fill(1))
            .height(Length::Content)
            .padding(EdgeInsets::all(theme.density.card_pad))
            .gap(theme.density.spacing)
            .bg(theme.surface)
            .border(theme.border, theme.shape.border_width.max(1))
            .radius(theme.shape.radius_md)
            .align_cross(Align::Center),
        |c| {
            if icon != IconKind::None {
                c.label(
                    Key(base_key + 1),
                    Props::new()
                        .width(Length::Px(22))
                        .height(Length::Px(22))
                        .icon(icon)
                        .fg(theme.text_muted),
                )?;
            }
            c.label(
                Key(base_key + 2),
                Props::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .fg(theme.text)
                    .font(theme.font())
                    .text_align(TextAlign::Center)
                    .text(title),
            )?;
            c.label(
                Key(base_key + 3),
                Props::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .fg(theme.text_muted)
                    .font(theme.typography.caption)
                    .text_align(TextAlign::Center)
                    .text(subtitle),
            )?;
            if let Some(act) = action_label {
                c.button(
                    Key(base_key + 4),
                    theme
                        .secondary_button()
                        .width(Length::Content)
                        .padding(EdgeInsets::symmetric(10, 0))
                        .font(theme.typography.caption)
                        .text(act),
                )?;
            }
            Ok(())
        },
    )
}

/// Check whether `action` activated the action button emitted by [`banner`].
#[inline]
pub fn banner_action_triggered(base_key: u32, action: UiAction) -> bool {
    action.kind == ActionKind::Activate && base_key.checked_add(3) == Some(action.key.0)
}

/// Check whether `action` activated the optional CTA button emitted by [`empty_state`].
#[inline]
pub fn empty_state_action_triggered(base_key: u32, action: UiAction) -> bool {
    action.kind == ActionKind::Activate && base_key.checked_add(4) == Some(action.key.0)
}

/// Decode a softkey press (`0..4`) emitted by [`softkey_bar`].
#[inline]
pub fn softkey_bar_action(base_key: u32, count: usize, action: UiAction) -> Option<usize> {
    if action.kind != ActionKind::Activate {
        return None;
    }
    let idx = action.key.0.checked_sub(base_key)?.checked_sub(1)? as usize;
    (idx < count.min(4)).then_some(idx)
}

/// Background and foreground for one hardware function-key legend.
pub fn softkey_colors(theme: &Theme, active: bool) -> (Rgb565, Rgb565) {
    let fill = if active {
        theme.accent
    } else {
        theme.surface_alt
    };
    (fill, contrast_text_on(fill, theme.text, theme.background))
}

/// Hardware function-key legend strip (`F1..F4` or `Left / Center / Right` softkeys).
#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn softkey_bar<L: Copy + Into<TextRef>>(
    ui: &mut Children<'_, '_>,
    base_key: u32,
    labels: &[L],
    active_idx: Option<usize>,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    if labels.is_empty() {
        return Ok(());
    }
    let h = theme.density.caption_height.clamp(
        14,
        if theme.typography.caption == FontId::Display28 {
            34
        } else {
            24
        },
    );
    ui.row(
        Key(base_key),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Px(u32::from(h)))
            .gap(2)
            .bg(theme.background),
        |r| {
            for (i, &lbl) in labels.iter().take(4).enumerate() {
                let active = active_idx == Some(i);
                let (fill, fg) = softkey_colors(theme, active);
                r.leaf(
                    Key(base_key + 1 + i as u32),
                    NodeKind::Button,
                    NodeProps {
                        focus_color: theme.focus,
                        focus_ring: theme.interaction.focus,
                        press_feedback: theme.interaction.press_surface,
                        ..NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Px(u32::from(h)))
                            .padding(EdgeInsets::ZERO)
                            .bg(fill)
                            .fg(fg)
                            .border(theme.border, 1)
                            .radius(theme.shape.radius_sm)
                            .font(theme.typography.caption)
                            .text_align(TextAlign::Center)
                            .text(lbl.into())
                            .checked(active)
                            .clickable(true)
                            .focusable(true)
                    },
                )?;
            }
            Ok(())
        },
    )
}

/// Utility strip for [`BannerKind`] mono stripe badges when custom painted.
pub fn paint_banner_accent_stripe(
    rect: Rect,
    mono: bool,
    color: Rgb565,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    if mono {
        fill_pattern_rect(
            canvas,
            rect,
            FillPattern::DiagSlash { step: 3 },
            color,
            None,
        )
    } else {
        canvas.fill(rect, color)
    }
}
