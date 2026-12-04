use core::convert::Infallible;

use liuli_core::geometry::{Rect, Size};
use liuli_core::layout::{TextMeasureOut, TextMeasurer};
use liuli_core::view::{EllipsisMode, FontId, TextAlign, WrapMode};

use crate::font::{
    FontFace, FontProvider, FontSet, GlyphBitmap, GlyphEncoding, GlyphFormat, GlyphMetrics,
    Lf4Font, ResolvedGlyph, resolve_with_faces,
};

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct TextLayoutOptions {
    pub max_width: u32,
    pub max_lines: u8,
    pub ellipsis: bool,
    pub align: TextAlign,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct TextLayoutStyle<'a> {
    pub wrap: WrapMode,
    pub letter_spacing: i8,
    pub line_spacing: i8,
    /// Optional relative `[y_min, y_max)` band clip window for early skip/stop.
    pub vis_y: Option<(i32, i32)>,
    pub fallback: Option<&'a Lf4Font<'a>>,
    /// When `Some`, overrides boolean `TextLayoutOptions::ellipsis` with placement control.
    pub ellipsis_mode: Option<EllipsisMode>,
}

#[derive(Copy, Clone)]
pub struct PositionedGlyph<'a> {
    pub x: i32,
    pub y: i32,
    pub line: u16,
    pub glyph: GlyphBitmap<'a>,
}

#[derive(Copy, Clone)]
pub struct PositionedGlyphEx<'a> {
    pub x: i32,
    pub y: i32,
    pub line: u16,
    pub phase: u8,
    pub format: GlyphFormat,
    pub encoding: GlyphEncoding,
    pub from_fallback: bool,
    pub glyph: GlyphBitmap<'a>,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct LineDecor {
    pub line: u16,
    pub x_start: i32,
    pub x_end: i32,
    pub baseline_y: i32,
    pub ascent: i16,
}

#[derive(Copy, Clone)]
pub enum LayoutEvent<'a> {
    Glyph(PositionedGlyphEx<'a>),
    Line(LineDecor),
}

#[derive(Copy, Clone)]
pub struct PositionedGlyphMetrics {
    pub x: i32,
    pub y: i32,
    pub line: u16,
    pub phase: u8,
    pub phases: u8,
    pub format: GlyphFormat,
    pub encoding: GlyphEncoding,
    pub from_fallback: bool,
    pub metrics: GlyphMetrics,
}

#[derive(Copy, Clone)]
pub enum ProviderLayoutEvent {
    Glyph(PositionedGlyphMetrics),
    Line(LineDecor),
}

#[derive(Copy, Clone, Debug, Default)]
pub struct ProviderLayoutStyle {
    pub wrap: WrapMode,
    pub letter_spacing: i8,
    pub line_spacing: i8,
    pub vis_y: Option<(i32, i32)>,
    /// When `Some`, overrides boolean `TextLayoutOptions::ellipsis` with placement control.
    pub ellipsis_mode: Option<EllipsisMode>,
}

impl ProviderLayoutStyle {
    #[inline]
    pub const fn resolved_ellipsis(self, legacy_ellipsis: bool) -> EllipsisMode {
        match self.ellipsis_mode {
            Some(mode) => mode,
            None => EllipsisMode::from_bool(legacy_ellipsis),
        }
    }
}

struct Lf4WithFallback<'a, 'f> {
    primary: &'a Lf4Font<'f>,
    fallback: Option<&'a Lf4Font<'f>>,
}

impl FontProvider for Lf4WithFallback<'_, '_> {
    type Error = Infallible;

    #[inline(always)]
    fn line_height(&self, _: FontId) -> u32 {
        self.primary.line_height()
    }

    #[inline(always)]
    fn ascent(&self, _: FontId) -> i16 {
        self.primary.ascent()
    }

    #[inline(always)]
    fn descent(&self, _: FontId) -> u16 {
        self.primary.descent()
    }

    #[inline(always)]
    fn line_gap(&self, _: FontId) -> u16 {
        self.primary.line_gap()
    }

    #[inline(always)]
    fn overhang_pad(&self, _: FontId) -> u32 {
        crate::font::face_overhang_pad(self.primary, self.fallback)
    }

    #[inline(always)]
    fn has_kerning(&self, _: FontId) -> bool {
        self.primary.has_kerning()
    }

    #[inline(always)]
    fn kerning(&self, _: FontId, left: char, right: char) -> Result<i16, Self::Error> {
        Ok(self.primary.kerning(left, right))
    }

    #[inline(always)]
    fn has_exact_char(&self, _: FontId, ch: char) -> Result<bool, Self::Error> {
        Ok(self.primary.lookup_exact(ch).is_some()
            || self
                .fallback
                .is_some_and(|fb| fb.lookup_exact(ch).is_some()))
    }

    #[inline(always)]
    fn resolve_char(&self, _: FontId, ch: char) -> Result<ResolvedGlyph, Self::Error> {
        resolve_with_faces(self.primary, self.fallback, ch)
    }

    #[inline(always)]
    fn with_glyph_bytes<R>(
        &self,
        _: FontId,
        from_fallback: bool,
        metrics: GlyphMetrics,
        f: impl FnOnce(&[u8], GlyphEncoding) -> R,
    ) -> Result<R, Self::Error> {
        let face = if from_fallback {
            self.fallback.unwrap_or(self.primary)
        } else {
            self.primary
        };
        FontFace::with_glyph_bytes(face, metrics, f)
    }
}

#[inline]
fn clamp_i64_to_i32(v: i64) -> i32 {
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

#[inline]
pub fn is_cjk_char(ch: char) -> bool {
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
pub fn is_cjk_break_after(ch: char) -> bool {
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
    )
}

#[inline]
pub fn no_line_start(ch: char) -> bool {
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
pub fn no_line_end(ch: char) -> bool {
    matches!(
        ch,
        '（' | '【' | '《' | '「' | '『' | '〈' | '“' | '‘' | '(' | '[' | '{'
    )
}

#[inline]
pub fn line_align_offset(align: TextAlign, rtl: bool, max_width: u32, line_w: u32) -> i32 {
    let slack = max_width.saturating_sub(line_w);
    match align {
        TextAlign::Center => (slack / 2) as i32,
        TextAlign::Start if rtl => slack as i32,
        TextAlign::End if !rtl => slack as i32,
        _ => 0,
    }
}

#[inline]
fn next_char(s: &str, idx: &mut usize) -> char {
    let ch = s[*idx..].chars().next().unwrap();
    *idx += ch.len_utf8();
    ch
}

#[inline]
fn is_combining_mark(ch: char, raw_adv_q2: i64) -> bool {
    let u = ch as u32;
    (raw_adv_q2 == 0 && u >= 0x0300)
        || matches!(
            u,
            0x0300..=0x036F
                | 0x1AB0..=0x1AFF
                | 0x1DC0..=0x1DFF
                | 0x20D0..=0x20FF
                | 0x3099..=0x309C
                | 0xFE20..=0xFE2F
        )
}

#[inline]
fn step_pen_q2<P: FontProvider>(
    provider: &P,
    slot: FontId,
    pen_q2: u64,
    prev_glyph_x_q2: u64,
    prev: Option<char>,
    ch: char,
    res: &ResolvedGlyph,
    letter_spacing: i8,
) -> Result<(u64, u64), P::Error> {
    let g_adv = glyph_raw_adv_q2(res).max(0) as u64;
    let delta = pair_delta_q2_provider(provider, slot, prev, ch, res, letter_spacing)?;
    let gx = if prev.is_some() {
        (pen_q2 as i64 + delta).max(prev_glyph_x_q2 as i64) as u64
    } else {
        pen_q2
    };
    Ok((gx, gx.saturating_add(g_adv)))
}

#[inline]
fn emit_glyph_provider(
    res: &ResolvedGlyph,
    pen_x_q2: i64,
    baseline: i64,
    line: u16,
    ink: &mut Rect,
    on_event: &mut impl FnMut(ProviderLayoutEvent),
) {
    let (px, phase) = if res.info.phases <= 1 {
        if res.info.advance_q2 {
            ((pen_x_q2 + 2) >> 2, 0)
        } else {
            (pen_x_q2 >> 2, 0)
        }
    } else {
        let sub = (pen_x_q2 & 3) as u8;
        let phase = (sub * res.info.phases) >> 2;
        (pen_x_q2 >> 2, phase.min(res.info.phases - 1))
    };
    let gx = clamp_i64_to_i32(px + i64::from(res.metrics.bearing_x));
    let gy = clamp_i64_to_i32(baseline - i64::from(res.metrics.bearing_y));
    let g_rect = Rect::new(
        gx,
        gy,
        u32::from(res.metrics.width),
        u32::from(res.metrics.height),
    );
    *ink = ink.union(g_rect);
    on_event(ProviderLayoutEvent::Glyph(PositionedGlyphMetrics {
        x: gx,
        y: gy,
        line,
        phase,
        phases: res.info.phases,
        format: res.info.format,
        encoding: res.info.encoding,
        from_fallback: res.from_fallback,
        metrics: res.metrics,
    }));
}

#[inline]
fn glyph_raw_adv_q2(res: &ResolvedGlyph) -> i64 {
    if res.info.advance_q2 {
        i64::from(res.metrics.advance)
    } else {
        i64::from(res.metrics.advance) * 4
    }
}

#[inline]
fn pair_delta_q2_provider<P: FontProvider>(
    provider: &P,
    slot: FontId,
    prev: Option<char>,
    ch: char,
    res: &ResolvedGlyph,
    letter_spacing: i8,
) -> Result<i64, P::Error> {
    let Some(p) = prev else {
        return Ok(0);
    };
    let kern = if !res.from_fallback && provider.has_kerning(slot) {
        let k = i64::from(provider.kerning(slot, p, ch)?);
        if res.info.advance_q2 { k } else { k * 4 }
    } else {
        0
    };
    let base = glyph_raw_adv_q2(res);
    let ls = if is_combining_mark(ch, base) {
        0
    } else {
        i64::from(letter_spacing) * 4
    };
    Ok(kern + ls)
}

#[derive(Copy, Clone)]
struct EllipsisSpec {
    glyph: ResolvedGlyph,
    count: u8,
    char_ch: char,
    total_adv_q2: u64,
}

fn resolve_ellipsis_spec<P: FontProvider>(
    provider: &P,
    slot: FontId,
    max_width_q2: u64,
    letter_spacing: i8,
) -> Result<Option<EllipsisSpec>, P::Error> {
    if provider.has_exact_char(slot, '…')? {
        let glyph = provider.resolve_char(slot, '…')?;
        let adv = glyph_raw_adv_q2(&glyph).max(0) as u64;
        if adv <= max_width_q2 {
            return Ok(Some(EllipsisSpec {
                glyph,
                count: 1,
                char_ch: '…',
                total_adv_q2: adv,
            }));
        }
    }
    if provider.has_exact_char(slot, '.')? {
        let glyph = provider.resolve_char(slot, '.')?;
        let single = glyph_raw_adv_q2(&glyph).max(0) as u64;
        if single > max_width_q2 {
            return Ok(None);
        }
        let (_, pen2) = step_pen_q2(
            provider,
            slot,
            single,
            0,
            Some('.'),
            '.',
            &glyph,
            letter_spacing,
        )?;
        let step = pen2.saturating_sub(single);
        for count in [3u8, 2, 1] {
            let total = single.saturating_add(step.saturating_mul(u64::from(count - 1)));
            if total <= max_width_q2 {
                return Ok(Some(EllipsisSpec {
                    glyph,
                    count,
                    char_ch: '.',
                    total_adv_q2: total,
                }));
            }
        }
        return Ok(None);
    }
    let glyph = provider.resolve_char(slot, '…')?;
    let adv = glyph_raw_adv_q2(&glyph).max(0) as u64;
    Ok((adv <= max_width_q2).then_some(EllipsisSpec {
        glyph,
        count: 1,
        char_ch: '…',
        total_adv_q2: adv,
    }))
}

fn trim_end_for_ellipsis(s: &str, trim_open_punct: bool) -> usize {
    let mut end = s.len();
    while let Some(ch) = s[..end].chars().next_back() {
        if ch == ' ' || ch == '\t' {
            end -= ch.len_utf8();
        } else {
            break;
        }
    }
    if trim_open_punct {
        let mut cur = end;
        while let Some(ch) = s[..cur].chars().next_back() {
            if no_line_end(ch) || ch == ' ' || ch == '\t' {
                cur -= ch.len_utf8();
            } else {
                break;
            }
        }
        if s[..cur].chars().any(|c| c != ' ' && c != '\t') {
            end = cur;
        }
    }
    end
}

fn measure_segment_capped_q2<P: FontProvider>(
    provider: &P,
    slot: FontId,
    text: &str,
    start: usize,
    end: usize,
    cap_q2: Option<u64>,
    letter_spacing: i8,
) -> Result<(u64, Option<char>), P::Error> {
    let mut pen_q2 = 0u64;
    let mut prev_x_q2 = 0u64;
    let mut prev: Option<char> = None;
    let mut idx = start;
    while idx < end {
        let ch = next_char(text, &mut idx);
        let res = provider.resolve_char(slot, ch)?;
        let (gx, next_pen) = step_pen_q2(
            provider,
            slot,
            pen_q2,
            prev_x_q2,
            prev,
            ch,
            &res,
            letter_spacing,
        )?;
        pen_q2 = next_pen;
        prev_x_q2 = gx;
        prev = Some(ch);
        if let Some(limit) = cap_q2
            && pen_q2 > limit
        {
            break;
        }
    }
    Ok((pen_q2, prev))
}

fn measure_segment_q2<P: FontProvider>(
    provider: &P,
    slot: FontId,
    text: &str,
    start: usize,
    end: usize,
    initial_pen_q2: u64,
    initial_prev_x_q2: u64,
    prev_initial: Option<char>,
    letter_spacing: i8,
) -> Result<(u64, u64, Option<char>), P::Error> {
    let mut pen_q2 = initial_pen_q2;
    let mut prev_x_q2 = initial_prev_x_q2;
    let mut prev = prev_initial;
    let mut idx = start;
    while idx < end {
        let ch = next_char(text, &mut idx);
        let res = provider.resolve_char(slot, ch)?;
        let (gx, next_pen) = step_pen_q2(
            provider,
            slot,
            pen_q2,
            prev_x_q2,
            prev,
            ch,
            &res,
            letter_spacing,
        )?;
        pen_q2 = next_pen;
        prev_x_q2 = gx;
        prev = Some(ch);
    }
    Ok((pen_q2, prev_x_q2, prev))
}

#[allow(clippy::too_many_arguments)]
fn emit_span<P: FontProvider>(
    provider: &P,
    slot: FontId,
    text: &str,
    prefix_start: usize,
    prefix_end: usize,
    suffix_start: usize,
    suffix_end: usize,
    max_width: u32,
    line_px: u32,
    align: TextAlign,
    letter_spacing: i8,
    baseline: i64,
    line_idx: u16,
    font_ascent: i16,
    ellipsis: Option<&EllipsisSpec>,
    ink: &mut Rect,
    on_event: &mut impl FnMut(ProviderLayoutEvent),
) -> Result<(), P::Error> {
    let slack_px = max_width.saturating_sub(line_px);
    let align_x: i64 = match align {
        TextAlign::Start => 0,
        TextAlign::Center => i64::from(slack_px / 2),
        TextAlign::End => i64::from(slack_px),
    };
    let align_x_q2 = align_x * 4;
    let mut pen_q2 = 0u64;
    let mut prev_x_q2 = 0u64;
    let mut cur = prefix_start;
    let mut prev_emit: Option<char> = None;
    while cur < prefix_end {
        let ch = next_char(text, &mut cur);
        let res = provider.resolve_char(slot, ch)?;
        let (gx, next_pen) = step_pen_q2(
            provider,
            slot,
            pen_q2,
            prev_x_q2,
            prev_emit,
            ch,
            &res,
            letter_spacing,
        )?;
        emit_glyph_provider(
            &res,
            align_x_q2 + gx as i64,
            baseline,
            line_idx,
            ink,
            on_event,
        );
        pen_q2 = next_pen;
        prev_x_q2 = gx;
        prev_emit = Some(ch);
    }
    if let Some(ell) = ellipsis {
        for _ in 0..ell.count {
            let (gx, next_pen) = step_pen_q2(
                provider,
                slot,
                pen_q2,
                prev_x_q2,
                prev_emit,
                ell.char_ch,
                &ell.glyph,
                letter_spacing,
            )?;
            emit_glyph_provider(
                &ell.glyph,
                align_x_q2 + gx as i64,
                baseline,
                line_idx,
                ink,
                on_event,
            );
            pen_q2 = next_pen;
            prev_x_q2 = gx;
            prev_emit = Some(ell.char_ch);
        }
    }
    let mut scur = suffix_start;
    while scur < suffix_end {
        let ch = next_char(text, &mut scur);
        let res = provider.resolve_char(slot, ch)?;
        let (gx, next_pen) = step_pen_q2(
            provider,
            slot,
            pen_q2,
            prev_x_q2,
            prev_emit,
            ch,
            &res,
            letter_spacing,
        )?;
        emit_glyph_provider(
            &res,
            align_x_q2 + gx as i64,
            baseline,
            line_idx,
            ink,
            on_event,
        );
        pen_q2 = next_pen;
        prev_x_q2 = gx;
        prev_emit = Some(ch);
    }
    if line_px > 0 || ellipsis.is_some() {
        on_event(ProviderLayoutEvent::Line(LineDecor {
            line: line_idx,
            x_start: clamp_i64_to_i32(align_x),
            x_end: clamp_i64_to_i32(align_x + i64::from(line_px)),
            baseline_y: clamp_i64_to_i32(baseline),
            ascent: font_ascent,
        }));
    }
    Ok(())
}

fn will_overflow_after_provider<P: FontProvider>(
    provider: &P,
    slot: FontId,
    rest: &str,
    max_width: u32,
    letter_spacing: i8,
    trim_trailing_ws: bool,
) -> Result<bool, P::Error> {
    let check_str =
        if trim_trailing_ws && !rest.as_bytes().iter().any(|&b| b == b'\r' || b == b'\n') {
            rest.trim_end_matches([' ', '\t'])
        } else {
            rest
        };
    let mut pen_q2 = 0u64;
    let mut prev_x_q2 = 0u64;
    let max_width_q2 = u64::from(max_width) * 4;
    let mut has_char = false;
    let mut idx = 0usize;
    let mut prev: Option<char> = None;
    let bytes = check_str.as_bytes();
    while idx < bytes.len() {
        let ch = next_char(check_str, &mut idx);
        if ch == '\r' {
            if idx < bytes.len() && bytes[idx] == b'\n' {
                idx += 1;
            }
            return Ok(idx <= bytes.len());
        }
        if ch == '\n' {
            return Ok(true);
        }
        let res = provider.resolve_char(slot, ch)?;
        let (gx, next_pen) = step_pen_q2(
            provider,
            slot,
            pen_q2,
            prev_x_q2,
            prev,
            ch,
            &res,
            letter_spacing,
        )?;
        let comb = is_combining_mark(ch, glyph_raw_adv_q2(&res));
        if has_char && !comb && next_pen > max_width_q2 {
            return Ok(true);
        }
        has_char = true;
        prev = Some(ch);
        prev_x_q2 = gx;
        pen_q2 = next_pen;
        if !comb && pen_q2 > max_width_q2 {
            return Ok(true);
        }
    }
    Ok(false)
}

enum ScanResult {
    Ellipsis {
        prefix_start: usize,
        prefix_end: usize,
        suffix_start: usize,
        suffix_end: usize,
        ell_spec: EllipsisSpec,
        total_px: u32,
        ended_by_newline: bool,
        at_end: bool,
        stop_after: bool,
    },
    Line {
        span_start: usize,
        span_end: usize,
        line_px: u32,
        ended_by_newline: bool,
        at_end: bool,
    },
}

struct LineScanner<'t, 'p, P> {
    provider: &'p P,
    slot: FontId,
    text: &'t str,
    max_width: u32,
    max_width_q2: u64,
    ellipsis: EllipsisMode,
    wrap: WrapMode,
    letter_spacing: i8,
    byte_idx: usize,
}

fn find_logical_line_bounds(text: &str, start: usize) -> (usize, usize, bool) {
    let bytes = text.as_bytes();
    let mut i = start;
    while i < bytes.len() {
        if bytes[i] == b'\r' {
            let next = if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i + 2
            } else {
                i + 1
            };
            return (i, next, true);
        }
        if bytes[i] == b'\n' {
            return (i, i + 1, true);
        }
        i += 1;
    }
    (bytes.len(), bytes.len(), false)
}

#[allow(clippy::too_many_arguments)]
fn measure_ellipsis_line_q2<P: FontProvider>(
    provider: &P,
    slot: FontId,
    text: &str,
    prefix_start: usize,
    prefix_end: usize,
    suffix_start: usize,
    suffix_end: usize,
    ell: &EllipsisSpec,
    letter_spacing: i8,
) -> Result<u64, P::Error> {
    let (mut total, mut prev_x, mut prev) = measure_segment_q2(
        provider,
        slot,
        text,
        prefix_start,
        prefix_end,
        0,
        0,
        None,
        letter_spacing,
    )?;
    for _ in 0..ell.count {
        let (gx, next_pen) = step_pen_q2(
            provider,
            slot,
            total,
            prev_x,
            prev,
            ell.char_ch,
            &ell.glyph,
            letter_spacing,
        )?;
        total = next_pen;
        prev_x = gx;
        prev = Some(ell.char_ch);
    }
    let (final_pen, _, _) = measure_segment_q2(
        provider,
        slot,
        text,
        suffix_start,
        suffix_end,
        total,
        prev_x,
        prev,
        letter_spacing,
    )?;
    Ok(final_pen)
}

impl<'t, 'p, P: FontProvider> LineScanner<'t, 'p, P> {
    fn make_ellipsis_result(
        &self,
        mode: EllipsisMode,
        line_start: usize,
        line_end: usize,
        next_line_start: usize,
        ended_by_newline: bool,
        stop_after: bool,
    ) -> Result<ScanResult, P::Error> {
        let empty_line = || ScanResult::Line {
            span_start: line_start,
            span_end: line_start,
            line_px: 0,
            ended_by_newline,
            at_end: next_line_start >= self.text.len(),
        };
        let Some(ell_spec) = resolve_ellipsis_spec(
            self.provider,
            self.slot,
            self.max_width_q2,
            self.letter_spacing,
        )?
        else {
            return Ok(empty_line());
        };
        let line_slice = &self.text[line_start..line_end];
        let budget_q2 = self.max_width_q2.saturating_sub(ell_spec.total_adv_q2);

        let (mut prefix_end, mut suffix_start) = match mode {
            EllipsisMode::Start | EllipsisMode::Middle => {
                let (full_w, _) = measure_segment_capped_q2(
                    self.provider,
                    self.slot,
                    self.text,
                    line_start,
                    line_end,
                    Some(self.max_width_q2),
                    self.letter_spacing,
                )?;
                if full_w <= self.max_width_q2 {
                    // Logical line fits horizontally; overflow was from trailing lines.
                    let trim_rel = trim_end_for_ellipsis(line_slice, self.wrap == WrapMode::Word);
                    let pe = line_start + trim_rel;
                    let total_q2 = measure_ellipsis_line_q2(
                        self.provider,
                        self.slot,
                        self.text,
                        line_start,
                        pe,
                        line_end,
                        line_end,
                        &ell_spec,
                        self.letter_spacing,
                    )?;
                    if total_q2 <= self.max_width_q2 {
                        let total_px = ((total_q2 + 2) >> 2).min(u64::from(self.max_width)) as u32;
                        return Ok(ScanResult::Ellipsis {
                            prefix_start: line_start,
                            prefix_end: pe,
                            suffix_start: line_end,
                            suffix_end: line_end,
                            ell_spec,
                            total_px,
                            ended_by_newline,
                            at_end: next_line_start >= self.text.len(),
                            stop_after,
                        });
                    }
                    let (pre_rel, _) =
                        self.fit_prefix_rel(line_slice, budget_q2, self.wrap == WrapMode::Word)?;
                    (line_start + pre_rel, line_end)
                } else if mode == EllipsisMode::Start {
                    let suf_rel = self.fit_suffix_rel(line_slice, budget_q2, ell_spec.char_ch)?;
                    (line_start, line_start + suf_rel)
                } else {
                    let prefix_budget = budget_q2.div_ceil(2);
                    let (mut pre_rel, pre_adv_q2) =
                        self.fit_prefix_rel(line_slice, prefix_budget, false)?;
                    let trim_rel = trim_end_for_ellipsis(&line_slice[..pre_rel], false);
                    let mut pre_used = if trim_rel < pre_rel {
                        measure_segment_q2(
                            self.provider,
                            self.slot,
                            line_slice,
                            0,
                            trim_rel,
                            0,
                            0,
                            None,
                            self.letter_spacing,
                        )?
                        .0
                    } else {
                        pre_adv_q2
                    };
                    pre_rel = trim_rel;
                    let suf_budget = budget_q2.saturating_sub(pre_used);
                    let mut suf_rel = pre_rel
                        + self.fit_suffix_rel(
                            &line_slice[pre_rel..],
                            suf_budget,
                            ell_spec.char_ch,
                        )?;
                    if pre_rel == 0 && suf_rel == line_slice.len() && suf_budget == 0 {
                        let (pre_only, _) = self.fit_prefix_rel(line_slice, budget_q2, true)?;
                        pre_rel = pre_only;
                        suf_rel = line_slice.len();
                    }
                    let _ = &mut pre_used;
                    (line_start + pre_rel, line_start + suf_rel)
                }
            }
            EllipsisMode::End | EllipsisMode::None => {
                let (pre_rel, _) =
                    self.fit_prefix_rel(line_slice, budget_q2, self.wrap == WrapMode::Word)?;
                (line_start + pre_rel, line_end)
            }
        };

        // Ensure kerning/letter-spacing across the ellipsis junction does not exceed max_width_q2.
        let mut total_q2 = measure_ellipsis_line_q2(
            self.provider,
            self.slot,
            self.text,
            line_start,
            prefix_end,
            suffix_start,
            line_end,
            &ell_spec,
            self.letter_spacing,
        )?;
        while total_q2 > self.max_width_q2 {
            if suffix_start < line_end {
                let step = self.text[suffix_start..line_end]
                    .chars()
                    .next()
                    .map_or(1, char::len_utf8);
                suffix_start += step;
                while suffix_start < line_end {
                    let Some(c) = self.text[suffix_start..line_end].chars().next() else {
                        break;
                    };
                    if matches!(c, ' ' | '\t') {
                        suffix_start += c.len_utf8();
                        continue;
                    }
                    if (c as u32) >= 0x0300 {
                        let res = self.provider.resolve_char(self.slot, c)?;
                        if is_combining_mark(c, glyph_raw_adv_q2(&res)) {
                            suffix_start += c.len_utf8();
                            continue;
                        }
                    }
                    break;
                }
            } else if prefix_end > line_start {
                let step = self.text[line_start..prefix_end]
                    .chars()
                    .next_back()
                    .map_or(1, char::len_utf8);
                prefix_end -= step;
                let trimmed = trim_end_for_ellipsis(&self.text[line_start..prefix_end], false);
                prefix_end = line_start + trimmed;
            } else {
                return Ok(empty_line());
            }
            total_q2 = measure_ellipsis_line_q2(
                self.provider,
                self.slot,
                self.text,
                line_start,
                prefix_end,
                suffix_start,
                line_end,
                &ell_spec,
                self.letter_spacing,
            )?;
        }

        let total_px = ((total_q2 + 2) >> 2).min(u64::from(self.max_width)) as u32;
        Ok(ScanResult::Ellipsis {
            prefix_start: line_start,
            prefix_end,
            suffix_start,
            suffix_end: line_end,
            ell_spec,
            total_px,
            ended_by_newline,
            at_end: next_line_start >= self.text.len(),
            stop_after,
        })
    }

    fn fit_prefix_rel(
        &self,
        slice: &str,
        budget_q2: u64,
        trim_open_punct: bool,
    ) -> Result<(usize, u64), P::Error> {
        let mut span_end = 0usize;
        let mut pen_q2 = 0u64;
        let mut prev_x_q2 = 0u64;
        let mut prev: Option<char> = None;
        let mut has_ch = false;
        while span_end < slice.len() {
            let saved = span_end;
            let ch = next_char(slice, &mut span_end);
            let res = self.provider.resolve_char(self.slot, ch)?;
            let comb = is_combining_mark(ch, glyph_raw_adv_q2(&res));
            let (gx, next_pen) = step_pen_q2(
                self.provider,
                self.slot,
                pen_q2,
                prev_x_q2,
                prev,
                ch,
                &res,
                self.letter_spacing,
            )?;
            if has_ch && !comb && next_pen > budget_q2 {
                span_end = saved;
                break;
            }
            if !has_ch && next_pen > budget_q2 {
                span_end = saved;
                break;
            }
            has_ch = true;
            prev_x_q2 = gx;
            pen_q2 = next_pen;
            prev = Some(ch);
        }
        let trimmed = trim_end_for_ellipsis(&slice[..span_end], trim_open_punct);
        if trimmed < span_end {
            let (t_adv, _, _) = measure_segment_q2(
                self.provider,
                self.slot,
                slice,
                0,
                trimmed,
                0,
                0,
                None,
                self.letter_spacing,
            )?;
            Ok((trimmed, t_adv))
        } else {
            Ok((span_end, pen_q2))
        }
    }

    fn fit_suffix_rel(&self, slice: &str, budget_q2: u64, ell_ch: char) -> Result<usize, P::Error> {
        let mut suf_start = slice.len();
        let mut suf_w_q2 = 0u64;
        let mut first_char: Option<char> = None;
        let mut first_res: Option<ResolvedGlyph> = None;
        let mut junction_delta_q2 = 0i64;
        for (idx, ch) in slice.char_indices().rev() {
            let res = self.provider.resolve_char(self.slot, ch)?;
            let new_junc = pair_delta_q2_provider(
                self.provider,
                self.slot,
                Some(ell_ch),
                ch,
                &res,
                self.letter_spacing,
            )?;
            let step_char = glyph_raw_adv_q2(&res);
            let pair_right = if let (Some(rc), Some(rr)) = (first_char, first_res.as_ref()) {
                step_char
                    + pair_delta_q2_provider(
                        self.provider,
                        self.slot,
                        Some(ch),
                        rc,
                        rr,
                        self.letter_spacing,
                    )?
            } else {
                step_char
            };
            let new_w =
                ((suf_w_q2 as i64) - junction_delta_q2 + new_junc + pair_right).max(0) as u64;
            if new_w > budget_q2 {
                break;
            }
            suf_start = idx;
            suf_w_q2 = new_w;
            junction_delta_q2 = new_junc;
            first_char = Some(ch);
            first_res = Some(res);
        }
        let mut trimmed_suf = slice.len();
        for (off, c) in slice[suf_start..].char_indices() {
            if c == ' ' || c == '\t' {
                continue;
            }
            if (c as u32) >= 0x0300 {
                let res = self.provider.resolve_char(self.slot, c)?;
                if is_combining_mark(c, glyph_raw_adv_q2(&res)) {
                    continue;
                }
            }
            trimmed_suf = suf_start + off;
            break;
        }
        Ok(trimmed_suf)
    }

    #[inline(never)]
    fn next_line(&mut self, is_last_allowed_line: bool) -> Result<ScanResult, P::Error> {
        let bytes = self.text.as_bytes();
        if self.wrap == WrapMode::None {
            let span_start = self.byte_idx;
            let (line_end, next_line_start, ended_by_newline) =
                find_logical_line_bounds(self.text, span_start);
            let (full_w, _) = measure_segment_capped_q2(
                self.provider,
                self.slot,
                self.text,
                span_start,
                line_end,
                Some(self.max_width_q2),
                self.letter_spacing,
            )?;
            let vertical_overflow =
                is_last_allowed_line && next_line_start <= bytes.len() && ended_by_newline;
            if (full_w > self.max_width_q2 || vertical_overflow) && self.ellipsis.is_enabled() {
                self.byte_idx = next_line_start;
                return self.make_ellipsis_result(
                    self.ellipsis,
                    span_start,
                    line_end,
                    next_line_start,
                    ended_by_newline,
                    is_last_allowed_line,
                );
            }
            let (vis_rel, vis_adv_q2) = if full_w > self.max_width_q2 {
                // Hard clip on WrapMode::None without ellipsis: fit at least 1 char if any.
                let mut cur = span_start;
                let mut pen_q2 = 0u64;
                let mut prev_x_q2 = 0u64;
                let mut prev: Option<char> = None;
                let mut has_ch = false;
                while cur < line_end {
                    let saved = cur;
                    let ch = next_char(self.text, &mut cur);
                    let res = self.provider.resolve_char(self.slot, ch)?;
                    let comb = is_combining_mark(ch, glyph_raw_adv_q2(&res));
                    let (gx, next_pen) = step_pen_q2(
                        self.provider,
                        self.slot,
                        pen_q2,
                        prev_x_q2,
                        prev,
                        ch,
                        &res,
                        self.letter_spacing,
                    )?;
                    if has_ch && !comb && next_pen > self.max_width_q2 {
                        cur = saved;
                        break;
                    }
                    has_ch = true;
                    prev_x_q2 = gx;
                    pen_q2 = next_pen;
                    prev = Some(ch);
                }
                (cur - span_start, pen_q2)
            } else {
                (line_end - span_start, full_w)
            };
            self.byte_idx = next_line_start;
            let line_px = ((vis_adv_q2 + 2) >> 2).min(u64::from(self.max_width)) as u32;
            return Ok(ScanResult::Line {
                span_start,
                span_end: span_start + vis_rel,
                line_px,
                ended_by_newline,
                at_end: self.byte_idx >= bytes.len(),
            });
        }

        if is_last_allowed_line
            && self.ellipsis.is_enabled()
            && will_overflow_after_provider(
                self.provider,
                self.slot,
                &self.text[self.byte_idx..],
                self.max_width,
                self.letter_spacing,
                self.wrap == WrapMode::Word,
            )?
        {
            let span_start = self.byte_idx;
            let (line_end, next_line_start, ended_by_newline) =
                find_logical_line_bounds(self.text, span_start);
            self.byte_idx = next_line_start;
            return self.make_ellipsis_result(
                self.ellipsis,
                span_start,
                line_end,
                next_line_start,
                ended_by_newline,
                true,
            );
        }

        let span_start = self.byte_idx;
        let mut span_end = self.byte_idx;
        let mut line_adv_q2 = 0u64;
        let mut prev_x_q2 = 0u64;
        let mut line_has_char = false;
        let mut ended_by_newline = false;
        let mut prev: Option<char> = None;
        let mut last_break: Option<(usize, usize, u64)> = None;

        while self.byte_idx < bytes.len() {
            let saved_idx = self.byte_idx;
            let ch = next_char(self.text, &mut self.byte_idx);

            if ch == '\r' {
                if self.byte_idx < bytes.len() && bytes[self.byte_idx] == b'\n' {
                    self.byte_idx += 1;
                }
                ended_by_newline = true;
                break;
            }
            if ch == '\n' {
                ended_by_newline = true;
                break;
            }

            let res = self.provider.resolve_char(self.slot, ch)?;
            let comb = is_combining_mark(ch, glyph_raw_adv_q2(&res));
            let (gx, next_pen) = step_pen_q2(
                self.provider,
                self.slot,
                line_adv_q2,
                prev_x_q2,
                prev,
                ch,
                &res,
                self.letter_spacing,
            )?;

            if self.wrap == WrapMode::Word && line_has_char && !comb {
                if ch == ' ' || ch == '\t' {
                    if !matches!(prev, Some(' ' | '\t')) {
                        let mut next_after = self.byte_idx;
                        while next_after < bytes.len() && matches!(bytes[next_after], b' ' | b'\t')
                        {
                            next_after += 1;
                        }
                        last_break = Some((next_after, span_end, line_adv_q2));
                    }
                } else if !no_line_start(ch)
                    && prev.is_some_and(|p| {
                        !no_line_end(p)
                            && ((is_cjk_char(ch) && p != ' ' && p != '\t')
                                || is_cjk_char(p)
                                || is_cjk_break_after(p))
                    })
                {
                    last_break = Some((saved_idx, span_end, line_adv_q2));
                }
            }

            if line_has_char && !comb && next_pen > self.max_width_q2 {
                if self.wrap == WrapMode::Word
                    && let Some((brk_next, brk_end, brk_adv)) = last_break
                    && brk_end > span_start
                {
                    self.byte_idx = brk_next;
                    span_end = brk_end;
                    line_adv_q2 = brk_adv;
                    if self.byte_idx < bytes.len() && bytes[self.byte_idx] == b'\r' {
                        self.byte_idx += 1;
                        if self.byte_idx < bytes.len() && bytes[self.byte_idx] == b'\n' {
                            self.byte_idx += 1;
                        }
                        ended_by_newline = true;
                    } else if self.byte_idx < bytes.len() && bytes[self.byte_idx] == b'\n' {
                        self.byte_idx += 1;
                        ended_by_newline = true;
                    }
                } else {
                    self.byte_idx = saved_idx;
                }
                break;
            }

            line_has_char = true;
            prev_x_q2 = gx;
            line_adv_q2 = next_pen;
            span_end = self.byte_idx;
            prev = Some(ch);

            if self.wrap == WrapMode::Word && matches!(ch, '-' | '/') {
                last_break = Some((self.byte_idx, span_end, line_adv_q2));
            }
        }

        let line_px = ((line_adv_q2 + 2) >> 2).min(u64::from(self.max_width)) as u32;
        Ok(ScanResult::Line {
            span_start,
            span_end,
            line_px,
            ended_by_newline,
            at_end: self.byte_idx >= bytes.len(),
        })
    }
}

/// Pull-style layout visitor emitting glyph and line decoration events sequentially.
pub fn visit_layout_events_provider<P: FontProvider>(
    provider: &P,
    slot: FontId,
    text: &str,
    opts: TextLayoutOptions,
    style: ProviderLayoutStyle,
    on_event: impl FnMut(ProviderLayoutEvent),
) -> Result<TextMeasureOut, P::Error> {
    visit_layout_events_with_resolved_align(provider, slot, text, opts, style, false, on_event)
}

/// Layout with physical edges for commands whose containing layout has already resolved alignment.
pub fn visit_layout_events_with_resolved_align<P: FontProvider>(
    provider: &P,
    slot: FontId,
    text: &str,
    opts: TextLayoutOptions,
    style: ProviderLayoutStyle,
    resolved: bool,
    mut on_event: impl FnMut(ProviderLayoutEvent),
) -> Result<TextMeasureOut, P::Error> {
    if text.is_empty() || opts.max_width == 0 {
        return Ok(TextMeasureOut {
            size: Size::new(0, 0),
            ink: Rect::ZERO,
            lines: 0,
            cacheable: true,
        });
    }
    if let Some(shaped) = provider.visit_shaped_events_with_resolved_align(
        slot,
        text,
        opts,
        style,
        resolved,
        &mut on_event,
    ) {
        return shaped;
    }

    let eff_ellipsis = style.resolved_ellipsis(opts.ellipsis);
    let lh = provider.line_height(slot);
    let lh_i64 = i64::from(lh);
    let raw_line_step = lh_i64 + i64::from(style.line_spacing);
    let line_step = raw_line_step.max(1);
    let overhang_pad = i64::from(provider.overhang_pad(slot));
    let line_ink_extent = lh_i64.max(line_step) + overhang_pad;
    let font_ascent = provider.ascent(slot);
    let ascent = if font_ascent > 0 {
        i64::from(font_ascent)
    } else {
        0
    };
    let max_lines = if opts.max_lines == 0 {
        u16::MAX
    } else {
        u16::from(opts.max_lines)
    };
    let max_width_q2 = u64::from(opts.max_width) * 4;
    let bytes = text.as_bytes();

    if max_lines == 1
        && opts.align == TextAlign::Start
        && !eff_ellipsis.is_enabled()
        && matches!(style.wrap, WrapMode::Char | WrapMode::None)
    {
        if let Some((vy0, vy1)) = style.vis_y
            && (-overhang_pad >= i64::from(vy1) || line_ink_extent <= i64::from(vy0))
        {
            return Ok(TextMeasureOut {
                size: Size::new(0, line_step as u32),
                ink: Rect::ZERO,
                lines: 1,
                cacheable: false,
            });
        }
        let baseline = ascent;
        let mut pen_q2 = 0u64;
        let mut prev_x_q2 = 0u64;
        let mut ink = Rect::ZERO;
        let mut prev: Option<char> = None;
        let mut idx = 0usize;
        while idx < bytes.len() {
            let ch = next_char(text, &mut idx);
            if ch == '\r' || ch == '\n' {
                break;
            }
            let res = provider.resolve_char(slot, ch)?;
            let comb = is_combining_mark(ch, glyph_raw_adv_q2(&res));
            let (gx, next_pen) = step_pen_q2(
                provider,
                slot,
                pen_q2,
                prev_x_q2,
                prev,
                ch,
                &res,
                style.letter_spacing,
            )?;
            if prev.is_some() && !comb && next_pen > max_width_q2 {
                break;
            }
            emit_glyph_provider(&res, gx as i64, baseline, 0, &mut ink, &mut on_event);
            prev_x_q2 = gx;
            pen_q2 = next_pen;
            prev = Some(ch);
        }
        let end_px = ((pen_q2 as i64 + 2) >> 2).min(i64::from(opts.max_width)) as u32;
        on_event(ProviderLayoutEvent::Line(LineDecor {
            line: 0,
            x_start: 0,
            x_end: end_px as i32,
            baseline_y: baseline as i32,
            ascent: font_ascent,
        }));
        return Ok(TextMeasureOut {
            size: Size::new(end_px, line_step as u32),
            ink,
            lines: 1,
            cacheable: style.vis_y.is_none(),
        });
    }

    let mut scanner = LineScanner {
        provider,
        slot,
        text,
        max_width: opts.max_width,
        max_width_q2,
        ellipsis: eff_ellipsis,
        wrap: style.wrap,
        letter_spacing: style.letter_spacing,
        byte_idx: 0,
    };

    if let Some((vy0, _)) = style.vis_y
        && i64::from(max_lines - 1)
            .saturating_mul(line_step)
            .saturating_add(line_ink_extent)
            <= i64::from(vy0)
    {
        return Ok(TextMeasureOut {
            size: Size::new(0, 0),
            ink: Rect::ZERO,
            lines: 0,
            cacheable: false,
        });
    }

    let mut line_idx = 0u16;
    let mut max_line_w = 0u32;
    let mut ink = Rect::ZERO;

    loop {
        if line_idx >= max_lines {
            break;
        }
        let line_top = i64::from(line_idx) * line_step;
        if let Some((_, vy1)) = style.vis_y
            && line_step > 0
            && line_top - overhang_pad >= i64::from(vy1)
        {
            break;
        }
        let skip_emit = style
            .vis_y
            .is_some_and(|(vy0, _)| line_top + line_ink_extent <= i64::from(vy0));
        let baseline = line_top + ascent;
        let is_last_allowed_line = line_idx + 1 == max_lines;

        match scanner.next_line(is_last_allowed_line)? {
            ScanResult::Ellipsis {
                prefix_start,
                prefix_end,
                suffix_start,
                suffix_end,
                ell_spec,
                total_px,
                ended_by_newline,
                at_end,
                stop_after,
            } => {
                if !skip_emit {
                    emit_span(
                        provider,
                        slot,
                        text,
                        prefix_start,
                        prefix_end,
                        suffix_start,
                        suffix_end,
                        opts.max_width,
                        total_px,
                        opts.align,
                        style.letter_spacing,
                        baseline,
                        line_idx,
                        font_ascent,
                        Some(&ell_spec),
                        &mut ink,
                        &mut on_event,
                    )?;
                }
                max_line_w = max_line_w.max(total_px);
                line_idx += 1;
                if stop_after || at_end {
                    if !stop_after && at_end && ended_by_newline && line_idx < max_lines {
                        line_idx += 1;
                    }
                    break;
                }
            }
            ScanResult::Line {
                span_start,
                span_end,
                line_px,
                ended_by_newline,
                at_end,
            } => {
                if !skip_emit {
                    emit_span(
                        provider,
                        slot,
                        text,
                        span_start,
                        span_end,
                        span_end,
                        span_end,
                        opts.max_width,
                        line_px,
                        opts.align,
                        style.letter_spacing,
                        baseline,
                        line_idx,
                        font_ascent,
                        None,
                        &mut ink,
                        &mut on_event,
                    )?;
                }
                max_line_w = max_line_w.max(line_px);
                line_idx += 1;
                if at_end {
                    if ended_by_newline && line_idx < max_lines {
                        line_idx += 1;
                    }
                    break;
                }
            }
        }
    }

    let total_h = (i64::from(line_idx) * line_step).max(0) as u32;
    Ok(TextMeasureOut {
        size: Size::new(max_line_w, total_h),
        ink,
        lines: line_idx,
        cacheable: style.vis_y.is_none(),
    })
}

/// Measures formatted text against any [`FontProvider`] via the shared layout engine.
#[inline]
pub fn measure_text_provider<P: FontProvider>(
    provider: &P,
    slot: FontId,
    text: &str,
    opts: TextLayoutOptions,
    style: ProviderLayoutStyle,
) -> Result<TextMeasureOut, P::Error> {
    visit_layout_events_provider(provider, slot, text, opts, style, |_| {})
}

/// Lays out text against any unified [`FontProvider`] (XIP, non-XIP streaming, or hybrid),
/// returning glyph coordinates and metrics without requiring upfront bitmap reads.
#[allow(clippy::too_many_arguments)]
pub fn visit_layout_glyphs_provider<P: FontProvider>(
    provider: &P,
    slot: FontId,
    text: &str,
    opts: TextLayoutOptions,
    style: ProviderLayoutStyle,
    mut on_glyph: impl FnMut(PositionedGlyphMetrics),
    mut on_line: impl FnMut(LineDecor),
) -> Result<TextMeasureOut, P::Error> {
    visit_layout_events_provider(provider, slot, text, opts, style, |ev| match ev {
        ProviderLayoutEvent::Glyph(pg) => on_glyph(pg),
        ProviderLayoutEvent::Line(dec) => on_line(dec),
    })
}

/// Event-stream layout over an in-memory [`Lf4Font`] and optional fallback face.
pub fn visit_layout_events_styled<'a>(
    font: &Lf4Font<'a>,
    text: &str,
    opts: TextLayoutOptions,
    style: TextLayoutStyle<'a>,
    mut on_event: impl FnMut(LayoutEvent<'a>),
) -> TextMeasureOut {
    let p_style = ProviderLayoutStyle {
        wrap: style.wrap,
        letter_spacing: style.letter_spacing,
        line_spacing: style.line_spacing,
        vis_y: style.vis_y,
        ellipsis_mode: style.ellipsis_mode,
    };
    let emit = |ev: ProviderLayoutEvent| match ev {
        ProviderLayoutEvent::Glyph(pg) => {
            let face = if pg.from_fallback {
                style.fallback.unwrap_or(font)
            } else {
                font
            };
            on_event(LayoutEvent::Glyph(PositionedGlyphEx {
                x: pg.x,
                y: pg.y,
                line: pg.line,
                phase: pg.phase,
                format: pg.format,
                encoding: pg.encoding,
                from_fallback: pg.from_fallback,
                glyph: face.glyph_at(pg.metrics),
            }));
        }
        ProviderLayoutEvent::Line(dec) => on_event(LayoutEvent::Line(dec)),
    };
    let res = if let Some(fallback) = style.fallback {
        let provider = Lf4WithFallback {
            primary: font,
            fallback: Some(fallback),
        };
        visit_layout_events_provider(&provider, FontId::Body16, text, opts, p_style, emit)
    } else {
        visit_layout_events_provider(font, FontId::Body16, text, opts, p_style, emit)
    };
    match res {
        Ok(out) => out,
        Err(never) => match never {},
    }
}

pub fn visit_layout_glyphs_styled<'a>(
    font: &Lf4Font<'a>,
    text: &str,
    opts: TextLayoutOptions,
    style: TextLayoutStyle<'a>,
    mut on_glyph: impl FnMut(PositionedGlyphEx<'a>),
    mut on_line: impl FnMut(LineDecor),
) -> TextMeasureOut {
    visit_layout_events_styled(font, text, opts, style, |ev| match ev {
        LayoutEvent::Glyph(pg) => on_glyph(pg),
        LayoutEvent::Line(dec) => on_line(dec),
    })
}

pub fn visit_layout_glyphs<'a>(
    font: &Lf4Font<'a>,
    text: &str,
    opts: TextLayoutOptions,
    mut on_glyph: impl FnMut(PositionedGlyph<'a>),
) -> TextMeasureOut {
    visit_layout_events_styled(font, text, opts, TextLayoutStyle::default(), |ev| {
        if let LayoutEvent::Glyph(pg) = ev {
            on_glyph(PositionedGlyph {
                x: pg.x,
                y: pg.y,
                line: pg.line,
                glyph: pg.glyph,
            });
        }
    })
}

impl TextMeasurer for Lf4Font<'_> {
    fn line_height(&self, _font: FontId) -> u32 {
        Lf4Font::line_height(self)
    }

    fn ascent(&self, _font: FontId) -> u16 {
        Lf4Font::ascent(self).max(0) as u16
    }

    fn measure(&self, text: &str, spec: liuli_core::layout::TextMeasureSpec) -> TextMeasureOut {
        match measure_text_provider(
            self,
            FontId::Body16,
            text,
            TextLayoutOptions {
                max_width: spec.max_width,
                max_lines: spec.max_lines,
                ellipsis: spec.ellipsis.is_enabled(),
                align: spec.align,
            },
            ProviderLayoutStyle {
                wrap: spec.wrap,
                letter_spacing: spec.letter_spacing,
                line_spacing: spec.line_spacing,
                vis_y: None,
                ellipsis_mode: Some(spec.ellipsis),
            },
        ) {
            Ok(out) => out,
            Err(never) => match never {},
        }
    }
}

impl TextMeasurer for FontSet<'_> {
    #[inline]
    fn line_height(&self, font: FontId) -> u32 {
        self.get(font).line_height()
    }

    #[inline]
    fn ascent(&self, font: FontId) -> u16 {
        self.get(font).ascent().max(0) as u16
    }

    #[inline]
    fn measure(&self, text: &str, spec: liuli_core::layout::TextMeasureSpec) -> TextMeasureOut {
        match measure_text_provider(
            self,
            spec.font,
            text,
            TextLayoutOptions {
                max_width: spec.max_width,
                max_lines: spec.max_lines,
                ellipsis: spec.ellipsis.is_enabled(),
                align: spec.align,
            },
            ProviderLayoutStyle {
                wrap: spec.wrap,
                letter_spacing: spec.letter_spacing,
                line_spacing: spec.line_spacing,
                vis_y: None,
                ellipsis_mode: Some(spec.ellipsis),
            },
        ) {
            Ok(out) => out,
            Err(never) => match never {},
        }
    }
}
