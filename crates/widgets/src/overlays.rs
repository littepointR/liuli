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
    let eff_vw = if viewport_width > 0 {
        viewport_width
    } else {
        ui.viewport_size().width.min(u32::from(u16::MAX)) as u16
    };
    let current = options
        .get(state.selected)
        .copied()
        .or_else(|| options.first().copied())
        .unwrap_or(TextRef::Static(""));
    ui.button(
        keys[0],
        NodeProps {
            text: current,
            icon: if eff_vw < 136 {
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
        let max_w = eff_vw
            .saturating_sub(8)
            .max(48.min(eff_vw))
            .min(eff_vw.max(280));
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
                let font_line_h = match theme.font {
                    FontId::Display28 => 30u16,
                    FontId::Title20 => 22u16,
                    FontId::Body16 => 18u16,
                    _ => 12u16,
                };
                let item_h = u32::from(if micro && font_line_h <= 14 {
                    12
                } else {
                    theme
                        .density
                        .control_height
                        .saturating_sub(2)
                        .max(font_line_h.saturating_add(4))
                        .max(22)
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
                                    accent: theme.accent,
                                    overlay_color: theme.overlay,
                                    focus_color: theme.focus,
                                    focus_ring: theme.interaction.focus,
                                    radius: theme.shape.radius_sm,
                                    font: theme.font,
                                    parts: theme.parts.resolve(crate::WidgetClass::BUTTON),
                                    text: label,
                                    icon: if is_sel && eff_vw >= 160 {
                                        IconKind::Check
                                    } else {
                                        IconKind::None
                                    },
                                    text_align: TextAlign::Start,
                                    checked: is_sel,
                                    ..NodeProps::new().input(InputSpec::TRIGGER)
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
    last_move_ms: InstantMs,
    vel_px_s: i32,
    dragging: bool,
    grabbed: bool,
    moved: bool,
    reduced: bool,
}

impl<const DETENTS: usize> BottomSheet<DETENTS> {
    const RELEASE_WINDOW_MS: u64 = 100;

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
            last_move_ms: InstantMs(0),
            vel_px_s: 0,
            dragging: false,
            grabbed: false,
            moved: false,
            reduced: false,
        }
    }

    /// Synchronize detent spring stiffness and reduced-motion instant settle with `motion`.
    pub fn apply_motion(&mut self, motion: crate::Motion, now: InstantMs) {
        self.reduced = motion.reduced || motion.state_ms == 0;
        self.spring.set_config(motion.spring_config());
        if self.reduced && self.spring.is_settling() {
            self.spring.cancel(now);
        }
    }

    #[inline]
    fn max_detent(&self) -> i32 {
        self.spring
            .detents()
            .iter()
            .copied()
            .max()
            .unwrap_or(0)
            .max(0)
    }

    #[inline]
    fn damped_height(raw_h: i32, max_h: i32) -> i32 {
        if raw_h <= 0 {
            0
        } else if raw_h <= max_h {
            raw_h
        } else {
            let over = raw_h - max_h;
            let cap = (max_h / 5).max(12);
            max_h.saturating_add((over / 4).min(cap))
        }
    }

    fn settle_detent(&mut self, idx: usize, now: InstantMs) {
        if DETENTS == 0 {
            return;
        }
        let clamped = idx.min(DETENTS - 1);
        self.spring.snap_to(clamped, now);
        if self.reduced {
            self.spring.set_drag(self.spring.detents()[clamped]);
        }
    }

    #[inline]
    pub fn current_height(&self) -> u16 {
        let max_h = self.max_detent();
        let h = if self.dragging {
            Self::damped_height(self.drag_start_h.saturating_sub(self.drag_offset_y), max_h)
        } else {
            let cap = max_h.saturating_add((max_h / 5).max(12));
            self.spring.value().clamp(0, cap)
        };
        h.max(0) as u16
    }

    #[inline]
    pub const fn is_visible(&self) -> bool {
        self.open
            || self.dragging
            || self.grabbed
            || self.spring.is_settling()
            || self.spring.value() > 0
    }

    pub fn open_detent(&mut self, detent_idx: usize, now: InstantMs) {
        if DETENTS == 0 {
            return;
        }
        let target = detent_idx.min(DETENTS - 1);
        self.open = target > 0;
        self.dragging = false;
        self.grabbed = false;
        self.vel_px_s = 0;
        self.settle_detent(target, now);
    }

    pub fn close(&mut self, now: InstantMs) {
        self.open = false;
        self.dragging = false;
        self.grabbed = false;
        self.vel_px_s = 0;
        self.settle_detent(0, now);
    }

    /// Drag the sheet vertically from its handle or body (`ev.delta` is cumulative relative to gesture start)
    /// and release onto the nearest detent with velocity.
    pub fn handle_pointer(&mut self, ev: PointerEvent, now: InstantMs) -> Change {
        let max_h = self.max_detent();
        match ev.phase {
            PointerPhase::Down => {
                let _ = self.spring.grab_at(now);
                self.grabbed = false;
                self.moved = ev.delta.y.abs() >= 4;
                let start_h = self.spring.value().max(0);
                self.dragging = true;
                self.drag_start_h = start_h;
                self.drag_offset_y = ev.delta.y;
                self.last_delta_y = ev.delta.y;
                self.last_move_ms = now;
                self.vel_px_s = 0;
                let h = Self::damped_height(start_h.saturating_sub(ev.delta.y), max_h);
                self.spring.set_drag(h);
                Change::View
            }
            PointerPhase::Move => {
                if !self.dragging {
                    let _ = self.spring.grab_at(now);
                    self.dragging = true;
                    self.grabbed = false;
                    self.moved = false;
                    self.drag_start_h = self.spring.value().max(0);
                    self.last_delta_y = 0;
                    self.last_move_ms = now;
                    self.vel_px_s = 0;
                }
                if ev.delta.y.abs() >= 4 {
                    self.moved = true;
                }
                let dy = ev.delta.y.saturating_sub(self.last_delta_y);
                if dy != 0 {
                    let dt = now.saturating_sub(self.last_move_ms).clamp(4, 120) as i32;
                    let inst_vel = ((-dy) * 1000) / dt;
                    self.vel_px_s = if self.vel_px_s == 0
                        || now.saturating_sub(self.last_move_ms) > Self::RELEASE_WINDOW_MS
                    {
                        inst_vel
                    } else {
                        (self.vel_px_s + inst_vel * 2) / 3
                    };
                    self.last_move_ms = now;
                } else if now.saturating_sub(self.last_move_ms) > Self::RELEASE_WINDOW_MS {
                    self.vel_px_s = 0;
                }
                self.last_delta_y = ev.delta.y;
                self.drag_offset_y = ev.delta.y;
                let h = i32::from(self.current_height());
                self.spring.set_drag(h);
                Change::View
            }
            PointerPhase::Up => {
                let was_dragging = self.dragging;
                let was_moved = self.moved || ev.delta.y.abs() >= 4;
                self.dragging = false;
                self.grabbed = false;
                self.moved = false;
                if !was_dragging && ev.delta.y == 0 && !self.is_visible() {
                    return Change::Unchanged;
                }
                if !was_moved {
                    let idx = self.spring.active_detent();
                    self.spring.release_to(idx, 0, now);
                    if self.reduced {
                        self.spring.set_drag(self.spring.detents()[idx]);
                    }
                    self.open = idx > 0;
                    self.vel_px_s = 0;
                    return Change::View;
                }
                let final_dy = ev.delta.y.saturating_sub(self.last_delta_y);
                let vel = if final_dy != 0 {
                    let dt = now.saturating_sub(self.last_move_ms).clamp(8, 120) as i32;
                    ((-final_dy) * 1000) / dt
                } else if now.saturating_sub(self.last_move_ms) <= Self::RELEASE_WINDOW_MS {
                    self.vel_px_s
                } else {
                    0
                };
                self.drag_offset_y = ev.delta.y;
                let h = Self::damped_height(
                    self.drag_start_h.saturating_sub(self.drag_offset_y),
                    max_h,
                );
                self.spring.set_drag(h);
                let fling_vel = if vel.abs() >= 180 { vel } else { 0 };
                let idx = self.spring.release(fling_vel, now);
                if self.reduced {
                    self.spring.set_drag(self.spring.detents()[idx]);
                }
                self.open = idx > 0;
                self.vel_px_s = 0;
                Change::View
            }
            PointerPhase::Cancel => {
                self.dragging = false;
                self.grabbed = false;
                self.drag_offset_y = 0;
                self.last_delta_y = 0;
                self.vel_px_s = 0;
                let idx = if self.open {
                    self.spring.active_detent().max(usize::from(DETENTS > 1))
                } else {
                    0
                };
                self.settle_detent(idx, now);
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
            ActionKind::Activate if action.key == handle_key && self.is_visible() => {
                let cur = if self.open {
                    self.spring.active_detent().max(1)
                } else {
                    0
                };
                let next = if cur + 1 < DETENTS { cur + 1 } else { 1 };
                self.open_detent(next, now);
                Change::View
            }
            ActionKind::Adjust(delta)
                if delta != 0 && self.is_visible() && action.key == handle_key =>
            {
                let cur = if self.open {
                    self.spring.active_detent() as isize
                } else {
                    0
                };
                let next = (cur + if delta > 0 { 1 } else { -1 }).clamp(0, DETENTS as isize - 1);
                self.open_detent(next as usize, now);
                Change::View
            }
            _ => Change::Unchanged,
        }
    }

    /// Convenience handle-action wrapper using `[base, base.sub(1), base.sub(2)]` keys.
    pub fn handle_action_with_base(
        &mut self,
        base: Key,
        action: UiAction,
        now: InstantMs,
    ) -> Change {
        self.handle_action(base, base.sub(2), action, now)
    }

    /// Single-base-key convenience wrapper around [`BottomSheet::view`] (`base`, `base.sub(1)`, `base.sub(2)`).
    #[allow(clippy::too_many_arguments)]
    pub fn view_with_base<F>(
        &self,
        ui: &mut Children<'_, '_>,
        base: Key,
        viewport_width: u16,
        theme: impl core::borrow::Borrow<Theme>,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
    {
        self.view(
            ui,
            [base, base.sub(1), base.sub(2)],
            viewport_width,
            theme,
            f,
        )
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
        let visible = self.is_visible();
        if !ui.optional(visible) {
            return Ok(());
        }
        let vp = ui.viewport_size();
        let eff_vw = if viewport_width > 0 {
            viewport_width
        } else {
            vp.width.min(u32::from(u16::MAX)) as u16
        };
        let vp_h_cap = if vp.height > 12 {
            vp.height.saturating_sub(6).min(u32::from(u16::MAX)) as u16
        } else {
            u16::MAX
        };
        let raw_h = self.current_height().min(vp_h_cap);
        let micro = theme.density.control_height <= 18 || eff_vw <= 156;
        let pad_floor = u16::from(theme.density.card_pad)
            .saturating_mul(2)
            .saturating_add(if micro { 12 } else { 24 })
            .min(vp_h_cap);
        let ref_h = self
            .spring
            .detents()
            .get(1)
            .copied()
            .filter(|&d| d > 0)
            .unwrap_or_else(|| self.max_detent().max(1))
            .min(i32::from(vp_h_cap));
        // Keep a comfortable minimum card height so inner labels/buttons are never crushed while sliding off-screen.
        let min_h = ((ref_h * 3) / 5)
            .clamp(i32::from(pad_floor), ref_h.max(i32::from(pad_floor)))
            .min(i32::from(vp_h_cap)) as u16;
        let h = u32::from(raw_h.max(min_h));
        let shadow_clearance = if !self.open && raw_h < min_h && min_h > 0 {
            (((i32::from(min_h) - i32::from(raw_h)) * 12) / i32::from(min_h.max(1))) as i16
        } else {
            0
        };
        let slide_down =
            ((i32::from(min_h) - i32::from(raw_h)).max(0) as i16).saturating_add(shadow_clearance);
        let panel_px_est = if eff_vw >= 480 {
            eff_vw.saturating_sub(64).min(520)
        } else {
            eff_vw
        };
        let panel_w = if eff_vw >= 480 {
            Length::Px(u32::from(panel_px_est))
        } else {
            Length::Fill(1)
        };
        let handle_w = u32::from((panel_px_est / 3).clamp(18, 44));
        let active_policy = if self.open {
            self.policy
        } else {
            OverlayPolicy::Modeless
        };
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
            enabled: visible,
            stack_align: StackAlign::BottomCenter,
            overlay_color: theme.overlay,
            overlay_alpha: scrim_alpha,
            ..NodeProps::new()
        };
        ui.overlay(keys[0], active_policy, backdrop, |ov| {
            #[cfg(feature = "surfaces")]
            let sheet_parts =
                WidgetPartStyle::new().with_corner_radii(CornerRadii::top(theme.shape.radius_lg));
            #[cfg(not(feature = "surfaces"))]
            let sheet_parts = WidgetPartStyle::new();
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
                    parts: sheet_parts,
                    align_cross: Align::Center,
                    ..NodeProps::new().input(InputSpec::PAN_Y)
                },
                |panel| {
                    panel.button(
                        keys[2],
                        NodeProps {
                            width: Length::Px(handle_w),
                            height: Length::Px(if theme.is_monochrome() && h <= 54 {
                                6
                            } else {
                                12
                            }),
                            bg: Some(theme.border),
                            focus_color: theme.focus,
                            focus_ring: theme.interaction.focus,
                            radius: if theme.is_monochrome() { 2 } else { 6 },
                            ..NodeProps::new().input(InputSpec::HANDLE_Y)
                        },
                    )?;
                    panel.set_hit_slop(keys[2], if micro { 8 } else { 12 })?;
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
    fn grab(&mut self, now: InstantMs) -> bool {
        if !self.is_visible() {
            return false;
        }
        let changed = self.spring.grab_at(now);
        self.grabbed = true;
        changed
    }

    fn release_grab(&mut self, now: InstantMs) -> bool {
        if !self.grabbed {
            return false;
        }
        self.grabbed = false;
        if self.dragging || self.spring.is_settling() {
            return false;
        }
        let idx = if self.open {
            self.spring.active_detent().max(usize::from(DETENTS > 1))
        } else {
            0
        };
        let prev = self.spring.value();
        self.settle_detent(idx, now);
        self.spring.is_settling() || self.spring.value() != prev
    }

    fn advance(&mut self, now: InstantMs) -> bool {
        let changed = self.spring.advance(now);
        if !self.dragging
            && !self.grabbed
            && !self.spring.is_settling()
            && self.spring.active_detent() == 0
        {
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
        self.grabbed = false;
        self.vel_px_s = 0;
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
    active_panel_w: u16,
    pub slide: SpringDetents<2>,
    drag_start_permille: i32,
    drag_offset_x: i32,
    last_delta_x: i32,
    last_move_ms: InstantMs,
    vel_px_s: i32,
    dragging: bool,
    grabbed: bool,
    moved: bool,
    reduced: bool,
}

impl NavigationDrawer {
    const RELEASE_WINDOW_MS: u64 = 100;

    #[inline]
    pub const fn new(drawer_w: u16, breakpoint_w: u16) -> Self {
        let w = if drawer_w < 48 { 48 } else { drawer_w };
        Self {
            open: false,
            selected: 0,
            breakpoint_w,
            drawer_w: w,
            active_panel_w: w,
            slide: SpringDetents::new([0, 1000], 0)
                .with_config(SpringConfig::DEFAULT.for_permille()),
            drag_start_permille: 0,
            drag_offset_x: 0,
            last_delta_x: 0,
            last_move_ms: InstantMs(0),
            vel_px_s: 0,
            dragging: false,
            grabbed: false,
            moved: false,
            reduced: false,
        }
    }

    /// Update the nominal modal/inline drawer width without resetting open/selection state.
    #[inline]
    pub fn set_drawer_width(&mut self, drawer_w: u16) {
        let w = drawer_w.max(48);
        self.drawer_w = w;
        self.active_panel_w = w;
    }

    /// Compute the clamped modal panel width leaving a tappable scrim margin on narrow screens.
    #[inline]
    pub fn effective_panel_width(&self, viewport_width: u16) -> u16 {
        if viewport_width == 0 {
            return self.drawer_w;
        }
        let scrim_margin = (viewport_width / 5).clamp(16, 48);
        let min_panel = 48.min(viewport_width);
        let max_modal_w = viewport_width.saturating_sub(scrim_margin).max(min_panel);
        self.drawer_w.min(max_modal_w)
    }

    /// Synchronize slide spring stiffness and reduced-motion instant settle with `motion`.
    pub fn apply_motion(&mut self, motion: crate::Motion, now: InstantMs) {
        self.reduced = motion.reduced || motion.state_ms == 0;
        self.slide.set_config(motion.spring_config().for_permille());
        if self.reduced && self.slide.is_settling() {
            self.slide.cancel(now);
        }
    }

    #[inline]
    pub const fn is_wide(&self, viewport_width: u16) -> bool {
        viewport_width >= self.breakpoint_w
    }

    /// Current drawer open progress in permille (`0..=1000`).
    #[inline]
    pub fn current_open_permille(&self) -> i32 {
        if self.dragging {
            let ref_w = i32::from(self.active_panel_w.max(1));
            let delta_p = (self.drag_offset_x * 1000) / ref_w;
            (self.drag_start_permille + delta_p).clamp(0, 1000)
        } else {
            self.slide.value().clamp(0, 1000)
        }
    }

    #[inline]
    pub fn current_open_px(&self) -> i32 {
        let w = i32::from(self.active_panel_w.max(1));
        ((self.current_open_permille() * w + 500) / 1000).clamp(0, w)
    }

    #[inline]
    pub const fn is_visible(&self) -> bool {
        self.open
            || self.dragging
            || self.grabbed
            || self.slide.is_settling()
            || self.slide.value() > 0
    }

    pub fn set_open(&mut self, open: bool, now: InstantMs) {
        self.open = open;
        self.dragging = false;
        self.grabbed = false;
        self.vel_px_s = 0;
        let idx = usize::from(open);
        self.slide.snap_to(idx, now);
        if self.reduced {
            self.slide.set_drag(self.slide.detents()[idx]);
        }
    }

    #[inline]
    fn sync_drag_panel_width(&mut self, size: Size) -> i32 {
        if size.width > 0 && !self.dragging {
            let w = size.width.min(u32::from(u16::MAX)) as u16;
            self.active_panel_w = if !self.open && self.slide.value() <= 0 {
                self.effective_panel_width(w)
            } else if w <= self.drawer_w {
                w
            } else {
                self.effective_panel_width(w)
            };
        }
        i32::from(self.active_panel_w.max(1))
    }

    /// Drag the drawer horizontally (either pulling open from a left-edge pan sensor or dragging the
    /// open/closing panel leftward) and release onto `[0, 1000]` permille with 1:1 finger tracking.
    pub fn handle_pointer(&mut self, ev: PointerEvent, now: InstantMs) -> Change {
        let ref_w = self.sync_drag_panel_width(ev.size);
        match ev.phase {
            PointerPhase::Down => {
                let _ = self.slide.grab_at(now);
                self.grabbed = false;
                self.moved = ev.delta.x.abs() >= 4;
                let start_p = self.slide.value().clamp(0, 1000);
                self.dragging = true;
                self.drag_start_permille = start_p;
                self.drag_offset_x = ev.delta.x;
                self.last_delta_x = ev.delta.x;
                self.last_move_ms = now;
                self.vel_px_s = 0;
                let cur = self.current_open_permille();
                self.slide.set_drag(cur);
                if self.moved && cur > 0 && !self.open {
                    self.open = true;
                }
                Change::View
            }
            PointerPhase::Move => {
                if !self.dragging {
                    let _ = self.slide.grab_at(now);
                    self.dragging = true;
                    self.grabbed = false;
                    self.moved = false;
                    self.drag_start_permille = self.slide.value().clamp(0, 1000);
                    self.last_delta_x = 0;
                    self.last_move_ms = now;
                    self.vel_px_s = 0;
                }
                if ev.delta.x.abs() >= 4 {
                    self.moved = true;
                }
                let dx = ev.delta.x.saturating_sub(self.last_delta_x);
                if dx != 0 {
                    let dt = now.saturating_sub(self.last_move_ms).clamp(4, 120) as i32;
                    let inst_vel = (dx * 1000) / dt;
                    self.vel_px_s = if self.vel_px_s == 0
                        || now.saturating_sub(self.last_move_ms) > Self::RELEASE_WINDOW_MS
                    {
                        inst_vel
                    } else {
                        (self.vel_px_s + inst_vel * 2) / 3
                    };
                    self.last_move_ms = now;
                } else if now.saturating_sub(self.last_move_ms) > Self::RELEASE_WINDOW_MS {
                    self.vel_px_s = 0;
                }
                self.last_delta_x = ev.delta.x;
                self.drag_offset_x = ev.delta.x;
                let cur = self.current_open_permille();
                self.slide.set_drag(cur);
                if cur > 0 && !self.open {
                    self.open = true;
                }
                Change::View
            }
            PointerPhase::Up => {
                let was_dragging = self.dragging;
                let was_moved = self.moved || ev.delta.x.abs() >= 4;
                self.dragging = false;
                self.grabbed = false;
                self.moved = false;
                if !was_dragging && ev.delta.x == 0 && !self.is_visible() {
                    return Change::Unchanged;
                }
                if !was_moved {
                    let idx = self.slide.active_detent();
                    self.slide.release_to(idx, 0, now);
                    if self.reduced {
                        self.slide.set_drag(self.slide.detents()[idx]);
                    }
                    self.open = idx > 0;
                    self.vel_px_s = 0;
                    return Change::View;
                }
                let final_dx = ev.delta.x.saturating_sub(self.last_delta_x);
                let vel = if final_dx != 0 {
                    let dt = now.saturating_sub(self.last_move_ms).clamp(8, 120) as i32;
                    (final_dx * 1000) / dt
                } else if now.saturating_sub(self.last_move_ms) <= Self::RELEASE_WINDOW_MS {
                    self.vel_px_s
                } else {
                    0
                };
                self.drag_offset_x = ev.delta.x;
                let cur =
                    (self.drag_start_permille + (self.drag_offset_x * 1000) / ref_w).clamp(0, 1000);
                self.slide.set_drag(cur);
                let vel_permille = (vel * 1000) / ref_w;
                let fling_vel = if vel.abs() >= 180 || vel_permille.abs() >= 900 {
                    vel_permille
                } else {
                    0
                };
                let idx = self.slide.release(fling_vel, now);
                if self.reduced {
                    self.slide.set_drag(self.slide.detents()[idx]);
                }
                self.open = idx > 0;
                self.vel_px_s = 0;
                Change::View
            }
            PointerPhase::Cancel => {
                self.dragging = false;
                self.grabbed = false;
                self.drag_offset_x = 0;
                self.last_delta_x = 0;
                self.vel_px_s = 0;
                let idx = usize::from(self.open);
                self.slide.snap_to(idx, now);
                if self.reduced {
                    self.slide.set_drag(self.slide.detents()[idx]);
                }
                Change::View
            }
        }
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
        let font_line_h = match theme.font {
            FontId::Display28 => 30u16,
            FontId::Title20 => 22u16,
            FontId::Body16 => 18u16,
            _ => 12u16,
        };
        let py = if theme.is_monochrome() { 1 } else { 4 };
        let item_h = u32::from(
            theme
                .density
                .control_height
                .max(min_h)
                .max(font_line_h.saturating_add(py * 2)),
        );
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
                    ..NodeProps::new().input(InputSpec::TRIGGER)
                },
            )?;
        }
        Ok(())
    }

    /// Handle actions emitted from a [`NavigationDrawer::view_with_base`] tree rooted at `base`.
    pub fn handle_action_with_base(
        &mut self,
        base: Key,
        items: &[(Key, TextRef, IconKind)],
        action: UiAction,
        now: InstantMs,
    ) -> Change {
        self.handle_action(base.sub(1), items, action, now)
    }

    /// Single-base-key convenience wrapper around [`NavigationDrawer::view`].
    #[allow(clippy::too_many_arguments)]
    pub fn view_with_base<F>(
        &self,
        ui: &mut Children<'_, '_>,
        base: Key,
        items: &[(Key, TextRef, IconKind)],
        viewport_width: u16,
        theme: impl core::borrow::Borrow<Theme>,
        content: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
    {
        self.view(
            ui,
            [base, base.sub(1), base.sub(2), base.sub(3)],
            items,
            viewport_width,
            theme,
            content,
        )
    }

    /// Render a standalone modal navigation drawer overlay (`keys`: `[overlay_key, panel_key]`)
    /// with horizontal drag-to-close capture, fading scrim, and mid-slide grab recovery.
    pub fn modal_view<F>(
        &self,
        ui: &mut Children<'_, '_>,
        keys: [Key; 2],
        panel_w: u32,
        theme: impl core::borrow::Borrow<Theme>,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
    {
        let theme = theme.borrow();
        let show_drawer = self.is_visible();
        if !ui.optional(show_drawer) {
            return Ok(());
        }
        let vp_w = ui.viewport_size().width;
        let eff_panel_w = if vp_w > 0 {
            panel_w.min(
                vp_w.saturating_sub((vp_w / 6).clamp(12, 48))
                    .max(40.min(vp_w)),
            )
        } else {
            panel_w
        }
        .max(1);
        let slide_p = self.current_open_permille();
        let open_px = ((slide_p * eff_panel_w as i32 + 500) / 1000).clamp(0, eff_panel_w as i32);
        let eff = floating_surface(theme, None);
        let shadow_extra = if !self.open && slide_p < 120 && eff.shadow.is_some() {
            ((120 - slide_p) * 14) / 120
        } else {
            0
        };
        let dx = (open_px - eff_panel_w as i32 - shadow_extra)
            .clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        let policy = if self.open {
            OverlayPolicy::LightDismiss
        } else {
            OverlayPolicy::Modeless
        };
        let overlay_alpha = scaled_scrim_alpha(theme.interaction.modal_scrim_alpha, slide_p, 1000);
        ui.overlay(
            keys[0],
            policy,
            NodeProps {
                width: Length::Fill(1),
                height: Length::Fill(1),
                enabled: show_drawer,
                stack_align: StackAlign::CenterStart,
                overlay_color: theme.overlay,
                overlay_alpha,
                ..NodeProps::new()
            },
            |ov| {
                ov.column(
                    keys[1],
                    NodeProps {
                        width: Length::Px(eff_panel_w),
                        height: Length::Fill(1),
                        padding: EdgeInsets::all(theme.density.card_pad),
                        gap: theme.spacing,
                        bg: Some(theme.colors.surface_floating),
                        border_color: Some(theme.colors.border_strong),
                        border_width: theme.shape.border_width.max(1),
                        align_cross: Align::Stretch,
                        ..NodeProps::new().input(InputSpec::PAN_X)
                    },
                    f,
                )?;
                if dx != 0 {
                    ov.set_offset(keys[1], dx, 0)?;
                }
                if eff.shadow.is_some() {
                    ov.decorate(keys[1], eff)?;
                }
                Ok(())
            },
        )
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
        let eff_vw = if viewport_width > 0 {
            viewport_width
        } else {
            ui.viewport_size().width.min(u32::from(u16::MAX)) as u16
        };
        let panel_w = u32::from(self.effective_panel_width(eff_vw));
        if self.is_wide(eff_vw) {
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
                    self.modal_view(stack, [keys[1], keys[2]], panel_w, theme, |drawer| {
                        self.build_items(drawer, items, theme)
                    })
                },
            )?;
            if !self.open {
                let edge_w = (eff_vw / 20).clamp(8, 18) as u8;
                ui.set_edge_pan(keys[0], EdgeMask::LEFT, edge_w)?;
            }
            Ok(())
        }
    }
}

impl Animation for NavigationDrawer {
    fn grab(&mut self, now: InstantMs) -> bool {
        if !self.is_visible() {
            return false;
        }
        let changed = self.slide.grab_at(now);
        self.grabbed = true;
        changed
    }

    fn release_grab(&mut self, now: InstantMs) -> bool {
        if !self.grabbed {
            return false;
        }
        self.grabbed = false;
        if self.dragging || self.slide.is_settling() {
            return false;
        }
        let idx = usize::from(self.open);
        let prev = self.slide.value();
        self.slide.snap_to(idx, now);
        if self.reduced {
            self.slide.set_drag(self.slide.detents()[idx]);
        }
        self.slide.is_settling() || self.slide.value() != prev
    }

    fn advance(&mut self, now: InstantMs) -> bool {
        let changed = self.slide.advance(now);
        if !self.dragging
            && !self.grabbed
            && !self.slide.is_settling()
            && self.slide.active_detent() == 0
        {
            self.open = false;
        }
        changed
    }

    fn next_wakeup(&self, now: InstantMs) -> NextWakeup {
        self.slide.next_wakeup(now)
    }

    fn cancel(&mut self, now: InstantMs) {
        self.slide.cancel(now);
        self.dragging = false;
        self.grabbed = false;
        self.vel_px_s = 0;
        if self.slide.active_detent() == 0 {
            self.open = false;
        }
    }
}
