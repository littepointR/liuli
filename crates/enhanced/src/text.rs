use alloc::{string::String, vec::Vec};
use core::ops::Range;
use harfrust::{Direction, FontRef, Script, ShapeOptions, ShaperData, UnicodeBuffer, script};
use liuli_core::view::{EllipsisMode, WrapMode};
use unicode_bidi::BidiInfo;
use unicode_segmentation::UnicodeSegmentation;

/// Committed UTF-8 text and independent IME preedit. Cursor positions are byte offsets.
#[derive(Default, Clone, Debug)]
pub struct Editor {
    text: String,
    cursor: usize,
    preedit: Option<String>,
    visual_stop: Option<usize>,
}
impl Editor {
    pub fn new(text: String) -> Self {
        let cursor = text.len();
        Self {
            text,
            cursor,
            preedit: None,
            visual_stop: None,
        }
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn cursor(&self) -> usize {
        self.cursor
    }
    pub fn preedit(&self) -> Option<&str> {
        self.preedit.as_deref()
    }
    #[cfg(feature = "field")]
    pub(crate) fn visual_stop(&self) -> Option<usize> {
        self.visual_stop
    }
    pub fn set_cursor(&mut self, pos: usize) -> bool {
        if pos != self.text.len() && !self.text.grapheme_indices(true).any(|(i, _)| i == pos) {
            return false;
        }
        self.visual_stop = None;
        self.cursor = pos;
        self.preedit = None;
        true
    }
    #[cfg(feature = "field")]
    pub(crate) fn set_visual_cursor(&mut self, pos: usize, index: usize) -> bool {
        if !self.set_cursor(pos) {
            return false;
        }
        self.visual_stop = Some(index);
        true
    }
    pub fn previous(&mut self) {
        self.visual_stop = None;
        self.preedit = None;
        self.cursor = self.text[..self.cursor]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i);
    }
    pub fn next(&mut self) {
        self.visual_stop = None;
        self.preedit = None;
        if let Some(g) = self.text[self.cursor..].graphemes(true).next() {
            self.cursor += g.len();
        }
    }
    /// Move one grapheme boundary in on-screen order, retaining the caret's affinity at run edges.
    pub fn move_visual(&mut self, right: bool) {
        let stops = visual_carets(&self.text);
        let Some(i) = self
            .visual_stop
            .filter(|&i| stops.get(i).is_some_and(|&pos| pos == self.cursor))
            .or_else(|| stops.iter().position(|&pos| pos == self.cursor))
        else {
            return;
        };
        let next = if right {
            (i + 1).min(stops.len() - 1)
        } else {
            i.saturating_sub(1)
        };
        self.visual_stop = Some(next);
        self.cursor = stops[next];
        self.preedit = None;
    }
    pub fn backspace(&mut self) {
        if self.preedit.take().is_some() {
            return;
        }
        let end = self.cursor;
        self.previous();
        self.text.replace_range(self.cursor..end, "");
        self.snap_forward();
    }
    pub fn compose(&mut self, s: &str) {
        self.preedit = Some(String::from(s));
    }
    pub fn cancel(&mut self) {
        self.preedit = None;
    }
    pub fn commit(&mut self, s: &str) {
        self.visual_stop = None;
        self.preedit = None;
        self.text.insert_str(self.cursor, s);
        self.cursor += s.len();
        self.snap_forward();
    }
    fn snap_forward(&mut self) {
        self.cursor = self
            .text
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .find(|&i| i >= self.cursor)
            .unwrap_or(self.text.len());
    }
}
/// Visit caret edges in drawing order. A step inside a run crosses a logical grapheme.
pub(crate) fn visit_visual_carets(text: &str, mut emit: impl FnMut(usize, Option<usize>)) {
    let bidi = BidiInfo::new(text, None);
    let boundaries: Vec<_> = text
        .grapheme_indices(true)
        .map(|(i, _)| i)
        .chain(core::iter::once(text.len()))
        .collect();
    let mut previous = None;
    let mut edge = |pos, crossed| {
        if previous != Some(pos) {
            emit(pos, crossed);
            previous = Some(pos);
        }
    };
    for p in &bidi.paragraphs {
        let (levels, runs) = bidi.visual_runs(p, p.range.clone());
        for run in runs {
            if run.is_empty() {
                continue;
            }
            let lo = boundaries.partition_point(|&i| i < run.start);
            let hi = boundaries.partition_point(|&i| i <= run.end);
            if lo == hi {
                continue;
            }
            if levels[run.start].is_rtl() {
                edge(boundaries[hi - 1], None);
                for i in (lo..hi - 1).rev() {
                    edge(boundaries[i], Some(i));
                }
            } else {
                edge(boundaries[lo], None);
                for i in lo..hi - 1 {
                    edge(boundaries[i + 1], Some(i));
                }
            }
        }
    }
    if previous.is_none() {
        emit(0, None);
    }
}
/// UTF-8 caret offsets in visual order, with an entry for each edge of a directional run.
pub fn visual_carets(text: &str) -> Vec<usize> {
    let mut result = Vec::new();
    visit_visual_carets(text, |offset, _| result.push(offset));
    result
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Glyph {
    pub id: u16,
    pub cluster: usize,
    pub advance: i32,
    pub x_offset: i32,
    pub y_offset: i32,
}
pub struct ShapingFont<'a> {
    font: FontRef<'a>,
    data: ShaperData,
    pub(crate) cmap: ttf_parser::Face<'a>,
}
impl<'a> ShapingFont<'a> {
    pub fn from_bytes(bytes: &'a [u8], index: u32) -> Option<Self> {
        let font = FontRef::from_index(bytes, index).ok()?;
        let data = ShaperData::new(&font);
        Some(Self {
            font,
            data,
            cmap: ttf_parser::Face::parse(bytes, index).ok()?,
        })
    }
}
fn probe_cluster_script(cluster: &str, buf: &mut UnicodeBuffer) -> Option<Script> {
    if cluster.is_ascii() {
        return cluster
            .bytes()
            .any(|b| b.is_ascii_alphabetic())
            .then_some(script::LATIN);
    }
    buf.clear();
    buf.push_str(cluster);
    buf.guess_segment_properties();
    let s = buf.script();
    if matches!(s, script::COMMON | script::INHERITED | script::UNKNOWN) {
        None
    } else {
        Some(s)
    }
}

/// Shape one paragraph in visual order. Positions are in caller-selected units per em.
/// Each callback receives the font index needed for glyph-ID raster lookup.
pub fn shape_paragraph(
    text: &str,
    fonts: &[ShapingFont<'_>],
    scale: i32,
    emit: impl FnMut(usize, Glyph),
) {
    shape_paragraph_with_level(text, None, fonts, scale, emit);
}

fn shape_paragraph_with_level(
    text: &str,
    default_level: Option<unicode_bidi::Level>,
    fonts: &[ShapingFont<'_>],
    scale: i32,
    mut emit: impl FnMut(usize, Glyph),
) {
    let Some(first) = fonts.first() else { return };
    let bidi = BidiInfo::new(text, default_level);
    let mut buffer = UnicodeBuffer::new();
    for paragraph in &bidi.paragraphs {
        let (levels, runs) = bidi.visual_runs(paragraph, paragraph.range.clone());
        let mut last_active_font: Option<usize> = None;
        for range in runs {
            if range.is_empty() {
                continue;
            }
            let rtl = levels[range.start].is_rtl();
            let mut spans: Vec<(Range<usize>, Script, usize)> = Vec::new();
            let mut previous = script::COMMON;
            for (offset, cluster) in text[range.clone()].grapheme_indices(true) {
                let raw_sc = probe_cluster_script(cluster, &mut buffer);
                let sc = raw_sc.unwrap_or(previous);
                previous = sc;
                let start = range.start + offset;
                let matches_font = |f: &ShapingFont<'_>| {
                    cluster
                        .chars()
                        .filter(|c| !matches!(*c, '\u{200C}' | '\u{200D}' | '\u{FE0F}'))
                        .all(|c| f.cmap.glyph_index(c).is_some())
                };
                let font = if raw_sc.is_none()
                    && let Some(prev_font) = spans.last().map(|&(_, _, pf)| pf).or(last_active_font)
                    && matches_font(&fonts[prev_font])
                {
                    prev_font
                } else {
                    fonts.iter().position(matches_font).unwrap_or(0)
                };
                if let Some((span, last_script, last_font)) = spans.last_mut()
                    && *last_font == font
                    && (*last_script == sc || *last_script == script::COMMON)
                {
                    *last_script = sc;
                    span.end = start + cluster.len();
                } else {
                    spans.push((start..start + cluster.len(), sc, font));
                }
            }
            if let Some(&(_, _, pf)) = spans.last() {
                last_active_font = Some(pf);
            }
            if rtl {
                spans.reverse();
            }
            for (span, _, font_index) in spans {
                let f = fonts.get(font_index).unwrap_or(first);
                let shaper = f.data.shaper(&f.font).build();
                buffer.clear();
                buffer.push_str(&text[span.clone()]);
                buffer.set_direction(if rtl {
                    Direction::RightToLeft
                } else {
                    Direction::LeftToRight
                });
                buffer.guess_segment_properties();
                let shaped = shaper.shape(buffer, ShapeOptions::new().scale(Some(scale)));
                for (info, pos) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
                    emit(
                        font_index,
                        Glyph {
                            id: info.glyph_id as u16,
                            cluster: span.start + info.cluster as usize,
                            advance: pos.x_advance,
                            x_offset: pos.x_offset,
                            y_offset: pos.y_offset,
                        },
                    );
                }
                buffer = shaped.clear();
            }
        }
    }
}

/// Horizontal line alignment for [`shape_paragraph_wrapped`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ParagraphAlign {
    /// Align LTR paragraphs to `x = 0` and RTL paragraphs to `max_width - line_w` (when `max_width < i32::MAX`).
    #[default]
    Auto,
    Left,
    Center,
    Right,
}

/// Wrapping and truncation configuration for [`shape_paragraph_wrapped`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParagraphOptions {
    pub max_width: i32,
    pub max_lines: u8,
    pub ellipsis: EllipsisMode,
    pub wrap: WrapMode,
    pub align: ParagraphAlign,
}

impl Default for ParagraphOptions {
    fn default() -> Self {
        Self {
            max_width: i32::MAX,
            max_lines: 0,
            ellipsis: EllipsisMode::End,
            wrap: WrapMode::Word,
            align: ParagraphAlign::Auto,
        }
    }
}

/// Shaped glyph output with wrapped line index, horizontal pen position, and base direction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShapedLineGlyph {
    pub line: u16,
    pub x: i32,
    pub rtl_line: bool,
    pub font_index: usize,
    pub glyph: Glyph,
}

fn shape_width_only_spaced(
    text: &str,
    fonts: &[ShapingFont<'_>],
    scale: i32,
    letter_spacing: i8,
    default_level: Option<unicode_bidi::Level>,
) -> i32 {
    let mut pen = 0i32;
    let mut prev_cluster: Option<usize> = None;
    let extra = i32::from(letter_spacing);
    shape_paragraph_with_level(text, default_level, fonts, scale, |_, g| {
        if extra != 0 && prev_cluster.is_some_and(|c| c != g.cluster) {
            pen = pen.saturating_add(extra).max(0);
        }
        prev_cluster = Some(g.cluster);
        pen = pen.saturating_add(g.advance);
    });
    pen
}

fn shape_measure_width_spaced(
    text: &str,
    fonts: &[ShapingFont<'_>],
    scale: i32,
    letter_spacing: i8,
    default_level: Option<unicode_bidi::Level>,
) -> (i32, Vec<(usize, Glyph, i32)>) {
    let mut glyphs = Vec::new();
    let mut pen = 0i32;
    let mut prev_cluster: Option<usize> = None;
    let extra = i32::from(letter_spacing);
    shape_paragraph_with_level(text, default_level, fonts, scale, |font_index, g| {
        if extra != 0 && prev_cluster.is_some_and(|c| c != g.cluster) {
            pen = pen.saturating_add(extra).max(0);
        }
        prev_cluster = Some(g.cluster);
        let x = pen;
        pen = pen.saturating_add(g.advance);
        glyphs.push((font_index, g, x));
    });
    (pen, glyphs)
}

fn choose_ellipsis_str(fonts: &[ShapingFont<'_>]) -> &'static str {
    if fonts
        .iter()
        .any(|f| f.cmap.glyph_index('\u{2026}').is_some())
    {
        "\u{2026}"
    } else if fonts.iter().any(|f| f.cmap.glyph_index('.').is_some()) {
        "..."
    } else {
        "\u{2026}"
    }
}

fn is_kinsoku_no_start(g: &str) -> bool {
    matches!(
        g.chars().next(),
        Some(
            '。' | '，'
                | '、'
                | '．'
                | '：'
                | '；'
                | '！'
                | '？'
                | '）'
                | '】'
                | '」'
                | '』'
                | '》'
                | ','
                | '.'
                | '!'
                | '?'
                | ')'
                | ']'
                | ':'
                | ';'
        )
    )
}

fn is_kinsoku_no_end(g: &str) -> bool {
    matches!(
        g.chars().next(),
        Some('（' | '【' | '「' | '『' | '《' | '(' | '[')
    )
}

fn is_cjk_breakable(c: char) -> bool {
    let cp = c as u32;
    matches!(
        cp,
        0x3000..=0x303F
            | 0x3040..=0x30FF
            | 0x3100..=0x312F
            | 0x31F0..=0x31FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xAC00..=0xD7AF
            | 0xF900..=0xFAFF
            | 0xFF01..=0xFF60
            | 0x20000..=0x2FA1F
    )
}

fn grapheme_bounds(slice: &str) -> Vec<(usize, usize, bool)> {
    let mut bounds: Vec<(usize, usize, bool)> = Vec::new();
    for (start, g) in slice.grapheme_indices(true) {
        let is_cjk = g.chars().next().is_some_and(is_cjk_breakable);
        if is_cjk
            && !is_kinsoku_no_start(g)
            && let Some(prev) = bounds.last_mut()
            && !is_kinsoku_no_end(&slice[prev.0..prev.1])
        {
            prev.2 = true;
        }
        let is_brk =
            g == " " || g == "\t" || g == "-" || g == "/" || (!is_kinsoku_no_end(g) && is_cjk);
        bounds.push((start, start + g.len(), is_brk));
    }
    bounds
}

fn find_grapheme_fit(
    slice: &str,
    max_width: i32,
    fonts: &[ShapingFont<'_>],
    scale: i32,
    letter_spacing: i8,
    default_level: Option<unicode_bidi::Level>,
) -> (Vec<(usize, usize, bool)>, usize) {
    let bounds = grapheme_bounds(slice);
    if bounds.is_empty() {
        return (bounds, 0);
    }
    let full_w = shape_width_only_spaced(slice, fonts, scale, letter_spacing, default_level);
    if full_w <= max_width {
        let len = bounds.len();
        return (bounds, len);
    }
    let mut lo = 1usize;
    let mut hi = bounds.len();
    let mut best = 1usize;
    while lo <= hi {
        let mid = (lo + hi) / 2;
        let w = shape_width_only_spaced(
            &slice[..bounds[mid - 1].1],
            fonts,
            scale,
            letter_spacing,
            default_level,
        );
        if w <= max_width {
            best = mid;
            lo = mid + 1;
        } else {
            if mid <= 1 {
                break;
            }
            hi = mid - 1;
        }
    }
    (bounds, best)
}

#[allow(clippy::too_many_arguments)]
fn shape_ellipsis_line(
    slice: &str,
    mode: EllipsisMode,
    wrap: WrapMode,
    force_end: bool,
    max_width: i32,
    fonts: &[ShapingFont<'_>],
    scale: i32,
    letter_spacing: i8,
    line_byte_off: usize,
    known_full_w: Option<i32>,
    default_level: Option<unicode_bidi::Level>,
) -> Vec<(usize, Glyph, i32)> {
    let eff_mode = if force_end && matches!(mode, EllipsisMode::Start | EllipsisMode::Middle) {
        EllipsisMode::End
    } else {
        mode
    };
    if !eff_mode.is_enabled() {
        let (bounds, fit_cnt) = find_grapheme_fit(
            slice,
            max_width,
            fonts,
            scale,
            letter_spacing,
            default_level,
        );
        if bounds.is_empty() {
            return Vec::new();
        }
        let mut end_b = bounds[fit_cnt.max(1) - 1].1;
        if wrap == WrapMode::Word
            && fit_cnt < bounds.len()
            && let Some(brk_idx) = (0..fit_cnt).rfind(|&i| {
                bounds[i].2
                    && !bounds
                        .get(i + 1)
                        .is_some_and(|nx| is_kinsoku_no_start(&slice[nx.0..nx.1]))
            })
        {
            let brk_str = &slice[bounds[brk_idx].0..bounds[brk_idx].1];
            if brk_str == " " || brk_str == "\t" {
                let le = slice[..bounds[brk_idx].0]
                    .trim_end_matches([' ', '\t'])
                    .len();
                if le > 0 {
                    end_b = le;
                }
            } else {
                end_b = bounds[brk_idx].1;
            }
        }
        let (_, mut glyphs) = shape_measure_width_spaced(
            &slice[..end_b],
            fonts,
            scale,
            letter_spacing,
            default_level,
        );
        for (_, g, _) in &mut glyphs {
            g.cluster += line_byte_off;
        }
        return glyphs;
    }

    let ell = choose_ellipsis_str(fonts);
    let ell_w = shape_width_only_spaced(ell, fonts, scale, letter_spacing, default_level);
    if ell_w > max_width {
        return Vec::new();
    }
    let full_w = known_full_w.unwrap_or_else(|| {
        shape_width_only_spaced(slice, fonts, scale, letter_spacing, default_level)
    });
    let mut cand = String::with_capacity(slice.len() + ell.len());
    if force_end && full_w <= max_width {
        cand.clear();
        let pre = slice.trim_end_matches([' ', '\t']);
        cand.push_str(pre);
        cand.push_str(ell);
        let (w, mut glyphs) =
            shape_measure_width_spaced(&cand, fonts, scale, letter_spacing, default_level);
        if w <= max_width {
            for (_, g, _) in &mut glyphs {
                let mapped = if g.cluster < pre.len() {
                    g.cluster
                } else {
                    pre.len()
                };
                g.cluster = line_byte_off + mapped;
            }
            return glyphs;
        }
    }

    let bounds = grapheme_bounds(slice);
    let n = bounds.len();
    let mut out_glyphs = match eff_mode {
        EllipsisMode::None => Vec::new(),
        EllipsisMode::End => {
            let mut lo = 0usize;
            let mut hi = n;
            let mut best_k = 0usize;
            while lo <= hi {
                let mid = (lo + hi) / 2;
                let pre = if mid == 0 {
                    ""
                } else {
                    slice[..bounds[mid - 1].1].trim_end_matches([' ', '\t'])
                };
                cand.clear();
                cand.push_str(pre);
                cand.push_str(ell);
                let w = shape_width_only_spaced(&cand, fonts, scale, letter_spacing, default_level);
                if w <= max_width {
                    best_k = mid;
                    lo = mid + 1;
                } else {
                    if mid == 0 {
                        break;
                    }
                    hi = mid - 1;
                }
            }
            let pre = if best_k == 0 {
                ""
            } else {
                slice[..bounds[best_k - 1].1].trim_end_matches([' ', '\t'])
            };
            cand.clear();
            cand.push_str(pre);
            cand.push_str(ell);
            let mut glyphs =
                shape_measure_width_spaced(&cand, fonts, scale, letter_spacing, default_level).1;
            for (_, g, _) in &mut glyphs {
                let mapped = if g.cluster < pre.len() {
                    g.cluster
                } else {
                    pre.len()
                };
                g.cluster = line_byte_off + mapped;
            }
            glyphs
        }
        EllipsisMode::Start => {
            let mut lo = 0usize;
            let mut hi = n;
            let mut best_k = 0usize;
            while lo <= hi {
                let mid = (lo + hi) / 2;
                let suf = if mid == 0 {
                    ""
                } else {
                    slice[bounds[n - mid].0..].trim_start_matches([' ', '\t'])
                };
                cand.clear();
                cand.push_str(ell);
                cand.push_str(suf);
                let w = shape_width_only_spaced(&cand, fonts, scale, letter_spacing, default_level);
                if w <= max_width {
                    best_k = mid;
                    lo = mid + 1;
                } else {
                    if mid == 0 {
                        break;
                    }
                    hi = mid - 1;
                }
            }
            let (suf, suf_src_start) = if best_k == 0 {
                ("", 0)
            } else {
                let raw_start = bounds[n - best_k].0;
                let trimmed = slice[raw_start..].trim_start_matches([' ', '\t']);
                let trimmed_off = slice[raw_start..].len() - trimmed.len();
                (trimmed, raw_start + trimmed_off)
            };
            cand.clear();
            cand.push_str(ell);
            cand.push_str(suf);
            let mut glyphs =
                shape_measure_width_spaced(&cand, fonts, scale, letter_spacing, default_level).1;
            for (_, g, _) in &mut glyphs {
                let mapped = if g.cluster < ell.len() {
                    0
                } else {
                    suf_src_start + (g.cluster - ell.len()).min(suf.len())
                };
                g.cluster = line_byte_off + mapped;
            }
            glyphs
        }
        EllipsisMode::Middle => {
            let half_budget = max_width / 2;
            let mut lo = 0usize;
            let mut hi = n;
            let mut best_pre = 0usize;
            while lo <= hi {
                let mid = (lo + hi) / 2;
                let pre = if mid == 0 {
                    ""
                } else {
                    slice[..bounds[mid - 1].1].trim_end_matches([' ', '\t'])
                };
                cand.clear();
                cand.push_str(pre);
                cand.push_str(ell);
                let w = shape_width_only_spaced(&cand, fonts, scale, letter_spacing, default_level);
                if w <= half_budget.max(ell_w) {
                    best_pre = mid;
                    lo = mid + 1;
                } else {
                    if mid == 0 {
                        break;
                    }
                    hi = mid - 1;
                }
            }
            let pre = if best_pre == 0 {
                ""
            } else {
                slice[..bounds[best_pre - 1].1].trim_end_matches([' ', '\t'])
            };
            let max_suf_cnt = n.saturating_sub(best_pre);
            let mut lo_s = 0usize;
            let mut hi_s = max_suf_cnt;
            let mut best_suf = 0usize;
            while lo_s <= hi_s {
                let mid = (lo_s + hi_s) / 2;
                let suf = if mid == 0 {
                    ""
                } else {
                    slice[bounds[n - mid].0..].trim_start_matches([' ', '\t'])
                };
                cand.clear();
                cand.push_str(pre);
                cand.push_str(ell);
                cand.push_str(suf);
                let w = shape_width_only_spaced(&cand, fonts, scale, letter_spacing, default_level);
                if w <= max_width {
                    best_suf = mid;
                    lo_s = mid + 1;
                } else {
                    if mid == 0 {
                        break;
                    }
                    hi_s = mid - 1;
                }
            }
            let (suf, suf_src_start) = if best_suf == 0 {
                ("", pre.len())
            } else {
                let raw_start = bounds[n - best_suf].0;
                let trimmed = slice[raw_start..].trim_start_matches([' ', '\t']);
                let trimmed_off = slice[raw_start..].len() - trimmed.len();
                (trimmed, raw_start + trimmed_off)
            };
            cand.clear();
            cand.push_str(pre);
            cand.push_str(ell);
            cand.push_str(suf);
            let mut glyphs =
                shape_measure_width_spaced(&cand, fonts, scale, letter_spacing, default_level).1;
            let ell_end = pre.len() + ell.len();
            for (_, g, _) in &mut glyphs {
                let mapped = if g.cluster < pre.len() {
                    g.cluster
                } else if g.cluster < ell_end {
                    pre.len()
                } else {
                    suf_src_start + (g.cluster - ell_end).min(suf.len())
                };
                g.cluster = line_byte_off + mapped;
            }
            glyphs
        }
    };
    let _ = &mut out_glyphs;
    out_glyphs
}

/// Shape complex-script and BiDi paragraphs with cluster-preserving wrapping and directional ellipsis.
/// Returns the total visual line count emitted.
pub fn shape_paragraph_wrapped(
    text: &str,
    fonts: &[ShapingFont<'_>],
    scale: i32,
    opts: ParagraphOptions,
    emit: impl FnMut(ShapedLineGlyph),
) -> u16 {
    shape_paragraph_wrapped_spaced(text, fonts, scale, opts, 0, false, emit)
}

fn shape_paragraph_wrapped_spaced(
    text: &str,
    fonts: &[ShapingFont<'_>],
    scale: i32,
    opts: ParagraphOptions,
    letter_spacing: i8,
    paragraph_end: bool,
    mut emit: impl FnMut(ShapedLineGlyph),
) -> u16 {
    if fonts.is_empty() || text.is_empty() || opts.max_width <= 0 {
        return 0;
    }
    let max_lines = if opts.max_lines == 0 {
        u16::MAX
    } else {
        u16::from(opts.max_lines)
    };

    let mut logical_paras: Vec<(usize, usize)> = Vec::new();
    let bytes = text.as_bytes();
    let mut start = 0usize;
    let mut idx = 0usize;
    while idx < bytes.len() {
        if bytes[idx] == b'\r' {
            logical_paras.push((start, idx));
            idx += 1;
            if idx < bytes.len() && bytes[idx] == b'\n' {
                idx += 1;
            }
            start = idx;
        } else if bytes[idx] == b'\n' {
            logical_paras.push((start, idx));
            idx += 1;
            start = idx;
        } else {
            idx += 1;
        }
    }
    if start <= bytes.len() {
        logical_paras.push((start, bytes.len()));
    }

    let align_offset = |glyphs: &[(usize, Glyph, i32)], rtl_line: bool| -> i32 {
        if opts.max_width >= (u32::MAX / 8) as i32 {
            return 0;
        }
        let line_w = glyphs
            .iter()
            .map(|(_, g, x)| x.saturating_add(g.advance))
            .max()
            .unwrap_or(0)
            .max(0);
        let avail = opts.max_width.saturating_sub(line_w).max(0);
        match opts.align {
            ParagraphAlign::Left => 0,
            ParagraphAlign::Right if rtl_line && paragraph_end => 0,
            ParagraphAlign::Right => avail,
            ParagraphAlign::Center => avail / 2,
            ParagraphAlign::Auto => {
                if rtl_line {
                    avail
                } else {
                    0
                }
            }
        }
    };

    let mut line_idx = 0u16;
    for (p_idx, &(p_start, p_end)) in logical_paras.iter().enumerate() {
        if line_idx >= max_lines {
            break;
        }
        let para_str = &text[p_start..p_end];
        let bidi_para = BidiInfo::new(para_str, None);
        let para_level = bidi_para.paragraphs.first().map(|p| p.level);
        let rtl_line = para_level.is_some_and(|l| l.is_rtl());

        let mut off = 0usize;
        loop {
            let is_last_allowed = line_idx + 1 == max_lines;
            let rest = &para_str[off..];
            let has_following_para = p_idx + 1 < logical_paras.len();
            let eff_rest = if opts.wrap == WrapMode::Word && is_last_allowed && !has_following_para
            {
                let trimmed = rest.trim_end_matches([' ', '\t']);
                if trimmed.is_empty() { rest } else { trimmed }
            } else {
                rest
            };
            let (full_w, full_glyphs) =
                shape_measure_width_spaced(eff_rest, fonts, scale, letter_spacing, para_level);

            if opts.wrap == WrapMode::None {
                let overflow_w = full_w > opts.max_width;
                let overflow_h = is_last_allowed && has_following_para;
                if (overflow_w || overflow_h) && opts.ellipsis.is_enabled() {
                    let glyphs = shape_ellipsis_line(
                        rest,
                        opts.ellipsis,
                        opts.wrap,
                        !overflow_w && overflow_h,
                        opts.max_width,
                        fonts,
                        scale,
                        letter_spacing,
                        p_start + off,
                        Some(full_w),
                        para_level,
                    );
                    let x_off = align_offset(&glyphs, rtl_line);
                    for (fi, g, x) in glyphs {
                        emit(ShapedLineGlyph {
                            line: line_idx,
                            x: x.saturating_add(x_off),
                            rtl_line,
                            font_index: fi,
                            glyph: g,
                        });
                    }
                } else if !overflow_w {
                    let x_off = align_offset(&full_glyphs, rtl_line);
                    for (fi, mut g, x) in full_glyphs {
                        g.cluster += p_start + off;
                        emit(ShapedLineGlyph {
                            line: line_idx,
                            x: x.saturating_add(x_off),
                            rtl_line,
                            font_index: fi,
                            glyph: g,
                        });
                    }
                } else {
                    let (bounds, fit_cnt) = find_grapheme_fit(
                        rest,
                        opts.max_width,
                        fonts,
                        scale,
                        letter_spacing,
                        para_level,
                    );
                    let end_b = if bounds.is_empty() {
                        0
                    } else {
                        bounds[fit_cnt.max(1) - 1].1
                    };
                    let (_, glyphs) = shape_measure_width_spaced(
                        &rest[..end_b],
                        fonts,
                        scale,
                        letter_spacing,
                        para_level,
                    );
                    let x_off = align_offset(&glyphs, rtl_line);
                    for (fi, mut g, x) in glyphs {
                        g.cluster += p_start + off;
                        emit(ShapedLineGlyph {
                            line: line_idx,
                            x: x.saturating_add(x_off),
                            rtl_line,
                            font_index: fi,
                            glyph: g,
                        });
                    }
                }
                line_idx += 1;
                break;
            }

            if full_w <= opts.max_width && !(is_last_allowed && has_following_para) {
                let x_off = align_offset(&full_glyphs, rtl_line);
                for (fi, mut g, x) in full_glyphs {
                    g.cluster += p_start + off;
                    emit(ShapedLineGlyph {
                        line: line_idx,
                        x: x.saturating_add(x_off),
                        rtl_line,
                        font_index: fi,
                        glyph: g,
                    });
                }
                line_idx += 1;
                break;
            }

            if is_last_allowed && (full_w > opts.max_width || has_following_para) {
                let glyphs = shape_ellipsis_line(
                    rest,
                    opts.ellipsis,
                    opts.wrap,
                    full_w <= opts.max_width && has_following_para,
                    opts.max_width,
                    fonts,
                    scale,
                    letter_spacing,
                    p_start + off,
                    Some(full_w),
                    para_level,
                );
                let x_off = align_offset(&glyphs, rtl_line);
                for (fi, g, x) in glyphs {
                    emit(ShapedLineGlyph {
                        line: line_idx,
                        x: x.saturating_add(x_off),
                        rtl_line,
                        font_index: fi,
                        glyph: g,
                    });
                }
                line_idx += 1;
                break;
            }

            let (bounds, fit_cnt) = find_grapheme_fit(
                rest,
                opts.max_width,
                fonts,
                scale,
                letter_spacing,
                para_level,
            );
            if bounds.is_empty() {
                break;
            }
            let (line_end, next_off) = if fit_cnt >= bounds.len() {
                (rest.len(), rest.len())
            } else if opts.wrap == WrapMode::Word {
                if let Some(brk_idx) = (0..fit_cnt).rfind(|&i| {
                    bounds[i].2
                        && !bounds
                            .get(i + 1)
                            .is_some_and(|nx| is_kinsoku_no_start(&rest[nx.0..nx.1]))
                }) {
                    let brk_str = &rest[bounds[brk_idx].0..bounds[brk_idx].1];
                    if brk_str == " " || brk_str == "\t" {
                        let le = rest[..bounds[brk_idx].0]
                            .trim_end_matches([' ', '\t'])
                            .len();
                        let mut nx = bounds[brk_idx].1;
                        while nx < rest.len() && matches!(rest.as_bytes()[nx], b' ' | b'\t') {
                            nx += 1;
                        }
                        if le > 0 {
                            (le, nx)
                        } else {
                            (bounds[fit_cnt - 1].1, bounds[fit_cnt - 1].1)
                        }
                    } else {
                        (bounds[brk_idx].1, bounds[brk_idx].1)
                    }
                } else {
                    (bounds[fit_cnt - 1].1, bounds[fit_cnt - 1].1)
                }
            } else {
                (bounds[fit_cnt - 1].1, bounds[fit_cnt - 1].1)
            };

            let (_, glyphs) = shape_measure_width_spaced(
                &rest[..line_end],
                fonts,
                scale,
                letter_spacing,
                para_level,
            );
            let x_off = align_offset(&glyphs, rtl_line);
            for (fi, mut g, x) in glyphs {
                g.cluster += p_start + off;
                emit(ShapedLineGlyph {
                    line: line_idx,
                    x: x.saturating_add(x_off),
                    rtl_line,
                    font_index: fi,
                    glyph: g,
                });
            }
            line_idx += 1;
            off += next_off.max(1);
            if off >= para_str.len() || line_idx >= max_lines {
                break;
            }
        }
    }
    line_idx
}

/// Unified shaped TrueType/OpenType font provider implementing [`FontProvider`](liuli_text::FontProvider)
/// and [`TextMeasurer`](liuli_core::layout::TextMeasurer) for standard UI widgets.
pub struct ShapedFontSet<'a> {
    fonts: Vec<ShapingFont<'a>>,
    slot_px: [u16; liuli_core::capacity::FONT_SLOTS],
    pixel_budget: usize,
    cache: core::cell::RefCell<crate::glyphs::GlyphCache>,
    uncached_glyph: core::cell::RefCell<Option<((usize, u16, u16), crate::glyphs::CachedGlyph)>>,
}

impl<'a> ShapedFontSet<'a> {
    pub fn new(fonts: Vec<ShapingFont<'a>>, cache_bytes: usize) -> Self {
        let defaults = [16u16, 12, 20, 28];
        let mut slot_px = [16u16; liuli_core::capacity::FONT_SLOTS];
        let n = defaults.len().min(slot_px.len());
        slot_px[..n].copy_from_slice(&defaults[..n]);
        Self {
            fonts,
            slot_px,
            pixel_budget: 65_536,
            cache: core::cell::RefCell::new(crate::glyphs::GlyphCache::new(cache_bytes)),
            uncached_glyph: core::cell::RefCell::new(None),
        }
    }

    pub fn with_slot_px(mut self, slot: liuli_core::view::FontId, px: u16) -> Self {
        if let Some(s) = self.slot_px.get_mut(usize::from(slot.0)) {
            *s = px.max(1);
        }
        self
    }

    pub fn with_pixel_budget(mut self, pixel_budget: usize) -> Self {
        self.pixel_budget = pixel_budget.max(1);
        self
    }

    pub fn clear_cache(&self) {
        self.cache.borrow_mut().clear();
    }

    fn px_for(&self, slot: liuli_core::view::FontId) -> u16 {
        self.slot_px
            .get(usize::from(slot.0))
            .copied()
            .unwrap_or_else(|| self.slot_px.first().copied().unwrap_or(16))
            .max(1)
    }

    fn face_metrics(&self, slot: liuli_core::view::FontId) -> (i16, u16, u16, u32) {
        let px = self.px_for(slot);
        let Some(face) = self.fonts.first().map(|f| &f.cmap) else {
            return (px as i16, 0, 0, u32::from(px));
        };
        let upem = i32::from(face.units_per_em().max(1));
        let asc = ((i32::from(face.ascender()) * i32::from(px) + upem - 1) / upem)
            .clamp(1, i32::from(i16::MAX)) as i16;
        let desc = ((-i32::from(face.descender()) * i32::from(px) + upem - 1) / upem)
            .clamp(0, i32::from(u16::MAX)) as u16;
        let gap = ((i32::from(face.line_gap()) * i32::from(px) + upem - 1) / upem)
            .clamp(0, i32::from(u16::MAX)) as u16;
        let lh = (asc.max(0) as u32)
            .saturating_add(u32::from(desc))
            .saturating_add(u32::from(gap))
            .max(1);
        (asc, desc, gap, lh)
    }
}

impl liuli_text::FontProvider for ShapedFontSet<'_> {
    type Error = crate::glyphs::GlyphError;

    fn line_height(&self, slot: liuli_core::view::FontId) -> u32 {
        self.face_metrics(slot).3
    }

    fn ascent(&self, slot: liuli_core::view::FontId) -> i16 {
        self.face_metrics(slot).0
    }

    fn descent(&self, slot: liuli_core::view::FontId) -> u16 {
        self.face_metrics(slot).1
    }

    fn line_gap(&self, slot: liuli_core::view::FontId) -> u16 {
        self.face_metrics(slot).2
    }

    fn has_kerning(&self, _: liuli_core::view::FontId) -> bool {
        false
    }

    fn kerning(&self, _: liuli_core::view::FontId, _: char, _: char) -> Result<i16, Self::Error> {
        Ok(0)
    }

    fn resolve_char(
        &self,
        _: liuli_core::view::FontId,
        _: char,
    ) -> Result<liuli_text::ResolvedGlyph, Self::Error> {
        Err(crate::glyphs::GlyphError::MissingGlyph)
    }

    fn with_glyph_bytes<R>(
        &self,
        slot: liuli_core::view::FontId,
        _: bool,
        metrics: liuli_text::GlyphMetrics,
        f: impl FnOnce(&[u8], liuli_text::GlyphEncoding) -> R,
    ) -> Result<R, Self::Error> {
        let font_idx = (metrics.data_offset >> 16) as usize;
        let glyph_id = (metrics.data_offset & 0xFFFF) as u16;
        let px = self.px_for(slot);
        let font = self
            .fonts
            .get(font_idx)
            .ok_or(crate::glyphs::GlyphError::MissingGlyph)?;
        let mut cache = self.cache.borrow_mut();
        if let Some(cached) =
            cache.raster_glyph_cached(font_idx, font, glyph_id, px, self.pixel_budget)?
        {
            return Ok(f(&cached.data, liuli_text::GlyphEncoding::Raw));
        }
        drop(cache);
        let key = (font_idx, glyph_id, px);
        let mut uncached = self.uncached_glyph.borrow_mut();
        if !uncached.as_ref().is_some_and(|(k, _)| *k == key) {
            *uncached = crate::glyphs::GlyphCache::raster_glyph_direct(
                font,
                glyph_id,
                px,
                self.pixel_budget,
            )?
            .map(|g| (key, g));
        }
        if let Some((_, g)) = uncached.as_ref() {
            Ok(f(&g.data, liuli_text::GlyphEncoding::Raw))
        } else {
            Ok(f(&[], liuli_text::GlyphEncoding::Raw))
        }
    }

    fn clear_caches(&self) {
        self.clear_cache();
        *self.uncached_glyph.borrow_mut() = None;
    }

    fn visit_shaped_events(
        &self,
        slot: liuli_core::view::FontId,
        text: &str,
        opts: liuli_text::TextLayoutOptions,
        style: liuli_text::ProviderLayoutStyle,
        on_event: &mut dyn FnMut(liuli_text::ProviderLayoutEvent),
    ) -> Option<Result<liuli_core::layout::TextMeasureOut, Self::Error>> {
        self.visit_shaped_events_with_resolved_align(slot, text, opts, style, false, on_event)
    }
    fn visit_shaped_events_with_resolved_align(
        &self,
        slot: liuli_core::view::FontId,
        text: &str,
        opts: liuli_text::TextLayoutOptions,
        style: liuli_text::ProviderLayoutStyle,
        resolved: bool,
        on_event: &mut dyn FnMut(liuli_text::ProviderLayoutEvent),
    ) -> Option<Result<liuli_core::layout::TextMeasureOut, Self::Error>> {
        if self.fonts.is_empty() {
            return Some(Err(crate::glyphs::GlyphError::MissingGlyph));
        }
        let px = self.px_for(slot);
        let (asc, _, _, lh) = self.face_metrics(slot);
        let lh_i64 = i64::from(lh);
        let line_step = (lh_i64 + i64::from(style.line_spacing)).max(1);
        let eff_ellipsis = style.resolved_ellipsis(opts.ellipsis);
        let max_w_i32 = opts.max_width.min(i32::MAX as u32) as i32;

        let mut shaped: Vec<ShapedLineGlyph> = Vec::new();
        let line_count = shape_paragraph_wrapped_spaced(
            text,
            &self.fonts,
            i32::from(px),
            ParagraphOptions {
                max_width: max_w_i32,
                max_lines: opts.max_lines,
                ellipsis: eff_ellipsis,
                wrap: style.wrap,
                align: match opts.align {
                    liuli_core::view::TextAlign::Start if resolved => ParagraphAlign::Left,
                    liuli_core::view::TextAlign::Start => ParagraphAlign::Auto,
                    liuli_core::view::TextAlign::Center => ParagraphAlign::Center,
                    liuli_core::view::TextAlign::End => ParagraphAlign::Right,
                },
            },
            style.letter_spacing,
            !resolved && opts.align == liuli_core::view::TextAlign::End,
            |sg| shaped.push(sg),
        );

        let mut face_over = 0i64;
        for f in &self.fonts {
            let bbox = f.cmap.global_bounding_box();
            let upem = i64::from(f.cmap.units_per_em().max(1));
            let y_max_px = (i64::from(bbox.y_max) * i64::from(px) + upem - 1) / upem;
            let y_min_px = (-i64::from(bbox.y_min) * i64::from(px) + upem - 1) / upem;
            let top_over = y_max_px - i64::from(asc.max(0));
            let bot_over = y_min_px - (lh_i64 - i64::from(asc.max(0)));
            face_over = face_over.max(top_over).max(bot_over);
        }
        let max_y_off = shaped
            .iter()
            .map(|sg| i64::from(sg.glyph.y_offset).abs())
            .max()
            .unwrap_or(0);
        let overhang_pad = (lh_i64 / 2)
            .max(8)
            .max(face_over.saturating_add(max_y_off).saturating_add(2));
        let line_ink_extent = lh_i64.max(line_step) + overhang_pad;

        let mut ink = liuli_core::geometry::Rect::ZERO;
        let mut max_content_w = 0u32;
        let mut line_ink = liuli_core::geometry::Rect::ZERO;
        let mut cur_line: Option<(u16, i32, i32)> = None;
        let flush_line =
            |line_info: Option<(u16, i32, i32)>,
             max_content_w: &mut u32,
             line_ink: liuli_core::geometry::Rect,
             emit: &mut dyn FnMut(liuli_text::ProviderLayoutEvent)| {
                let Some((ln, lx0, lx1)) = line_info else {
                    return;
                };
                // Content tracks need room for glyph bearings beyond the pen advances,
                // including a negative left bearing on right-aligned RTL amounts.
                let mut extent = liuli_core::geometry::Rect::new(
                    lx0,
                    0,
                    lx1.saturating_sub(lx0).max(0) as u32,
                    1,
                );
                if !line_ink.is_empty() {
                    extent = extent.union(liuli_core::geometry::Rect::new(
                        line_ink.x, 0, line_ink.w, 1,
                    ));
                }
                *max_content_w = (*max_content_w).max(extent.w);
                let y_top = i64::from(ln) * line_step;
                let visible = style.vis_y.is_none_or(|(vy0, vy1)| {
                    y_top - overhang_pad < i64::from(vy1)
                        && y_top + line_ink_extent > i64::from(vy0)
                });
                if visible {
                    emit(liuli_text::ProviderLayoutEvent::Line(
                        liuli_text::LineDecor {
                            line: ln,
                            x_start: lx0,
                            x_end: lx1,
                            baseline_y: (y_top + i64::from(asc)) as i32,
                            ascent: asc,
                        },
                    ));
                }
            };

        for sg in shaped {
            let g_start = sg.x;
            let g_end = sg.x.saturating_add(sg.glyph.advance);
            match cur_line {
                Some((ln, lx0, lx1)) if ln == sg.line => {
                    cur_line = Some((ln, lx0.min(g_start), lx1.max(g_end)));
                }
                prev => {
                    flush_line(prev, &mut max_content_w, line_ink, on_event);
                    line_ink = liuli_core::geometry::Rect::ZERO;
                    cur_line = Some((sg.line, g_start, g_end));
                }
            }

            let y_top = i64::from(sg.line) * line_step;
            let visible = style.vis_y.is_none_or(|(vy0, vy1)| {
                y_top - overhang_pad < i64::from(vy1) && y_top + line_ink_extent > i64::from(vy0)
            });
            if !visible {
                continue;
            }
            let baseline = y_top + i64::from(asc);
            let Some(font) = self.fonts.get(sg.font_index) else {
                return Some(Err(crate::glyphs::GlyphError::MissingGlyph));
            };
            let (bx, by, gw, gh) = {
                let mut cache = self.cache.borrow_mut();
                match cache.raster_glyph_cached(
                    sg.font_index,
                    font,
                    sg.glyph.id,
                    px,
                    self.pixel_budget,
                ) {
                    Ok(Some(c)) => (c.left, c.top, c.width, c.height),
                    Ok(None) => {
                        drop(cache);
                        let key = (sg.font_index, sg.glyph.id, px);
                        let mut uncached = self.uncached_glyph.borrow_mut();
                        if !uncached.as_ref().is_some_and(|(k, _)| *k == key) {
                            match crate::glyphs::GlyphCache::raster_glyph_direct(
                                font,
                                sg.glyph.id,
                                px,
                                self.pixel_budget,
                            ) {
                                Ok(opt) => *uncached = opt.map(|g| (key, g)),
                                Err(e) => return Some(Err(e)),
                            }
                        }
                        if let Some((_, g)) = uncached.as_ref() {
                            (g.left, g.top, g.width, g.height)
                        } else {
                            (0, 0, 0, 0)
                        }
                    }
                    Err(e) => return Some(Err(e)),
                }
            };
            let gx =
                sg.x.saturating_add(sg.glyph.x_offset)
                    .saturating_add(i32::from(bx));
            let gy = (baseline as i32)
                .saturating_sub(sg.glyph.y_offset)
                .saturating_sub(i32::from(by));
            let grect = liuli_core::geometry::Rect::new(gx, gy, u32::from(gw), u32::from(gh));
            ink = ink.union(grect);
            line_ink = line_ink.union(grect);
            on_event(liuli_text::ProviderLayoutEvent::Glyph(
                liuli_text::PositionedGlyphMetrics {
                    x: gx,
                    y: gy,
                    line: sg.line,
                    phase: 0,
                    phases: 1,
                    format: liuli_text::GlyphFormat::A4,
                    encoding: liuli_text::GlyphEncoding::Raw,
                    from_fallback: sg.font_index > 0,
                    metrics: liuli_text::GlyphMetrics {
                        unicode: 0,
                        advance: sg.glyph.advance.clamp(0, i32::from(u16::MAX)) as u16,
                        bearing_x: bx,
                        bearing_y: by,
                        width: gw,
                        height: gh,
                        data_offset: ((sg.font_index as u32) << 16) | u32::from(sg.glyph.id),
                    },
                },
            ));
        }
        flush_line(cur_line, &mut max_content_w, line_ink, on_event);

        let total_h = (i64::from(line_count) * line_step).max(0) as u32;
        Some(Ok(liuli_core::layout::TextMeasureOut {
            size: liuli_core::geometry::Size::new(max_content_w.min(opts.max_width), total_h),
            ink,
            lines: line_count,
            cacheable: style.vis_y.is_none(),
        }))
    }
}

impl liuli_core::layout::TextMeasurer for ShapedFontSet<'_> {
    fn shapes_full_runs(&self) -> bool {
        true
    }
    fn line_height(&self, font: liuli_core::view::FontId) -> u32 {
        liuli_text::FontProvider::line_height(self, font)
    }

    fn ascent(&self, font: liuli_core::view::FontId) -> u16 {
        liuli_text::FontProvider::ascent(self, font).max(0) as u16
    }

    fn measure(
        &self,
        text: &str,
        spec: liuli_core::layout::TextMeasureSpec,
    ) -> liuli_core::layout::TextMeasureOut {
        self.measure_with_resolved_align(text, spec, false)
    }

    fn measure_with_resolved_align(
        &self,
        text: &str,
        spec: liuli_core::layout::TextMeasureSpec,
        resolved: bool,
    ) -> liuli_core::layout::TextMeasureOut {
        match liuli_text::layout::visit_layout_events_with_resolved_align(
            self,
            spec.font,
            text,
            liuli_text::TextLayoutOptions {
                max_width: spec.max_width,
                max_lines: spec.max_lines,
                ellipsis: spec.ellipsis.is_enabled(),
                align: spec.align,
            },
            liuli_text::ProviderLayoutStyle {
                wrap: spec.wrap,
                letter_spacing: spec.letter_spacing,
                line_spacing: spec.line_spacing,
                vis_y: None,
                ellipsis_mode: Some(spec.ellipsis),
            },
            resolved,
            |_| {},
        ) {
            Ok(out) => out,
            Err(_) => liuli_core::layout::TextMeasureOut {
                size: liuli_core::geometry::Size::new(
                    0,
                    liuli_text::FontProvider::line_height(self, spec.font),
                ),
                ink: liuli_core::geometry::Rect::ZERO,
                lines: 1,
                cacheable: false,
            },
        }
    }
}
