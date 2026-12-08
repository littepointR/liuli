//! Stateful selection decorations use measured content and never participate in hit testing.
use super::{
    BuiltinPaintCtx, CmdSink, PaintCmd, control_content, draw_control_content, resolve_state_bg,
};
use crate::capacity::BuildError;
use crate::geometry::{Rect, Rgb565};
use crate::node::{RetainedNode, RetainedTree};
use crate::part_style::{IndicatorMotion, IndicatorShape, ResolvedParts};
use crate::time::{ANIM_SCALE, AnimPool, AnimProp};
use crate::view::{MotionState, NodeKind};

pub(super) fn selection_progress(node: &RetainedNode, anims: &AnimPool) -> i32 {
    let settled = if node.props.checked() { ANIM_SCALE } else { 0 };
    if node.motion.state() != MotionState::Checked {
        return settled;
    }
    anims
        .cached_value(node.key, AnimProp::Style)
        .unwrap_or(settled)
        .clamp(0, ANIM_SCALE)
}

fn emit_indicator(
    out: &mut CmdSink<'_>,
    rect: Rect,
    clip: Rect,
    color: Rgb565,
    radius: u8,
    alpha: u8,
) -> Result<(), BuildError> {
    if alpha == 0 || !rect.intersects(clip) {
        return Ok(());
    }
    let cmd = match (radius, alpha) {
        (0, 15) => PaintCmd::FillRect { rect, clip, color },
        (_, 15) => PaintCmd::FillRoundedRect {
            rect,
            clip,
            color,
            radius,
            border_color: None,
            border_width: 0,
        },
        (0, _) => PaintCmd::Overlay {
            rect,
            clip,
            color,
            alpha,
        },
        _ => PaintCmd::RoundedOverlay {
            rect,
            clip,
            color,
            alpha,
            radius,
        },
    };
    out.push(cmd)
}

/// A moving marker belongs to the strip. Per-item checked transitions supply weights,
/// including the current positions when selection is retargeted between frames.
pub(super) fn paint_sliding_indicator(
    tree: &RetainedTree,
    ctx: &BuiltinPaintCtx<'_>,
    out: &mut CmdSink<'_>,
) -> Result<(), BuildError> {
    let (bar, anims, root_bg) = (ctx.node, ctx.anims, ctx.root_bg);
    let mut selected = None;
    let mut weighted = [0i32; 4];
    let mut total = 0;
    let mut child = bar.first_child;
    while let Some(i) = child.get() {
        let n = &tree.nodes[i];
        child = n.next_sibling;
        if n.kind != NodeKind::Tab || !n.props.visible() {
            continue;
        }
        let part = tree.part_styles.get(i);
        if part.indicator_transition != IndicatorMotion::Slide {
            continue;
        }
        let active = part.for_state(super::node_visual_state(n, i as u16, ctx.focus));
        let paint = active.as_ref().unwrap_or(part);
        let content_bounds = control_content(n, part, tree.text_cache(i)).bounds;
        tab_surface(
            n,
            tree.effects.get(i).composition,
            paint,
            content_bounds,
            root_bg,
            anims,
            ctx.focus.focused_slot == Some(i as u16) && ctx.focus.ring_visible,
            out,
        )?;
        let p = selection_progress(n, anims);
        if p == 0 && !n.props.checked() {
            continue;
        }
        if n.props.checked() {
            selected = Some((n.clip_rect, part, i, p));
        }
        let rect = part.indicator_layout().bounds(
            n.layout_rect,
            content_bounds,
            part.indicator_inset().unwrap_or(0),
        );
        for (v, coordinate) in
            weighted
                .iter_mut()
                .zip([rect.x, rect.y, rect.w as i32, rect.h as i32])
        {
            *v += p * coordinate;
        }
        total += p;
    }
    if let Some((clip, selected_part, i, progress)) = selected
        && total > 0
    {
        if selected_part.indicator_layout().shape == IndicatorShape::Invert {
            // `IndicatorShape::Invert` renders post-children in `paint_sliding_invert_indicator`.
            return Ok(());
        }
        let [x, y, w, h] = weighted.map(|v| v / total);
        let bounds = Rect::new(x as i32, y as i32, w as u32, h as u32);
        let owner = &tree.nodes[i];
        let active = selected_part.for_state(super::node_visual_state(owner, i as u16, ctx.focus));
        let selected_part = active.as_ref().unwrap_or(selected_part);
        let color = selected_part
            .indicator_color()
            .unwrap_or(owner.props.accent);
        let radius = selected_part.indicator_radius().unwrap_or(0);
        let focused = ctx.focus.focused_slot == Some(i as u16);
        let strip = BuiltinPaintCtx {
            node: owner,
            slot: i as u16,
            text: tree.text_cache(i),
            state: super::PaintState {
                pressed: owner.pressed,
                focused: focused && ctx.focus.ring_visible,
                editing: focused && ctx.focus.editing,
                checked: true,
                enabled: owner.props.enabled(),
                anim_progress: progress,
                ..super::PaintState::default()
            },
            part: selected_part,
            ..*ctx
        };
        if strip.paint_part_at(
            bar.layout_rect,
            crate::part_style::WidgetPart::Indicator,
            bounds,
            clip,
            color,
            15,
            out,
        )? == super::PaintOverride::Handled
        {
            return Ok(());
        }
        emit_indicator(out, bounds, clip, color, radius, 15)?;
    }
    Ok(())
}

/// Interpolate a moving selection bar with dual-edge spring stretch & overshoot:
/// leading edge tracks unclamped spring curve (overshooting slightly), while trailing edge
/// follows quadratically so the highlight elongates mid-flight and settles briskly.
fn dual_edge_stretch_bounds(origin: Rect, target: Rect, raw_p: i32) -> Rect {
    let clamped_p = raw_p.clamp(0, ANIM_SCALE);
    let u_trail = (clamped_p * clamped_p) / ANIM_SCALE;
    let u_lead = raw_p;
    let lerp =
        |a: i32, b: i32, u: i32| -> i32 { a + ((b - a) * u + (ANIM_SCALE / 2)) / ANIM_SCALE };
    let (u_l, u_r) = if target.x >= origin.x {
        (u_trail, u_lead)
    } else {
        (u_lead, u_trail)
    };
    let left = lerp(origin.x, target.x, u_l);
    let right = lerp(
        origin.x.saturating_add_unsigned(origin.w),
        target.x.saturating_add_unsigned(target.w),
        u_r,
    )
    .max(left + 2);
    let (u_t, u_b) = if target.y >= origin.y {
        (u_trail, u_lead)
    } else {
        (u_lead, u_trail)
    };
    let top = lerp(origin.y, target.y, u_t);
    let bottom = lerp(
        origin.y.saturating_add_unsigned(origin.h),
        target.y.saturating_add_unsigned(target.h),
        u_b,
    )
    .max(top + 2);
    Rect::new(left, top, (right - left) as u32, (bottom - top) as u32)
}

/// Stage-1 (post-children) pass for `IndicatorShape::Invert` inside a `TabBar`.
pub(super) fn paint_sliding_invert_indicator(
    tree: &RetainedTree,
    ctx: &BuiltinPaintCtx<'_>,
    out: &mut CmdSink<'_>,
) -> Result<(), BuildError> {
    let (bar, anims) = (ctx.node, ctx.anims);
    let mut selected: Option<(&ResolvedParts, usize, &RetainedNode, Rect)> = None;
    let mut out_weighted = [0i32; 4];
    let mut out_total = 0i32;
    let mut child = bar.first_child;
    while let Some(i) = child.get() {
        let n = &tree.nodes[i];
        child = n.next_sibling;
        if n.kind != NodeKind::Tab || !n.props.visible() {
            continue;
        }
        let part = tree.part_styles.get(i);
        if part.indicator_transition != IndicatorMotion::Slide {
            continue;
        }
        let content_bounds = control_content(n, part, tree.text_cache(i)).bounds;
        let rect = part.indicator_layout().bounds(
            n.layout_rect,
            content_bounds,
            part.indicator_inset().unwrap_or(0),
        );
        if n.props.checked() && part.indicator_layout().shape == IndicatorShape::Invert {
            selected = Some((part, i, n, rect));
        } else if !n.props.checked() {
            let p = selection_progress(n, anims);
            if p > 0 {
                for (v, coordinate) in
                    out_weighted
                        .iter_mut()
                        .zip([rect.x, rect.y, rect.w as i32, rect.h as i32])
                {
                    *v += p * coordinate;
                }
                out_total += p;
            }
        }
    }
    let Some((selected_part, i, owner, target)) = selected else {
        return Ok(());
    };
    let active = selected_part.for_state(super::node_visual_state(owner, i as u16, ctx.focus));
    let selected_part = active.as_ref().unwrap_or(selected_part);
    let color = selected_part
        .indicator_color()
        .unwrap_or(owner.props.accent);
    let radius = selected_part.indicator_radius().unwrap_or(0);
    let raw_p = if owner.motion.state() == MotionState::Checked {
        anims
            .cached_value(owner.key, AnimProp::Style)
            .unwrap_or(ANIM_SCALE)
    } else {
        ANIM_SCALE
    };
    let mut bounds = if out_total > 0 && raw_p != ANIM_SCALE {
        let origin = Rect::new(
            out_weighted[0] / out_total,
            out_weighted[1] / out_total,
            (out_weighted[2] / out_total) as u32,
            (out_weighted[3] / out_total) as u32,
        );
        dual_edge_stretch_bounds(origin, target, raw_p)
    } else {
        target
    };
    let focused = ctx.focus.focused_slot == Some(i as u16);
    let press_p = owner.state_progress_unclamped_for(MotionState::Pressed, focused, anims, || {
        crate::view::NumericRange::DEFAULT
    });
    if press_p > 0 && bounds.w > 6 {
        let max_inset = ((bounds.w - 4) / 2).min(2) as i32;
        let inset_x =
            ((press_p.clamp(0, 2000) * max_inset + 500) / 1000).clamp(0, max_inset) as u32;
        bounds = bounds.inset(inset_x, 0, inset_x, 0);
    }
    let clip = bar.layout_rect.intersect(bar.clip_rect);
    let strip = BuiltinPaintCtx {
        node: owner,
        slot: i as u16,
        text: tree.text_cache(i),
        state: super::PaintState {
            pressed: owner.pressed,
            focused: focused && ctx.focus.ring_visible,
            editing: focused && ctx.focus.editing,
            checked: true,
            enabled: owner.props.enabled(),
            anim_progress: raw_p,
            ..super::PaintState::default()
        },
        part: selected_part,
        ..*ctx
    };
    if strip.paint_part_at(
        bar.layout_rect,
        crate::part_style::WidgetPart::Indicator,
        bounds,
        clip,
        color,
        super::INVERT_ALPHA,
        out,
    )? == super::PaintOverride::Handled
    {
        return Ok(());
    }
    emit_indicator(out, bounds, clip, color, radius, super::INVERT_ALPHA)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_selection(
    out: &mut CmdSink<'_>,
    ctx: &BuiltinPaintCtx<'_>,
    rect: Rect,
    content: Rect,
    clip: Rect,
    accent: Rgb565,
    checked: bool,
    progress: i32,
) -> Result<(), BuildError> {
    let part = ctx.part;
    let is_invert = part.indicator_layout().shape == IndicatorShape::Invert;
    let shape = part
        .indicator_layout()
        .bounds(rect, content, part.indicator_inset().unwrap_or(0));
    let color = part.indicator_color().unwrap_or(accent);
    let (mut shape, alpha) = match part.indicator_transition {
        IndicatorMotion::Fade => (
            shape,
            if is_invert {
                if progress >= ANIM_SCALE / 2 {
                    super::INVERT_ALPHA
                } else {
                    0
                }
            } else {
                (progress * 15 / ANIM_SCALE) as u8
            },
        ),
        IndicatorMotion::Instant | IndicatorMotion::Slide => (
            shape,
            if checked {
                if is_invert { super::INVERT_ALPHA } else { 15 }
            } else {
                0
            },
        ),
        IndicatorMotion::Reveal => {
            let width = (shape.w.min(u16::MAX as u32) * (progress.clamp(0, ANIM_SCALE) as u32))
                / ANIM_SCALE as u32;
            (
                Rect::new(
                    shape.x + ((shape.w - width) / 2) as i32,
                    shape.y,
                    width,
                    shape.h,
                ),
                if is_invert {
                    if width > 0 { super::INVERT_ALPHA } else { 0 }
                } else {
                    15
                },
            )
        }
    };
    if is_invert && alpha != 0 && shape.w > 6 {
        let press_p = ctx.node.state_progress_unclamped_for(
            MotionState::Pressed,
            ctx.state.focused,
            ctx.anims,
            || crate::view::NumericRange::DEFAULT,
        );
        if press_p > 0 {
            let max_inset = ((shape.w - 4) / 2).min(2) as i32;
            let inset_x =
                ((press_p.clamp(0, 2000) * max_inset + 500) / 1000).clamp(0, max_inset) as u32;
            shape = shape.inset(inset_x, 0, inset_x, 0);
        }
    }
    if ctx.paint_part(
        crate::part_style::WidgetPart::Indicator,
        shape,
        clip,
        color,
        alpha,
        out,
    )? == super::PaintOverride::Handled
    {
        return Ok(());
    }
    if part.indicator_radius().is_none()
        && part.indicator_layout().span == crate::part_style::IndicatorSpan::Control
        && matches!(
            part.indicator_layout().shape,
            IndicatorShape::Fill | IndicatorShape::Invert
        )
    {
        let inset = u32::from(part.indicator_inset().unwrap_or(0));
        let sil = super::resolve_node_silhouette(
            ctx.node,
            ctx.composition,
            part,
            ctx.anims,
            ctx.state.focused,
        )
        .inset_xy(inset, inset);
        if alpha == 15 {
            return super::emit_silhouette_surface(out, sil, shape, clip, Some(color), None, 0);
        }
        return super::emit_silhouette_overlay(out, sil, shape, clip, color, alpha);
    }
    emit_indicator(
        out,
        shape,
        clip,
        color,
        part.indicator_radius().unwrap_or(0),
        alpha,
    )
}

#[allow(clippy::too_many_arguments)]
fn tab_surface(
    node: &RetainedNode,
    composition: Option<&crate::composition::SurfaceComposition>,
    part: &ResolvedParts,
    content_bounds: Rect,
    root_bg: Rgb565,
    anims: &AnimPool,
    is_focused_ring: bool,
    out: &mut CmdSink<'_>,
) -> Result<(), BuildError> {
    let rect = node.layout_rect;
    let clip = rect.intersect(node.clip_rect);
    if clip.is_empty() {
        return Ok(());
    }
    let state_bg = resolve_state_bg(node, part, root_bg);
    let sil = super::resolve_node_silhouette(node, composition, part, anims, is_focused_ring);
    let shape = part.indicator_layout().shape;
    if shape == IndicatorShape::Fill {
        super::emit_surface(node, composition, part, None, anims, is_focused_ring, out)?;
        if let Some(bg_color) = state_bg {
            let inset = part.indicator_inset().unwrap_or(0);
            let fill_rect = part.indicator_layout().bounds(rect, content_bounds, inset);
            let mut fill_sil = sil.inset_xy(u32::from(inset), u32::from(inset));
            if let Some(ir) = part.indicator_radius() {
                fill_sil.radius = u32::from(ir);
                fill_sil.corners = None;
            }
            super::emit_silhouette_surface(
                out,
                fill_sil,
                fill_rect,
                clip,
                Some(bg_color),
                None,
                0,
            )?;
        }
    } else if shape == IndicatorShape::Invert {
        super::emit_surface(node, composition, part, None, anims, is_focused_ring, out)?;
        if node.pressed && !node.props.checked() {
            let outline = part.indicator_layout().bounds(
                rect,
                content_bounds,
                part.indicator_inset().unwrap_or(0),
            );
            out.push(PaintCmd::StrokeRoundedRect {
                rect: outline,
                clip,
                color: part.indicator_color().unwrap_or(node.props.accent),
                width: 1,
                radius: part.indicator_radius().unwrap_or(node.props.radius),
            })?;
        }
    } else {
        super::emit_surface(
            node,
            composition,
            part,
            state_bg,
            anims,
            is_focused_ring,
            out,
        )?;
    }
    let default_div = if shape == IndicatorShape::Fill { 0 } else { 1 };
    let divider = u32::from(part.track_thickness().unwrap_or(default_div)).min(rect.h);
    if divider > 0 {
        let (in_l, in_r) = sil.bottom_chord_insets(divider);
        let div_w = rect.w.saturating_sub(in_l.saturating_add(in_r));
        if div_w > 0 {
            out.push(PaintCmd::FillRect {
                rect: Rect::new(
                    rect.x.saturating_add_unsigned(in_l),
                    rect.bottom64() as i32 - divider as i32,
                    div_w,
                    divider,
                ),
                clip,
                color: part.track_color().unwrap_or(node.props.overlay_color),
            })?;
        }
    }
    Ok(())
}

pub(super) fn paint_tab(ctx: &BuiltinPaintCtx<'_>, out: &mut CmdSink<'_>) -> Result<(), BuildError> {
    let node = ctx.node;
    let rect = node.layout_rect;
    let clip = rect.intersect(node.clip_rect);
    if clip.is_empty() {
        return Ok(());
    }
    let content = control_content(node, ctx.part, ctx.text);
    if !crate::capacity::TAB_INDICATOR
        || ctx.part.indicator_transition != IndicatorMotion::Slide
        || !ctx.in_tab_bar
    {
        tab_surface(
            node,
            ctx.composition,
            ctx.part,
            content.bounds,
            ctx.root_bg,
            ctx.anims,
            ctx.state.focused,
            out,
        )?;
        if ctx.part.indicator_layout().shape == IndicatorShape::Invert {
            draw_control_content(ctx, content, out)?;
            return paint_selection(
                out,
                ctx,
                rect,
                content.bounds,
                clip,
                node.props.accent,
                node.props.checked(),
                selection_progress(node, ctx.anims),
            );
        }
        paint_selection(
            out,
            ctx,
            rect,
            content.bounds,
            clip,
            node.props.accent,
            node.props.checked(),
            selection_progress(node, ctx.anims),
        )?;
    }
    draw_control_content(ctx, content, out)
}
