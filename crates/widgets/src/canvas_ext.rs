use liuli::prelude::*;

/// Line dash pattern for monochrome differentiation, chart thresholds, and tree connectors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum StrokeDash {
    #[default]
    Solid,
    Dashed {
        on: u8,
        off: u8,
    },
    Dotted {
        step: u8,
    },
    DashDot {
        dash: u8,
        gap: u8,
    },
}

/// 2D hatch / stipple pattern for distinguishing bars, areas, and heatmap tiles without color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FillPattern {
    #[default]
    Solid,
    HorizStripe {
        step: u8,
    },
    VertStripe {
        step: u8,
    },
    DiagSlash {
        step: u8,
    },
    DiagCross {
        step: u8,
    },
    Checker {
        cell: u8,
    },
    SparseDots {
        step: u8,
    },
}

/// Sample vertex marker style for charts, waveforms, and status plots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SeriesMarker {
    #[default]
    None,
    Circle,
    Square,
    Diamond,
    Cross,
}

impl FillPattern {
    /// Deterministic non-solid pattern rotation for multi-series monochrome charts.
    #[inline]
    pub const fn for_series(index: usize) -> Self {
        match index % 5 {
            0 => Self::Solid,
            1 => Self::DiagSlash { step: 5 },
            2 => Self::HorizStripe { step: 4 },
            3 => Self::SparseDots { step: 5 },
            _ => Self::VertStripe { step: 5 },
        }
    }
}

impl StrokeDash {
    /// Deterministic dash rotation for multi-series monochrome line charts.
    #[inline]
    pub const fn for_series(index: usize) -> Self {
        match index % 4 {
            0 => Self::Solid,
            1 => Self::Dashed { on: 6, off: 4 },
            2 => Self::Dotted { step: 4 },
            _ => Self::DashDot { dash: 6, gap: 3 },
        }
    }
}

impl SeriesMarker {
    /// Deterministic marker shape rotation for multi-series charts.
    #[inline]
    pub const fn for_series(index: usize) -> Self {
        match index % 4 {
            0 => Self::Circle,
            1 => Self::Square,
            2 => Self::Diamond,
            _ => Self::Cross,
        }
    }
}

/// Choose `preferred` or `alternative` (falling back to pure black/white if tied) to maximize
/// readable contrast against `bg_fill`.
#[inline]
pub fn contrast_text_on(bg_fill: Rgb565, preferred: Rgb565, alternative: Rgb565) -> Rgb565 {
    let c_pref = contrast_ratio_x10(bg_fill, preferred);
    let c_alt = contrast_ratio_x10(bg_fill, alternative);
    let best = if c_pref >= c_alt && c_pref >= 25 {
        preferred
    } else if c_alt >= 25 {
        alternative
    } else {
        let black = Rgb565::new(0, 0, 0);
        let white = Rgb565::new(31, 63, 31);
        if contrast_ratio_x10(bg_fill, black) >= contrast_ratio_x10(bg_fill, white) {
            black
        } else {
            white
        }
    };
    best
}

/// Returns `true` when both background and foreground are crisp black/white extremes (1-bit OLED/EPD look).
#[inline]
pub fn is_high_contrast_mono(bg: Rgb565, fg: Rgb565) -> bool {
    let gl_bg = rgb565_to_gray8(bg).0;
    let gl_fg = rgb565_to_gray8(fg).0;
    (gl_bg <= 12 && gl_fg >= 240) || (gl_bg >= 240 && gl_fg <= 12)
}

/// Paint a solid, dashed, dotted, or dash-dot line segment onto `WidgetCanvas`.
pub fn draw_dashed_line(
    canvas: &mut WidgetCanvas<'_>,
    p0: Point,
    p1: Point,
    color: Rgb565,
    width: u8,
    dash: StrokeDash,
) -> Result<(), BuildError> {
    if width == 0 {
        return Ok(());
    }
    if matches!(dash, StrokeDash::Solid) {
        return canvas.line(p0, p1, color, width, false);
    }

    let dx = p1.x - p0.x;
    let dy = p1.y - p0.y;
    let len = dx.abs().max(dy.abs());
    if len == 0 {
        return canvas.fill(
            Rect::new(p0.x, p0.y, u32::from(width), u32::from(width)),
            color,
        );
    }

    // Limit emitted segment count so long lines never overflow command budget.
    let min_cycle = ((len / 12).max(2)).min(255) as i32;
    let point_at = |t: i32| -> Point {
        Point::new(
            p0.x + ((i64::from(dx) * i64::from(t) + i64::from(len / 2)) / i64::from(len)) as i32,
            p0.y + ((i64::from(dy) * i64::from(t) + i64::from(len / 2)) / i64::from(len)) as i32,
        )
    };

    match dash {
        StrokeDash::Solid => canvas.line(p0, p1, color, width, false),
        StrokeDash::Dashed { on, off } => {
            let on_i = i32::from(on.max(2));
            let off_i = i32::from(off.max(2));
            let cycle = (on_i + off_i).max(min_cycle);
            let draw_on = (on_i * cycle / (on_i + off_i)).max(1);
            let mut t = 0;
            while t <= len {
                let end = (t + draw_on).min(len);
                canvas.line(point_at(t), point_at(end), color, width, false)?;
                t += cycle;
            }
            Ok(())
        }
        StrokeDash::Dotted { step } => {
            let stride = i32::from(step.max(3)).max(min_cycle);
            let dot = u32::from(width.max(1));
            let mut t = 0;
            while t <= len {
                let pt = point_at(t);
                canvas.fill(Rect::new(pt.x, pt.y, dot, dot), color)?;
                t += stride;
            }
            Ok(())
        }
        StrokeDash::DashDot { dash: d, gap: g } => {
            let d_i = i32::from(d.max(3));
            let g_i = i32::from(g.max(2));
            let raw_cycle = d_i + g_i + 2 + g_i;
            let cycle = raw_cycle.max(min_cycle);
            let scale_on = (d_i * cycle / raw_cycle).max(2);
            let gap_scaled = (g_i * cycle / raw_cycle).max(2);
            let mut t = 0;
            while t <= len {
                let end = (t + scale_on).min(len);
                canvas.line(point_at(t), point_at(end), color, width, false)?;
                let dot_t = t + scale_on + gap_scaled;
                if dot_t <= len {
                    let dp = point_at(dot_t);
                    canvas.fill(
                        Rect::new(dp.x, dp.y, u32::from(width.max(1)), u32::from(width.max(1))),
                        color,
                    )?;
                }
                t += cycle;
            }
            Ok(())
        }
    }
}

/// Fill `rect` with a clipped 2D monochrome-safe hatch, stripe, checker, or stipple pattern.
pub fn fill_pattern_rect(
    canvas: &mut WidgetCanvas<'_>,
    rect: Rect,
    pattern: FillPattern,
    fg: Rgb565,
    bg: Option<Rgb565>,
) -> Result<(), BuildError> {
    if rect.is_empty() {
        return Ok(());
    }
    if let Some(bg_col) = bg {
        canvas.fill(rect, bg_col)?;
    }
    if matches!(pattern, FillPattern::Solid) {
        return canvas.fill(rect, fg);
    }

    if !canvas.push_clip(rect) {
        return Ok(());
    }
    let res = paint_pattern_inner(canvas, rect, pattern, fg);
    canvas.pop_clip();
    res
}

fn paint_pattern_inner(
    canvas: &mut WidgetCanvas<'_>,
    rect: Rect,
    pattern: FillPattern,
    fg: Rgb565,
) -> Result<(), BuildError> {
    let w = rect.w as i32;
    let h = rect.h as i32;
    let cap_step = |raw: u8, span: i32| -> i32 {
        let base = i32::from(raw.max(2));
        base.max((span + 9) / 10)
    };
    match pattern {
        FillPattern::Solid => canvas.fill(rect, fg),
        FillPattern::HorizStripe { step } => {
            let s = cap_step(step, h);
            let mut y = rect.y;
            while y < rect.y + h {
                canvas.fill(Rect::new(rect.x, y, rect.w, 1), fg)?;
                y += s;
            }
            Ok(())
        }
        FillPattern::VertStripe { step } => {
            let s = cap_step(step, w);
            let mut x = rect.x;
            while x < rect.x + w {
                canvas.fill(Rect::new(x, rect.y, 1, rect.h), fg)?;
                x += s;
            }
            Ok(())
        }
        FillPattern::DiagSlash { step } => {
            let s = cap_step(step, w + h);
            let mut k = -h;
            while k < w {
                canvas.line(
                    Point::new(rect.x + k, rect.y + h - 1),
                    Point::new(rect.x + k + h, rect.y - 1),
                    fg,
                    1,
                    false,
                )?;
                k += s;
            }
            Ok(())
        }
        FillPattern::DiagCross { step } => {
            let s = cap_step(step, (w + h) * 2).max(5);
            let mut k = -h;
            while k < w {
                canvas.line(
                    Point::new(rect.x + k, rect.y + h - 1),
                    Point::new(rect.x + k + h, rect.y - 1),
                    fg,
                    1,
                    false,
                )?;
                canvas.line(
                    Point::new(rect.x + k, rect.y),
                    Point::new(rect.x + k + h, rect.y + h),
                    fg,
                    1,
                    false,
                )?;
                k += s;
            }
            Ok(())
        }
        FillPattern::Checker { cell } => {
            let c = i32::from(cell.max(2)).max(((w.max(h)) + 9) / 10);
            let cols = ((w + c - 1) / c).min(12);
            let rows = ((h + c - 1) / c).min(12);
            let cw = ((w / cols.max(1)).max(c)) as u32;
            let ch = ((h / rows.max(1)).max(c)) as u32;
            let mut row_i = 0i32;
            let mut y = rect.y;
            while y < rect.y + h {
                let mut col_i = row_i & 1;
                let mut x = rect.x + col_i * (cw as i32);
                while x < rect.x + w {
                    canvas.fill(Rect::new(x, y, cw, ch), fg)?;
                    x += (cw as i32) * 2;
                    col_i += 2;
                    let _ = col_i;
                }
                y += ch as i32;
                row_i += 1;
            }
            Ok(())
        }
        FillPattern::SparseDots { step } => {
            let sx = cap_step(step, w * 2).max(4);
            let sy = cap_step(step, h * 2).max(4);
            let mut row = 0i32;
            let mut y = rect.y + 1;
            while y < rect.y + h {
                let off = if (row & 1) != 0 { sx / 2 } else { 0 };
                let mut x = rect.x + 1 + off;
                while x < rect.x + w {
                    canvas.fill(Rect::new(x, y, 2, 2), fg)?;
                    x += sx;
                }
                y += sy;
                row += 1;
            }
            Ok(())
        }
    }
}

/// Draw a small data-series vertex marker centered at `pt`.
pub fn draw_series_marker(
    canvas: &mut WidgetCanvas<'_>,
    pt: Point,
    marker: SeriesMarker,
    color: Rgb565,
    bg_cutout: Option<Rgb565>,
) -> Result<(), BuildError> {
    match marker {
        SeriesMarker::None => Ok(()),
        SeriesMarker::Circle => {
            canvas.circle(pt, 2, Some(color), bg_cutout, u8::from(bg_cutout.is_some()))
        }
        SeriesMarker::Square => {
            canvas.fill(Rect::new(pt.x - 2, pt.y - 2, 5, 5), color)?;
            if let Some(bg) = bg_cutout {
                canvas.fill(Rect::new(pt.x - 1, pt.y - 1, 3, 3), bg)?;
            }
            Ok(())
        }
        SeriesMarker::Diamond => {
            canvas.line(
                Point::new(pt.x, pt.y - 3),
                Point::new(pt.x + 3, pt.y),
                color,
                1,
                false,
            )?;
            canvas.line(
                Point::new(pt.x + 3, pt.y),
                Point::new(pt.x, pt.y + 3),
                color,
                1,
                false,
            )?;
            canvas.line(
                Point::new(pt.x, pt.y + 3),
                Point::new(pt.x - 3, pt.y),
                color,
                1,
                false,
            )?;
            canvas.line(
                Point::new(pt.x - 3, pt.y),
                Point::new(pt.x, pt.y - 3),
                color,
                1,
                false,
            )
        }
        SeriesMarker::Cross => {
            canvas.line(
                Point::new(pt.x - 2, pt.y - 2),
                Point::new(pt.x + 2, pt.y + 2),
                color,
                1,
                false,
            )?;
            canvas.line(
                Point::new(pt.x - 2, pt.y + 2),
                Point::new(pt.x + 2, pt.y - 2),
                color,
                1,
                false,
            )
        }
    }
}
