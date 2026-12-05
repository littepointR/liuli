//! A native slider with a transient thumb-anchored reading.
use core::ops::RangeInclusive;
use liuli::prelude::*;

use crate::ThemedUi;

/// Show a formatted value above the thumb while touching or editing a native
/// slider. The label stays inside its viewport at both endpoints and follows
/// the same animated, themed and RTL-aware thumb as the native renderer.
#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::page_widget(ThemedUi))]
pub fn slider_readout(
    ui: &mut ThemedUi<'_, '_, '_>,
    key: Key,
    range: RangeInclusive<i16>,
    step: i16,
    reading: impl crate::value::WidgetValue<(i16, TextRef)>,
    fonts: &dyn liuli::core::layout::TextMeasurer,
) -> Result<(), BuildError> {
    let (min, max) = range.into_inner();
    if min > max || step <= 0 {
        return Err(BuildError::InvalidRange);
    }
    let theme = ui.theme();
    let mut props = theme.slider(min);
    let font = theme.typography.caption;
    let knob_height = props.parts.knob_size().map_or(20, |(_, h)| h.max(2));
    let reading_height = fonts.line_height(font).saturating_add(6);
    props.height = Length::Px(
        reading_height
            .saturating_add(2)
            .saturating_mul(2)
            .saturating_add(u32::from(knob_height))
            .max(u32::from(theme.density.control_height)),
    );
    props.geometry = Some(&GEOMETRY);
    props.paint_mode = PaintMode::Override;
    props.font = font;
    props.min = min;
    props.max = max;
    props.step = step;
    reading.mount(ui.raw(), key, props)
}

static GEOMETRY: WidgetGeometry = WidgetGeometry::SURFACE.with_behavior(&WidgetBehavior {
    measure: None,
    layout: None,
    paint: Some(paint),
    on_pointer: None,
});

fn paint(
    props: &StoredProps,
    state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    canvas.paint_default()?;
    if state.enabled && (state.pressed || state.editing || state.focused) {
        let thumb = canvas.slider_thumb_rect().unwrap();
        let size = canvas.size();
        let text = canvas.node_text_str();
        let font = props.font();
        let width = canvas
            .measure_text(font, text, size.width)
            .width
            .saturating_add(8)
            .min(size.width);
        let height = canvas
            .line_height(font)
            .saturating_add(6)
            .min(thumb.y.saturating_sub(2).max(0) as u32);
        let center = i64::from(thumb.x) + i64::from(thumb.w / 2);
        let x = (center - i64::from(width / 2)).clamp(0, i64::from(size.width - width));
        let bubble = Rect::new(
            x as i32,
            (thumb.y - 2).saturating_sub_unsigned(height),
            width,
            height,
        );
        canvas.rounded_rect(bubble, props.accent, 4, None, 0)?;
        let fg = crate::canvas_ext::contrast_text_on(
            props.accent,
            Rgb565::new(31, 63, 31),
            Rgb565::new(0, 0, 0),
        );
        canvas.aligned_text_ellipsis(
            bubble.inset(2, 1, 2, 1),
            text,
            fg,
            font,
            TextAlign::Center,
            EllipsisMode::End,
        )?;
    }
    Ok(PaintOverride::Handled)
}
