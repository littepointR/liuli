use liuli::prelude::*;
use liuli::render::vector::{atan2_deg_q4, sin_cos_q12};

use crate::Theme;

#[cfg(feature = "widget-behaviors")]
fn paint_arc_knob_behavior(
    props: &StoredProps,
    state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    paint_arc_knob(props, state, canvas)?;
    Ok(PaintOverride::Handled)
}

#[cfg(feature = "widget-behaviors")]
fn arc_knob_on_pointer_behavior(props: &StoredProps, ev: PointerEvent) -> Option<ActionKind> {
    if !matches!(
        ev.phase,
        PointerPhase::Down | PointerPhase::Move | PointerPhase::Up
    ) {
        return None;
    }
    let cx = (ev.size.width / 2) as i32;
    let cy = (ev.size.height / 2) as i32;
    let dx = ev.local.x - cx;
    let dy = ev.local.y - cy;
    // Ignore exact center singularity during continuous drags so 1px wobble never flips 180°.
    if ev.phase == PointerPhase::Move && dx * dx + dy * dy < 16 {
        return None;
    }
    let v = arc_knob_from_pointer(ev, props.min, props.max, props.step);
    let span = i32::from(props.max) - i32::from(props.min);
    if ev.phase == PointerPhase::Move && span > 0 {
        // Prevent bottom dead-zone 0% <-> 100% cliff wraparound while dragging continuously.
        if (i32::from(v) - i32::from(props.value)).abs() * 10 > span * 7 {
            let clamped = if i32::from(props.value) - i32::from(props.min) > span / 2 {
                props.max
            } else {
                props.min
            };
            return Some(ActionKind::SetValue(clamped));
        }
    }
    Some(ActionKind::SetValue(v))
}

#[cfg(feature = "widget-behaviors")]
static ARC_KNOB_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: None,
    layout: None,
    paint: Some(paint_arc_knob_behavior),
    on_pointer: Some(arc_knob_on_pointer_behavior),
};

#[cfg(feature = "widget-behaviors")]
static ARC_KNOB_GEOMETRY: WidgetGeometry = WidgetGeometry::DIAL.with_behavior(&ARC_KNOB_BEHAVIOR);

/// Interactive 270-degree rotary dial backed by `NodeKind::Custom` with free pointer capture.
#[track_caller]
#[allow(clippy::too_many_arguments)]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn arc_knob(
    ui: &mut Children<'_, '_>,
    key: Key,
    diameter: u16,
    range: core::ops::RangeInclusive<i16>,
    value: i16,
    step: i16,
    label: TextRef,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let (min, max) = range.into_inner();
    if min > max || step <= 0 {
        return Err(BuildError::InvalidRange);
    }
    ui.custom(
        key,
        NodeProps {
            text: label,
            bg: Some(theme.surface_alt),
            fg: theme.text,
            accent: theme.accent,
            focus_color: theme.focus,
            focus_ring: theme.interaction.focus,
            #[cfg(feature = "widget-behaviors")]
            geometry: Some(&ARC_KNOB_GEOMETRY),
            #[cfg(not(feature = "widget-behaviors"))]
            geometry: None,
            font: theme.font(),
            min,
            max,
            step,
            value: value.clamp(min, max),
            width: Length::Px(diameter.into()),
            height: Length::Px(diameter.into()),
            monochrome: Some(theme.is_monochrome()),
            style_source: theme.source.declared(),
            ranged_value: true,
            ..NodeProps::new().input(InputSpec::CANVAS_2D.with_clickable(true))
        }
        .state_motion(theme.motion.state(MotionState::Value, None)),
    )
}

/// Draw a 270-degree arc knob gauge and indicator dot into a `WidgetCanvas`.
pub fn paint_arc_knob(
    props: &StoredProps,
    state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let size = canvas.size();
    let (body, _) = canvas.body_outline();
    let min_dim = body.w.min(body.h);
    if min_dim < 4 {
        return Ok(());
    }
    let stroke_w = (min_dim / 9).clamp(3, 10) as u8;
    let cx = body.x.saturating_add_unsigned(body.w / 2);
    let cy = body.y.saturating_add_unsigned(body.h / 2);
    let radius = ((min_dim / 2).saturating_sub(u32::from(stroke_w) / 2 + 2)).max(2) as u16;
    let track_col = props
        .bg()
        .unwrap_or_else(|| mix_rgb565(props.fg, Rgb565::new(0, 0, 0), 210));
    let mono_track = canvas.is_monochrome()
        || track_col == props.accent
        || contrast_ratio_x10(track_col, props.accent) < 12;

    if mono_track {
        // On 1-bit displays where track surface equals arc ink, render crisp outline ticks instead.
        canvas.circle(Point::new(cx, cy), radius, None, Some(props.fg), 1)?;
    } else {
        canvas.arc(
            Point::new(cx, cy),
            radius,
            135,
            270,
            stroke_w,
            true,
            track_col,
        )?;
    }

    let sweep = if props.has_state_motion() {
        ((270 * i64::from(state.anim_progress.clamp(0, 1000)) + 500) / 1000) as i16
    } else {
        let min = i64::from(props.min);
        let max = i64::from(props.max);
        let span = (max - min).max(1);
        let rel = (i64::from(props.value).clamp(min, max.max(min)) - min).max(0);
        ((270 * rel + span / 2) / span) as i16
    };
    if sweep > 0 {
        canvas.arc(
            Point::new(cx, cy),
            radius,
            135,
            sweep,
            stroke_w,
            true,
            props.accent,
        )?;
    }

    let angle_deg = 135 + i32::from(sweep);
    let (sin_q12, cos_q12) = sin_cos_q12(angle_deg);
    let dot_x = cx + ((i32::from(radius) * cos_q12) >> 12);
    let dot_y = cy + ((i32::from(radius) * sin_q12) >> 12);
    let dot_r = u16::from(stroke_w).div_ceil(2).max(2);
    let is_mono = canvas.is_monochrome();
    let dot_col = if state.editing {
        props.focus_color
    } else {
        props.fg
    };
    let cutout = props.bg().unwrap_or(props.accent);
    canvas.circle(
        Point::new(dot_x, dot_y),
        if is_mono && state.editing {
            dot_r.saturating_add(1)
        } else {
            dot_r
        },
        Some(if is_mono && state.editing {
            cutout
        } else {
            dot_col
        }),
        Some(if is_mono && state.editing {
            dot_col
        } else {
            cutout
        }),
        if is_mono && state.editing { 2 } else { 1 },
    )?;

    if !matches!(props.text(), TextRef::Static("")) {
        let text_h = canvas.line_height(props.font()).min(size.height);
        let text_y = cy.saturating_sub((text_h / 2) as i32);
        canvas.node_text(
            Rect::new(0, text_y, size.width, text_h),
            props,
            props.fg,
            TextAlign::Center,
        )?;
    }
    Ok(())
}

/// Convert a widget-local `PointerEvent` on an `arc_knob` into a quantized `[min..=max]` value.
pub fn arc_knob_from_pointer(ev: PointerEvent, min: i16, max: i16, step: i16) -> i16 {
    if min >= max {
        return min;
    }
    let cx = (ev.size.width / 2) as i32;
    let cy = (ev.size.height / 2) as i32;
    let dx = ev.local.x - cx;
    let dy = ev.local.y - cy;
    let deg_q4 = atan2_deg_q4(dy, dx);

    // Sweep spans 135 deg -> 405 deg (= 45 deg), with bottom 90 deg dead-zone split at 90 deg.
    let rel_q4 = if (45 * 16..90 * 16).contains(&deg_q4) {
        270 * 16
    } else if (90 * 16..135 * 16).contains(&deg_q4) {
        0
    } else if deg_q4 < 45 * 16 {
        deg_q4 + 360 * 16 - 135 * 16
    } else {
        deg_q4 - 135 * 16
    };

    let span = (i32::from(max) - i32::from(min)) as u32;
    let max_rel_q4 = 270u32 * 16;
    let raw_offset = (span * (rel_q4 as u32) + max_rel_q4 / 2) / max_rel_q4;
    liuli::core::input::snap_stepped_value(
        min,
        max,
        step,
        (i32::from(min) + raw_offset as i32) as i16,
    )
}

#[inline]
pub(crate) fn scale_permille_u32(mut rel: u32, mut span: u32) -> i32 {
    if span == 0 {
        return 0;
    }
    while (rel | span) > 4_000_000 {
        rel >>= 1;
        span >>= 1;
    }
    ((rel * 1000 + span / 2) / span.max(1)) as i32
}

#[inline]
fn scale_u32_mul_div(mut rel: u32, mul: u32, mut span: u32) -> i32 {
    if span == 0 || mul == 0 {
        return 0;
    }
    let limit = (u32::MAX / mul).max(1);
    while rel > limit && span > 1 {
        rel >>= 1;
        span >>= 1;
    }
    if rel > limit {
        mul as i32
    } else {
        ((rel * mul) / span.max(1)) as i32
    }
}

#[cfg(feature = "widget-behaviors")]
fn paint_ticked_slider_behavior(
    props: &StoredProps,
    state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    paint_ticked_slider(props, state, props.series.max(2), canvas)
}

#[cfg(feature = "widget-behaviors")]
static TICKED_SLIDER_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: None,
    layout: None,
    paint: Some(paint_ticked_slider_behavior),
    on_pointer: None,
};

#[cfg(feature = "widget-behaviors")]
static TICKED_SLIDER_GEOMETRY: WidgetGeometry = WidgetGeometry {
    focus: liuli::core::composition::FocusTarget::Part(&liuli::core::composition::FocusPart {
        part: WidgetPart::Track,
        bounds: liuli::core::composition::PartBounds::SliderTravel,
        outline: liuli::core::composition::Outline::Surface,
    }),
    ..WidgetGeometry::SURFACE
}
.with_behavior(&TICKED_SLIDER_BEHAVIOR);

#[cfg(not(feature = "widget-behaviors"))]
static TICKED_SLIDER_GEOMETRY: WidgetGeometry = WidgetGeometry {
    focus: liuli::core::composition::FocusTarget::Part(&liuli::core::composition::FocusPart {
        part: WidgetPart::Track,
        bounds: liuli::core::composition::PartBounds::SliderTravel,
        outline: liuli::core::composition::Outline::Surface,
    }),
    ..WidgetGeometry::SURFACE
};

/// Self-contained `NodeKind::Slider` with tick marks and circular thumb (`paint_mode: PaintMode::Override`).
#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn ticked_slider(
    ui: &mut Children<'_, '_>,
    key: Key,
    range: core::ops::RangeInclusive<i16>,
    value: i16,
    step: i16,
    ticks: u8,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let (min, max) = range.into_inner();
    if min > max || step <= 0 {
        return Err(BuildError::InvalidRange);
    }
    ui.leaf(
        key,
        NodeKind::Slider,
        NodeProps {
            geometry: Some(&TICKED_SLIDER_GEOMETRY),
            paint_mode: PaintMode::Override,
            min,
            max,
            step,
            series: ticks.max(2),
            ..theme.slider(value.clamp(min, max))
        },
    )
}

/// Layer-2 `paint_override` helper that adds tick marks and a circular vector thumb to `NodeKind::Slider`.
pub fn paint_ticked_slider(
    props: &StoredProps,
    state: PaintState,
    ticks: u8,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    let size = canvas.size();
    if size.width < 12 || size.height < 6 {
        return Ok(PaintOverride::Default);
    }
    let (pad_x, end_x) = canvas.slider_track_span();
    let usable_w = end_x - pad_x;
    let tick_count = ticks.max(2);
    if usable_w > 0 {
        let y0 = (size.height as i32 / 2) + 4;
        let y1 = ((size.height as i32) - 2).max(y0);
        let tick_col = if state.editing {
            props.focus_color
        } else {
            props.fg
        };
        for i in 0..tick_count {
            let tx = pad_x + ((i32::from(i) * usable_w as i32) / i32::from(tick_count - 1));
            canvas.line(Point::new(tx, y0), Point::new(tx, y1), tick_col, 1, false)?;
        }
    }

    let min = props.min;
    let max = props.max.max(min);
    let span = u32::from(max.abs_diff(min)).max(1);
    let rel = u32::from(props.value.clamp(min, max).abs_diff(min));
    let exact_pm = scale_permille_u32(rel, span);
    let raw_p = if props.has_state_motion() {
        canvas.state_progress_unclamped(MotionState::Value)
    } else {
        exact_pm
    };
    let rtl = props.is_rtl();
    let mono_fg_eq_accent =
        props.fg == props.accent && canvas.parts().track_border_width().is_some();
    if mono_fg_eq_accent && usable_w > 0 {
        let fg = props.accent;
        let bg = if crate::tokens::relative_luminance_scaled(fg) >= 500 {
            crate::rgb8(0, 0, 0)
        } else {
            crate::rgb8(255, 255, 255)
        };
        let track_h = size.height.saturating_sub(4).min(7).max(5);
        let outer = Rect::new(
            pad_x,
            ((size.height - track_h) / 2) as i32,
            usable_w as u32,
            track_h,
        );
        canvas.rounded_rect(outer, bg, 1, Some(fg), 1)?;
        let inner = outer.inset(2, 2, 2, 2);
        if !inner.is_empty() {
            let iw = inner.w.min(u16::MAX as u32) as i32;
            let fill_w = ((iw * raw_p.clamp(0, 1000) + 500) / 1000).clamp(0, iw) as u32;
            if fill_w > 0 {
                let fill_x = if rtl {
                    inner.x + (iw - fill_w as i32)
                } else {
                    inner.x
                };
                canvas.fill(Rect::new(fill_x, inner.y, fill_w, inner.h), fg)?;
            }
        }
        let uw = usable_w.clamp(0, u16::MAX as i32);
        let travel = (uw * raw_p.clamp(-1000, 2000) + 500) / 1000;
        let cx = if rtl {
            (end_x - travel).clamp(pad_x, end_x)
        } else {
            (pad_x + travel).clamp(pad_x, end_x)
        };
        let cy = (size.height / 2) as i32;
        let knob_r = (size.height / 2).saturating_sub(3).clamp(4, 9) as u16;
        canvas.circle(
            Point::new(cx, cy),
            knob_r,
            Some(bg),
            Some(fg),
            if state.editing { 2 } else { 1 },
        )?;
        return Ok(PaintOverride::Handled);
    }

    canvas.paint_slider_track()?;

    let uw = usable_w.max(0) as u32;
    let offset = if props.has_state_motion() {
        (uw.min(u16::MAX as u32) as i32 * raw_p.clamp(0, 1000) + 500) / 1000
    } else {
        scale_u32_mul_div(rel, uw, span)
    };
    let cx = if rtl { end_x - offset } else { pad_x + offset };
    let cy = (size.height / 2) as i32;
    let knob_r = (size.height / 2).saturating_sub(3).clamp(4, 9) as u16;
    let parts = canvas.parts();
    let knob_fill = parts.knob_color().unwrap_or(props.fg);
    let default_border_w = parts.knob_border_width().unwrap_or(1);
    let mut border_col = if state.editing {
        parts.focused_border().unwrap_or(props.focus_color)
    } else {
        parts.knob_border_color().unwrap_or(props.accent)
    };
    let mut border_w = if state.editing {
        default_border_w.max(2)
    } else {
        default_border_w
    };
    if crate::tokens::contrast_ratio_x10(knob_fill, border_col) < 30 {
        let alt = parts.track_color().unwrap_or(Rgb565::new(0, 0, 0));
        border_col = crate::canvas_ext::contrast_text_on(knob_fill, alt, Rgb565::new(0, 0, 0));
        border_w = border_w.max(2);
    }
    canvas.circle(
        Point::new(cx, cy),
        knob_r,
        Some(knob_fill),
        Some(border_col),
        border_w,
    )?;
    Ok(PaintOverride::Handled)
}

/// Composite primary button with an overlaid top-end badge aligned inside a `Stack`.
#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn badge_button(
    ui: &mut Children<'_, '_>,
    keys: [Key; 3],
    label: TextRef,
    badge_text: TextRef,
    badge_bg: Rgb565,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let rtl = ui.is_rtl();
    let mut stack_p = NodeProps::new();
    stack_p.width = Length::Fill(1);
    stack_p.height = Length::Px(u32::from(theme.control_height()).saturating_add(4));
    stack_p.padding = EdgeInsets {
        top: 4,
        right: if rtl { 0 } else { 4 },
        bottom: 0,
        left: if rtl { 4 } else { 0 },
    };
    ui.stack(keys[0], stack_p, |s| {
        s.button(
            keys[1],
            theme
                .primary_button()
                .text(label)
                .width(Length::Fill(1))
                .height(Length::Fill(1)),
        )?;
        let (eff_bg, eff_fg, border_color, border_width, radius) = if theme.is_monochrome() {
            (
                Some(theme.background),
                theme.text,
                Some(theme.text),
                1,
                theme.shape.radius_md.min(2),
            )
        } else {
            let badge_fg = if crate::tokens::contrast_ratio_x10(badge_bg, theme.on_accent) >= 35 {
                theme.on_accent
            } else if crate::tokens::contrast_ratio_x10(badge_bg, theme.text) >= 45 {
                theme.text
            } else {
                let black = Rgb565::new(0, 0, 0);
                let white = Rgb565::new(31, 63, 31);
                if crate::tokens::contrast_ratio_x10(badge_bg, black)
                    >= crate::tokens::contrast_ratio_x10(badge_bg, white)
                {
                    black
                } else {
                    white
                }
            };
            (Some(badge_bg), badge_fg, None, 0, 6)
        };
        s.leaf(
            keys[2],
            NodeKind::Label,
            NodeProps {
                text: badge_text,
                width: Length::Content,
                height: Length::Content,
                padding: EdgeInsets::symmetric(if theme.is_monochrome() { 4 } else { 5 }, 1),
                bg: eff_bg,
                fg: eff_fg,
                border_color,
                border_width,
                radius,
                font: FontId::Small12,
                text_align: TextAlign::Center,
                align_cross: Align::Center,
                stack_align: StackAlign::TopEnd,
                ..NodeProps::new()
            },
        )?;
        s.set_offset(keys[2], if rtl { 4 } else { -4 }, -4)
    })
}
