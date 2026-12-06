#[cfg(feature = "widget-behaviors")]
use liuli::core::layout::intrinsic_text_height;
use liuli::core::layout::{TextMeasureOut, TextMeasurer};
use liuli::prelude::*;

use crate::Theme;
use crate::wheel::{WheelParts, fling_sample_dy, wheel_fade_color, wheel_pos_parts};

const ROLLER_PARTS: WheelParts = WheelParts::equal(1, 0, 12);

struct FontFallbackMeasurer(FontId);

impl TextMeasurer for FontFallbackMeasurer {
    fn line_height(&self, font: FontId) -> u32 {
        match font {
            FontId::Display28 => 30,
            FontId::Title20 => 22,
            FontId::Body16 => 18,
            _ => 14,
        }
    }

    fn measure(&self, text: &str, spec: TextMeasureSpec) -> TextMeasureOut {
        let half_em = match self.0 {
            FontId::Display28 => 14u32,
            FontId::Title20 => 10u32,
            FontId::Body16 => 8u32,
            _ => 6u32,
        };
        let mut w = 0u32;
        for ch in text.chars() {
            w = w.saturating_add(if ch > '\u{02FF}' {
                half_em * 2
            } else {
                half_em
            });
        }
        let w = w.min(spec.max_width);
        let lh = self.line_height(spec.font);
        TextMeasureOut {
            size: Size::new(w, lh),
            ink: Rect::new(0, 0, w, lh),
            lines: 1,
            cacheable: true,
        }
    }
}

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
    let rtl = props.is_rtl();
    let bx = if rtl {
        sz.width as i32 - i32::from(parts.indicator_inset().unwrap_or(2)) - box_sz as i32
    } else {
        i32::from(parts.indicator_inset().unwrap_or(2))
    };
    let progress = checked_progress(props, state);
    let track_bg = parts
        .track_color()
        .or(canvas.background())
        .unwrap_or_else(|| mix_rgb565(props.fg, Rgb565::new(0, 0, 0), 210));
    let is_mono = canvas.is_monochrome();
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
    let (tx, tw) = if rtl {
        (0i32, (bx - i32::from(gap)).max(0) as u32)
    } else {
        let tx = bx + box_sz as i32 + i32::from(gap);
        (tx, sz.width.saturating_sub(tx as u32))
    };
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

#[cfg(feature = "widget-behaviors")]
fn paint_checkbox_behavior(
    props: &StoredProps,
    state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    paint_checkbox(props, state, canvas)?;
    Ok(PaintOverride::Handled)
}

#[cfg(feature = "widget-behaviors")]
static CHECKBOX_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: None,
    layout: None,
    paint: Some(paint_checkbox_behavior),
    on_pointer: None,
};

#[cfg(feature = "widget-behaviors")]
static CHECKBOX_GEOMETRY: WidgetGeometry =
    WidgetGeometry::SURFACE.with_behavior(&CHECKBOX_BEHAVIOR);

/// Accessible focusable checkbox row. A disabled option remains visible with its checked state
/// and is skipped during input routing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Checkbox {
    pub label: TextRef,
    pub checked: bool,
    pub enabled: bool,
}

impl Checkbox {
    #[inline]
    pub fn new(label: impl Into<TextRef>, checked: bool) -> Self {
        Self {
            label: label.into(),
            checked,
            enabled: true,
        }
    }

    #[inline]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    #[track_caller]
    pub fn show(
        self,
        ui: &mut Children<'_, '_>,
        key: Key,
        theme: impl core::borrow::Borrow<Theme>,
    ) -> Result<(), BuildError> {
        let theme = theme.borrow();
        let h = theme
            .control_height()
            .max(16)
            .max(if theme.font() == FontId::Display28 {
                crate::font_min_line_height(FontId::Display28).saturating_add(4)
            } else {
                0
            });
        ui.custom(
            key,
            NodeProps {
                focus_color: theme.focus,
                focus_ring: theme.interaction.focus,
                radius: theme.shape.radius_sm.min(4),
                #[cfg(feature = "widget-behaviors")]
                geometry: Some(&CHECKBOX_GEOMETRY),
                #[cfg(not(feature = "widget-behaviors"))]
                geometry: None,
                monochrome: Some(theme.is_monochrome()),
                ..NodeProps::new()
                    .with_parts(theme.parts.resolve(crate::WidgetClass::CHECKBOX))
                    .width(Length::Fill(1))
                    .height(Length::Px(u32::from(h)))
                    .bg(theme.surface_alt)
                    .fg(theme.text)
                    .accent(theme.accent)
                    .font(theme.font())
                    .text(self.label)
                    .state_motion(theme.motion.state(MotionState::Checked, None))
                    .checked(self.checked)
                    .input(InputSpec::TRIGGER)
                    .enabled(self.enabled)
            },
        )
    }
}

#[cfg(feature = "widget-behaviors")]
fn paint_radio_behavior(
    props: &StoredProps,
    state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    paint_radio(props, state, canvas)?;
    Ok(PaintOverride::Handled)
}

#[cfg(feature = "widget-behaviors")]
static RADIO_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: None,
    layout: None,
    paint: Some(paint_radio_behavior),
    on_pointer: None,
};

#[cfg(feature = "widget-behaviors")]
static RADIO_GEOMETRY: WidgetGeometry = WidgetGeometry::SURFACE.with_behavior(&RADIO_BEHAVIOR);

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
    let is_mono = canvas.is_monochrome();
    let rtl = props.is_rtl();
    let rad = (sz.height.saturating_sub(4) / 2).clamp(4, 10) as u16;
    let cy = (sz.height / 2) as i32;
    let cx = if rtl {
        sz.width as i32 - i32::from(rad) - 3
    } else {
        i32::from(rad) + 3
    };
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
    let gap = if sz.height < 20 { 5 } else { 8 };
    let (tx, tw) = if rtl {
        (0i32, (cx - i32::from(rad) - gap).max(0) as u32)
    } else {
        let tx = cx + i32::from(rad) + gap;
        (tx, sz.width.saturating_sub(tx as u32))
    };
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
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn radio(
    ui: &mut Children<'_, '_>,
    key: Key,
    label: TextRef,
    selected: bool,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let h = theme
        .control_height()
        .max(16)
        .max(if theme.font() == FontId::Display28 {
            crate::font_min_line_height(FontId::Display28).saturating_add(4)
        } else {
            0
        });
    ui.custom(
        key,
        NodeProps {
            focus_color: theme.focus,
            focus_ring: theme.interaction.focus,
            #[cfg(feature = "widget-behaviors")]
            geometry: Some(&RADIO_GEOMETRY),
            #[cfg(not(feature = "widget-behaviors"))]
            geometry: None,
            monochrome: Some(theme.is_monochrome()),
            ..NodeProps::new()
                .with_parts(theme.parts.resolve(crate::WidgetClass::RADIO))
                .width(Length::Fill(1))
                .height(Length::Px(u32::from(h)))
                .bg(theme.surface_alt)
                .fg(theme.text)
                .accent(theme.accent)
                .font(theme.font())
                .text(label)
                .state_motion(theme.motion.state(MotionState::Checked, None))
                .checked(selected)
                .input(InputSpec::TRIGGER)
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

    pub fn on_action(
        &mut self,
        action: UiAction,
        trigger_key: Key,
        overlay_key: Key,
        item_base_key: u32,
        option_count: usize,
    ) -> (Change, Option<usize>) {
        if option_count == 0 {
            return (Change::Unchanged, None);
        }
        if action.key == overlay_key && action.kind == ActionKind::Dismiss {
            if self.open {
                self.open = false;
                return (Change::View, None);
            }
            return (Change::Unchanged, None);
        }
        match action.kind {
            ActionKind::Activate | ActionKind::Toggle => {
                if action.key == trigger_key {
                    self.open = !self.open;
                    return (Change::View, None);
                }
                if action.key.0 >= item_base_key {
                    let idx = (action.key.0 - item_base_key) as usize;
                    if idx < option_count {
                        self.selected = idx;
                        self.open = false;
                        return (Change::View, Some(idx));
                    }
                }
            }
            ActionKind::Dismiss if self.open => {
                self.open = false;
                return (Change::View, None);
            }
            ActionKind::Adjust(delta) if delta != 0 => {
                let on_item = action.key.0 >= item_base_key
                    && ((action.key.0 - item_base_key) as usize) < option_count;
                if action.key == trigger_key || (self.open && on_item) {
                    let len = option_count as isize;
                    let step = isize::from(delta).rem_euclid(len);
                    let next = ((self.selected as isize + step) % len) as usize;
                    if next != self.selected {
                        self.selected = next;
                        return (Change::View, Some(next));
                    }
                }
            }
            _ => {}
        }
        (Change::Unchanged, None)
    }

    /// Derive `[base, base.sub(1), base.sub(2)]` container keys and `base.sub(3)+...` item keys.
    #[track_caller]
    pub fn view<O: Copy + Into<TextRef>>(
        &self,
        ui: &mut Children<'_, '_>,
        base: Key,
        options: &[O],
        theme: impl core::borrow::Borrow<Theme>,
    ) -> Result<(), BuildError> {
        Dropdown::new(options, *self).show(
            ui,
            [base, base.sub(1), base.sub(2)],
            base.sub(3).0,
            theme,
        )
    }

    /// Handle actions emitted from a `DropdownState::view` tree rooted at `base`.
    pub fn on_base_action(
        &mut self,
        action: UiAction,
        base: Key,
        option_count: usize,
    ) -> (Change, Option<usize>) {
        self.on_action(action, base, base.sub(1), base.sub(3).0, option_count)
    }
}

pub(crate) fn dropdown_trigger(ui: &Children<'_, '_>, theme: &Theme) -> NodeProps {
    let mut props = NodeProps::from(theme.button(crate::ButtonVariant::Surface));
    props.parts = props.parts.merge(
        Button::parts()
            .icon(PartStyle::new().min_width(136))
            .resolved(),
    );
    if let (Length::Px(height), Some(line)) = (props.height, ui.font_line_height(props.font)) {
        props.height = Length::Px(height.max(line.saturating_add(props.padding.vertical())));
    }
    props
}

pub(crate) fn render_dropdown_list<O: Copy + Into<TextRef>>(
    ui: &mut Children<'_, '_>,
    list_key: Key,
    item_base_key: u32,
    options: &[O],
    state: DropdownState,
    eff_vw: u16,
    eff_vh: u16,
    floating_surface: bool,
    theme: &Theme,
) -> Result<(), BuildError> {
    let micro = theme.density.control_height <= 18;
    let line_height = ui.font_line_height(theme.font()).unwrap_or(0);
    let pad_y = if micro { 1 } else { 2 };
    let minimum = if micro {
        12
    } else {
        u32::from(theme.density.control_height.saturating_sub(2)).max(22)
    };
    let item_h = minimum.max(line_height.saturating_add(2 * u32::from(pad_y)));
    let gap = if micro { 1u16 } else { 2u16 };
    let count = options.len() as u32;
    let total_list_h = count
        .saturating_mul(item_h)
        .saturating_add(count.saturating_sub(1).saturating_mul(u32::from(gap)));
    let trigger_reserve = u32::from(theme.density.control_height)
        .max(line_height.saturating_add(2 * u32::from(theme.density.pad_y)))
        .saturating_add(8);
    let max_list_h = if eff_vh > 0 {
        u32::from(eff_vh)
            .saturating_sub(trigger_reserve)
            .max(item_h.saturating_add(4))
            .min(u32::from(eff_vh).saturating_mul(2) / 3)
    } else {
        total_list_h
    };
    let scrollable = total_list_h > max_list_h && max_list_h >= item_h;
    let populate = |list: &mut Children<'_, '_>| -> Result<(), BuildError> {
        for (i, &opt) in options.iter().enumerate() {
            let label: TextRef = opt.into();
            let is_sel = i == state.selected;
            let bg = if is_sel {
                theme.accent
            } else if floating_surface {
                theme.colors.surface_floating
            } else {
                theme.surface_alt
            };
            list.leaf(
                Key(item_base_key + i as u32),
                NodeKind::Button,
                NodeProps {
                    focus_color: theme.focus,
                    focus_ring: theme.interaction.focus,
                    parts: theme.parts.resolve(crate::WidgetClass::BUTTON),
                    accent: theme.accent,
                    overlay_color: theme.overlay,
                    ..NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Px(item_h))
                        .padding(EdgeInsets::symmetric(theme.density.pad_x, pad_y))
                        .bg(bg)
                        .fg(if is_sel { theme.on_accent } else { theme.text })
                        .radius(theme.shape.radius_sm)
                        .font(theme.font())
                        .text(label)
                        .icon(if floating_surface && is_sel && eff_vw >= 160 {
                            IconKind::Check
                        } else {
                            IconKind::None
                        })
                        .text_align(TextAlign::Start)
                        .checked(is_sel)
                        .input(InputSpec::TRIGGER)
                },
            )?;
        }
        Ok(())
    };
    let mut base_props = NodeProps::new()
        .width(Length::Fill(1))
        .gap(gap)
        .align_cross(Align::Stretch)
        .focus_scope(FocusScope::ScopeRemember);
    if !floating_surface {
        base_props = base_props
            .padding(EdgeInsets::all(4))
            .bg(theme.surface)
            .border(theme.accent, theme.shape.border_width.max(1))
            .radius(theme.shape.radius_md);
    }
    if ui.variant(scrollable, &[false, true]) {
        let step = item_h.saturating_add(u32::from(gap));
        let sel_top =
            (state.selected.min(options.len().saturating_sub(1)) as u32).saturating_mul(step);
        let init_off = sel_top
            .saturating_sub(max_list_h / 2)
            .min(total_list_h.saturating_sub(max_list_h)) as i32;
        ui.scroll_y(
            list_key,
            base_props
                .height(Length::Px(max_list_h))
                .accent(theme.accent)
                .scroll_policy(theme.scroll_policy(ScrollPolicy::FREE))
                .initial_scroll_offset(init_off),
            populate,
        )
    } else {
        ui.container(
            list_key,
            NodeKind::Column,
            base_props.height(Length::Content),
            populate,
        )
    }
}

/// Unified, scrollable, keyboard/rotary-accessible dropdown control.
///
/// - `keys`: `[trigger_key, overlay_or_wrap_key, list_key]`
/// - Option buttons receive `Key(item_base_key + index)`.
#[derive(Clone, Copy, Debug)]
pub struct Dropdown<'a, O> {
    pub options: &'a [O],
    pub state: DropdownState,
    pub presence: Option<&'a crate::OverlayPresence>,
}

impl<'a, O: Copy + Into<TextRef>> Dropdown<'a, O> {
    #[inline]
    pub const fn new(options: &'a [O], state: DropdownState) -> Self {
        Self {
            options,
            state,
            presence: None,
        }
    }

    #[inline]
    pub const fn presence(mut self, presence: &'a crate::OverlayPresence) -> Self {
        self.presence = Some(presence);
        self
    }

    #[track_caller]
    pub fn show(
        self,
        ui: &mut Children<'_, '_>,
        keys: [Key; 3],
        item_base_key: u32,
        theme: impl core::borrow::Borrow<Theme>,
    ) -> Result<(), BuildError> {
        let options = self.options;
        let selected = if options.is_empty() {
            0
        } else {
            self.state.selected.min(options.len() - 1)
        };
        let state = DropdownState {
            selected,
            ..self.state
        };
        #[cfg(feature = "interactive-overlays")]
        {
            crate::overlays::dropdown_inner(
                ui,
                keys,
                item_base_key,
                options,
                state,
                self.presence,
                theme.borrow(),
            )
        }
        #[cfg(not(feature = "interactive-overlays"))]
        {
            if self.presence.is_some() {
                return Err(BuildError::UnsupportedEffect);
            }
            let theme = theme.borrow();
            let vp = ui.viewport_size();
            let eff_vw = vp.width.min(u32::from(u16::MAX)) as u16;
            let eff_vh = vp.height.min(u32::from(u16::MAX)) as u16;
            let rtl = ui.is_rtl();
            let trigger = dropdown_trigger(ui, theme);
            let current = options
                .get(state.selected)
                .copied()
                .or_else(|| options.first().copied())
                .map_or(TextRef::Static(""), Into::into);
            ui.column(
                keys[1],
                Props::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .gap(4),
                |col| {
                    col.leaf(
                        keys[0],
                        NodeKind::Button,
                        NodeProps {
                            text: current,
                            icon: if rtl {
                                IconKind::ChevronLeft
                            } else {
                                IconKind::ChevronRight
                            },
                            text_align: TextAlign::Start,
                            ..trigger
                        },
                    )?;
                    if col.optional(state.open) && !options.is_empty() {
                        render_dropdown_list(
                            col,
                            keys[2],
                            item_base_key,
                            options,
                            state,
                            eff_vw,
                            eff_vh,
                            false,
                            theme,
                        )?;
                    }
                    Ok(())
                },
            )
        }
    }
}

/// State and option slice for a vertical wheel [`roller`] picker.
#[derive(Clone, Copy, Eq, PartialEq, Debug, Default)]
pub struct RollerState<'a> {
    pub options: &'a [&'a str],
    pub selected: usize,
    pub wrap: bool,
    virtual_step: i32,
    synced_selected: u16,
    has_virtual: bool,
    dragging: bool,
    pointer_down: bool,
    drag_anchor_milli: i32,
    drag_milli: i32,
    last_dy: i16,
    last_step_dy: i16,
    rev: u32,
}

impl<'a> RollerState<'a> {
    #[inline]
    pub const fn new(options: &'a [&'a str], selected: usize, wrap: bool) -> Self {
        let max_i = if options.is_empty() {
            0
        } else {
            options.len() - 1
        };
        let sel = if selected > max_i { max_i } else { selected };
        let synced = if sel > u16::MAX as usize {
            u16::MAX
        } else {
            sel as u16
        };
        let milli = (sel as i32).saturating_mul(1000);
        Self {
            options,
            selected: sel,
            wrap,
            virtual_step: sel as i32,
            synced_selected: synced,
            has_virtual: false,
            dragging: false,
            pointer_down: false,
            drag_anchor_milli: milli,
            drag_milli: milli,
            last_dy: 0,
            last_step_dy: 0,
            rev: 1,
        }
    }

    #[inline]
    pub const fn revision(&self) -> u32 {
        self.rev
    }

    #[inline]
    pub const fn is_dragging(&self) -> bool {
        self.dragging
    }

    fn bump_rev(&mut self) {
        self.rev = self.rev.wrapping_add(1).max(1);
    }

    fn sync_virtual_to_selected(&mut self) {
        let count = self.options.len();
        if count == 0 {
            self.virtual_step = 0;
            self.synced_selected = 0;
            return;
        }
        let sel = self.selected.min(count - 1);
        self.selected = sel;
        let synced_u16 = sel.min(u16::MAX as usize) as u16;
        if !self.has_virtual || self.synced_selected != synced_u16 {
            if self.has_virtual && self.wrap && count > 1 {
                let c = count as i32;
                let cur_mod = self.virtual_step.rem_euclid(c);
                let rem = (sel as i32 - cur_mod).rem_euclid(c);
                let delta = if rem > c / 2 { rem - c } else { rem };
                self.virtual_step = self.virtual_step.saturating_add(delta);
            } else {
                self.virtual_step = sel as i32;
            }
            self.synced_selected = synced_u16;
            self.drag_milli = self.virtual_step.saturating_mul(1000);
        }
    }

    pub(crate) fn resolved_milli(&self) -> (i32, u16) {
        let count = self.options.len();
        if count == 0 {
            return (0, 0);
        }
        let sel = self.selected.min(count - 1);
        if self.dragging {
            return (self.drag_milli, 0);
        }
        let synced_u16 = sel.min(u16::MAX as usize) as u16;
        if self.has_virtual && self.synced_selected == synced_u16 {
            (self.virtual_step.saturating_mul(1000), 0)
        } else {
            let ring = if self.wrap && count > 1 {
                count.min(u16::MAX as usize) as u16
            } else {
                0
            };
            ((sel as i32).saturating_mul(1000), ring)
        }
    }

    fn clamp_milli(&self, milli: i32) -> i32 {
        if self.wrap || self.options.is_empty() {
            milli
        } else {
            let hi = (self.options.len().saturating_sub(1) as i32).saturating_mul(1000);
            milli.clamp(-350, hi.saturating_add(350))
        }
    }

    fn nearest_step_and_sel(&self, milli: i32) -> (i32, usize) {
        let count = self.options.len();
        if count == 0 {
            return (0, 0);
        }
        let step = if milli >= 0 {
            (milli + 500) / 1000
        } else {
            (milli - 500) / 1000
        };
        if self.wrap {
            (step, step.rem_euclid(count as i32) as usize)
        } else {
            let clamped = step.clamp(0, count as i32 - 1);
            (clamped, clamped as usize)
        }
    }

    pub fn step(&mut self, delta: i32) -> bool {
        let count = self.options.len();
        if count == 0 || delta == 0 {
            return false;
        }
        self.sync_virtual_to_selected();
        let old_sel = self.selected;
        self.dragging = false;
        self.pointer_down = false;
        if self.wrap {
            let next_v = self.virtual_step.saturating_add(delta);
            let next_sel = next_v.rem_euclid(count as i32) as usize;
            self.virtual_step = next_v;
            self.selected = next_sel;
            self.synced_selected = next_sel.min(u16::MAX as usize) as u16;
            self.has_virtual = true;
            self.drag_milli = next_v.saturating_mul(1000);
            if next_sel != old_sel {
                self.bump_rev();
                true
            } else {
                false
            }
        } else {
            let next_sel =
                (old_sel as isize + delta as isize).clamp(0, count as isize - 1) as usize;
            self.virtual_step = next_sel as i32;
            self.selected = next_sel;
            self.synced_selected = next_sel.min(u16::MAX as usize) as u16;
            self.has_virtual = true;
            self.drag_milli = (next_sel as i32).saturating_mul(1000);
            if next_sel != old_sel {
                self.bump_rev();
                true
            } else {
                false
            }
        }
    }

    pub fn handle_action(&mut self, action: ActionKind) -> bool {
        match action {
            ActionKind::Adjust(steps) => self.step(i32::from(steps)),
            _ => false,
        }
    }

    /// Handle vertical wheel drag, release inertia/snap, and upper/lower neighbor row taps.
    pub fn on_pointer(&mut self, size: Size, event: PointerEvent) -> bool {
        if self.options.is_empty() || size.height == 0 {
            return false;
        }
        self.sync_virtual_to_selected();
        let row_h = ROLLER_PARTS.row_h(size) as i32;
        let dy_i16 = event
            .delta
            .y
            .clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        match event.phase {
            PointerPhase::Down => {
                self.pointer_down = true;
                self.drag_anchor_milli = self.virtual_step.saturating_mul(1000);
                self.last_dy = dy_i16;
                self.last_step_dy = 0;
                if event.drag_exceeded_y() {
                    self.dragging = true;
                    let delta_milli = (-event.delta.y * 1000) / row_h;
                    let next_milli =
                        self.clamp_milli(self.drag_anchor_milli.saturating_add(delta_milli));
                    self.drag_milli = next_milli;
                    let (step, sel) = self.nearest_step_and_sel(next_milli);
                    self.virtual_step = step;
                    self.selected = sel;
                    self.synced_selected = sel.min(u16::MAX as usize) as u16;
                    self.has_virtual = true;
                    self.bump_rev();
                    true
                } else {
                    self.dragging = false;
                    self.drag_milli = self.drag_anchor_milli;
                    false
                }
            }
            PointerPhase::Move => {
                if !self.pointer_down {
                    self.pointer_down = true;
                    self.drag_anchor_milli = self.virtual_step.saturating_mul(1000);
                    self.last_dy = 0;
                    self.last_step_dy = 0;
                }
                let step_dy = dy_i16.saturating_sub(self.last_dy);
                if step_dy != 0 {
                    self.last_step_dy = step_dy;
                }
                self.last_dy = dy_i16;
                if !self.dragging && !event.drag_exceeded_y() {
                    return false;
                }
                self.dragging = true;
                let delta_milli = (-event.delta.y * 1000) / row_h;
                let next_milli =
                    self.clamp_milli(self.drag_anchor_milli.saturating_add(delta_milli));
                if next_milli != self.drag_milli {
                    self.drag_milli = next_milli;
                    let (step, sel) = self.nearest_step_and_sel(next_milli);
                    self.virtual_step = step;
                    self.selected = sel;
                    self.synced_selected = sel.min(u16::MAX as usize) as u16;
                    self.has_virtual = true;
                    self.bump_rev();
                    true
                } else {
                    false
                }
            }
            PointerPhase::Up => {
                let was_dragging = self.dragging;
                self.pointer_down = false;
                self.dragging = false;
                if was_dragging || event.drag_exceeded_y() {
                    let delta_milli = (-event.delta.y * 1000) / row_h;
                    let cur_milli =
                        self.clamp_milli(self.drag_anchor_milli.saturating_add(delta_milli));
                    let fling_dy =
                        fling_sample_dy(event.delta.y, self.last_dy, self.last_step_dy, row_h);
                    let fling_milli = ((-fling_dy * 1600) / row_h).clamp(-4000, 4000);
                    let projected = cur_milli.saturating_add(fling_milli);
                    let (target_step, target_sel) = self.nearest_step_and_sel(projected);
                    self.virtual_step = target_step;
                    self.selected = target_sel;
                    self.synced_selected = sel_to_u16(target_sel);
                    self.has_virtual = true;
                    self.drag_milli = target_step.saturating_mul(1000);
                    self.last_step_dy = 0;
                    self.bump_rev();
                    true
                } else {
                    self.last_step_dy = 0;
                    if size.height >= 36 {
                        let step_delta = ROLLER_PARTS.tap_step_roller(size, event.local.y);
                        if step_delta != 0 {
                            self.step(step_delta)
                        } else {
                            false
                        }
                    } else if event.local.y < (size.height as i32) / 2 {
                        self.step(-1)
                    } else {
                        self.step(1)
                    }
                }
            }
            PointerPhase::Cancel => {
                let was_dragging = self.dragging;
                self.pointer_down = false;
                self.dragging = false;
                self.last_step_dy = 0;
                if was_dragging {
                    let (step, sel) = self.nearest_step_and_sel(self.drag_milli);
                    self.virtual_step = step;
                    self.selected = sel;
                    self.synced_selected = sel.min(u16::MAX as usize) as u16;
                    self.has_virtual = true;
                    self.drag_milli = step.saturating_mul(1000);
                    self.bump_rev();
                    true
                } else {
                    false
                }
            }
        }
    }
}

#[inline]
const fn sel_to_u16(sel: usize) -> u16 {
    if sel > u16::MAX as usize {
        u16::MAX
    } else {
        sel as u16
    }
}

#[cfg(feature = "widget-behaviors")]
fn measure_roller(
    _props: &StoredProps,
    _metrics: PartMetrics,
    font: FontId,
    avail: Size,
    measurer: &dyn TextMeasurer,
) -> Size {
    let h = intrinsic_text_height(measurer, font, 3, 12);
    Size::new(avail.width, h)
}

#[cfg(feature = "widget-behaviors")]
static ROLLER_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: Some(measure_roller),
    layout: None,
    paint: None,
    on_pointer: None,
};

#[cfg(feature = "widget-behaviors")]
static ROLLER_GEOMETRY: WidgetGeometry = WidgetGeometry::SURFACE.with_behavior(&ROLLER_BEHAVIOR);

/// Declare an interactive wheel picker backed by `NodeKind::Custom`.
#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn roller(
    ui: &mut Children<'_, '_>,
    key: Key,
    width: Length,
    height: u16,
    state: RollerState<'_>,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let max_idx = state.options.len().saturating_sub(1).min(i16::MAX as usize) as i16;
    let cur = state.selected.min(max_idx.max(0) as usize) as i16;
    let cur_str = state.options.get(cur as usize).copied().unwrap_or("");
    let text = ui.text_dyn(cur_str)?;
    let h_len = if height == 0 {
        Length::Content
    } else {
        Length::Px(u32::from(height))
    };
    let props = NodeProps {
        focus_color: theme.focus,
        focus_ring: theme.interaction.focus,
        monochrome: Some(theme.is_monochrome()),
        ..NodeProps::new()
            .width(width)
            .height(h_len)
            .bg(theme.surface)
            .fg(theme.text)
            .accent(theme.accent)
            .border(theme.border, theme.shape.border_width.max(1))
            .radius(theme.shape.radius_md)
            .font(theme.font())
            .text(text)
            .range(0, max_idx, 1)
            .value(cur)
            .input(InputSpec::WHEEL_Y)
            .state_motion(theme.motion.state(MotionState::Value, None))
    };
    #[cfg(feature = "widget-behaviors")]
    let props = props.geometry(&ROLLER_GEOMETRY);
    ui.custom(key, props)?;
    ui.set_custom_rev(key, state.revision())?;
    #[cfg(feature = "widget-behaviors")]
    {
        let (target_milli, ring_count) = state.resolved_milli();
        ui.set_custom_target(key, 0, target_milli, ring_count, state.is_dragging())?;
    }
    Ok(())
}

/// Draw a roller's previous/current/next rows and center selection highlight bar.
pub fn paint_roller(
    state: RollerState<'_>,
    props: &StoredProps,
    paint_state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let options = state.options;
    let sz = canvas.size();
    let lh = canvas.line_height(props.font()).max(8);
    let parts = WheelParts::equal(1, 0, (lh + 2).min(u32::from(u16::MAX)) as u16);
    let part_map = PartMap::<6>::resolve(&parts, sz, false);
    let band_center = part_map
        .rect(WheelParts::BAND_CENTER)
        .unwrap_or_else(|| Rect::new(0, 0, sz.width, sz.height));
    let row_h = band_center.h.max(1);
    let mid_y = band_center.y;
    let bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    let is_mono = canvas.is_monochrome();
    let outer_r = if is_mono {
        props.radius.min(2)
    } else {
        props.radius
    };
    let border_col = if (paint_state.focused && !props.focus_ring().enabled) || paint_state.editing
    {
        props.focus_color
    } else {
        props.border_color().unwrap_or(props.fg)
    };
    canvas.rounded_rect(
        Rect::new(0, 0, sz.width, sz.height),
        bg,
        outer_r,
        Some(border_col),
        if paint_state.editing { 2 } else { 1 },
    )?;
    let squeeze = if is_mono && paint_state.pressed {
        2i32
    } else {
        0
    };
    let bar_w = sz.width.saturating_sub(4 + (squeeze as u32) * 2).max(4);
    let bar_rect = Rect::new(2 + squeeze, mid_y, bar_w, row_h);
    if !is_mono {
        canvas.rounded_rect(
            bar_rect,
            props.accent,
            outer_r.saturating_sub(1).min(4),
            None,
            0,
        )?;
    }
    if options.is_empty() {
        if is_mono {
            canvas.invert_rounded_rect(bar_rect, props.radius.min(2))?;
        }
        return Ok(());
    }
    let count = options.len();
    let fallback_milli = state.resolved_milli().0;
    let pos_milli = if props.has_state_motion() && count > 1 {
        canvas.custom_anim(0).unwrap_or(fallback_milli)
    } else {
        fallback_milli
    };
    let row_hi = row_h.min(u16::MAX as u32) as i32;
    let (nearest, shift_px, range) = wheel_pos_parts(pos_milli, row_hi);
    let center_slot = nearest as isize;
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
    let mut res = Ok(());
    for slot_off in range {
        let offset_px = slot_off * row_hi - shift_px;
        let row_y = mid_y + offset_px;
        if row_y + row_hi <= 0 || row_y >= sz.height as i32 {
            continue;
        }
        let col = wheel_fade_color(is_mono, props.fg, center_fg, dim, offset_px, row_hi);
        let target = center_slot + slot_off as isize;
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
    preedit_start: usize,
    preedit_len: usize,
    scroll_line: usize,
    last_drag_y: i32,
    font: FontId,
    rtl: bool,
    rev: u32,
}

impl<const CAP: usize> MultiLineState<CAP> {
    pub const fn new() -> Self {
        Self {
            buf: [0; CAP],
            len: 0,
            cursor: 0,
            preedit_start: 0,
            preedit_len: 0,
            scroll_line: 0,
            last_drag_y: 0,
            font: FontId::Body16,
            rtl: false,
            rev: 1,
        }
    }

    #[inline]
    pub const fn with_font(mut self, font: FontId) -> Self {
        self.font = font;
        self
    }

    #[inline]
    pub fn set_font(&mut self, font: FontId) {
        self.font = font;
    }

    #[inline]
    pub const fn with_rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    #[inline]
    pub fn set_rtl(&mut self, rtl: bool) {
        self.rtl = rtl;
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

    /// Active preedit byte span `(start, end)` inside [`Self::text`], if composing.
    #[inline]
    pub const fn preedit_range(&self) -> Option<(usize, usize)> {
        if self.preedit_len > 0 {
            Some((self.preedit_start, self.preedit_start + self.preedit_len))
        } else {
            None
        }
    }

    fn strip_preedit_inner(&mut self) -> bool {
        if self.preedit_len == 0 {
            return false;
        }
        let start = self.preedit_start.min(self.len);
        let end = (start + self.preedit_len).min(self.len);
        self.buf.copy_within(end..self.len, start);
        self.len -= end - start;
        self.cursor = start;
        self.preedit_start = 0;
        self.preedit_len = 0;
        true
    }

    fn cancel_preedit(&mut self) -> bool {
        if self.strip_preedit_inner() {
            self.rev = self.rev.wrapping_add(1).max(1);
            true
        } else {
            false
        }
    }

    pub fn insert_str(&mut self, s: &str) -> bool {
        let cleared = self.strip_preedit_inner();
        let bytes = s.as_bytes();
        let avail = CAP.saturating_sub(self.len);
        if bytes.is_empty() || avail == 0 {
            if cleared {
                self.rev = self.rev.wrapping_add(1).max(1);
            }
            return cleared;
        }
        let mut take = bytes.len().min(avail);
        while take > 0 && !s.is_char_boundary(take) {
            take -= 1;
        }
        if take == 0 {
            if cleared {
                self.rev = self.rev.wrapping_add(1).max(1);
            }
            return cleared;
        }
        self.buf
            .copy_within(self.cursor..self.len, self.cursor + take);
        self.buf[self.cursor..self.cursor + take].copy_from_slice(&bytes[..take]);
        self.len += take;
        self.cursor += take;
        self.rev = self.rev.wrapping_add(1).max(1);
        true
    }

    fn set_compose(&mut self, s: &str) -> bool {
        let cleared = self.strip_preedit_inner();
        let bytes = s.as_bytes();
        let avail = CAP.saturating_sub(self.len);
        if bytes.is_empty() || avail == 0 {
            if cleared {
                self.rev = self.rev.wrapping_add(1).max(1);
            }
            return cleared;
        }
        let mut take = bytes.len().min(avail);
        while take > 0 && !s.is_char_boundary(take) {
            take -= 1;
        }
        if take == 0 {
            if cleared {
                self.rev = self.rev.wrapping_add(1).max(1);
            }
            return cleared;
        }
        let start = self.cursor;
        self.buf.copy_within(start..self.len, start + take);
        self.buf[start..start + take].copy_from_slice(&bytes[..take]);
        self.len += take;
        self.preedit_start = start;
        self.preedit_len = take;
        self.cursor = start + take;
        self.rev = self.rev.wrapping_add(1).max(1);
        true
    }

    pub fn insert_newline(&mut self) -> bool {
        self.insert_str("\n")
    }

    pub fn backspace(&mut self) -> bool {
        if self.strip_preedit_inner() {
            self.rev = self.rev.wrapping_add(1).max(1);
            return true;
        }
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
        let cleared = self.strip_preedit_inner();
        let s = self.text();
        if forward {
            if self.cursor >= self.len {
                if cleared {
                    self.rev = self.rev.wrapping_add(1).max(1);
                }
                return cleared;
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
                if cleared {
                    self.rev = self.rev.wrapping_add(1).max(1);
                }
                return cleared;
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
        let cleared = self.strip_preedit_inner();
        let (cur_line, cur_col) = self.cursor_line_col();
        let target_line = if down {
            cur_line + 1
        } else if cur_line == 0 {
            if cleared {
                self.rev = self.rev.wrapping_add(1).max(1);
            }
            return cleared;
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
                    if !down {
                        self.scroll_line = self.scroll_line.min(target_line);
                    }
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
            if !down {
                self.scroll_line = self.scroll_line.min(target_line);
            }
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
            TextInput::Compose(s) => self.set_compose(s),
            TextInput::Cancel => self.cancel_preedit(),
        }
    }

    pub fn apply_nav(&mut self, dir: NavDir) -> bool {
        match dir {
            NavDir::Left => self.move_horizontal(self.rtl),
            NavDir::Right => self.move_horizontal(!self.rtl),
            NavDir::Prev => self.move_horizontal(false),
            NavDir::Next => self.move_horizontal(true),
            NavDir::Up => self.move_vertical(false),
            NavDir::Down => self.move_vertical(true),
        }
    }

    /// Handle rotary/keypad `Adjust` or 2D `Nav` cursor movement.
    pub fn on_action(&mut self, action: UiAction) -> bool {
        match action.kind {
            ActionKind::Adjust(steps) if steps > 0 => {
                let mut changed = false;
                for _ in 0..steps {
                    changed |= self.move_vertical(true) || self.move_horizontal(true);
                }
                changed
            }
            ActionKind::Adjust(steps) if steps < 0 => {
                let mut changed = false;
                for _ in 0..steps.unsigned_abs() {
                    changed |= self.move_vertical(false) || self.move_horizontal(false);
                }
                changed
            }
            ActionKind::Nav(dir) => self.apply_nav(dir),
            _ => false,
        }
    }

    fn on_pointer_with_measurer(
        &mut self,
        size: Size,
        event: PointerEvent,
        font: FontId,
        measurer: &dyn TextMeasurer,
    ) -> bool {
        if size.height == 0 || size.width == 0 {
            return false;
        }
        let line_h = (measurer.line_height(font) as i32).max(10);
        let pad = if size.height <= 36 { 3i32 } else { 6i32 };
        let max_rows = ((size.height as i32 - pad * 2) / line_h).max(1) as usize;
        let cleared = match event.phase {
            PointerPhase::Down | PointerPhase::Up if !event.drag_exceeded_y() => {
                self.strip_preedit_inner()
            }
            _ => false,
        };
        let total_lines = self.line_count();
        let (cur_line, cur_col) = self.cursor_line_col();
        let first_line = self
            .scroll_line
            .min(cur_line)
            .max(cur_line.saturating_add(1).saturating_sub(max_rows));
        match event.phase {
            PointerPhase::Move if total_lines > max_rows => {
                let dy = event.delta.y - self.last_drag_y;
                if dy.abs() < line_h {
                    return false;
                }
                let delta_lines = (-dy / line_h) as isize;
                let max_scroll = total_lines.saturating_sub(max_rows);
                let next_scroll = (self.scroll_line as isize + delta_lines)
                    .clamp(0, max_scroll as isize) as usize;
                self.last_drag_y += (dy / line_h) * line_h;
                if next_scroll != self.scroll_line {
                    self.scroll_line = next_scroll;
                    self.rev = self.rev.wrapping_add(1).max(1);
                    true
                } else {
                    false
                }
            }
            PointerPhase::Down | PointerPhase::Up if !event.drag_exceeded_y() => {
                if event.phase == PointerPhase::Down {
                    self.last_drag_y = 0;
                }
                let rel_y = (event.local.y - pad).max(0);
                let vis_row = (rel_y / line_h) as usize;
                let target_line = (first_line + vis_row).min(total_lines.saturating_sub(1));
                let inner_w = size.width.saturating_sub((pad * 2) as u32) as i32;
                let full_txt = self.text();
                let mut line_start = 0usize;
                let mut line_end = full_txt.len();
                let mut cur_idx = 0usize;
                for (i, &b) in self.buf[..self.len].iter().enumerate() {
                    if b == b'\n' {
                        if cur_idx == target_line {
                            line_end = i;
                            break;
                        }
                        cur_idx += 1;
                        line_start = i + 1;
                    }
                }
                let line_str = &full_txt[line_start..line_end];
                let spec = TextMeasureSpec::new(font, u32::MAX / 4)
                    .max_lines(1)
                    .wrap(WrapMode::None);
                let scroll_x = if target_line == cur_line {
                    let caret_px = measurer.caret_x(line_str, cur_col.min(line_str.len()), spec);
                    let line_w = measurer.caret_x(line_str, line_str.len(), spec);
                    ensure_caret_visible_scroll(caret_px, line_w, inner_w, 0)
                } else {
                    0
                };
                let best_off = caret_hit_with_padding(
                    &measurer,
                    line_str,
                    event.local.x,
                    size.width,
                    pad,
                    scroll_x,
                    spec,
                    false,
                );
                let next = line_start + best_off;
                if next != self.cursor || cleared {
                    self.cursor = next;
                    self.rev = self.rev.wrapping_add(1).max(1);
                    true
                } else {
                    false
                }
            }
            _ => {
                self.last_drag_y = 0;
                cleared
            }
        }
    }

    /// Place the caret on tap or scroll visible lines on vertical drag.
    pub fn on_pointer(&mut self, size: Size, event: PointerEvent) -> bool {
        self.on_pointer_with_font(size, event, self.font)
    }

    /// Place the caret on tap or scroll visible lines using `font`'s nominal line height and glyph advances.
    pub fn on_pointer_with_font(&mut self, size: Size, event: PointerEvent, font: FontId) -> bool {
        let fallback = FontFallbackMeasurer(font);
        self.on_pointer_with_measurer(size, event, font, &fallback)
    }

    /// Place the caret or scroll using exact [`TextMeasurer`] line height and prefix widths.
    pub fn on_pointer_measured(
        &mut self,
        size: Size,
        event: PointerEvent,
        font: FontId,
        measurer: &dyn TextMeasurer,
    ) -> bool {
        self.on_pointer_with_measurer(size, event, font, measurer)
    }
}

impl<const CAP: usize> Default for MultiLineState<CAP> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "widget-behaviors")]
fn measure_multi_line_editor(
    props: &StoredProps,
    _metrics: PartMetrics,
    font: FontId,
    avail: Size,
    measurer: &dyn TextMeasurer,
) -> Size {
    let lines = match props.text() {
        TextRef::Static(s) if !s.is_empty() => (s.split('\n').count() as u32).max(1),
        _ => u32::from(props.max_lines.max(1)),
    };
    let h = intrinsic_text_height(measurer, font, lines, 12);
    Size::new(avail.width, h)
}

#[cfg(feature = "widget-behaviors")]
static MULTI_LINE_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: Some(measure_multi_line_editor),
    layout: None,
    paint: None,
    on_pointer: None,
};

#[cfg(feature = "widget-behaviors")]
static MULTI_LINE_GEOMETRY: WidgetGeometry =
    WidgetGeometry::SURFACE.with_behavior(&MULTI_LINE_BEHAVIOR);

/// Declare a focusable multi-line editor container backed by `NodeKind::Custom`.
#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn multi_line_editor<const CAP: usize>(
    ui: &mut Children<'_, '_>,
    key: Key,
    width: Length,
    height: u16,
    state: &MultiLineState<CAP>,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let cap = if state.line_count() > 2 {
        PointerCaptureMode::LockY
    } else {
        PointerCaptureMode::LockX
    };
    let h = if height == 0 {
        Length::Content
    } else {
        Length::Px(u32::from(height))
    };
    let mut props = NodeProps {
        focus_color: theme.focus,
        focus_ring: theme.interaction.focus,
        overlay_color: theme.border,
        #[cfg(feature = "widget-behaviors")]
        geometry: Some(&MULTI_LINE_GEOMETRY),
        monochrome: Some(theme.is_monochrome()),
        smooth_corners: theme.shape.smooth_corners,
        style_source: theme.source.declared(),
        parts: theme.parts.resolve(crate::WidgetClass::TEXT_INPUT),
        ..NodeProps::new()
            .width(width)
            .height(h)
            .bg(theme.surface)
            .fg(theme.text)
            .accent(theme.accent)
            .border(theme.border, theme.shape.border_width)
            .radius(theme.shape.radius_md)
            .font(state.font)
            .max_lines(state.line_count().clamp(1, usize::from(u8::MAX)) as u8)
            .input(
                InputSpec::WHEEL_Y
                    .with_pointer_capture(cap)
                    .with_editable(true)
                    .with_nav_2d(true),
            )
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
    let bw = if canvas.parts().has_painter() {
        0
    } else {
        props.border_width
    };
    canvas.body_surface(Some(bg), (bw > 0).then_some(border), bw)?;

    let line_h = (canvas.line_height(props.font()) as i32).max(10);
    let pad = if sz.height <= 36 { 3i32 } else { 6i32 };
    let (cur_line, cur_col) = state.cursor_line_col();
    let max_rows = ((sz.height as i32 - pad * 2) / line_h).max(1) as usize;
    let first_line = state
        .scroll_line
        .min(cur_line)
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
        let line_start_byte = (line.as_ptr() as usize).saturating_sub(base_ptr);
        if let Some((ps, pe)) = state.preedit_range() {
            let ov_s = ps.saturating_sub(line_start_byte).min(line.len());
            let ov_e = pe.saturating_sub(line_start_byte).min(line.len());
            if ov_e > ov_s {
                let measure_span = |sub: &str| -> i32 {
                    canvas
                        .measure_text_full(
                            font,
                            sub,
                            u32::MAX / 4,
                            1,
                            EllipsisMode::None,
                            TextAlign::Start,
                            WrapMode::None,
                            0,
                            0,
                        )
                        .size
                        .width as i32
                };
                let ux0 = (pad + measure_span(&line[..ov_s]) - scroll_x)
                    .clamp(pad, (sz.width as i32 - pad).max(pad));
                let ux1 = (pad + measure_span(&line[..ov_e]) - scroll_x)
                    .clamp(pad, (sz.width as i32 - pad).max(pad));
                if ux1 > ux0 {
                    let uy = (y + line_h - 1).min(sz.height as i32 - pad - 1);
                    canvas.line(
                        Point::new(ux0, uy),
                        Point::new(ux1, uy),
                        props.accent,
                        1,
                        false,
                    )?;
                }
            }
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
