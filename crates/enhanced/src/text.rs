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
    pub fn set_cursor(&mut self, pos: usize) -> bool {
        if pos != self.text.len() && !self.text.grapheme_indices(true).any(|(i, _)| i == pos) {
            return false;
        }
        self.visual_stop = None;
        self.cursor = pos;
        self.preedit = None;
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
            .filter(|&i| stops.get(i) == Some(&self.cursor))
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
/// UTF-8 caret offsets in visual order, with an entry for each edge of a directional run.
pub fn visual_carets(text: &str) -> Vec<usize> {
    let bidi = BidiInfo::new(text, None);
    let boundaries: Vec<_> = text
        .grapheme_indices(true)
        .map(|(i, _)| i)
        .chain(core::iter::once(text.len()))
        .collect();
    let mut result = Vec::new();
    for p in &bidi.paragraphs {
        let (levels, runs) = bidi.visual_runs(p, p.range.clone());
        for run in runs {
            if run.is_empty() {
                continue;
            }
            let lo = boundaries.partition_point(|&i| i < run.start);
            let hi = boundaries.partition_point(|&i| i <= run.end);
            let edges = &boundaries[lo..hi];
            if levels[run.start].is_rtl() {
                result.extend(edges.iter().rev().copied());
            } else {
                result.extend_from_slice(edges);
            }
        }
    }
    if result.is_empty() {
        result.push(0);
    }
    result.dedup();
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
    mut emit: impl FnMut(usize, Glyph),
) {
    let Some(first) = fonts.first() else { return };
    let bidi = BidiInfo::new(text, None);
    let mut buffer = UnicodeBuffer::new();
    for paragraph in &bidi.paragraphs {
        let (levels, runs) = bidi.visual_runs(paragraph, paragraph.range.clone());
        for range in runs {
            if range.is_empty() {
                continue;
            }
            let rtl = levels[range.start].is_rtl();
            let mut spans: Vec<(Range<usize>, Script, usize)> = Vec::new();
            let mut previous = script::COMMON;
            for (offset, cluster) in text[range.clone()].grapheme_indices(true) {
                let sc = probe_cluster_script(cluster, &mut buffer).unwrap_or(previous);
                previous = sc;
                let start = range.start + offset;
                let font = fonts
                    .iter()
                    .position(|f| {
                        cluster
                            .chars()
                            .filter(|c| !matches!(*c, '\u{200C}' | '\u{200D}' | '\u{FE0F}'))
                            .all(|c| f.cmap.glyph_index(c).is_some())
                    })
                    .unwrap_or(0);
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

/// Wrapping and truncation configuration for [`shape_paragraph_wrapped`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParagraphOptions {
    pub max_width: i32,
    pub max_lines: u8,
    pub ellipsis: EllipsisMode,
    pub wrap: WrapMode,
}

impl Default for ParagraphOptions {
    fn default() -> Self {
        Self {
            max_width: i32::MAX,
            max_lines: 0,
            ellipsis: EllipsisMode::End,
            wrap: WrapMode::Word,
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

fn shape_width_only(text: &str, fonts: &[ShapingFont<'_>], scale: i32) -> i32 {
    let mut pen = 0i32;
    shape_paragraph(text, fonts, scale, |_, g| {
        pen = pen.saturating_add(g.advance);
    });
    pen
}

fn shape_measure_width(
    text: &str,
    fonts: &[ShapingFont<'_>],
    scale: i32,
) -> (i32, Vec<(usize, Glyph, i32)>) {
    let mut glyphs = Vec::new();
    let mut pen = 0i32;
    shape_paragraph(text, fonts, scale, |font_index, g| {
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

fn grapheme_bounds(slice: &str) -> Vec<(usize, usize, bool)> {
    let mut bounds: Vec<(usize, usize, bool)> = Vec::new();
    for (start, g) in slice.grapheme_indices(true) {
        let is_brk = g == " "
            || g == "\t"
            || g == "-"
            || g == "/"
            || g.chars().next().is_some_and(|c| (c as u32) >= 0x3040);
        bounds.push((start, start + g.len(), is_brk));
    }
    bounds
}

fn find_grapheme_fit(
    slice: &str,
    max_width: i32,
    fonts: &[ShapingFont<'_>],
    scale: i32,
) -> (Vec<(usize, usize, bool)>, usize) {
    let bounds = grapheme_bounds(slice);
    if bounds.is_empty() {
        return (bounds, 0);
    }
    let full_w = shape_width_only(slice, fonts, scale);
    if full_w <= max_width {
        let len = bounds.len();
        return (bounds, len);
    }
    let mut lo = 1usize;
    let mut hi = bounds.len();
    let mut best = 1usize;
    while lo <= hi {
        let mid = (lo + hi) / 2;
        let w = shape_width_only(&slice[..bounds[mid - 1].1], fonts, scale);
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
    force_end: bool,
    max_width: i32,
    fonts: &[ShapingFont<'_>],
    scale: i32,
    line_byte_off: usize,
    known_full_w: Option<i32>,
) -> Vec<(usize, Glyph, i32)> {
    let eff_mode = if force_end && matches!(mode, EllipsisMode::Start | EllipsisMode::Middle) {
        EllipsisMode::End
    } else {
        mode
    };
    if !eff_mode.is_enabled() {
        let (bounds, fit_cnt) = find_grapheme_fit(slice, max_width, fonts, scale);
        if bounds.is_empty() {
            return Vec::new();
        }
        let end_b = bounds[fit_cnt.max(1) - 1].1;
        let (_, mut glyphs) = shape_measure_width(&slice[..end_b], fonts, scale);
        for (_, g, _) in &mut glyphs {
            g.cluster += line_byte_off;
        }
        return glyphs;
    }

    let bounds = grapheme_bounds(slice);
    if bounds.is_empty() {
        return Vec::new();
    }
    let ell = choose_ellipsis_str(fonts);
    let ell_w = shape_width_only(ell, fonts, scale);
    if ell_w > max_width {
        return Vec::new();
    }
    let full_w = known_full_w.unwrap_or_else(|| shape_width_only(slice, fonts, scale));
    let mut cand = String::with_capacity(slice.len() + ell.len());
    if force_end && full_w <= max_width {
        cand.clear();
        cand.push_str(slice.trim_end_matches([' ', '\t']));
        cand.push_str(ell);
        let (w, glyphs) = shape_measure_width(&cand, fonts, scale);
        if w <= max_width {
            return glyphs;
        }
    }

    let n = bounds.len();
    match eff_mode {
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
                let w = shape_width_only(&cand, fonts, scale);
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
            shape_measure_width(&cand, fonts, scale).1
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
                let w = shape_width_only(&cand, fonts, scale);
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
            let suf = if best_k == 0 {
                ""
            } else {
                slice[bounds[n - best_k].0..].trim_start_matches([' ', '\t'])
            };
            cand.clear();
            cand.push_str(ell);
            cand.push_str(suf);
            shape_measure_width(&cand, fonts, scale).1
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
                let w = shape_width_only(&cand, fonts, scale);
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
                let w = shape_width_only(&cand, fonts, scale);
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
            let suf = if best_suf == 0 {
                ""
            } else {
                slice[bounds[n - best_suf].0..].trim_start_matches([' ', '\t'])
            };
            cand.clear();
            cand.push_str(pre);
            cand.push_str(ell);
            cand.push_str(suf);
            shape_measure_width(&cand, fonts, scale).1
        }
    }
}

/// Shape complex-script and BiDi paragraphs with cluster-preserving wrapping and directional ellipsis.
/// Returns the total visual line count emitted.
pub fn shape_paragraph_wrapped(
    text: &str,
    fonts: &[ShapingFont<'_>],
    scale: i32,
    opts: ParagraphOptions,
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
    if start < bytes.len() {
        logical_paras.push((start, bytes.len()));
    }

    let mut line_idx = 0u16;
    for (p_idx, &(p_start, p_end)) in logical_paras.iter().enumerate() {
        if line_idx >= max_lines {
            break;
        }
        let para_str = &text[p_start..p_end];
        let bidi_para = BidiInfo::new(para_str, None);
        let rtl_line = bidi_para
            .paragraphs
            .first()
            .is_some_and(|p| p.level.is_rtl());

        if para_str.is_empty() {
            line_idx += 1;
            continue;
        }

        let mut off = 0usize;
        while off < para_str.len() && line_idx < max_lines {
            let is_last_allowed = line_idx + 1 == max_lines;
            let rest = &para_str[off..];
            let (full_w, full_glyphs) = shape_measure_width(rest, fonts, scale);
            let has_following_para = p_idx + 1 < logical_paras.len();

            if opts.wrap == WrapMode::None {
                let overflow_w = full_w > opts.max_width;
                let overflow_h = is_last_allowed && has_following_para;
                if (overflow_w || overflow_h) && opts.ellipsis.is_enabled() {
                    let glyphs = shape_ellipsis_line(
                        rest,
                        opts.ellipsis,
                        !overflow_w && overflow_h,
                        opts.max_width,
                        fonts,
                        scale,
                        p_start + off,
                        Some(full_w),
                    );
                    for (fi, g, x) in glyphs {
                        emit(ShapedLineGlyph {
                            line: line_idx,
                            x,
                            rtl_line,
                            font_index: fi,
                            glyph: g,
                        });
                    }
                } else if !overflow_w {
                    for (fi, mut g, x) in full_glyphs {
                        g.cluster += p_start + off;
                        emit(ShapedLineGlyph {
                            line: line_idx,
                            x,
                            rtl_line,
                            font_index: fi,
                            glyph: g,
                        });
                    }
                } else {
                    let (bounds, fit_cnt) = find_grapheme_fit(rest, opts.max_width, fonts, scale);
                    let end_b = if bounds.is_empty() {
                        0
                    } else {
                        bounds[fit_cnt.max(1) - 1].1
                    };
                    let (_, glyphs) = shape_measure_width(&rest[..end_b], fonts, scale);
                    for (fi, mut g, x) in glyphs {
                        g.cluster += p_start + off;
                        emit(ShapedLineGlyph {
                            line: line_idx,
                            x,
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
                for (fi, mut g, x) in full_glyphs {
                    g.cluster += p_start + off;
                    emit(ShapedLineGlyph {
                        line: line_idx,
                        x,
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
                    full_w <= opts.max_width && has_following_para,
                    opts.max_width,
                    fonts,
                    scale,
                    p_start + off,
                    Some(full_w),
                );
                for (fi, g, x) in glyphs {
                    emit(ShapedLineGlyph {
                        line: line_idx,
                        x,
                        rtl_line,
                        font_index: fi,
                        glyph: g,
                    });
                }
                line_idx += 1;
                break;
            }

            let (bounds, fit_cnt) = find_grapheme_fit(rest, opts.max_width, fonts, scale);
            if bounds.is_empty() {
                break;
            }
            let (line_end, next_off) = if fit_cnt >= bounds.len() {
                (rest.len(), rest.len())
            } else if opts.wrap == WrapMode::Word {
                if let Some(brk_idx) = (0..fit_cnt).rfind(|&i| bounds[i].2) {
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

            let (_, glyphs) = shape_measure_width(&rest[..line_end], fonts, scale);
            for (fi, mut g, x) in glyphs {
                g.cluster += p_start + off;
                emit(ShapedLineGlyph {
                    line: line_idx,
                    x,
                    rtl_line,
                    font_index: fi,
                    glyph: g,
                });
            }
            line_idx += 1;
            off += next_off.max(1);
        }
    }
    line_idx
}
