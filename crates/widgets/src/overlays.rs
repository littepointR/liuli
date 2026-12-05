//! Responsive overlays, anchored popovers/dropdowns, bottom sheets, and navigation drawers (`design-system` feature).

use liuli::prelude::*;

use crate::Theme;

#[inline]
fn floating_surface(theme: &Theme, _corner_radii: Option<CornerRadii>) -> SurfaceStyle {
    let resolved = theme.resolve_surface(crate::SurfaceSpec::FLOATING, NodeProps::new());
    let mut style = SurfaceStyle::FLAT;
    if let Some(shadow) = resolved.effect.shadow {
        style = style.with_shadow(shadow);
    }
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
        .gap(theme.spacing().min(6))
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
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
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
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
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
pub(crate) fn dropdown_inner<O: Copy + Into<TextRef>>(
    ui: &mut Children<'_, '_>,
    keys: [Key; 3],
    item_base_key: u32,
    options: &[O],
    state: crate::DropdownState,
    presence: Option<&crate::OverlayPresence>,
    theme: &Theme,
) -> Result<(), BuildError> {
    let vp = ui.viewport_size();
    let eff_vw = vp.width.min(u32::from(u16::MAX)) as u16;
    let eff_vh = vp.height.min(u32::from(u16::MAX)) as u16;
    let rtl = ui.is_rtl();
    let current = options
        .get(state.selected)
        .copied()
        .or_else(|| options.first().copied())
        .map_or(TextRef::Static(""), Into::into);
    ui.leaf(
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
            ..crate::inputs::dropdown_trigger(ui, theme)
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
                crate::inputs::render_dropdown_list(
                    portal,
                    keys[2],
                    item_base_key,
                    options,
                    state,
                    eff_vw,
                    eff_vh,
                    true,
                    theme,
                )
            },
        )?;
        if let Some(p) = presence {
            p.apply_popover(ui, keys[1])?;
        }
    }
    Ok(())
}

/// Anchored scrollable dropdown driven by [`OverlayPresence`] so open and close both animate cleanly.
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn dropdown_with_presence<O: Copy + Into<TextRef>>(
    ui: &mut Children<'_, '_>,
    keys: [Key; 3],
    item_base_key: u32,
    options: &[O],
    state: crate::DropdownState,
    presence: &crate::OverlayPresence,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    dropdown_inner(
        ui,
        keys,
        item_base_key,
        options,
        state,
        Some(presence),
        theme.borrow(),
    )
}

/// Scale `content_key` smoothly down to `min_scale_permille` (`500..=1000`) when an overlay is open (`open_permille` in `0..=1000`).
#[cfg(feature = "surfaces")]
#[inline]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn apply_modal_backdrop_scale(
    ui: &mut Children<'_, '_>,
    content_key: Key,
    open_permille: u16,
    min_scale_permille: u16,
) -> Result<(), BuildError> {
    if !SurfaceStyle::has_layers_support() {
        return Ok(());
    }
    let open_p = open_permille.min(1000);
    let min_scale = min_scale_permille.clamp(500, 1000);
    if min_scale >= 1000 || open_p == 0 {
        return Ok(());
    }
    let span = u32::from(1000 - min_scale);
    let scale = 1000u16.saturating_sub(((span * u32::from(open_p) + 500) / 1000) as u16);
    if scale >= 1000 {
        return Ok(());
    }
    ui.decorate(content_key, SurfaceStyle::FLAT.with_layer(Layer::OPAQUE))?;
    ui.animate_layer_transform(content_key, 15, 0, scale)
}

/// Multi-detent spring-driven bottom sheet (`no_std`, fixed-point) supporting `Modal`,
/// `LightDismiss`, and `Modeless` overlay policies as well as touch drag and keyboard/rotary control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BottomSheet<const DETENTS: usize> {
    pub open: bool,
    pub policy: OverlayPolicy,
    pub spring: SpringDetents<DETENTS>,
    pub max_width: u16,
    detent_permille: Option<[u16; DETENTS]>,
    relative_bounds: Option<(u16, u16)>,
    viewport_h: u16,
    backdrop_min_scale_permille: u16,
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
            max_width: 520,
            detent_permille: None,
            relative_bounds: None,
            viewport_h: 0,
            backdrop_min_scale_permille: 1000,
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

    #[inline]
    fn scale_permille_detents(permille: [u16; DETENTS], viewport_height: u16) -> [i32; DETENTS] {
        let vh = i64::from(viewport_height.max(1));
        let mut out = [0i32; DETENTS];
        let mut i = 0usize;
        while i < DETENTS {
            out[i] = ((i64::from(permille[i]) * vh + 500) / 1000) as i32;
            i += 1;
        }
        out
    }

    #[inline]
    fn compute_detents(
        permille: [u16; DETENTS],
        bounds: Option<(u16, u16)>,
        viewport_height: u16,
    ) -> [i32; DETENTS] {
        let mut out = Self::scale_permille_detents(permille, viewport_height);
        if let Some((min_px, max_px)) = bounds {
            let lo = i32::from(min_px);
            let hi = i32::from(max_px.max(min_px));
            let mut i = 0usize;
            while i < DETENTS {
                if permille[i] > 0 {
                    out[i] = out[i].clamp(lo, hi);
                }
                i += 1;
            }
        }
        out
    }

    /// Create a responsive bottom sheet whose detents are viewport-height ratios (`0..=1000‰`, `detent_permille[0]` = `0`).
    #[inline]
    pub fn from_permille(
        detent_permille: [u16; DETENTS],
        viewport_height: u16,
        policy: OverlayPolicy,
    ) -> Self {
        let mut s = Self::new(
            Self::scale_permille_detents(detent_permille, viewport_height),
            policy,
        );
        s.detent_permille = Some(detent_permille);
        s.viewport_h = viewport_height;
        s
    }

    /// Configure the maximum sheet panel width on wide viewports (defaults to `520`).
    #[inline]
    pub const fn with_max_width(mut self, max_width: u16) -> Self {
        self.max_width = max_width;
        self
    }

    /// Scale a sibling root content container down to `min_scale_permille` (`500..=1000`) when open.
    #[inline]
    pub const fn with_backdrop_scale(mut self, min_scale_permille: u16) -> Self {
        self.backdrop_min_scale_permille = if min_scale_permille > 1000 {
            1000
        } else if min_scale_permille < 500 {
            500
        } else {
            min_scale_permille
        };
        self
    }

    /// Current interpolated backdrop scale (`500..=1000` permille) from sheet opening height.
    #[inline]
    pub fn backdrop_scale_permille(&self) -> u16 {
        if self.backdrop_min_scale_permille >= 1000 || !self.is_visible() {
            return 1000;
        }
        let max_h = self.max_detent();
        if max_h <= 0 {
            return 1000;
        }
        let open_p =
            ((i64::from(self.current_height()) * 1000) / i64::from(max_h)).clamp(0, 1000) as u16;
        let span = u32::from(1000 - self.backdrop_min_scale_permille);
        1000u16.saturating_sub(((span * u32::from(open_p) + 500) / 1000) as u16)
    }

    /// Apply this sheet's interpolated backdrop scale (`1000` -> `min_scale_permille`) to `content_key`.
    #[cfg(feature = "surfaces")]
    #[inline]
    pub fn apply_backdrop_scale(
        &self,
        ui: &mut Children<'_, '_>,
        content_key: Key,
    ) -> Result<(), BuildError> {
        if self.backdrop_min_scale_permille >= 1000 || !self.is_visible() {
            return Ok(());
        }
        let max_h = self.max_detent().max(1);
        let open_p =
            ((i64::from(self.current_height()) * 1000) / i64::from(max_h)).clamp(0, 1000) as u16;
        apply_modal_backdrop_scale(ui, content_key, open_p, self.backdrop_min_scale_permille)
    }

    /// Recompute permille detents when the viewport height changes while preserving open state and active detent.
    pub fn sync_viewport(&mut self, viewport_height: u16, now: InstantMs) {
        let Some(permille) = self.detent_permille else {
            return;
        };
        if viewport_height == 0 || viewport_height == self.viewport_h {
            return;
        }
        self.viewport_h = viewport_height;
        let active = self.spring.active_detent();
        let detents = Self::compute_detents(permille, self.relative_bounds, viewport_height);
        self.spring.set_detents(detents);
        if self.reduced {
            self.spring.snap_to(active, now);
            self.spring.set_drag(self.spring.detents()[active]);
        } else if self.open && !self.dragging {
            self.spring.release_to(active, 0, now);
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
                self.moved = ev.drag_exceeded_y();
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
                if ev.drag_exceeded_y() {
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
                let was_moved = self.moved || ev.drag_exceeded_y();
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
            ActionKind::Dismiss
                if self.policy != OverlayPolicy::Modeless
                    && (self.open || action.key == sheet_key || action.key == handle_key) =>
            {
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
            ActionKind::Nav(dir) if action.key == handle_key && self.is_visible() => {
                let cur = if self.open {
                    self.spring.active_detent().max(1)
                } else {
                    0
                };
                let next = match dir {
                    NavDir::Next | NavDir::Up | NavDir::Right => {
                        if cur + 1 < DETENTS {
                            cur + 1
                        } else {
                            1
                        }
                    }
                    NavDir::Prev | NavDir::Down | NavDir::Left => {
                        if cur > 1 {
                            cur - 1
                        } else {
                            DETENTS - 1
                        }
                    }
                };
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

    /// Responsive wrapper around [`BottomSheet::view`] deriving viewport width from `ui.viewport_size()`.
    #[allow(clippy::too_many_arguments)]
    pub fn view_responsive<F>(
        &self,
        ui: &mut Children<'_, '_>,
        keys: [Key; 3], // [overlay_key, panel_key, handle_key]
        theme: impl core::borrow::Borrow<Theme>,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
    {
        self.view(ui, keys, 0, theme, f)
    }

    /// Single-base-key responsive wrapper around [`BottomSheet::view_responsive`].
    #[allow(clippy::too_many_arguments)]
    pub fn view_responsive_with_base<F>(
        &self,
        ui: &mut Children<'_, '_>,
        base: Key,
        theme: impl core::borrow::Borrow<Theme>,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
    {
        self.view(ui, [base, base.sub(1), base.sub(2)], 0, theme, f)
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
        let eff_vh = vp.height.min(u32::from(u16::MAX)) as u16;
        let vp_h_cap = if vp.height > 12 {
            vp.height.saturating_sub(6).min(u32::from(u16::MAX)) as u16
        } else {
            u16::MAX
        };
        let resolved_detents = self
            .detent_permille
            .filter(|_| eff_vh > 0 && eff_vh != self.viewport_h)
            .map(|permille| Self::compute_detents(permille, self.relative_bounds, eff_vh));
        let raw_h = if let Some(detents) = resolved_detents
            && !self.dragging
            && !self.spring.is_settling()
        {
            (detents[self.spring.active_detent()].max(0) as u16).min(vp_h_cap)
        } else {
            self.current_height().min(vp_h_cap)
        };
        let micro = theme.density.control_height <= 18 || eff_vw <= 156;
        let pad_floor = u16::from(theme.density.card_pad)
            .saturating_mul(2)
            .saturating_add(if micro { 12 } else { 24 })
            .min(vp_h_cap);
        let ref_h = if let Some(detents) = resolved_detents {
            detents
                .get(1)
                .copied()
                .filter(|&d| d > 0)
                .unwrap_or_else(|| detents.iter().copied().max().unwrap_or(1).max(1))
                .min(i32::from(vp_h_cap))
        } else {
            self.spring
                .detents()
                .get(1)
                .copied()
                .filter(|&d| d > 0)
                .unwrap_or_else(|| self.max_detent().max(1))
                .min(i32::from(vp_h_cap))
        };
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
        let desktop_cap = self.max_width.max(120);
        let wide_threshold = desktop_cap.saturating_sub(40);
        let panel_px_est = if eff_vw >= wide_threshold {
            eff_vw.saturating_sub(64).min(desktop_cap)
        } else {
            eff_vw
        };
        let panel_w = if eff_vw >= wide_threshold {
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
            ov.container(
                keys[1],
                NodeKind::Column,
                NodeProps {
                    width: panel_w,
                    height: Length::Px(h),
                    padding: EdgeInsets::all(theme.density.card_pad),
                    gap: theme.spacing(),
                    bg: Some(theme.colors.surface_floating),
                    border_color: Some(theme.colors.border_strong),
                    border_width: theme.shape.border_width.max(1),
                    radius: theme.shape.radius_lg,
                    parts: sheet_parts,
                    align_cross: Align::Center,
                    ..NodeProps::new().input(InputSpec::PAN_Y)
                },
                |panel| {
                    panel.leaf(
                        keys[2],
                        NodeKind::Button,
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

impl BottomSheet<3> {
    /// Configure relative detent percentages (`pct[i]` in `0..=100`) with non-zero detents
    /// clamped to `[min_px, max_px]`, resolved automatically from `ui.viewport_size().height`.
    #[inline]
    pub fn with_relative_detents(mut self, pct: [u8; 3], min_px: u16, max_px: u16) -> Self {
        let permille = [
            u16::from(pct[0].min(100)) * 10,
            u16::from(pct[1].min(100)) * 10,
            u16::from(pct[2].min(100)) * 10,
        ];
        let lo = min_px;
        let hi = max_px.max(lo);
        self.detent_permille = Some(permille);
        self.relative_bounds = Some((lo, hi));
        if self.viewport_h > 0 {
            let detents = Self::compute_detents(permille, self.relative_bounds, self.viewport_h);
            self.spring.set_detents(detents);
        }
        self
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

/// Edge/side placement for [`NavigationDrawer`] (`Start`/`End` mirror automatically under RTL).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DrawerSide {
    #[default]
    Start,
    End,
    Left,
    Right,
}

impl DrawerSide {
    #[inline]
    pub const fn is_right(self, is_rtl: bool) -> bool {
        match self {
            Self::Left => false,
            Self::Right => true,
            Self::Start => is_rtl,
            Self::End => !is_rtl,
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
    pub side: DrawerSide,
    pub dismiss_on_scrim: bool,
    pub close_on_select: bool,
    is_rtl: bool,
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
            side: DrawerSide::Start,
            dismiss_on_scrim: true,
            close_on_select: true,
            is_rtl: false,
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

    /// Compute a responsive drawer width for `viewport_width` and `theme.density`.
    #[inline]
    pub fn responsive_width(viewport_width: u16, theme: &Theme) -> u16 {
        let vw = viewport_width.max(64);
        let scrim_margin = (vw / 5).clamp(16, 48);
        let max_modal_w = vw.saturating_sub(scrim_margin).max(48);
        let base = match crate::ViewportClass::from_size(Size::new(u32::from(vw), u32::from(vw))) {
            crate::ViewportClass::Micro => vw.saturating_sub(24).clamp(72, 112),
            crate::ViewportClass::Compact => (vw * 3 / 4).clamp(140, 210),
            crate::ViewportClass::Regular => (vw / 2).clamp(180, 240),
            crate::ViewportClass::Wide => 240u16
                .saturating_add(u16::from(theme.density.pad_x) * 2)
                .min(280),
        };
        base.min(max_modal_w).max(48)
    }

    /// Construct a responsive navigation drawer sized for `viewport_width` and `theme`.
    #[inline]
    pub fn for_viewport(viewport_width: u16, theme: &Theme) -> Self {
        let w = Self::responsive_width(viewport_width, theme);
        let breakpoint_w = 480u16.max(w.saturating_add(160));
        Self::new(w, breakpoint_w)
    }

    #[inline]
    pub const fn with_side(mut self, side: DrawerSide) -> Self {
        self.side = side;
        self
    }

    #[inline]
    pub const fn with_dismiss_on_scrim(mut self, dismiss_on_scrim: bool) -> Self {
        self.dismiss_on_scrim = dismiss_on_scrim;
        self
    }

    #[inline]
    pub const fn with_close_on_select(mut self, close_on_select: bool) -> Self {
        self.close_on_select = close_on_select;
        self
    }

    #[inline]
    pub fn set_rtl(&mut self, is_rtl: bool) {
        self.is_rtl = is_rtl;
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

    /// Drag the drawer horizontally (either pulling open from the configured edge pan sensor or
    /// dragging the open/closing panel) and release onto `[0, 1000]` permille with 1:1 finger tracking.
    pub fn handle_pointer(&mut self, ev: PointerEvent, now: InstantMs) -> Change {
        let ref_w = self.sync_drag_panel_width(ev.size);
        let eff_rtl = self.is_rtl || ev.rtl;
        let dir_sign = if self.side.is_right(eff_rtl) { -1 } else { 1 };
        let signed_dx = ev.delta.x.saturating_mul(dir_sign);
        match ev.phase {
            PointerPhase::Down => {
                let _ = self.slide.grab_at(now);
                self.grabbed = false;
                self.moved = ev.drag_exceeded_x();
                let start_p = self.slide.value().clamp(0, 1000);
                self.dragging = true;
                self.drag_start_permille = start_p;
                self.drag_offset_x = signed_dx;
                self.last_delta_x = signed_dx;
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
                if ev.drag_exceeded_x() {
                    self.moved = true;
                }
                let dx = signed_dx.saturating_sub(self.last_delta_x);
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
                self.last_delta_x = signed_dx;
                self.drag_offset_x = signed_dx;
                let cur = self.current_open_permille();
                self.slide.set_drag(cur);
                if cur > 0 && !self.open {
                    self.open = true;
                }
                Change::View
            }
            PointerPhase::Up => {
                let was_dragging = self.dragging;
                let was_moved = self.moved || ev.drag_exceeded_x();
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
                let final_dx = signed_dx.saturating_sub(self.last_delta_x);
                let vel = if final_dx != 0 {
                    let dt = now.saturating_sub(self.last_move_ms).clamp(8, 120) as i32;
                    (final_dx * 1000) / dt
                } else if now.saturating_sub(self.last_move_ms) <= Self::RELEASE_WINDOW_MS {
                    self.vel_px_s
                } else {
                    0
                };
                self.drag_offset_x = signed_dx;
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
        if action.key == overlay_key && action.kind == ActionKind::Dismiss {
            if self.dismiss_on_scrim {
                self.set_open(false, now);
                return Change::View;
            }
            return Change::Unchanged;
        }
        match action.kind {
            ActionKind::Dismiss if self.open => {
                self.set_open(false, now);
                return Change::View;
            }
            ActionKind::Activate => {
                if let Some(pos) = items.iter().position(|&(k, _, _)| k == action.key) {
                    self.selected = pos;
                    if self.close_on_select {
                        self.set_open(false, now);
                    }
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
        if items.is_empty() {
            return Ok(());
        }
        let py = if theme.is_monochrome() { 1 } else { 4 };
        let font_line_h = list
            .font_line_height(theme.font())
            .map(|h| h.min(u32::from(u16::MAX)) as u16)
            .unwrap_or_else(|| crate::font_min_line_height(theme.font()));
        let item_h = u32::from(theme.row_height_for_line(font_line_h));
        for (i, &(key, label, icon)) in items.iter().enumerate() {
            let is_sel = i == self.selected;
            list.leaf(
                key,
                NodeKind::Button,
                NodeProps {
                    width: Length::Fill(1),
                    height: Length::Px(item_h),
                    padding: EdgeInsets::symmetric(theme.density.pad_x, py),
                    bg: Some(if is_sel { theme.accent } else { theme.surface }),
                    fg: if is_sel { theme.on_accent } else { theme.text },
                    focus_color: theme.focus,
                    focus_ring: theme.interaction.focus,
                    parts: theme.parts.resolve(crate::WidgetClass::NAV_ITEM),
                    accent: theme.accent,
                    overlay_color: theme.overlay,
                    radius: theme.shape.radius_md,
                    smooth_corners: theme.shape.smooth_corners,
                    font: theme.font(),
                    text: label,
                    icon,
                    text_align: TextAlign::Start,
                    checked: is_sel,
                    ..NodeProps::new().input(InputSpec::TRIGGER)
                },
            )?;
            #[cfg(feature = "interactive-overlays")]
            if theme.interaction.proximity_radius > 0 {
                let _ = list.try_set_proximity_hover(key, theme.interaction.proximity_radius);
            }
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
        let modal_rtl = ui.is_rtl() || self.is_rtl;
        let is_right = self.side.is_right(modal_rtl);
        let raw_dx = (open_px - eff_panel_w as i32 - shadow_extra)
            .clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        let dx = if is_right { -raw_dx } else { raw_dx };
        let policy = if !self.open {
            OverlayPolicy::Modeless
        } else if self.dismiss_on_scrim {
            OverlayPolicy::LightDismiss
        } else {
            OverlayPolicy::Modal
        };
        let overlay_alpha = scaled_scrim_alpha(theme.interaction.modal_scrim_alpha, slide_p, 1000);
        let mut ov_props = NodeProps {
            width: Length::Fill(1),
            height: Length::Fill(1),
            enabled: show_drawer,
            stack_align: if is_right == modal_rtl {
                StackAlign::CenterStart
            } else {
                StackAlign::CenterEnd
            },
            overlay_color: theme.overlay,
            overlay_alpha,
            ..NodeProps::new()
        };
        if self.is_rtl && !ui.is_rtl() {
            ov_props = ov_props.dir(LayoutDir::Rtl);
        }
        ui.overlay(keys[0], policy, ov_props, |ov| {
            ov.container(
                keys[1],
                NodeKind::Column,
                NodeProps {
                    width: Length::Px(eff_panel_w),
                    height: Length::Fill(1),
                    padding: EdgeInsets::all(theme.density.card_pad),
                    gap: theme.spacing(),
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
        })
    }

    fn build_scrollable_items(
        &self,
        drawer: &mut Children<'_, '_>,
        scroll_key: Key,
        items: &[(Key, TextRef, IconKind)],
        theme: &Theme,
    ) -> Result<(), BuildError> {
        drawer.scroll_y(
            scroll_key,
            NodeProps {
                parts: theme.parts.resolve(crate::WidgetClass::SCROLLBAR),
                ..NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Fill(1))
                    .gap(theme.spacing())
                    .align_cross(Align::Stretch)
                    .accent(theme.accent)
                    .scroll_policy(theme.scroll_policy(ScrollPolicy::FREE))
            },
            |list| self.build_items(list, items, theme),
        )
    }

    /// Render a responsive layout: side-by-side persistent drawer on wide viewports, or
    /// sliding `LightDismiss` modal drawer over full-width content on narrow viewports.
    /// Pass zero for a full-screen drawer. For a nested drawer, pass the width assigned to
    /// `keys[0]`. An adaptive app can read that node with `LayoutContext::current_rect`
    /// in `App::resolve_layout` and request a rebuild when its allocated width changes.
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
        let scroll_key = Key(keys[2].0 ^ 0x5343_524C);
        let eff_vw = if viewport_width > 0 {
            viewport_width
        } else {
            ui.viewport_size().width.min(u32::from(u16::MAX)) as u16
        };
        let panel_w = u32::from(self.effective_panel_width(eff_vw));
        let eff_rtl = ui.is_rtl() || self.is_rtl;
        let is_right = self.side.is_right(eff_rtl);
        if ui.variant(self.is_wide(eff_vw), &[false, true]) {
            let mut row_props = NodeProps {
                width: Length::Fill(1),
                height: Length::Fill(1),
                align_cross: Align::Stretch,
                ..NodeProps::new()
            };
            if self.is_rtl && !ui.is_rtl() {
                row_props = row_props.dir(LayoutDir::Rtl);
            }
            ui.row(keys[0], row_props, |row| {
                let rail_props = NodeProps {
                    width: Length::Px(panel_w),
                    height: Length::Fill(1),
                    padding: EdgeInsets::all(theme.density.card_pad),
                    gap: theme.spacing(),
                    bg: Some(theme.surface),
                    border_color: Some(theme.border),
                    border_width: theme.shape.border_width.max(1),
                    align_cross: Align::Stretch,
                    ..NodeProps::new()
                };
                let body_props = NodeProps {
                    width: Length::Fill(1),
                    height: Length::Fill(1),
                    align_cross: Align::Stretch,
                    ..NodeProps::new()
                };
                if is_right != eff_rtl {
                    row.container(keys[3], NodeKind::Column, body_props, content)?;
                    row.container(keys[2], NodeKind::Column, rail_props, |drawer| {
                        self.build_scrollable_items(drawer, scroll_key, items, theme)
                    })
                } else {
                    row.container(keys[2], NodeKind::Column, rail_props, |drawer| {
                        self.build_scrollable_items(drawer, scroll_key, items, theme)
                    })?;
                    row.container(keys[3], NodeKind::Column, body_props, content)
                }
            })
        } else {
            let mut stack_props = NodeProps {
                width: Length::Fill(1),
                height: Length::Fill(1),
                ..NodeProps::new()
            };
            if self.is_rtl && !ui.is_rtl() {
                stack_props = stack_props.dir(LayoutDir::Rtl);
            }
            ui.stack(keys[0], stack_props, |stack| {
                stack.column(
                    keys[3],
                    Props::new()
                        .width(Length::Fill(1))
                        .height(Length::Fill(1))
                        .align_cross(Align::Stretch),
                    content,
                )?;
                self.modal_view(stack, [keys[1], keys[2]], panel_w, theme, |drawer| {
                    self.build_scrollable_items(drawer, scroll_key, items, theme)
                })
            })?;
            if !self.open {
                let edge_w = (eff_vw / 20).clamp(8, 18) as u8;
                ui.set_edge_pan(
                    keys[0],
                    if is_right {
                        EdgeMask::RIGHT
                    } else {
                        EdgeMask::LEFT
                    },
                    edge_w,
                )?;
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

#[cfg(all(test, feature = "surfaces"))]
mod tests {
    use super::apply_modal_backdrop_scale;
    use liuli::core::node::ScenePools;
    use liuli::core::scene::Scene;
    use liuli::core::view::{DraftTree, ViewBuilder};
    use liuli::prelude::*;

    #[test]
    fn apply_modal_backdrop_scale_tolerates_surfaces_without_layers() {
        let mut draft = DraftTree::new();
        let mut pools = ScenePools::new();
        let mut vb = ViewBuilder::new(&mut draft, &mut pools).with_viewport(Size::new(240, 320));
        let res = Scene::build(
            layout(Key(1), Props::new(), |root| {
                root.column(Key(2), Props::new(), |_| Ok(()))?;
                apply_modal_backdrop_scale(root, Key(2), 1000, 920)
            }),
            &mut vb,
        )
        .and_then(|()| vb.finish());
        assert_eq!(res, Ok(()));
    }
}
