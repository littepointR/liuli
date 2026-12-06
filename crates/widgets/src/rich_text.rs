use liuli::core::layout::{TextMeasureSpec, TextMeasurer};
use liuli::prelude::*;
use liuli::text::{is_cjk_break_after, is_cjk_char, line_align_offset, no_line_end, no_line_start};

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
    /// Use right-to-left alignment when this flag or the widget's layout direction is RTL.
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

    fn with_host_direction(self, host_rtl: bool) -> Self {
        self.with_rtl(self.rtl || host_rtl)
    }
}

/// Tracks the link under the original press for a widget mounted with [`InputSpec::TAP`].
/// Store one instance per interactive rich-text widget and forward each pointer phase.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RichTextLinkPress {
    pressed: Option<u16>,
}

impl RichTextLinkPress {
    /// Return the activated link on release. Every sample uses the current painted layout.
    pub fn on_pointer(
        &mut self,
        measurer: Option<&dyn TextMeasurer>,
        spans: &[TextSpan<'_>],
        default_font: FontId,
        opts: RichTextOptions,
        ev: PointerEvent,
    ) -> Option<u16> {
        if ev.phase == PointerPhase::Cancel {
            self.pressed = None;
            return None;
        }
        if ev.phase != PointerPhase::Down && self.pressed.is_none() {
            return None;
        }
        let hit = hit_test_rich_text(
            measurer,
            spans,
            default_font,
            ev.size,
            opts.with_host_direction(ev.rtl),
            ev.local,
        );
        match ev.phase {
            PointerPhase::Down => self.pressed = hit,
            PointerPhase::Move if self.pressed != hit => self.pressed = None,
            PointerPhase::Up => return self.pressed.take().filter(|old| Some(*old) == hit),
            _ => {}
        }
        None
    }
}

struct LinkSliceParts<'a>(&'a [PartRect]);

impl WidgetParts for LinkSliceParts<'_> {
    fn resolve_parts(&self, _size: Size, _rtl: bool, out: &mut PartSlots<'_>) {
        for part in self.0 {
            if !out.push(part.id, part.rect) {
                break;
            }
        }
    }
}

/// Stateful pointer link hit-test cache for [`paint_rich_text`] and [`paint_rich_text_with`].
/// Caches resolved link hit rectangles during paint so pointer handling requires no span
/// reformatting or [`TextMeasurer`] lookup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RichTextInteraction<const LINKS: usize = 16> {
    links: core::cell::Cell<PartMap<LINKS>>,
    size: core::cell::Cell<Size>,
    pressed: Option<u16>,
}

impl<const LINKS: usize> Default for RichTextInteraction<LINKS> {
    #[inline]
    fn default() -> Self {
        Self {
            links: core::cell::Cell::new(PartMap::default()),
            size: core::cell::Cell::new(Size::zero()),
            pressed: None,
        }
    }
}

impl RichTextInteraction<16> {
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }
}

impl<const LINKS: usize> RichTextInteraction<LINKS> {
    #[inline]
    pub fn cached_size(&self) -> Size {
        self.size.get()
    }

    #[inline]
    pub fn link_count(&self) -> usize {
        self.links.get().len()
    }

    #[inline]
    pub fn links(&self) -> PartMap<LINKS> {
        self.links.get()
    }

    /// Paint default-option rich text and cache all painted link hit rectangles.
    pub fn paint(
        &self,
        spans: &[TextSpan<'_>],
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        self.paint_with(spans, RichTextOptions::DEFAULT, props, canvas)
    }

    /// Paint rich text with explicit options and cache all painted link hit rectangles.
    pub fn paint_with(
        &self,
        spans: &[TextSpan<'_>],
        opts: RichTextOptions,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let sz = canvas.size();
        let mut buf = [PartRect::ZERO; LINKS];
        let mut slots = PartSlots::new(&mut buf);
        let res = paint_rich_text_inner(spans, opts, props, canvas, Some(&mut slots));
        self.size.set(sz);
        self.links.set(PartMap::resolve(
            &LinkSliceParts(slots.as_slice()),
            sz,
            opts.with_host_direction(props.is_rtl()).rtl,
        ));
        res
    }

    /// Hit-test a local point against the cached link rectangles for `size`.
    #[inline]
    pub fn hit_test(&self, size: Size, point: Point) -> Option<u16> {
        if size != self.size.get()
            || !Rect::from_point_size(Point::zero(), size).contains_point(point)
        {
            return None;
        }
        self.links.get().hit(point).map(|PartId(id)| id)
    }

    /// Return the activated link ID on release using the cached painted link rectangles.
    pub fn on_pointer(&mut self, ev: PointerEvent) -> Option<u16> {
        if ev.phase == PointerPhase::Cancel {
            self.pressed = None;
            return None;
        }
        if ev.phase != PointerPhase::Down && self.pressed.is_none() {
            return None;
        }
        let hit = self.hit_test(ev.size, ev.local);
        match ev.phase {
            PointerPhase::Down => self.pressed = hit,
            PointerPhase::Move if self.pressed != hit => self.pressed = None,
            PointerPhase::Up => return self.pressed.take().filter(|old| Some(*old) == hit),
            _ => {}
        }
        None
    }
}

impl<const LINKS: usize> WidgetParts for RichTextInteraction<LINKS> {
    fn resolve_parts(&self, size: Size, _rtl: bool, out: &mut PartSlots<'_>) {
        if self.size.get() != size {
            return;
        }
        let map = self.links.get();
        for part in map.as_slice() {
            if !out.push(part.id, part.rect) {
                break;
            }
        }
    }
}

/// Declare a rich-text custom container rendered with [`paint_rich_text`].
/// Rich text control with optional fixed height (`0` = measure from content) and input role
/// (default [`InputSpec::READ_ONLY`]; use [`InputSpec::TAP`] with [`RichTextLinkPress`] for links).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RichText {
    pub width: Length,
    pub height: u16,
    pub input: InputSpec,
}

impl RichText {
    #[inline]
    pub const fn new(width: Length) -> Self {
        Self {
            width,
            height: 0,
            input: InputSpec::READ_ONLY,
        }
    }

    #[inline]
    pub const fn height(mut self, height: u16) -> Self {
        self.height = height;
        self
    }

    #[inline]
    pub const fn input(mut self, input: InputSpec) -> Self {
        self.input = input;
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
        let h = if self.height == 0 {
            Length::Content
        } else {
            Length::Px(u32::from(self.height))
        };
        let props = NodeProps::new()
            .width(self.width)
            .height(h)
            .input(self.input)
            .fg(theme.text)
            .accent(theme.accent)
            .font(theme.font())
            .monochrome(theme.is_monochrome());
        #[cfg(feature = "widget-behaviors")]
        let props = props.geometry(&RICH_TEXT_GEOMETRY);
        ui.custom(key, props)
    }
}

#[cfg(feature = "widget-behaviors")]
fn measure_rich_text_behavior(
    props: &StoredProps,
    _metrics: PartMetrics,
    font: FontId,
    avail: Size,
    measurer: &dyn TextMeasurer,
) -> Size {
    let max_w = avail.width.max(1);
    match props.text() {
        TextRef::Static(s) if !s.is_empty() => {
            let spec = TextMeasureSpec::new(font, max_w)
                .max_lines(props.max_lines)
                .wrap(props.wrap());
            let measured = measurer.measure(s, spec).size;
            let min_h = intrinsic_text_height(measurer, font, 1, 0);
            Size::new(measured.width.min(avail.width), measured.height.max(min_h))
        }
        _ => {
            let lines = u32::from(props.max_lines.max(1));
            let gap = lines
                .saturating_sub(1)
                .saturating_mul(u32::from(RichTextOptions::DEFAULT.line_gap));
            let h = intrinsic_text_height(measurer, font, lines, gap);
            Size::new(avail.width, h)
        }
    }
}

#[cfg(feature = "widget-behaviors")]
static RICH_TEXT_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: Some(measure_rich_text_behavior),
    layout: None,
    paint: None,
    on_pointer: None,
};

#[cfg(feature = "widget-behaviors")]
static RICH_TEXT_GEOMETRY: WidgetGeometry =
    WidgetGeometry::SURFACE.with_behavior(&RICH_TEXT_BEHAVIOR);

trait RichMetrics {
    fn width(&self, text: &str, spec: TextMeasureSpec) -> u32;

    fn advance(&self, font: FontId, text: &str) -> u32 {
        self.width(text, single_line(font))
    }

    fn ellipsis(&self, font: FontId, max_width: u32) -> &'static str {
        let spec = single_line(font);
        // The text engine uses U+2026 when the face supplies it, otherwise dots.
        let auto = self.width("a\nb", spec.ellipsis(EllipsisMode::End));
        if self.width("a…", spec) == auto && self.advance(font, "…") <= max_width {
            return "…";
        }
        ["...", "..", "."]
            .into_iter()
            .find(|text| self.advance(font, text) <= max_width)
            .unwrap_or("")
    }

    fn line_height(&self, font: FontId) -> u32;
    fn ascent(&self, font: FontId) -> u32;
}

fn single_line(font: FontId) -> TextMeasureSpec {
    TextMeasureSpec::new(font, u32::MAX / 4)
        .max_lines(1)
        .wrap(WrapMode::None)
}

impl RichMetrics for WidgetCanvas<'_> {
    #[inline]
    fn width(&self, text: &str, spec: TextMeasureSpec) -> u32 {
        self.measure_spec(text, spec).size.width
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
    fn width(&self, text: &str, spec: TextMeasureSpec) -> u32 {
        if let Some(m) = self.0 {
            m.measure(text, spec).size.width
        } else {
            let cw = match spec.font {
                FontId::Small12 => 7u32,
                FontId::Body16 => 8u32,
                FontId::Title20 => 10u32,
                FontId::Display28 => 14u32,
                _ => 8u32,
            };
            (text.chars().count() as u32)
                .saturating_mul(cw)
                .min(spec.max_width)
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
    span_idx: usize,
    b_start: usize,
    b_len: usize,
    width: u32,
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

// Keep the search endpoints on UTF-8 boundaries, including when the first glyph is too wide.
fn fitting_prefix(text: &str, font: FontId, budget: u32, m: &impl RichMetrics) -> usize {
    let mut lo = 0;
    // Bound work on a long paragraph by the visible prefix of this line.
    let mut hi = 16.min(text.len());
    loop {
        while !text.is_char_boundary(hi) {
            hi += 1;
        }
        if m.advance(font, &text[..hi]) > budget {
            break;
        }
        if hi == text.len() {
            return hi;
        }
        lo = hi;
        hi = hi.saturating_mul(2).min(text.len());
    }
    while lo < hi {
        let mut mid = lo + (hi - lo).div_ceil(2);
        while !text.is_char_boundary(mid) {
            mid += 1;
        }
        if m.advance(font, &text[..mid]) <= budget {
            lo = mid;
        } else {
            hi = mid - text[..mid].chars().next_back().unwrap().len_utf8();
        }
    }
    lo
}

fn word_boundary(spans: &[TextSpan<'_>], piece: LinePiece, prefix: usize) -> Option<usize> {
    let span = spans[piece.span_idx];
    let text = &span.text[piece.b_start..];
    for (start, ch) in text[..prefix].char_indices().rev() {
        let end = start + ch.len_utf8();
        if matches!(ch, ' ' | '\t' | '-' | '/') {
            return Some(end);
        }
        if no_line_end(ch) {
            continue;
        }
        let next = text[end..].chars().next().or_else(|| {
            spans[piece.span_idx + 1..].iter().find_map(|s| {
                if s.icon != IconKind::None {
                    Some(' ')
                } else {
                    s.text.chars().next()
                }
            })
        });
        if next.is_some_and(no_line_start) {
            continue;
        }
        if is_cjk_char(ch) || is_cjk_break_after(ch) || next.is_some_and(is_cjk_char) {
            return Some(end);
        }
    }
    None
}

#[derive(Clone, Copy, Default)]
struct RichCursor {
    span_idx: usize,
    byte_off: usize,
    icon_done: bool,
    // Cache the next newline in a span so wrapping a long paragraph scans it once.
    line_end: Option<usize>,
}

impl RichCursor {
    fn skip_exhausted(&mut self, spans: &[TextSpan<'_>]) {
        while let Some(span) = spans.get(self.span_idx) {
            if (span.icon != IconKind::None && !self.icon_done) || self.byte_off < span.text.len() {
                break;
            }
            *self = Self {
                span_idx: self.span_idx + 1,
                ..Self::default()
            };
        }
    }

    fn at_newline(&self, spans: &[TextSpan<'_>]) -> bool {
        spans.get(self.span_idx).is_some_and(|span| {
            (self.icon_done || span.icon == IconKind::None)
                && matches!(span.text.as_bytes().get(self.byte_off), Some(b'\r' | b'\n'))
        })
    }

    fn consume_newline(&mut self, spans: &[TextSpan<'_>]) {
        let cr = spans[self.span_idx].text.as_bytes()[self.byte_off] == b'\r';
        self.byte_off += 1;
        self.line_end = None;
        self.skip_exhausted(spans);
        if cr
            && spans.get(self.span_idx).is_some_and(|span| {
                (self.icon_done || span.icon == IconKind::None)
                    && span.text.as_bytes().get(self.byte_off) == Some(&b'\n')
            })
        {
            self.byte_off += 1;
            self.skip_exhausted(spans);
        }
    }

    fn text_to_newline<'a>(&mut self, text: &'a str) -> &'a str {
        let start = self.byte_off;
        let end = self.line_end.get_or_insert_with(|| {
            text[start..]
                .find(['\r', '\n'])
                .map_or(text.len(), |i| start + i)
        });
        &text[start..*end]
    }

    fn skip_separators(&mut self, spans: &[TextSpan<'_>]) {
        self.skip_exhausted(spans);
        while let Some(span) = spans.get(self.span_idx) {
            if !self.icon_done && span.icon != IconKind::None {
                break;
            }
            let rest = &span.text[self.byte_off..];
            let trimmed = rest.trim_start_matches([' ', '\t']);
            self.byte_off += rest.len() - trimmed.len();
            if !trimmed.is_empty() {
                break;
            }
            self.skip_exhausted(spans);
        }
    }

    // Consume clipped content until the next explicit line. Icons belong before their span text.
    fn skip_logical_line(&mut self, spans: &[TextSpan<'_>]) {
        while let Some(span) = spans.get(self.span_idx) {
            self.icon_done = true;
            self.byte_off += self.text_to_newline(span.text).len();
            if self.at_newline(spans) {
                self.consume_newline(spans);
                break;
            }
            self.skip_exhausted(spans);
        }
    }
}

struct RichLayout<'a> {
    spans: &'a [TextSpan<'a>],
    font: FontId,
    width: u32,
    opts: RichTextOptions,
}

#[derive(Default)]
struct PieceScanner {
    cursor: RichCursor,
    count: usize,
    width: u32,
    descent: u32,
    ascent: u32,
    last_span: Option<usize>,
    done: bool,
    clipped: bool,
    // A legal word boundary can fall inside a previous styled piece.
    word_stop: Option<(usize, usize)>,
    needs_previous_break: bool,
}

impl PieceScanner {
    fn height(&self) -> u32 {
        self.ascent.saturating_add(self.descent)
    }

    fn from(cursor: RichCursor) -> Self {
        Self {
            cursor,
            ..Self::default()
        }
    }

    fn finish_overflow(&mut self, layout: &RichLayout<'_>) {
        self.done = true;
        self.cursor.skip_separators(layout.spans);
        if self.cursor.at_newline(layout.spans) {
            self.cursor.consume_newline(layout.spans);
        } else if layout.opts.wrap == WrapMode::None && self.cursor.span_idx < layout.spans.len() {
            self.clipped = true;
            self.cursor.skip_logical_line(layout.spans);
        }
    }

    fn next(&mut self, layout: &RichLayout<'_>, m: &impl RichMetrics) -> Option<LinePiece> {
        if self.done {
            return None;
        }
        let spans = layout.spans;
        self.cursor.skip_exhausted(spans);
        let span = spans.get(self.cursor.span_idx)?;
        if self.cursor.at_newline(spans) {
            self.cursor.consume_newline(spans);
            self.done = true;
            return None;
        }
        let font = span.font.unwrap_or(layout.font);
        let height = m.line_height(font);
        let available = layout.width - self.width;
        let mut piece = LinePiece {
            span_idx: self.cursor.span_idx,
            b_start: self.cursor.byte_off,
            height: height.min(u32::from(u16::MAX)) as u16,
            ascent: m.ascent(font).min(u32::from(u16::MAX)) as u16,
            ..LinePiece::EMPTY
        };
        if !self.cursor.icon_done && span.icon != IconKind::None {
            let icon_width = height.saturating_sub(2).clamp(10, 16) + 3;
            if icon_width > available && self.count != 0 {
                self.finish_overflow(layout);
                return None;
            }
            piece.width = icon_width.min(available);
            piece.is_icon = true;
            self.cursor.icon_done = true;
            if icon_width > available {
                self.clipped = true;
                self.finish_overflow(layout);
            }
        } else {
            let mut text = self.cursor.text_to_newline(span.text);
            if let Some((idx, end)) = self.word_stop
                && idx == piece.span_idx
            {
                text = &text[..end - piece.b_start];
            }
            piece.is_pill = span.bg.is_some() || span.border.is_some();
            let pad = if piece.is_pill { 8 } else { 0 };
            let fit = fitting_prefix(text, font, available.saturating_sub(pad), m);
            let overflow = fit < text.len() || available < pad;
            let mut end = if fit < text.len() && layout.opts.wrap == WrapMode::Word {
                word_boundary(spans, piece, fit).unwrap_or_else(|| {
                    self.needs_previous_break = self.count > 0;
                    fit
                })
            } else {
                fit
            };
            if end == 0 && self.count == 0 {
                // One oversized glyph still consumes a line and advances the cursor.
                end = text.chars().next()?.len_utf8();
                self.clipped = true;
            }
            self.cursor.byte_off += end;
            if overflow {
                self.finish_overflow(layout);
            }
            if end == 0 {
                return None;
            }
            piece.b_len = end;
            piece.width = m
                .advance(font, &text[..end])
                .saturating_add(pad)
                .min(available);
            if piece.is_pill {
                piece.height = piece.height.saturating_add(2);
            }
        }
        if self.word_stop == Some((piece.span_idx, piece.b_start + piece.b_len)) {
            self.finish_overflow(layout);
        }
        self.count += 1;
        self.width += piece.width;
        self.descent = self
            .descent
            .max(u32::from(piece.height.saturating_sub(piece.ascent)));
        self.ascent = self.ascent.max(u32::from(piece.ascent));
        self.last_span = Some(piece.span_idx);
        Some(piece)
    }
}

struct LineMarker {
    text: &'static str,
    font: FontId,
    color: Option<Rgb565>,
    width: u32,
}

struct RichLine {
    start: RichCursor,
    word_stop: Option<(usize, usize)>,
    count: usize,
    width: u32,
    height: u32,
    ascent: u32,
    shortened_last: Option<LinePiece>,
    marker: Option<LineMarker>,
}

impl RichLine {
    // Measure first, then replay the pieces to position them after alignment/truncation.
    // Storage is constant even when every character is a different styled span.
    fn pieces(&self) -> PieceScanner {
        PieceScanner {
            word_stop: self.word_stop,
            ..PieceScanner::from(self.start)
        }
    }

    fn next_piece(
        &self,
        scanner: &mut PieceScanner,
        layout: &RichLayout<'_>,
        m: &impl RichMetrics,
    ) -> Option<LinePiece> {
        if scanner.count >= self.count {
            return None;
        }
        let p = scanner.next(layout, m)?;
        Some(if scanner.count == self.count {
            self.shortened_last.unwrap_or(p)
        } else {
            p
        })
    }

    fn add_marker(
        &mut self,
        layout: &RichLayout<'_>,
        last_span: Option<usize>,
        m: &impl RichMetrics,
    ) {
        let last = last_span.map(|i| layout.spans[i]);
        let font = last.and_then(|s| s.font).unwrap_or(layout.font);
        let text = m.ellipsis(font, layout.width);
        if text.is_empty() {
            return;
        }
        let width = m.advance(font, text);
        let budget = layout.width.saturating_sub(width);
        if self.width > budget {
            let mut scanner = self.pieces();
            self.width = 0;
            self.count = 0;
            while let Some(mut piece) = scanner.next(layout, m) {
                if piece.width <= budget - self.width {
                    self.width += piece.width;
                    self.count += 1;
                    continue;
                }
                let span = layout.spans[piece.span_idx];
                let pad = if piece.is_pill { 8 } else { 0 };
                if !piece.is_icon && pad < budget - self.width {
                    let font = span.font.unwrap_or(layout.font);
                    let txt = &span.text[piece.b_start..piece.b_start + piece.b_len];
                    let end = fitting_prefix(txt, font, budget - self.width - pad, m);
                    let prefix = txt[..end].trim_end_matches([' ', '\t']);
                    if !prefix.is_empty() {
                        piece.b_len = prefix.len();
                        piece.width = m.advance(font, prefix) + pad;
                        self.width += piece.width;
                        self.count += 1;
                        self.shortened_last = Some(piece);
                    }
                }
                break;
            }
        }
        self.width += width;
        self.marker = Some(LineMarker {
            text,
            font,
            width,
            color: last
                .filter(|s| s.bg.is_none() && s.border.is_none())
                .and_then(|s| s.color),
        });
    }
}

#[derive(Default)]
struct RichLines {
    cursor: RichCursor,
    count: usize,
    y: u32,
}

impl RichLines {
    fn scan(layout: &RichLayout<'_>, start: RichCursor, m: &impl RichMetrics) -> PieceScanner {
        let mut scan = PieceScanner::from(start);
        while scan.next(layout, m).is_some() {}
        if scan.needs_previous_break {
            // The overflowing fragment begins mid-word. Find the last break in the
            // visible pieces, then measure exactly that prefix (including its fonts).
            let mut pieces = PieceScanner::from(start);
            let mut stop = None;
            while let Some(piece) = pieces.next(layout, m) {
                if piece.is_icon {
                    stop = Some((piece.span_idx, 0));
                } else if let Some(end) = word_boundary(layout.spans, piece, piece.b_len) {
                    stop = Some((piece.span_idx, piece.b_start + end));
                }
            }
            if stop.is_some() {
                scan = PieceScanner {
                    word_stop: stop,
                    ..PieceScanner::from(start)
                };
                while scan.next(layout, m).is_some() {}
            }
        }
        scan.cursor.skip_exhausted(layout.spans);
        if scan.count == 0 {
            scan.ascent = m.ascent(layout.font);
            scan.descent = m.line_height(layout.font).saturating_sub(scan.ascent);
        }
        scan
    }

    fn next(
        &mut self,
        layout: &RichLayout<'_>,
        height: Option<u32>,
        m: &impl RichMetrics,
    ) -> Option<(u32, RichLine)> {
        self.cursor.skip_exhausted(layout.spans);
        if layout.width == 0
            || self.cursor.span_idx >= layout.spans.len()
            || (layout.opts.max_lines > 0 && self.count >= usize::from(layout.opts.max_lines))
            || height.is_some_and(|h| self.y >= h)
        {
            return None;
        }
        let start = self.cursor;
        let scan = Self::scan(layout, start, m);
        self.cursor = scan.cursor;
        self.count += 1;
        let top = self.y;
        self.y = top
            .saturating_add(scan.height())
            .saturating_add(u32::from(layout.opts.line_gap));
        let mut line = RichLine {
            start,
            word_stop: scan.word_stop,
            count: scan.count,
            width: scan.width,
            height: scan.height(),
            ascent: scan.ascent,
            shortened_last: None,
            marker: None,
        };
        if layout.opts.ellipsis {
            let more = self.cursor.span_idx < layout.spans.len();
            let at_limit =
                layout.opts.max_lines > 0 && self.count >= usize::from(layout.opts.max_lines);
            let next_hidden = more
                && !at_limit
                && height.is_some_and(|h| {
                    self.y >= h
                        || self
                            .y
                            .saturating_add(Self::scan(layout, self.cursor, m).height())
                            > h
                });
            if scan.clipped || (more && at_limit) || next_hidden {
                line.add_marker(layout, scan.last_span, m);
            }
            if next_hidden {
                self.cursor.span_idx = layout.spans.len();
            }
        }
        Some((top, line))
    }
}

/// Measure the bounding size of wrapped [`TextSpan`]s using real font glyph metrics.
pub fn measure_rich_text(
    measurer: Option<&dyn TextMeasurer>,
    spans: &[TextSpan<'_>],
    default_font: FontId,
    max_width: u32,
    opts: RichTextOptions,
) -> Size {
    let layout = RichLayout {
        spans,
        font: default_font,
        width: max_width,
        opts,
    };
    let mut lines = RichLines::default();
    let mut size = Size::zero();
    while let Some((y, line)) = lines.next(&layout, None, &OptMeasurer(measurer)) {
        size.width = size.width.max(line.width);
        size.height = y.saturating_add(line.height);
    }
    size
}

/// Hit-test a local coordinate in the same widget bounds used to paint the spans.
pub fn hit_test_rich_text(
    measurer: Option<&dyn TextMeasurer>,
    spans: &[TextSpan<'_>],
    default_font: FontId,
    bounds: Size,
    opts: RichTextOptions,
    point: Point,
) -> Option<u16> {
    if point.x < 0
        || point.y < 0
        || point.x as u32 >= bounds.width
        || point.y as u32 >= bounds.height
    {
        return None;
    }
    let m = OptMeasurer(measurer);
    let layout = RichLayout {
        spans,
        font: default_font,
        width: bounds.width,
        opts,
    };
    let mut lines = RichLines::default();
    while let Some((y, line)) = lines.next(&layout, Some(bounds.height), &m) {
        let py = point.y as u32;
        if py < y {
            break;
        }
        if py >= y.saturating_add(line.height) {
            continue;
        }
        let mut x = line_align_offset(opts.align, opts.rtl, bounds.width, line.width);
        let mut pieces = line.pieces();
        while let Some(p) = line.next_piece(&mut pieces, &layout, &m) {
            if point.x >= x && point.x < x.saturating_add_unsigned(p.width) {
                return spans[p.span_idx].link_id;
            }
            x = x.saturating_add_unsigned(p.width);
        }
        break;
    }
    None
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
    paint_rich_text_inner(spans, opts, props, canvas, None)
}

fn paint_rich_text_inner(
    spans: &[TextSpan<'_>],
    opts: RichTextOptions,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
    mut link_slots: Option<&mut PartSlots<'_>>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    if sz.width == 0 || sz.height == 0 || spans.is_empty() {
        return Ok(());
    }
    let default_font = props.font();
    let opts = opts.with_host_direction(props.is_rtl());
    let container_bg = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    let mono = canvas.is_monochrome();

    let layout = RichLayout {
        spans,
        font: default_font,
        width: sz.width,
        opts,
    };
    let mut lines = RichLines::default();
    while let Some((y, line)) = lines.next(&layout, Some(sz.height), &*canvas) {
        let lh = line.height;
        let line_ascent = line.ascent;
        let y = y as i32;
        let mut x = line_align_offset(opts.align, opts.rtl, sz.width, line.width);
        let mut pieces = line.pieces();
        while let Some(p) = line.next_piece(&mut pieces, &layout, &*canvas) {
            let span = spans[p.span_idx];
            if let Some(link_id) = span.link_id
                && let Some(slots) = link_slots.as_deref_mut()
            {
                let _ = slots.push(PartId(link_id), Rect::new(x, y, p.width, lh));
            }
            let font = span.font.unwrap_or(default_font);
            let span_fg = if mono {
                props.fg
            } else {
                span.color.unwrap_or(props.fg)
            };
            let pw = p.width;
            let baseline_y = y + line_ascent.saturating_sub(u32::from(p.ascent)) as i32;

            if p.is_icon {
                let icon_sz = u32::from(p.height).saturating_sub(2).clamp(10, 16);
                let iy = y + (lh.saturating_sub(icon_sz) / 2) as i32;
                canvas.icon(Rect::new(x, iy, icon_sz, icon_sz), span.icon, span_fg)?;
                x += p.width as i32;
                continue;
            }

            let raw_txt = &span.text[p.b_start..p.b_start + p.b_len];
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

            if tw > 0 && (span.underline || span.link_id.is_some()) {
                let uy = ty + i32::from(p.ascent) + 1;
                canvas.line(
                    Point::new(tx, uy),
                    Point::new(tx + tw as i32 - 1, uy),
                    draw_fg,
                    1,
                    false,
                )?;
            }
            if tw > 0 && span.strikethrough {
                let sy = ty + i32::from(p.ascent) - ((i32::from(p.ascent) * 3) / 8);
                canvas.line(
                    Point::new(tx, sy),
                    Point::new(tx + tw as i32 - 1, sy),
                    draw_fg,
                    1,
                    false,
                )?;
            }
            x += p.width as i32;
        }
        if let Some(marker) = line.marker {
            let fg = if mono {
                props.fg
            } else {
                marker.color.unwrap_or(props.fg)
            };
            let y = y + line
                .ascent
                .saturating_sub(u32::from(canvas.ascent(marker.font)))
                as i32;
            canvas.text(
                Rect::new(x, y, marker.width, canvas.line_height(marker.font)),
                marker.text,
                contrast_text_on(container_bg, fg, props.fg),
                marker.font,
                TextAlign::Start,
            )?;
        }
    }
    Ok(())
}
