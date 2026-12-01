//! Responsive overlays, anchored popovers/dropdowns, bottom sheets, and navigation drawers (`design-system` feature).

use liuli::prelude::*;

use crate::Theme;

#[inline]
fn floating_surface(theme: &Theme, corner_radii: Option<CornerRadii>) -> SurfaceStyle {
    let mut style = SurfaceStyle::FLAT;
    if liuli::core::capacity::SHADOWS && theme.effects.shadows {
        if theme.is_monochrome() {
            style = style.with_shadow(Shadow {
                color: theme.border,
                x: 2,
                y: 2,
                blur: 0,
                opacity: 15,
            });
        } else {
            let key_shadow = Shadow {
                color: theme.colors.overlay,
                x: 0,
                y: 3,
                blur: 8,
                opacity: 5,
            };
            let ambient = Shadow {
                color: theme.colors.overlay,
                x: 0,
                y: 1,
                blur: 3,
                opacity: 3,
            };
            style = style.with_dual_shadow(key_shadow, ambient);
        }
    }
    let _ = corner_radii;
    style
}

#[inline]
fn scaled_scrim_alpha(max_alpha: u8, value: i32, denom: i32) -> u8 {
    let d = denom.max(1);
    let clamped = value.clamp(0, d);
    ((i32::from(max_alpha) * clamped + d / 2) / d).clamp(0, 15) as u8
}

fn anchored_popover_inner<F>(
    ui: &mut Children<'_, '_>,
    portal_key: Key,
    policy: OverlayPolicy,
    enabled: bool,
    anchor: AnchorSpec,
    max_width: u16,
    theme: &Theme,
    f: F,
) -> Result<(), BuildError>
where
    F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
{
    let panel = NodeProps::new()
        .width(Length::Content)
        .height(Length::Content)
        .enabled(enabled)
        .padding(EdgeInsets::all(theme.density.pad_y.clamp(2, 4)))
        .gap(theme.spacing.min(6))
        .bg(theme.colors.surface_floating)
        .border(theme.colors.border_strong, theme.shape.border_width.max(1))
        .radius(theme.shape.radius_md);
    ui.overlay(portal_key, policy, panel, f)?;
    ui.set_anchor(portal_key, anchor)?;
    ui.set_z_index(portal_key, 20)?;
    if max_width > 0 {
        ui.set_layout_constraints(portal_key, None, Some(max_width), None, None)?;
    }
    let eff = floating_surface(theme, None);
    if eff.shadow.is_some() {
        ui.decorate(portal_key, eff)?;
    }
    Ok(())
}

/// Mount an anchored popover portal with an explicit overlay policy (`LightDismiss`,
/// `Modal`, or `Modeless`) and viewport-aware flip/clamp elevation.
pub fn anchored_popover_with_policy<F>(
    ui: &mut Children<'_, '_>,
    portal_key: Key,
    policy: OverlayPolicy,
    anchor: AnchorSpec,
    max_width: u16,
    theme: impl core::borrow::Borrow<Theme>,
    f: F,
) -> Result<(), BuildError>
where
    F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
{
    anchored_popover_inner(
        ui,
        portal_key,
        policy,
        true,
        anchor,
        max_width,
        theme.borrow(),
        f,
    )
}

/// Mount a light-dismiss anchored popover portal positioning cleanly around `anchor.target`
/// with flip/clamp viewport awareness and theme elevation.
pub fn anchored_popover<F>(
    ui: &mut Children<'_, '_>,
    portal_key: Key,
    anchor: AnchorSpec,
    max_width: u16,
    theme: impl core::borrow::Borrow<Theme>,
    f: F,
) -> Result<(), BuildError>
where
    F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
{
    anchored_popover_with_policy(
        ui,
        portal_key,
        OverlayPolicy::LightDismiss,
        anchor,
        max_width,
        theme.borrow(),
        f,
    )
}

#[allow(clippy::too_many_arguments)]
fn anchored_dropdown_inner(
    ui: &mut Children<'_, '_>,
    keys: [Key; 3],
    item_base_key: u32,
    options: &[TextRef],
    state: crate::DropdownState,
    presence: Option<&crate::OverlayPresence>,
    viewport_width: u16,
    theme: &Theme,
) -> Result<(), BuildError> {
    let current = options
        .get(state.selected)
        .copied()
        .or_else(|| options.first().copied())
        .unwrap_or(TextRef::Static(""));
    ui.button(
        keys[0],
        NodeProps {
            text: current,
            icon: if viewport_width < 160 {
                IconKind::None
            } else {
                IconKind::ChevronRight
            },
            text_align: TextAlign::Start,
            ..theme.button(crate::ButtonVariant::Surface)
        },
    )?;

    let mounted = state.open || presence.is_some_and(crate::OverlayPresence::is_mounted);
    if ui.optional(mounted) && !options.is_empty() {
        let max_w = viewport_width.saturating_sub(8).clamp(64, 280);
        let anchor = AnchorSpec {
            target: keys[0],
            placement: AnchorPlacement::BottomStart,
            gap: 4,
            flip: true,
            clamp_to_screen: true,
        };
        let policy = presence.map_or(OverlayPolicy::LightDismiss, |p| {
            p.policy(OverlayPolicy::LightDismiss)
        });
        let enabled = presence.is_none_or(crate::OverlayPresence::is_open);
        anchored_popover_inner(
            ui,
            keys[1],
            policy,
            enabled,
            anchor,
            max_w,
            theme,
            |portal| {
                let micro = theme.density.control_height <= 18;
                let item_h = u32::from(if micro {
                    12
                } else {
                    theme.density.control_height.saturating_sub(2).max(22)
                });
                portal.column(
                    keys[2],
                    NodeProps {
                        width: Length::Fill(1),
                        height: Length::Content,
                        gap: if micro { 1 } else { 2 },
                        align_cross: Align::Stretch,
                        ..NodeProps::new()
                    },
                    |list| {
                        for (i, &label) in options.iter().enumerate() {
                            let is_sel = i == state.selected;
                            list.button(
                                Key(item_base_key + i as u32),
                                NodeProps {
                                    width: Length::Fill(1),
                                    height: Length::Px(item_h),
                                    padding: EdgeInsets::symmetric(
                                        theme.density.pad_x,
                                        if micro { 1 } else { 2 },
                                    ),
                                    bg: Some(if is_sel {
                                        theme.accent
                                    } else {
                                        theme.colors.surface_floating
                                    }),
                                    fg: if is_sel { theme.on_accent } else { theme.text },
                                    focus_color: theme.focus,
                                    focus_ring: theme.interaction.focus,
                                    radius: theme.shape.radius_sm,
                                    font: theme.font,
                                    parts: theme.parts.resolve(crate::WidgetClass::BUTTON),
                                    text: label,
                                    icon: if is_sel && viewport_width >= 180 {
                                        IconKind::Check
                                    } else {
                                        IconKind::None
                                    },
                                    text_align: TextAlign::Start,
                                    checked: is_sel,
                                    focusable: true,
                                    clickable: true,
                                    ..NodeProps::new()
                                },
                            )?;
                        }
                        Ok(())
                    },
                )
            },
        )?;
        if let Some(p) = presence {
            p.apply_popover(ui, keys[1])?;
        }
    }
    Ok(())
}

/// Anchored, keyboard/rotary-accessible dropdown using [`anchored_popover`].
///
/// - `keys`: `[trigger_key, portal_key, list_key]`
/// - Option buttons receive `Key(item_base_key + index)`.
#[allow(clippy::too_many_arguments)]
pub fn anchored_dropdown(
    ui: &mut Children<'_, '_>,
    keys: [Key; 3],
    item_base_key: u32,
    options: &[TextRef],
    state: crate::DropdownState,
    viewport_width: u16,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    anchored_dropdown_inner(
        ui,
        keys,
        item_base_key,
        options,
        state,
        None,
        viewport_width,
        theme.borrow(),
    )
}

/// Anchored dropdown driven by [`OverlayPresence`] so open and close both animate cleanly.
#[allow(clippy::too_many_arguments)]
pub fn anchored_dropdown_with_presence(
    ui: &mut Children<'_, '_>,
    keys: [Key; 3],
    item_base_key: u32,
    options: &[TextRef],
    state: crate::DropdownState,
    presence: &crate::OverlayPresence,
    viewport_width: u16,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    anchored_dropdown_inner(
        ui,
        keys,
        item_base_key,
        options,
        state,
        Some(presence),
        viewport_width,
        theme.borrow(),
    )
}

/// Apply an [`UiAction`] (touch click, `Back`/`Dismiss`, or rotary `Adjust`) to [`DropdownState`]
/// driving an [`anchored_dropdown`]. Returns `(changed, newly_selected_index)`.
pub fn anchored_dropdown_action(
    state: &mut crate::DropdownState,
    action: UiAction,
    trigger_key: Key,
    portal_key: Key,
    item_base_key: u32,
    option_count: usize,
) -> (Change, Option<usize>) {
    if option_count == 0 {
        return (Change::Unchanged, None);
    }
    if action.key == portal_key && action.kind == ActionKind::Dismiss {
        if state.open {
            state.open = false;
            return (Change::View, None);
        }
        return (Change::Unchanged, None);
    }
    match action.kind {
        ActionKind::Activate | ActionKind::Toggle => {
            if action.key == trigger_key {
                state.open = !state.open;
                return (Change::View, None);
            }
            if action.key.0 >= item_base_key {
                let idx = (action.key.0 - item_base_key) as usize;
                if idx < option_count {
                    state.selected = idx;
                    state.open = false;
                    return (Change::View, Some(idx));
                }
            }
        }
        ActionKind::Dismiss if state.open => {
            state.open = false;
            return (Change::View, None);
        }
        ActionKind::Adjust(delta) if delta != 0 => {
            let on_item = action.key.0 >= item_base_key
                && ((action.key.0 - item_base_key) as usize) < option_count;
            if action.key == trigger_key || (state.open && on_item) {
                let len = option_count as isize;
                let step = isize::from(delta).rem_euclid(len);
                let next = ((state.selected as isize + step) % len) as usize;
                if next != state.selected {
                    state.selected = next;
                    return (Change::View, Some(next));
                }
            }
        }
        _ => {}
    }
    (Change::Unchanged, None)
}

/// Multi-detent spring-driven bottom sheet (`no_std`, fixed-point) supporting `Modal`,
/// `LightDismiss`, and `Modeless` overlay policies as well as touch drag and keyboard/rotary control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BottomSheet<const DETENTS: usize> {
    pub open: bool,
    pub policy: OverlayPolicy,
    pub spring: SpringDetents<DETENTS>,
    drag_start_h: i32,
    drag_offset_y: i32,
    last_delta_y: i32,
    last_step_dy: i32,
    dragging: bool,
}

impl<const DETENTS: usize> BottomSheet<DETENTS> {
    /// Create a closed bottom sheet whose detent heights are measured in pixels (`detents[0]` = closed `0`).
    #[inline]
    pub const fn new(detents: [i32; DETENTS], policy: OverlayPolicy) -> Self {
        Self {
            open: false,
            policy,
            spring: SpringDetents::new(detents, 0),
            drag_start_h: 0,
            drag_offset_y: 0,
            last_delta_y: 0,
            last_step_dy: 0,
            dragging: false,
        }
    }

    #[inline]
    pub fn current_height(&self) -> u16 {
        let h = if self.dragging {
            self.drag_start_h.saturating_sub(self.drag_offset_y)
        } else {
            self.spring.value()
        };
        let hi = self
            .spring
            .detents()
            .iter()
            .copied()
            .max()
            .unwrap_or(0)
            .max(0);
        h.clamp(0, hi) as u16
    }

    #[inline]
    pub const fn is_visible(&self) -> bool {
        self.open || self.spring.is_settling() || self.spring.value() > 0
    }

    pub fn open_detent(&mut self, detent_idx: usize, now: InstantMs) {
        if DETENTS == 0 {
            return;
        }
        let target = detent_idx.min(DETENTS - 1);
        self.open = target > 0;
        self.dragging = false;
        self.last_step_dy = 0;
        self.spring.snap_to(target, now);
    }

    pub fn close(&mut self, now: InstantMs) {
        self.open = false;
        self.dragging = false;
        self.last_step_dy = 0;
        self.spring.snap_to(0, now);
    }

    /// Drag the sheet vertically from its top handle (`ev.delta` is cumulative relative to gesture start)
    /// and release onto the nearest detent with velocity.
    pub fn handle_pointer(&mut self, ev: PointerEvent, now: InstantMs) -> Change {
        match ev.phase {
            PointerPhase::Down => {
                self.dragging = true;
                self.drag_start_h = i32::from(self.current_height());
                self.drag_offset_y = ev.delta.y;
                self.last_delta_y = ev.delta.y;
                self.last_step_dy = 0;
                if ev.delta.y != 0 {
                    let h = i32::from(self.current_height());
                    self.spring.set_drag(h);
                    Change::View
                } else {
                    Change::Unchanged
                }
            }
            PointerPhase::Move => {
                if !self.dragging {
                    self.dragging = true;
                    self.drag_start_h = i32::from(self.current_height());
                    self.last_delta_y = 0;
                    self.last_step_dy = 0;
                }
                let dy = ev.delta.y.saturating_sub(self.last_delta_y);
                if dy != 0 {
                    self.last_step_dy = dy;
                }
                self.last_delta_y = ev.delta.y;
                self.drag_offset_y = ev.delta.y;
                let h = i32::from(self.current_height());
                self.spring.set_drag(h);
                Change::View
            }
            PointerPhase::Up => {
                self.dragging = false;
                let final_dy = ev.delta.y.saturating_sub(self.last_delta_y);
                let fling_dy = if final_dy.abs() >= 4 {
                    final_dy
                } else if ev.delta.y.abs() >= 18 && self.last_step_dy.abs() >= 4 {
                    self.last_step_dy
                } else {
                    0
                };
                self.drag_offset_y = ev.delta.y;
                let h = self.drag_start_h.saturating_sub(self.drag_offset_y);
                self.spring.set_drag(h);
                // Dragging upward (`fling_dy < 0`) increases height (`vel > 0`).
                let vel = (-fling_dy).saturating_mul(60);
                let idx = self.spring.release(vel, now);
                self.spring.snap_to(idx, now);
                self.open = idx > 0;
                self.last_step_dy = 0;
                Change::View
            }
            PointerPhase::Cancel => {
                self.dragging = false;
                self.drag_offset_y = 0;
                self.last_delta_y = 0;
                self.last_step_dy = 0;
                let idx = self.spring.active_detent();
                self.spring.snap_to(idx, now);
                Change::View
            }
        }
    }

    /// Handle scrim/Back dismissal, handle click cycling, and rotary `Adjust` stepping between detents.
    pub fn handle_action(
        &mut self,
        sheet_key: Key,
        handle_key: Key,
        action: UiAction,
        now: InstantMs,
    ) -> Change {
        if DETENTS <= 1 {
            return Change::Unchanged;
        }
        match action.kind {
            ActionKind::Dismiss if action.key == sheet_key || self.open => {
                self.close(now);
                Change::View
            }
            ActionKind::Activate if action.key == handle_key && self.open => {
                let cur = self.spring.active_detent().max(1);
                let next = if cur + 1 < DETENTS { cur + 1 } else { 1 };
                self.open_detent(next, now);
                Change::View
            }
            ActionKind::Adjust(delta) if delta != 0 && self.open && action.key == handle_key => {
                let cur = self.spring.active_detent() as isize;
                let next = (cur + if delta > 0 { 1 } else { -1 }).clamp(0, DETENTS as isize - 1);
                self.open_detent(next as usize, now);
                Change::View
            }
            _ => Change::Unchanged,
        }
    }

    /// Mount the sheet inside an overlay whose width adapts to narrow (`240px`) and wide (`800px`) screens.
    #[allow(clippy::too_many_arguments)]
    pub fn view<F>(
        &self,
        ui: &mut Children<'_, '_>,
        keys: [Key; 3], // [overlay_key, panel_key, handle_key]
        viewport_width: u16,
        theme: impl core::borrow::Borrow<Theme>,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
    {
        let theme = theme.borrow();
        if !ui.optional(self.is_visible()) {
            return Ok(());
        }
        let raw_h = self.current_height();
        let micro = theme.density.control_height <= 18;
        let min_h = u16::from(theme.density.card_pad)
            .saturating_mul(2)
            .saturating_add(if micro { 8 } else { 12 })
            .max(if micro { 16 } else { 24 });
        let h = u32::from(raw_h.max(min_h));
        let slide_down = (i32::from(min_h) - i32::from(raw_h)).max(0) as i16;
        let panel_w = if viewport_width >= 480 {
            Length::Px(u32::from(viewport_width.saturating_sub(64).min(520)))
        } else {
            Length::Fill(1)
        };
        let active_policy = if self.open {
            self.policy
        } else {
            OverlayPolicy::Modeless
        };
        let ref_h = i32::from(
            self.spring
                .detents()
                .get(1)
                .copied()
                .filter(|&d| d > 0)
                .unwrap_or_else(|| {
                    self.spring
                        .detents()
                        .iter()
                        .copied()
                        .max()
                        .unwrap_or(1)
                        .max(1)
                }),
        );
        let scrim_alpha = if matches!(self.policy, OverlayPolicy::Modeless) {
            0
        } else {
            scaled_scrim_alpha(
                theme.interaction.modal_scrim_alpha,
                i32::from(raw_h).min(ref_h),
                ref_h,
            )
        };
        let backdrop = NodeProps {
            width: Length::Fill(1),
            height: Length::Fill(1),
            enabled: self.open,
            stack_align: StackAlign::BottomCenter,
            overlay_color: theme.overlay,
            overlay_alpha: scrim_alpha,
            ..NodeProps::new()
        };
        ui.overlay(keys[0], active_policy, backdrop, |ov| {
            ov.column(
                keys[1],
                NodeProps {
                    width: panel_w,
                    height: Length::Px(h),
                    padding: EdgeInsets::all(theme.density.card_pad),
                    gap: theme.spacing,
                    bg: Some(theme.colors.surface_floating),
                    border_color: Some(theme.colors.border_strong),
                    border_width: theme.shape.border_width.max(1),
                    radius: theme.shape.radius_lg,
                    align_cross: Align::Center,
                    ..NodeProps::new()
                },
                |panel| {
                    panel.button(
                        keys[2],
                        NodeProps {
                            width: Length::Px(44),
                            height: Length::Px(if theme.is_monochrome() && h <= 54 {
                                6
                            } else {
                                12
                            }),
                            bg: Some(theme.border),
                            focus_color: theme.focus,
                            focus_ring: theme.interaction.focus,
                            radius: if theme.is_monochrome() { 2 } else { 6 },
                            pointer_capture: PointerCaptureMode::LockY,
                            focusable: true,
                            clickable: true,
                            editable: true,
                            ..NodeProps::new()
                        },
                    )?;
                    f(panel)
                },
            )?;
            let eff = floating_surface(
                theme,
                Some(CornerRadii::new(
                    theme.shape.radius_lg,
                    theme.shape.radius_lg,
                    0,
                    0,
                )),
            );
            if eff.shadow.is_some() {
                ov.decorate(keys[1], eff)?;
            }
            if slide_down > 0 {
                ov.set_offset(keys[1], 0, slide_down)?;
            }
            Ok(())
        })
    }
}

impl<const DETENTS: usize> Animation for BottomSheet<DETENTS> {
    fn advance(&mut self, now: InstantMs) -> bool {
        let changed = self.spring.advance(now);
        if !self.spring.is_settling() && self.spring.active_detent() == 0 {
            self.open = false;
        }
        changed
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.spring.next_wakeup(now)
    }

    fn cancel(&mut self, now: InstantMs) {
        self.spring.cancel(now);
        self.dragging = false;
        self.last_step_dy = 0;
        if self.spring.active_detent() == 0 {
            self.open = false;
        }
    }
}

/// Responsive navigation drawer / side rail adapting between narrow modal edge drawer
/// (`viewport_width < breakpoint_w`) and persistent inline panel (`viewport_width >= breakpoint_w`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NavigationDrawer {
    pub open: bool,
    pub selected: usize,
    pub breakpoint_w: u16,
    pub drawer_w: u16,
    pub slide: SpringDetents<2>,
}

impl NavigationDrawer {
    #[inline]
    pub const fn new(drawer_w: u16, breakpoint_w: u16) -> Self {
        let w = if drawer_w < 72 { 72 } else { drawer_w };
        Self {
            open: false,
            selected: 0,
            breakpoint_w,
            drawer_w: w,
            slide: SpringDetents::new([0, w as i32], 0),
        }
    }

    #[inline]
    pub const fn is_wide(&self, viewport_width: u16) -> bool {
        viewport_width >= self.breakpoint_w
    }

    #[inline]
    pub const fn is_visible(&self) -> bool {
        self.open || self.slide.is_settling() || self.slide.value() > 0
    }

    pub fn set_open(&mut self, open: bool, now: InstantMs) {
        self.open = open;
        self.slide.snap_to(usize::from(open), now);
    }

    /// Map item activation, light-dismiss/back close, and rotary selection changes.
    pub fn handle_action(
        &mut self,
        overlay_key: Key,
        items: &[(Key, TextRef, IconKind)],
        action: UiAction,
        now: InstantMs,
    ) -> Change {
        if items.is_empty() {
            return Change::Unchanged;
        }
        if action.key == overlay_key && action.kind == ActionKind::Dismiss {
            self.set_open(false, now);
            return Change::View;
        }
        match action.kind {
            ActionKind::Dismiss if self.open => {
                self.set_open(false, now);
                return Change::View;
            }
            ActionKind::Activate => {
                if let Some(pos) = items.iter().position(|&(k, _, _)| k == action.key) {
                    self.selected = pos;
                    self.set_open(false, now);
                    return Change::View;
                }
            }
            ActionKind::Adjust(delta) if delta != 0 => {
                if items.iter().any(|&(k, _, _)| k == action.key) {
                    let len = items.len() as isize;
                    let step = isize::from(delta).rem_euclid(len);
                    let next = ((self.selected as isize + step) % len) as usize;
                    if next != self.selected {
                        self.selected = next;
                        return Change::View;
                    }
                }
            }
            _ => {}
        }
        Change::Unchanged
    }

    fn build_items(
        &self,
        list: &mut Children<'_, '_>,
        items: &[(Key, TextRef, IconKind)],
        theme: &Theme,
    ) -> Result<(), BuildError> {
        let min_h = if theme.is_monochrome() { 15 } else { 32 };
        let item_h = u32::from(theme.density.control_height.max(min_h));
        let py = if theme.is_monochrome() { 1 } else { 4 };
        for (i, &(key, label, icon)) in items.iter().enumerate() {
            let is_sel = i == self.selected;
            list.button(
                key,
                NodeProps {
                    width: Length::Fill(1),
                    height: Length::Px(item_h),
                    padding: EdgeInsets::symmetric(theme.density.pad_x, py),
                    bg: Some(if is_sel { theme.accent } else { theme.surface }),
                    fg: if is_sel { theme.on_accent } else { theme.text },
                    focus_color: theme.focus,
                    focus_ring: theme.interaction.focus,
                    radius: theme.shape.radius_md,
                    font: theme.font,
                    text: label,
                    icon,
                    text_align: TextAlign::Start,
                    checked: is_sel,
                    focusable: true,
                    clickable: true,
                    ..NodeProps::new()
                },
            )?;
        }
        Ok(())
    }

    /// Render a responsive layout: side-by-side persistent drawer on wide viewports, or
    /// sliding `LightDismiss` modal drawer over full-width content on narrow viewports.
    #[allow(clippy::too_many_arguments)]
    pub fn view<F>(
        &self,
        ui: &mut Children<'_, '_>,
        keys: [Key; 4], // [row_or_stack_key, overlay_key, panel_key, content_key]
        items: &[(Key, TextRef, IconKind)],
        viewport_width: u16,
        theme: impl core::borrow::Borrow<Theme>,
        content: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
    {
        let theme = theme.borrow();
        let panel_w = u32::from(self.drawer_w.min(viewport_width.saturating_sub(32).max(72)));
        if self.is_wide(viewport_width) {
            ui.row(
                keys[0],
                NodeProps {
                    width: Length::Fill(1),
                    height: Length::Fill(1),
                    align_cross: Align::Stretch,
                    ..NodeProps::new()
                },
                |row| {
                    row.column(
                        keys[2],
                        NodeProps {
                            width: Length::Px(panel_w),
                            height: Length::Fill(1),
                            padding: EdgeInsets::all(theme.density.card_pad),
                            gap: theme.spacing,
                            bg: Some(theme.surface),
                            border_color: Some(theme.border),
                            border_width: theme.shape.border_width.max(1),
                            align_cross: Align::Stretch,
                            ..NodeProps::new()
                        },
                        |drawer| self.build_items(drawer, items, theme),
                    )?;
                    row.column(
                        keys[3],
                        NodeProps {
                            width: Length::Fill(1),
                            height: Length::Fill(1),
                            align_cross: Align::Stretch,
                            ..NodeProps::new()
                        },
                        content,
                    )
                },
            )
        } else {
            ui.stack(
                keys[0],
                NodeProps {
                    width: Length::Fill(1),
                    height: Length::Fill(1),
                    ..NodeProps::new()
                },
                |stack| {
                    stack.column(
                        keys[3],
                        NodeProps {
                            width: Length::Fill(1),
                            height: Length::Fill(1),
                            align_cross: Align::Stretch,
                            ..NodeProps::new()
                        },
                        content,
                    )?;
                    let show_drawer = self.is_visible();
                    if stack.optional(show_drawer) {
                        let drawer_max = i32::from(self.drawer_w.max(1));
                        let slide_val = self.slide.value().clamp(0, drawer_max);
                        let open_px =
                            (slide_val * panel_w as i32 / drawer_max).clamp(0, panel_w as i32);
                        let dx = (open_px - panel_w as i32) as i16;
                        let policy = if self.open {
                            OverlayPolicy::LightDismiss
                        } else {
                            OverlayPolicy::Modeless
                        };
                        let overlay_alpha = scaled_scrim_alpha(
                            theme.interaction.modal_scrim_alpha,
                            slide_val,
                            drawer_max,
                        );
                        stack.overlay(
                            keys[1],
                            policy,
                            NodeProps {
                                width: Length::Fill(1),
                                height: Length::Fill(1),
                                enabled: self.open,
                                stack_align: StackAlign::CenterStart,
                                overlay_color: theme.overlay,
                                overlay_alpha,
                                ..NodeProps::new()
                            },
                            |ov| {
                                ov.column(
                                    keys[2],
                                    NodeProps {
                                        width: Length::Px(panel_w),
                                        height: Length::Fill(1),
                                        padding: EdgeInsets::all(theme.density.card_pad),
                                        gap: theme.spacing,
                                        bg: Some(theme.colors.surface_floating),
                                        border_color: Some(theme.colors.border_strong),
                                        border_width: theme.shape.border_width.max(1),
                                        align_cross: Align::Stretch,
                                        ..NodeProps::new()
                                    },
                                    |drawer| self.build_items(drawer, items, theme),
                                )?;
                                if dx != 0 {
                                    ov.set_offset(keys[2], dx, 0)?;
                                }
                                let eff = floating_surface(theme, None);
                                if eff.shadow.is_some() {
                                    ov.decorate(keys[2], eff)?;
                                }
                                Ok(())
                            },
                        )?;
                    }
                    Ok(())
                },
            )
        }
    }
}

impl Animation for NavigationDrawer {
    fn advance(&mut self, now: InstantMs) -> bool {
        self.slide.advance(now)
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.slide.next_wakeup(now)
    }

    fn cancel(&mut self, now: InstantMs) {
        self.slide.cancel(now);
    }
}
