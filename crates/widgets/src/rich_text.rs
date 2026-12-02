use liuli::core::layout::TextMeasurer;
use liuli::prelude::*;

use crate::Theme;
use crate::canvas_ext::contrast_text_on;

/// Inline styled fragment for [`paint_rich_text`], [`paint_rich_text_with`], and [`measure_rich_text`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextSpan<'a> {
    pub text: &'a str,
    pub color: Option<Rgb565>,
    pub font: Option<FontId>,
    pub underline: bool,
    pub bold: bool,
    pub strikethrough: bool,
    pub bg: Option<Rgb565>,
    pub border: Option<Rgb565>,
    pub icon: IconKind,
    pub link_id: Option<u16>,
}

impl<'a> TextSpan<'a> {
    #[inline]
    pub const fn new(text: &'a str) -> Self {
        Self {
            text,
            color: None,
            font: None,
            underline: false,
            bold: false,
            strikethrough: false,
            bg: None,
            border: None,
            icon: IconKind::None,
            link_id: None,
        }
    }

    #[inline]
    pub const fn badge(text: &'a str, fg: Rgb565, bg: Rgb565) -> Self {
        Self::new(text).with_color(fg).with_bg(bg)
    }

    #[inline]
    pub const fn icon(kind: IconKind, color: Rgb565) -> Self {
        Self {
            text: "",
            color: Some(color),
            font: None,
            underline: false,
            bold: false,
            strikethrough: false,
            bg: None,
            border: None,
            icon: kind,
            link_id: None,
        }
    }

    #[inline]
    pub const fn with_color(mut self, color: Rgb565) -> Self {
        self.color = Some(color);
        self
    }

    #[inline]
    pub const fn with_font(mut self, font: FontId) -> Self {
        self.font = Some(font);
        self
    }

    #[inline]
    pub const fn with_underline(mut self, underline: bool) -> Self {
        self.underline = underline;
        self
    }

    #[inline]
    pub const fn with_bold(mut self, bold: bool) -> Self {
        self.bold = bold;
        self
    }

    #[inline]
    pub const fn with_strikethrough(mut self, strikethrough: bool) -> Self {
        self.strikethrough = strikethrough;
        self
    }

    #[inline]
    pub const fn with_bg(mut self, bg: Rgb565) -> Self {
        self.bg = Some(bg);
        self
    }

    #[inline]
    pub const fn with_border(mut self, border: Rgb565) -> Self {
        self.border = Some(border);
        self
    }

    #[inline]
    pub const fn with_icon(mut self, icon: IconKind) -> Self {
        self.icon = icon;
        self
    }

    #[inline]
    pub const fn with_link(mut self, link_id: u16) -> Self {
        self.link_id = Some(link_id);
        self
    }
}

/// Wrapping, alignment, and ellipsis options for [`paint_rich_text_with`] and [`measure_rich_text`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct RichTextOptions {
    /// Maximum wrapped lines (`0` = unlimited).
    pub max_lines: u8,
    pub ellipsis: bool,
    pub line_gap: u8,
    pub align: TextAlign,
    pub wrap: WrapMode,
    pub rtl: bool,
}

impl RichTextOptions {
    pub const DEFAULT: Self = Self {
        max_lines: 0,
        ellipsis: false,
        line_gap: 2,
        align: TextAlign::Start,
        wrap: WrapMode::Word,
        rtl: false,
    };

    #[inline]
    pub const fn with_max_lines(mut self, max_lines: u8, ellipsis: bool) -> Self {
        self.max_lines = max_lines;
        self.ellipsis = ellipsis;
        self
    }

    #[inline]
    pub const fn with_line_gap(mut self, line_gap: u8) -> Self {
        self.line_gap = line_gap;
        self
    }

    #[inline]
    pub const fn with_align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    #[inline]
    pub const fn with_wrap(mut self, wrap: WrapMode) -> Self {
        self.wrap = wrap;
        self
    }

    #[inline]
    pub const fn with_rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }
}

/// Declare a rich-text custom container rendered with [`paint_rich_text`].
#[track_caller]
pub fn rich_text(
    ui: &mut Children<'_, '_>,
    key: Key,
    width: Length,
    height: u16,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let h = if height == 0 {
        Length::Content
    } else {
        Length::Px(u32::from(height))
    };
    ui.custom(
        key,
        NodeProps::new()
            .width(width)
            .height(h)
            .fg(theme.text)
            .accent(theme.accent)
            .font(theme.font())
            .monochrome(theme.is_monochrome()),
    )
}

trait RichMetrics {
    fn measure(&self, font: FontId, s: &str, max_w: u32) -> u32;
    fn line_height(&self, font: FontId) -> u32;
    fn ascent(&self, font: FontId) -> u32;
}

impl RichMetrics for WidgetCanvas<'_> {
    #[inline]
    fn measure(&self, font: FontId, s: &str, max_w: u32) -> u32 {
        self.measure_text(font, s, max_w).width
    }

    #[inline]
    fn line_height(&self, font: FontId) -> u32 {
        self.line_height(font).max(1)
    }

    #[inline]
    fn ascent(&self, font: FontId) -> u32 {
        u32::from(self.ascent(font))
    }
}

struct OptMeasurer<'a>(Option<&'a dyn TextMeasurer>);

impl RichMetrics for OptMeasurer<'_> {
    #[inline]
    fn measure(&self, font: FontId, s: &str, max_w: u32) -> u32 {
        if let Some(m) = self.0 {
            m.measure_text(font, s, max_w, 0, false, TextAlign::Start)
                .size
                .width
        } else {
            let cw = match font {
                FontId::Small12 => 7u32,
                FontId::Body16 => 8u32,
                FontId::Title20 => 10u32,
                FontId::Display28 => 14u32,
                _ => 8u32,
            };
            (s.chars().count() as u32).saturating_mul(cw).min(max_w)
        }
    }

    #[inline]
    fn line_height(&self, font: FontId) -> u32 {
        if let Some(m) = self.0 {
            m.line_height(font).max(1)
        } else {
            match font {
                FontId::Small12 => 14,
                FontId::Body16 => 18,
                FontId::Title20 => 22,
                FontId::Display28 => 30,
                _ => 18,
            }
        }
    }

    #[inline]
    fn ascent(&self, font: FontId) -> u32 {
        if let Some(m) = self.0 {
            u32::from(m.ascent(font))
        } else {
            (self.line_height(font) * 4) / 5
        }
    }
}

#[derive(Clone, Copy)]
struct LinePiece {
    span_idx: u16,
    b_start: u16,
    b_len: u16,
    width: u16,
    height: u16,
    ascent: u16,
    is_icon: bool,
    is_pill: bool,
}

impl LinePiece {
    const EMPTY: Self = Self {
        span_idx: 0,
        b_start: 0,
        b_len: 0,
        width: 0,
        height: 0,
        ascent: 0,
        is_icon: false,
        is_pill: false,
    };
}

const MAX_LINE_PIECES: usize = 20;

#[inline]
fn is_cjk_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3040..=0x30FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xAC00..=0xD7AF
            | 0xF900..=0xFAFF
            | 0xFF01..=0xFF60
    )
}

#[inline]
fn no_line_start(ch: char) -> bool {
    matches!(
        ch,
        '，' | '。'
            | '、'
            | '！'
            | '？'
            | '；'
            | '：'
            | '”'
            | '’'
            | '）'
            | '】'
            | '》'
            | '」'
            | '』'
            | '〉'
            | ','
            | '.'
            | '!'
            | '?'
            | ';'
            | ':'
            | ')'
            | ']'
            | '}'
    )
}

#[inline]
fn no_line_end(ch: char) -> bool {
    matches!(
        ch,
        '（' | '【' | '《' | '「' | '『' | '〈' | '“' | '‘' | '(' | '[' | '{'
    )
}

#[inline]
fn line_align_offset(align: TextAlign, max_width: u32, line_w: u32) -> i32 {
    let slack = max_width.saturating_sub(line_w);
    match align {
        TextAlign::Start => 0,
        TextAlign::Center => (slack / 2) as i32,
        TextAlign::End => slack as i32,
    }
}

fn next_wrap_segment_bytes(
    s: &str,
    max_w: u32,
    avail_w: u32,
    font: FontId,
    wrap: WrapMode,
    m: &impl RichMetrics,
) -> (usize, usize) {
    if s.starts_with('\n') {
        return (0, 1);
    }
    if wrap == WrapMode::None {
        let len = s.find('\n').unwrap_or(s.len());
        return (len, len);
    }
    let bytes = s.as_bytes();
    let nl_end = bytes
        .iter()
        .position(|&b| b == b'\n')
        .unwrap_or(bytes.len());
    if wrap == WrapMode::None {
        return (nl_end, nl_end);
    }
    let limit = avail_w.max(8);
    if nl_end == 0 {
        return (0, 0);
    }
    if m.measure(font, &s[..nl_end], max_w) <= limit {
        return (nl_end, nl_end);
    }

    // Binary search longest UTF-8 char boundary in `0..=nl_end` fitting within `limit`.
    let mut lo_ch = 0usize;
    let mut lo_b = 0usize;
    let mut char_bounds = [0usize; 256];
    let mut ch_len = 0usize;
    if bytes.len() <= 256 {
        for (idx, ch) in s[..nl_end].char_indices() {
            char_bounds[ch_len] = idx + ch.len_utf8();
            ch_len += 1;
        }
        let mut lo = 0usize;
        let mut hi = ch_len;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let end = char_bounds[mid];
            if m.measure(font, &s[..end], max_w) <= limit {
                lo_b = end;
                lo_ch = mid + 1;
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let _ = lo_ch;
    } else {
        let mut lo = 0usize;
        let mut hi = nl_end;
        while lo < hi {
            let mid_raw = lo + (hi - lo).div_ceil(2);
            let mut end = mid_raw.min(nl_end);
            while end > lo && !s.is_char_boundary(end) {
                end -= 1;
            }
            if end == lo {
                end = mid_raw.min(nl_end);
                while end < hi && !s.is_char_boundary(end) {
                    end += 1;
                }
            }
            if m.measure(font, &s[..end], max_w) <= limit {
                lo_b = end;
                lo = end;
            } else {
                hi = end.saturating_sub(1);
                while hi > lo && !s.is_char_boundary(hi) {
                    hi -= 1;
                }
            }
        }
    }
    if lo_b == 0
        && let Some(ch) = s[..nl_end].chars().next()
    {
        return (ch.len_utf8(), ch.len_utf8());
    }

    if matches!(wrap, WrapMode::Word) {
        let mut cur = lo_b;
        while cur > 0 {
            let prev_end = cur;
            let ch = s[..cur].chars().next_back().unwrap_or(' ');
            cur -= ch.len_utf8();
            let prev = s[..cur].chars().next_back();
            let cjk_ok = is_cjk_char(ch)
                && !no_line_start(ch)
                && prev.is_none_or(|p| !no_line_end(p) && p != ' ' && p != '\t');
            let next_no_start = s[prev_end..].chars().next().is_some_and(no_line_start);
            let is_break = matches!(ch, ' ' | '\t' | '-' | '/')
                || (cjk_ok && !next_no_start)
                || prev_end == bytes.len()
                || bytes.get(prev_end) == Some(&b'\n');
            if is_break {
                return (prev_end, prev_end);
            }
        }
    }
    (lo_b, lo_b)
}

#[derive(Clone, Copy)]
struct RichCursor {
    span_idx: usize,
    byte_off: usize,
    icon_done: bool,
    line_no: usize,
    y: i32,
}

fn next_rich_line<M: RichMetrics>(
    spans: &[TextSpan<'_>],
    default_font: FontId,
    max_width: u32,
    opts: RichTextOptions,
    m: &M,
    cur: &mut RichCursor,
    out: &mut [LinePiece; MAX_LINE_PIECES],
) -> Option<(usize, u32, u32, u32, bool)> {
    if cur.span_idx >= spans.len() {
        return None;
    }
    if opts.max_lines > 0 && cur.line_no >= usize::from(opts.max_lines) {
        return None;
    }
    let mut count = 0usize;
    let mut cur_x = 0u32;
    let mut line_h = 0u32;
    let mut line_ascent = 0u32;

    while cur.span_idx < spans.len() {
        let span = spans[cur.span_idx];
        let font = span.font.unwrap_or(default_font);
        let lh = m.line_height(font);
        let asc = m.ascent(font);

        if span.icon != IconKind::None && !cur.icon_done {
            let icon_sz = lh.saturating_sub(2).clamp(10, 16);
            let iw = icon_sz + 3;
            if (cur_x > 0 && cur_x + iw > max_width) || count >= MAX_LINE_PIECES {
                break;
            }
            out[count] = LinePiece {
                span_idx: cur.span_idx as u16,
                b_start: 0,
                b_len: 0,
                width: iw.min(u16::MAX as u32) as u16,
                height: lh.min(u16::MAX as u32) as u16,
                ascent: asc.min(u16::MAX as u32) as u16,
                is_icon: true,
                is_pill: span.bg.is_some() || span.border.is_some(),
            };
            count += 1;
            cur_x += iw;
            line_h = line_h.max(lh);
            line_ascent = line_ascent.max(asc);
            cur.icon_done = true;
        }

        let bytes = span.text.as_bytes();
        if cur.byte_off >= bytes.len() {
            cur.span_idx += 1;
            cur.byte_off = 0;
            cur.icon_done = false;
            continue;
        }
        if bytes[cur.byte_off] == b'\n' {
            cur.byte_off += 1;
            if count == 0 {
                line_h = m.line_height(default_font);
                line_ascent = m.ascent(default_font);
            }
            cur.line_no += 1;
            return Some((count, cur_x, line_h, line_ascent, false));
        }

        let is_pill = span.bg.is_some() || span.border.is_some();
        let pad_x = if is_pill { 8u32 } else { 0 };
        let avail = max_width.saturating_sub(cur_x);
        if (avail <= pad_x + 4 && cur_x > 0) || count >= MAX_LINE_PIECES {
            break;
        }
        let (take, adv) = next_wrap_segment_bytes(
            &span.text[cur.byte_off..],
            max_width,
            max_width.saturating_sub(cur_x + pad_x),
            font,
            opts.wrap,
            m,
        );
        if take == 0 && adv == 0 {
            cur.span_idx += 1;
            cur.byte_off = 0;
            cur.icon_done = false;
            continue;
        }
        let piece_txt = &span.text[cur.byte_off..cur.byte_off + take];
        let tw = m.measure(font, piece_txt, max_width).saturating_add(pad_x);
        if cur_x > 0 && cur_x + tw > max_width {
            if piece_txt == " " {
                cur.byte_off += adv;
            }
            break;
        }
        if cur_x == 0 && tw > max_width && opts.wrap == WrapMode::None {
            let eff_h = if is_pill { lh + 2 } else { lh };
            out[count] = LinePiece {
                span_idx: cur.span_idx as u16,
                b_start: cur.byte_off.min(u16::MAX as usize) as u16,
                b_len: take.min(u16::MAX as usize) as u16,
                width: max_width.min(u16::MAX as u32) as u16,
                height: eff_h.min(u16::MAX as u32) as u16,
                ascent: asc.min(u16::MAX as u32) as u16,
                is_icon: false,
                is_pill,
            };
            count += 1;
            cur_x = max_width;
            line_h = line_h.max(eff_h);
            line_ascent = line_ascent.max(asc);
            cur.byte_off += adv;
            if cur.byte_off >= bytes.len() {
                cur.span_idx += 1;
                cur.byte_off = 0;
                cur.icon_done = false;
            }
            break;
        }
        let eff_h = if is_pill { lh + 2 } else { lh };
        out[count] = LinePiece {
            span_idx: cur.span_idx as u16,
            b_start: cur.byte_off.min(u16::MAX as usize) as u16,
            b_len: take.min(u16::MAX as usize) as u16,
            width: tw.min(u16::MAX as u32) as u16,
            height: eff_h.min(u16::MAX as u32) as u16,
            ascent: asc.min(u16::MAX as u32) as u16,
            is_icon: false,
            is_pill,
        };
        count += 1;
        cur_x += tw;
        line_h = line_h.max(eff_h);
        line_ascent = line_ascent.max(asc);
        cur.byte_off += adv;
        if cur.byte_off >= bytes.len() {
            cur.span_idx += 1;
            cur.byte_off = 0;
            cur.icon_done = false;
        }
    }

    if count == 0 {
        None
    } else {
        cur.line_no += 1;
        let has_more = cur.span_idx < spans.len();
        let hit_limit = opts.max_lines > 0 && cur.line_no >= usize::from(opts.max_lines);
        Some((count, cur_x, line_h, line_ascent, has_more && hit_limit))
    }
}

#[inline(never)]
fn layout_rich_text_walk<M: RichMetrics>(
    spans: &[TextSpan<'_>],
    default_font: FontId,
    max_width: u32,
    opts: RichTextOptions,
    m: &M,
    mut on_line: impl FnMut(usize, i32, u32, u32, u32, &[LinePiece]) -> Result<(), BuildError>,
) -> Result<Size, BuildError> {
    if spans.is_empty() || max_width == 0 {
        return Ok(Size::zero());
    }
    let gap = u32::from(opts.line_gap);
    let mut pieces = [LinePiece::EMPTY; MAX_LINE_PIECES];
    let mut cur = RichCursor {
        span_idx: 0,
        byte_off: 0,
        icon_done: false,
        line_no: 0,
        y: 0,
    };
    let mut max_line_w = 0u32;
    let mut any_line = false;
    while let Some((cnt, w, lh, la, _)) = next_rich_line(
        spans,
        default_font,
        max_width,
        opts,
        m,
        &mut cur,
        &mut pieces,
    ) {
        any_line = true;
        on_line(cur.line_no - 1, cur.y, w, lh, la, &pieces[..cnt])?;
        max_line_w = max_line_w.max(w);
        cur.y += (lh + gap) as i32;
    }
    let total_h = (cur.y.max(0) as u32).saturating_sub(if any_line { gap } else { 0 });
    Ok(Size::new(max_line_w, total_h))
}

/// Measure the bounding size of wrapped [`TextSpan`]s using real font glyph metrics.
pub fn measure_rich_text(
    measurer: Option<&dyn TextMeasurer>,
    spans: &[TextSpan<'_>],
    default_font: FontId,
    max_width: u32,
    opts: RichTextOptions,
) -> Size {
    let m = OptMeasurer(measurer);
    layout_rich_text_walk(
        spans,
        default_font,
        max_width,
        opts,
        &m,
        |_, _, _, _, _, _| Ok(()),
    )
    .unwrap_or_else(|_| Size::zero())
}

/// Hit-test a local coordinate inside wrapped [`TextSpan`]s and return the tapped `link_id`.
pub fn hit_test_rich_text(
    measurer: Option<&dyn TextMeasurer>,
    spans: &[TextSpan<'_>],
    default_font: FontId,
    max_width: u32,
    opts: RichTextOptions,
    point: Point,
) -> Option<u16> {
    let m = OptMeasurer(measurer);
    let mut hit: Option<u16> = None;
    let _ = layout_rich_text_walk(
        spans,
        default_font,
        max_width,
        opts,
        &m,
        |_, y, line_w, lh, _, pcs| {
            if hit.is_some() || point.y < y || point.y >= y + (lh as i32) {
                return Ok(());
            }
            let eff_align = if opts.rtl {
                match opts.align {
                    TextAlign::Start => TextAlign::End,
                    TextAlign::End => TextAlign::Start,
                    TextAlign::Center => TextAlign::Center,
                }
            } else {
                opts.align
            };
            let mut x = line_align_offset(eff_align, max_width, line_w);
            for p in pcs {
                let pw = i32::from(p.width);
                if point.x >= x && point.x < x + pw {
                    hit = spans.get(usize::from(p.span_idx)).and_then(|s| s.link_id);
                    break;
                }
                x += pw;
            }
            Ok(())
        },
    );
    hit
}

/// Render inline styled [`TextSpan`]s with baseline alignment, wrapping, pill badges, and icons.
pub fn paint_rich_text(
    spans: &[TextSpan<'_>],
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    paint_rich_text_with(spans, RichTextOptions::DEFAULT, props, canvas)
}

/// Render inline styled [`TextSpan`]s with explicit wrapping, ellipsis, and monochrome options.
pub fn paint_rich_text_with(
    spans: &[TextSpan<'_>],
    opts: RichTextOptions,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    if sz.width == 0 || sz.height == 0 || spans.is_empty() {
        return Ok(());
    }
    let default_font = props.font();
    let container_bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    let mono = canvas.is_monochrome();

    struct MetricsWrap<'a, 'b>(&'a WidgetCanvas<'b>);
    impl RichMetrics for MetricsWrap<'_, '_> {
        #[inline]
        fn measure(&self, font: FontId, s: &str, max_w: u32) -> u32 {
            self.0.measure_text(font, s, max_w).width
        }
        #[inline]
        fn line_height(&self, font: FontId) -> u32 {
            self.0.line_height(font).max(1)
        }
        #[inline]
        fn ascent(&self, font: FontId) -> u32 {
            u32::from(self.0.ascent(font))
        }
    }

    let gap = u32::from(opts.line_gap);
    let mut pieces = [LinePiece::EMPTY; MAX_LINE_PIECES];
    let mut cur = RichCursor {
        span_idx: 0,
        byte_off: 0,
        icon_done: false,
        line_no: 0,
        y: 0,
    };

    while cur.y < sz.height as i32 {
        let next = {
            let m = MetricsWrap(canvas);
            next_rich_line(
                spans,
                default_font,
                sz.width,
                opts,
                &m,
                &mut cur,
                &mut pieces,
            )
        };
        let Some((cnt, line_w, lh, line_ascent, clipped_ellipsis)) = next else {
            break;
        };
        let next_lh = canvas.line_height(default_font).max(1) as i32;
        let height_clamped =
            cur.span_idx < spans.len() && cur.y + (lh + gap) as i32 + next_lh > sz.height as i32;
        let line_overflow =
            line_w > sz.width || (opts.wrap == WrapMode::None && cur.span_idx < spans.len());
        let eff_ellipsis = opts.ellipsis && (clipped_ellipsis || height_clamped || line_overflow);
        let y = cur.y;
        let eff_align = if opts.rtl || props.is_rtl() {
            match opts.align {
                TextAlign::Start => TextAlign::End,
                TextAlign::End => TextAlign::Start,
                TextAlign::Center => TextAlign::Center,
            }
        } else {
            opts.align
        };
        let mut x = line_align_offset(eff_align, sz.width, line_w.min(sz.width));
        for (pi, p) in pieces[..cnt].iter().enumerate() {
            let span = spans[usize::from(p.span_idx)];
            let font = span.font.unwrap_or(default_font);
            let span_fg = if mono {
                props.fg
            } else {
                span.color.unwrap_or(props.fg)
            };
            let pw = u32::from(p.width);
            let baseline_y = y + line_ascent.saturating_sub(u32::from(p.ascent)) as i32;

            if p.is_icon {
                let icon_sz = lh.saturating_sub(2).clamp(10, 16);
                let iy = y + (lh.saturating_sub(icon_sz) / 2) as i32;
                canvas.icon(Rect::new(x, iy, icon_sz, icon_sz), span.icon, span_fg)?;
                x += i32::from(p.width);
                continue;
            }

            let raw_txt = &span.text[usize::from(p.b_start)..usize::from(p.b_start + p.b_len)];
            let draw_fg = if p.is_pill {
                let fill = if mono {
                    span.bg.map(|_| props.accent)
                } else {
                    span.bg
                };
                let b_col = if mono {
                    if span.border.is_some() || span.bg.is_some() {
                        Some(props.fg)
                    } else {
                        None
                    }
                } else {
                    span.border
                };
                if let Some(bg_col) = fill {
                    canvas.rounded_rect(
                        Rect::new(x, y + 1, pw.saturating_sub(1), lh.saturating_sub(2)),
                        bg_col,
                        3,
                        b_col,
                        u8::from(b_col.is_some()),
                    )?;
                    contrast_text_on(bg_col, span_fg, container_bg)
                } else {
                    if let Some(bc) = b_col {
                        canvas.stroke_rounded_rect(
                            Rect::new(x, y + 1, pw.saturating_sub(1), lh.saturating_sub(2)),
                            bc,
                            1,
                            3,
                        )?;
                    }
                    span_fg
                }
            } else {
                span_fg
            };

            let tx = if p.is_pill { x + 4 } else { x };
            let tw = if p.is_pill { pw.saturating_sub(8) } else { pw };
            let ty = if p.is_pill {
                baseline_y + 1
            } else {
                baseline_y
            };
            let text_rect = Rect::new(tx, ty, tw.max(1), u32::from(p.height));

            let emit_ellipsis = eff_ellipsis && pi + 1 == cnt;
            let mut drawn_w = tw;
            if emit_ellipsis {
                let probe_ell = canvas
                    .measure_text_full(
                        font,
                        "a\u{2026}",
                        u32::MAX / 4,
                        1,
                        EllipsisMode::None,
                        TextAlign::Start,
                        WrapMode::None,
                        0,
                        0,
                    )
                    .size
                    .width;
                let probe_auto = canvas
                    .measure_text_full(
                        font,
                        "a\nb",
                        64,
                        1,
                        EllipsisMode::End,
                        TextAlign::Start,
                        WrapMode::None,
                        0,
                        0,
                    )
                    .size
                    .width;
                let ell_str = if probe_ell == probe_auto {
                    "\u{2026}"
                } else {
                    "..."
                };
                let ell_w = canvas.measure_text(font, ell_str, u32::MAX / 4).width;
                let avail_space = (sz.width as i32 - tx)
                    .saturating_sub(if p.is_pill { 4 } else { 0 })
                    .max(0) as u32;
                let raw_w = canvas
                    .measure_text_full(
                        font,
                        raw_txt,
                        u32::MAX / 4,
                        1,
                        EllipsisMode::None,
                        TextAlign::Start,
                        WrapMode::None,
                        0,
                        0,
                    )
                    .size
                    .width;
                let fits_trailing_ell = raw_w <= tw
                    && (cur.span_idx < spans.len() || height_clamped || clipped_ellipsis)
                    && avail_space >= tw.saturating_add(ell_w);
                if fits_trailing_ell {
                    canvas.text(text_rect, raw_txt, draw_fg, font, TextAlign::Start)?;
                    canvas.text(
                        Rect::new(tx + tw as i32, ty, ell_w + 4, u32::from(p.height)),
                        ell_str,
                        draw_fg,
                        font,
                        TextAlign::Start,
                    )?;
                    drawn_w = tw.saturating_add(ell_w);
                } else {
                    let budget = tw.min(avail_space).saturating_sub(ell_w);
                    let mut keep_end = 0usize;
                    let mut pre_w = 0u32;
                    let mut lo = 0usize;
                    let mut hi = raw_txt.len();
                    while lo < hi {
                        let mid_raw = lo + (hi - lo).div_ceil(2);
                        let mut end = mid_raw.min(raw_txt.len());
                        while end > lo && !raw_txt.is_char_boundary(end) {
                            end -= 1;
                        }
                        if end == lo {
                            end = mid_raw.min(raw_txt.len());
                            while end < hi && !raw_txt.is_char_boundary(end) {
                                end += 1;
                            }
                        }
                        let cand_w = canvas
                            .measure_text_full(
                                font,
                                &raw_txt[..end],
                                u32::MAX / 4,
                                1,
                                EllipsisMode::None,
                                TextAlign::Start,
                                WrapMode::None,
                                0,
                                0,
                            )
                            .size
                            .width;
                        if cand_w <= budget {
                            keep_end = end;
                            pre_w = cand_w;
                            lo = end;
                        } else {
                            hi = end.saturating_sub(1);
                            while hi > lo && !raw_txt.is_char_boundary(hi) {
                                hi -= 1;
                            }
                        }
                    }
                    let trimmed_len = raw_txt[..keep_end].trim_end_matches([' ', '\t']).len();
                    if trimmed_len < keep_end {
                        keep_end = trimmed_len;
                        pre_w = canvas
                            .measure_text_full(
                                font,
                                &raw_txt[..keep_end],
                                u32::MAX / 4,
                                1,
                                EllipsisMode::None,
                                TextAlign::Start,
                                WrapMode::None,
                                0,
                                0,
                            )
                            .size
                            .width;
                    }
                    if keep_end > 0 {
                        canvas.text(
                            Rect::new(tx, ty, pre_w.max(1), u32::from(p.height)),
                            &raw_txt[..keep_end],
                            draw_fg,
                            font,
                            TextAlign::Start,
                        )?;
                    }
                    if avail_space >= ell_w {
                        canvas.text(
                            Rect::new(tx + pre_w as i32, ty, ell_w + 4, u32::from(p.height)),
                            ell_str,
                            draw_fg,
                            font,
                            TextAlign::Start,
                        )?;
                    }
                    drawn_w = pre_w.saturating_add(ell_w).min(tw.max(avail_space));
                }
            } else {
                canvas.text(text_rect, raw_txt, draw_fg, font, TextAlign::Start)?;
                if span.bold {
                    canvas.text(
                        Rect::new(tx + 1, ty, tw.max(1), u32::from(p.height)),
                        raw_txt,
                        draw_fg,
                        font,
                        TextAlign::Start,
                    )?;
                }
            }

            if span.underline || span.link_id.is_some() {
                let uy = ty + i32::from(p.ascent) + 1;
                canvas.line(
                    Point::new(tx, uy),
                    Point::new(tx + drawn_w as i32, uy),
                    draw_fg,
                    1,
                    false,
                )?;
            }
            if span.strikethrough {
                let sy = ty + i32::from(p.ascent) - ((i32::from(p.ascent) * 3) / 8);
                canvas.line(
                    Point::new(tx, sy),
                    Point::new(tx + drawn_w as i32, sy),
                    draw_fg,
                    1,
                    false,
                )?;
            }
            x += i32::from(p.width);
        }
        cur.y += (lh + gap) as i32;
    }
    Ok(())
}
