use liuli::prelude::*;
use liuli::text::Lf4Font;

use crate::Theme;
use crate::pinyin_dict::{DEFAULT_PHRASES, DEFAULT_SYLLABLES, PackedDictEntry};

/// Noto Sans CJK SC 16 px subset covering the bundled IME character set.
/// Add it with `FontSet::with_fallback` to keep a product's primary face.
/// The 204,108-byte LF4 asset is shared with the IME example and lives in flash.
#[cfg(feature = "ime-zh-font")]
pub const ZH_BODY16: Lf4Font<'static> =
    match Lf4Font::from_bytes(include_bytes!("../fonts/ime/ime_body16.lf4")) {
        Ok(font) => font,
        Err(_) => panic!("invalid bundled Chinese IME font"),
    };

const TEXT_BOX_PAD_X: i32 = 8;
use liuli::core::capacity::IME_DISPLAY_BYTES as MAX_DISPLAY_BYTES;
const MAX_PREEDIT_BYTES: usize = liuli::core::capacity::IME_PREEDIT_BYTES;
const MAX_CODE_BYTES: usize = 16;
const MAX_CANDS_SHOWN: usize = liuli::core::capacity::IME_CANDIDATES;

// ---------------------------------------------------------------------------
// 1. FixedTextEditor<CAP> — Zero-heap UTF-8 text + preedit + cursor state
// ---------------------------------------------------------------------------

/// Presentation of the uncommitted IME text in a password field. Committed text is
/// always masked. Visible preedit preserves the original behavior for existing callers.
#[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
pub enum PasswordPreedit {
    #[default]
    Visible,
    Masked,
}

/// Fixed-capacity UTF-8 text buffer with independent IME preedit composition and caret tracking.
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub struct FixedTextEditor<const CAP: usize> {
    buf: [u8; CAP],
    len: usize,
    cursor: usize,
    preedit: [u8; MAX_PREEDIT_BYTES],
    preedit_len: usize,
    password: bool,
    password_preedit: PasswordPreedit,
    rev: u32,
}

impl<const CAP: usize> FixedTextEditor<CAP> {
    pub const fn new() -> Self {
        Self {
            buf: [0; CAP],
            len: 0,
            cursor: 0,
            preedit: [0; MAX_PREEDIT_BYTES],
            preedit_len: 0,
            password: false,
            password_preedit: PasswordPreedit::Visible,
            rev: 1,
        }
    }

    pub fn from_text(initial: &str) -> Self {
        let mut ed = Self::new();
        let _ = ed.apply(TextInput::Commit(initial));
        ed
    }

    #[inline]
    pub const fn with_password(mut self, password: bool) -> Self {
        self.password = password;
        self
    }

    /// Set how composition appears when this editor is configured as a password field.
    pub const fn with_password_preedit(mut self, policy: PasswordPreedit) -> Self {
        self.password_preedit = policy;
        self
    }
    fn masks_preedit(&self) -> bool {
        self.password && self.password_preedit == PasswordPreedit::Masked
    }

    #[inline]
    pub fn text(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }

    #[inline]
    pub fn preedit(&self) -> &str {
        core::str::from_utf8(&self.preedit[..self.preedit_len]).unwrap_or("")
    }

    #[inline]
    pub const fn cursor(&self) -> usize {
        self.cursor
    }

    #[inline]
    pub const fn revision(&self) -> u32 {
        self.rev
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.len == 0 && self.preedit_len == 0
    }

    #[inline]
    pub const fn is_password(&self) -> bool {
        self.password
    }

    pub fn clear(&mut self) {
        if self.len > 0 || self.preedit_len > 0 {
            self.len = 0;
            self.cursor = 0;
            self.preedit_len = 0;
            self.rev = self.rev.wrapping_add(1).max(1);
        }
    }

    fn prev_char_boundary(s: &str, pos: usize) -> usize {
        let mut p = pos.min(s.len());
        if p == 0 {
            return 0;
        }
        p -= 1;
        while p > 0 && !s.is_char_boundary(p) {
            p -= 1;
        }
        p
    }

    fn next_char_boundary(s: &str, pos: usize) -> usize {
        let p = pos.min(s.len());
        if p >= s.len() {
            return s.len();
        }
        s[p..]
            .chars()
            .next()
            .map_or(s.len(), |ch| p + ch.len_utf8())
    }

    /// Apply a `TextInput` event. Returns `true` when editor contents, preedit, or cursor changed.
    pub fn apply(&mut self, input: TextInput<'_>) -> bool {
        match input {
            TextInput::Compose(s) => {
                let take = utf8_prefix_len(s, MAX_PREEDIT_BYTES);
                if self.preedit_len == take && self.preedit[..take] == s.as_bytes()[..take] {
                    return false;
                }
                self.preedit[..take].copy_from_slice(&s.as_bytes()[..take]);
                self.preedit_len = take;
                self.rev = self.rev.wrapping_add(1).max(1);
                true
            }
            TextInput::Commit(s) => {
                let had_preedit = self.preedit_len > 0;
                self.preedit_len = 0;
                let mut inserted = 0usize;
                for ch in s.chars() {
                    if matches!(ch, '\r' | '\n') {
                        continue;
                    }
                    let cw = ch.len_utf8();
                    if self.len + cw > CAP {
                        break;
                    }
                    self.buf
                        .copy_within(self.cursor..self.len, self.cursor + cw);
                    let mut tmp = [0u8; 4];
                    let encoded = ch.encode_utf8(&mut tmp);
                    self.buf[self.cursor..self.cursor + cw].copy_from_slice(encoded.as_bytes());
                    self.cursor += cw;
                    self.len += cw;
                    inserted += cw;
                }
                if had_preedit || inserted > 0 {
                    self.rev = self.rev.wrapping_add(1).max(1);
                    true
                } else {
                    false
                }
            }
            TextInput::Cancel => {
                if self.preedit_len > 0 {
                    self.preedit_len = 0;
                    self.rev = self.rev.wrapping_add(1).max(1);
                    true
                } else {
                    false
                }
            }
            TextInput::Backspace => {
                if self.preedit_len > 0 {
                    self.preedit_len = 0;
                    self.rev = self.rev.wrapping_add(1).max(1);
                    return true;
                }
                if self.cursor == 0 {
                    return false;
                }
                let prev = Self::prev_char_boundary(self.text(), self.cursor);
                let rem = self.cursor - prev;
                self.buf.copy_within(self.cursor..self.len, prev);
                self.cursor = prev;
                self.len -= rem;
                self.rev = self.rev.wrapping_add(1).max(1);
                true
            }
            TextInput::Left => {
                let cleared = self.preedit_len > 0;
                self.preedit_len = 0;
                if self.cursor > 0 {
                    self.cursor = Self::prev_char_boundary(self.text(), self.cursor);
                    self.rev = self.rev.wrapping_add(1).max(1);
                    true
                } else if cleared {
                    self.rev = self.rev.wrapping_add(1).max(1);
                    true
                } else {
                    false
                }
            }
            TextInput::Right => {
                let cleared = self.preedit_len > 0;
                self.preedit_len = 0;
                if self.cursor < self.len {
                    self.cursor = Self::next_char_boundary(self.text(), self.cursor);
                    self.rev = self.rev.wrapping_add(1).max(1);
                    true
                } else if cleared {
                    self.rev = self.rev.wrapping_add(1).max(1);
                    true
                } else {
                    false
                }
            }
        }
    }

    /// Apply an `ImeEvent` produced by `SoftKeyboard`. Returns `true` if contents changed.
    pub fn apply_ime(&mut self, ev: ImeEvent<'_>) -> bool {
        match ev {
            ImeEvent::Text(ti) => self.apply(ti),
            ImeEvent::CommitCompose { commit, compose } => {
                self.apply(TextInput::Commit(commit)) | self.apply(TextInput::Compose(compose))
            }
            ImeEvent::Done => {
                if self.preedit_len == 0 {
                    false
                } else {
                    let n = self.preedit_len.min(MAX_PREEDIT_BYTES);
                    let mut tmp = [0u8; MAX_PREEDIT_BYTES];
                    tmp[..n].copy_from_slice(&self.preedit[..n]);
                    let s = core::str::from_utf8(&tmp[..n]).unwrap_or("");
                    self.apply(TextInput::Commit(s))
                }
            }
            ImeEvent::None => false,
        }
    }

    /// Text presented by a text box, including the placeholder, preedit and password masking.
    pub fn display_or<'a>(&'a self, placeholder: &'a str) -> impl core::fmt::Display + 'a {
        core::fmt::from_fn(move |f| {
            if self.is_empty() {
                f.write_str(placeholder)
            } else {
                let mut scratch = [0; MAX_DISPLAY_BYTES];
                f.write_str(self.format_display(&mut scratch).0)
            }
        })
    }

    /// Format display string (inserting active preedit at `cursor`) into `out`.
    /// Returns `(display_str, pre_start, pre_end, caret_byte)`.
    pub fn format_display<'b>(&self, out: &'b mut [u8]) -> (&'b str, usize, usize, usize) {
        let mut n = 0usize;
        let text = self.text();
        let cur = self.cursor.min(text.len());
        let pre = self.preedit();

        let push_masked_or_raw = |slice: &str, out: &mut [u8], n: &mut usize, password: bool| {
            if !password {
                let take = utf8_prefix_len(slice, out.len().saturating_sub(*n));
                out[*n..*n + take].copy_from_slice(&slice.as_bytes()[..take]);
                *n += take;
            } else {
                for _ in slice.chars() {
                    if *n >= out.len() {
                        break;
                    }
                    out[*n] = b'*';
                    *n += 1;
                }
            }
        };

        push_masked_or_raw(&text[..cur], out, &mut n, self.password);
        let pre_start = n;
        push_masked_or_raw(pre, out, &mut n, self.masks_preedit());
        let pre_end = n;
        let caret_byte = pre_end;
        push_masked_or_raw(&text[cur..], out, &mut n, self.password);

        let s = core::str::from_utf8(&out[..n]).unwrap_or("");
        (s, pre_start, pre_end, caret_byte)
    }

    /// Move committed cursor to the boundary closest to widget-local `local_x`.
    pub fn set_cursor_from_x(
        &mut self,
        local_x: i32,
        scroll_x: i32,
        font: Option<&Lf4Font<'_>>,
    ) -> bool {
        self.place_display_cursor(local_x, scroll_x, font)
    }

    fn place_display_cursor(
        &mut self,
        local_x: i32,
        scroll_x: i32,
        font: Option<&Lf4Font<'_>>,
    ) -> bool {
        let target_x = local_x
            .saturating_sub(TEXT_BOX_PAD_X)
            .saturating_add(scroll_x)
            .max(0);
        let text = self.text();
        let cur = self.cursor.min(text.len());
        let pre = self.preedit();
        let masked = self.password;
        let mut best_pos = 0usize;
        let mut best_dist = target_x.abs();
        let mut pen_q2 = 0i32;
        let mut prev: Option<char> = None;
        let mut pos = 0usize;
        let mut rem_budget = MAX_DISPLAY_BYTES;
        let mut step_slice = |slice: &str, committed: bool, mask_chars: bool| {
            for (idx, ch) in slice.char_indices() {
                let c = if mask_chars { '*' } else { ch };
                let cost = if mask_chars { 1 } else { ch.len_utf8() };
                if cost > rem_budget {
                    break;
                }
                rem_budget -= cost;
                pen_q2 += char_adv_q2(c, prev, font);
                prev = Some(c);
                if committed {
                    pos += ch.len_utf8();
                }
                let boundary_x = (pen_q2 + 2) >> 2;
                let dist = (target_x - boundary_x).abs();
                let is_tail = committed && idx + ch.len_utf8() == slice.len() && pre.is_empty();
                if dist < best_dist || (is_tail && dist == best_dist) {
                    best_dist = dist;
                    best_pos = pos;
                }
            }
        };
        step_slice(&text[..cur], true, masked);
        step_slice(pre, false, self.masks_preedit());
        step_slice(&text[cur..], true, masked);

        let changed = self.cursor != best_pos || self.preedit_len > 0;
        self.cursor = best_pos;
        self.preedit_len = 0;
        if changed {
            self.rev = self.rev.wrapping_add(1).max(1);
        }
        changed
    }

    fn set_cursor_at_committed(&mut self, best_pos: usize) -> bool {
        let clamped = best_pos.min(self.len);
        let changed = self.cursor != clamped || self.preedit_len > 0;
        self.cursor = clamped;
        self.preedit_len = 0;
        if changed {
            self.rev = self.rev.wrapping_add(1).max(1);
        }
        changed
    }
}

impl<const CAP: usize> Default for FixedTextEditor<CAP> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const CAP: usize> core::str::FromStr for FixedTextEditor<CAP> {
    type Err = core::convert::Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self::from_text(s))
    }
}

#[inline]
fn utf8_prefix_len(s: &str, max_bytes: usize) -> usize {
    let mut take = 0usize;
    for (idx, ch) in s.char_indices() {
        let end = idx + ch.len_utf8();
        if end <= max_bytes {
            take = end;
        } else {
            break;
        }
    }
    take
}

fn char_adv_q2(ch: char, prev: Option<char>, font: Option<&Lf4Font<'_>>) -> i32 {
    if let Some(f) = font {
        let (g, from_fb) = f.lookup_or_fallback(ch);
        let base = if f.advance_is_q2() {
            i32::from(g.metrics.advance)
        } else {
            i32::from(g.metrics.advance) * 4
        };
        let kern = if let Some(p) = prev
            && !from_fb
            && f.has_kerning()
        {
            let k = i32::from(f.kerning(p, ch));
            if f.advance_is_q2() { k } else { k * 4 }
        } else {
            0
        };
        (base + kern).max(0)
    } else if ch.is_ascii() {
        8 * 4
    } else {
        16 * 4
    }
}

fn measure_editor_spans<const CAP: usize>(
    editor: &FixedTextEditor<CAP>,
    font: Option<&Lf4Font<'_>>,
) -> (i32, i32, i32, i32) {
    let text = editor.text();
    let cur = editor.cursor().min(text.len());
    let pre = editor.preedit();
    let masked = editor.is_password();
    let mut pen_q2 = 0i32;
    let mut prev: Option<char> = None;
    let mut rem_budget = MAX_DISPLAY_BYTES;
    let mut advance_slice = |slice: &str, mask_chars: bool| -> i32 {
        for ch in slice.chars() {
            let cost = if mask_chars { 1 } else { ch.len_utf8() };
            if cost > rem_budget {
                break;
            }
            rem_budget -= cost;
            let c = if mask_chars { '*' } else { ch };
            pen_q2 += char_adv_q2(c, prev, font);
            prev = Some(c);
        }
        (pen_q2 + 2) >> 2
    };
    let pre_start_x = advance_slice(&text[..cur], masked);
    let pre_end_x = advance_slice(pre, editor.masks_preedit());
    let caret_x = pre_end_x;
    let total_w = advance_slice(&text[cur..], masked);
    (total_w, pre_start_x, pre_end_x, caret_x)
}

// ---------------------------------------------------------------------------
// 2. Pluggable ImeDict & Built-in Pinyin / T9 Table
// ---------------------------------------------------------------------------

/// Pluggable candidate lookup interface for QWERTY Pinyin (`t9 = false`) and 9-key (`t9 = true`).
pub trait ImeDict {
    /// Whether this dictionary supports CJK composition (`ZhPinyin` / `ZhT9`).
    const SUPPORTS_CJK: bool = true;

    /// Fill `out` with up to `out.len()` candidates starting at `offset`.
    /// Returns `(filled_count, has_more)`.
    fn query<'a>(
        &'a self,
        query: &str,
        t9: bool,
        offset: usize,
        out: &mut [&'a str],
    ) -> (usize, bool);

    /// Query candidates together with the prefix length in bytes of `query` matched.
    /// Defaults to consuming the full `query` length.
    fn query_with_prefix<'a>(
        &'a self,
        query: &str,
        t9: bool,
        offset: usize,
        out: &mut [&'a str],
    ) -> (usize, bool, usize) {
        let (n, more) = self.query(query, t9, offset, out);
        (n, more, query.len())
    }
}

/// Zero-heap ASCII-only keyboard dictionary without CJK Pinyin/T9 lookup tables.
#[derive(Copy, Clone, Default)]
pub struct AsciiImeDict;

impl ImeDict for AsciiImeDict {
    const SUPPORTS_CJK: bool = false;

    fn query<'a>(
        &'a self,
        _query: &str,
        _t9: bool,
        _offset: usize,
        _out: &mut [&'a str],
    ) -> (usize, bool) {
        (0, false)
    }
}

#[derive(Copy, Clone)]
enum DictSource {
    Slice(&'static [(&'static str, &'static str)]),
    Packed {
        entries: &'static [PackedDictEntry],
        sorted_keys: bool,
    },
}

impl DictSource {
    #[inline]
    fn len(self) -> usize {
        match self {
            Self::Slice(s) => s.len(),
            Self::Packed { entries, .. } => entries.len(),
        }
    }

    #[inline]
    fn get(self, idx: usize) -> (&'static str, &'static str) {
        match self {
            Self::Slice(s) => s[idx],
            Self::Packed { entries, .. } => entries[idx].pair(),
        }
    }

    #[inline]
    fn exact_range(self, query: &str, t9: bool) -> core::ops::Range<usize> {
        if !t9
            && let Self::Packed {
                entries,
                sorted_keys: true,
            } = self
        {
            return match entries.binary_search_by(|e| e.pair().0.cmp(query)) {
                Ok(idx) => idx..idx + 1,
                Err(_) => 0..0,
            };
        }
        0..self.len()
    }

    #[inline]
    fn prefix_range(self, query: &str, t9: bool) -> core::ops::Range<usize> {
        if !t9
            && let Self::Packed {
                entries,
                sorted_keys: true,
            } = self
        {
            let lo = entries.partition_point(|e| e.pair().0 < query);
            let mut hi = lo;
            while hi < entries.len() && entries[hi].pair().0.starts_with(query) {
                hi += 1;
            }
            return lo..hi;
        }
        0..self.len()
    }
}

/// Zero-heap static `.rodata` Pinyin/T9 dictionary combining syllable entries and phrases.
#[derive(Copy, Clone)]
pub struct StaticPinyinDict {
    phrases: DictSource,
    syllables: DictSource,
}

impl StaticPinyinDict {
    /// Wrap a flat phrase/entry slice (`pinyin -> candidate`) without a separate syllable table.
    pub const fn new(entries: &'static [(&'static str, &'static str)]) -> Self {
        Self {
            phrases: DictSource::Slice(entries),
            syllables: DictSource::Slice(&[]),
        }
    }

    /// Construct a dictionary from separate `phrases` (`ni'hao -> "你好"`) and `syllables` (`ni -> "你拟尼..."`).
    pub const fn with_syllables(
        phrases: &'static [(&'static str, &'static str)],
        syllables: &'static [(&'static str, &'static str)],
    ) -> Self {
        Self {
            phrases: DictSource::Slice(phrases),
            syllables: DictSource::Slice(syllables),
        }
    }

    fn exact_only_query<'a>(
        &'a self,
        query: &str,
        t9: bool,
        offset: usize,
        out: &mut [&'a str],
    ) -> (usize, bool) {
        if query.is_empty() || out.is_empty() {
            return (0, false);
        }
        let mut matched_idx = 0usize;
        let mut filled = 0usize;
        let phr_len = self.phrases.len();
        let syl_range = self.syllables.exact_range(query, t9);

        macro_rules! push_cand {
            ($cand:expr) => {{
                if matched_idx < offset {
                    matched_idx += 1;
                } else if filled < out.len() {
                    out[filled] = $cand;
                    filled += 1;
                    matched_idx += 1;
                } else {
                    return (filled, true);
                }
            }};
        }

        // Exact phrases
        for i in 0..phr_len {
            let (py, word) = self.phrases.get(i);
            if !pinyin_matches(py, query, t9, true) {
                continue;
            }
            if (0..i).any(|j| {
                let (p2, w2) = self.phrases.get(j);
                w2 == word && pinyin_matches(p2, query, t9, true)
            }) {
                continue;
            }
            push_cand!(word);
        }

        // Stage 1: first char of each exact syllable
        for i in syl_range.clone() {
            let (py, chars) = self.syllables.get(i);
            if !pinyin_matches(py, query, t9, true) {
                continue;
            }
            if let Some(ch) = chars.chars().next() {
                let word = &chars[..ch.len_utf8()];
                if self.exact_phrase_has(query, t9, word)
                    || (syl_range.start..i).any(|j| {
                        let (p2, c2) = self.syllables.get(j);
                        pinyin_matches(p2, query, t9, true) && c2.starts_with(ch)
                    })
                {
                    continue;
                }
                push_cand!(word);
            }
        }

        // Stage 2: remaining chars of each exact syllable
        for i in syl_range.clone() {
            let (py, chars) = self.syllables.get(i);
            if !pinyin_matches(py, query, t9, true) {
                continue;
            }
            for (b, ch) in chars.char_indices().skip(1) {
                if chars[..b].contains(ch) {
                    continue;
                }
                let word = &chars[b..b + ch.len_utf8()];
                if self.exact_phrase_has(query, t9, word)
                    || self.exact_first_char_has(query, t9, ch)
                    || (syl_range.start..i).any(|j| {
                        let (p2, c2) = self.syllables.get(j);
                        pinyin_matches(p2, query, t9, true) && tail_contains(c2, ch)
                    })
                {
                    continue;
                }
                push_cand!(word);
            }
        }

        (filled, false)
    }

    fn exact_phrase_has(&self, query: &str, t9: bool, word: &str) -> bool {
        (0..self.phrases.len()).any(|i| {
            let (py, w) = self.phrases.get(i);
            w == word && pinyin_matches(py, query, t9, true)
        })
    }

    fn exact_first_char_has(&self, query: &str, t9: bool, ch: char) -> bool {
        let mut range = self.syllables.exact_range(query, t9);
        range.any(|i| {
            let (py, chars) = self.syllables.get(i);
            pinyin_matches(py, query, t9, true) && chars.starts_with(ch)
        })
    }

    fn exact_any_char_has(&self, query: &str, t9: bool, ch: char) -> bool {
        let mut range = self.syllables.exact_range(query, t9);
        range.any(|i| {
            let (py, chars) = self.syllables.get(i);
            pinyin_matches(py, query, t9, true) && chars.contains(ch)
        })
    }

    fn prefix_first_char_has(&self, query: &str, t9: bool, ch: char) -> bool {
        let mut range = self.syllables.prefix_range(query, t9);
        range.any(|i| {
            let (py, chars) = self.syllables.get(i);
            pinyin_matches(py, query, t9, false) && chars.starts_with(ch)
        })
    }

    fn prefix_phrase_has(&self, query: &str, t9: bool, word: &str, limit: usize) -> bool {
        let mut seen = 0usize;
        let phr_len = self.phrases.len();
        for boundary in [true, false] {
            for i in 0..phr_len {
                let (py, w) = self.phrases.get(i);
                if !pinyin_matches(py, query, t9, false)
                    || (pinyin_first_syllable_exact(py, query, t9) != boundary)
                {
                    continue;
                }
                if self.exact_phrase_has(query, t9, w)
                    || (w.chars().count() == 1
                        && self.exact_first_char_has(query, t9, w.chars().next().unwrap()))
                    || (!boundary
                        && (0..phr_len).any(|j| {
                            let (pa, wa) = self.phrases.get(j);
                            wa == w
                                && pinyin_matches(pa, query, t9, false)
                                && pinyin_first_syllable_exact(pa, query, t9)
                        }))
                    || (0..i).any(|j| {
                        let (p2, w2) = self.phrases.get(j);
                        w2 == w
                            && pinyin_matches(p2, query, t9, false)
                            && (pinyin_first_syllable_exact(p2, query, t9) == boundary)
                    })
                {
                    continue;
                }
                if w == word {
                    return true;
                }
                seen += 1;
                if seen >= limit {
                    return false;
                }
            }
        }
        false
    }
}

fn pinyin_first_syllable_exact(pinyin: &str, query: &str, t9: bool) -> bool {
    let pb = pinyin.as_bytes();
    let qb = query.as_bytes();
    if qb.is_empty() || pb.len() <= qb.len() || pb[qb.len()] != b'\'' {
        return false;
    }
    for i in 0..qb.len() {
        let lhs = if t9 { ascii_to_t9_digit(pb[i]) } else { pb[i] };
        if lhs != qb[i] {
            return false;
        }
    }
    true
}

#[inline]
fn tail_contains(chars: &str, ch: char) -> bool {
    let mut it = chars.chars();
    let _ = it.next();
    it.any(|c| c == ch)
}

#[inline]
const fn ascii_to_t9_digit(b: u8) -> u8 {
    match b {
        b'a'..=b'c' => b'2',
        b'd'..=b'f' => b'3',
        b'g'..=b'i' => b'4',
        b'j'..=b'l' => b'5',
        b'm'..=b'o' => b'6',
        b'p'..=b's' => b'7',
        b't'..=b'v' => b'8',
        b'w'..=b'z' => b'9',
        _ => b'?',
    }
}

fn pinyin_matches(pinyin: &str, query: &str, t9: bool, exact: bool) -> bool {
    let qb = query.as_bytes();
    if qb.is_empty() {
        return false;
    }
    let mut qi = 0usize;
    let mut has_trailing = false;
    for &b in pinyin.as_bytes() {
        if b == b'\'' {
            continue;
        }
        if qi < qb.len() {
            let lhs = if t9 { ascii_to_t9_digit(b) } else { b };
            if lhs != qb[qi] {
                return false;
            }
            qi += 1;
        } else {
            has_trailing = true;
            break;
        }
    }
    if qi < qb.len() {
        return false;
    }
    if exact { !has_trailing } else { has_trailing }
}

fn initials_match(py: &str, query: &str, t9: bool) -> bool {
    let qb = query.as_bytes();
    if qb.len() < 2 {
        return false;
    }
    let pb = py.as_bytes();
    if !pb.contains(&b'\'') {
        return false;
    }
    let mut qi = 0usize;
    let mut take_next = true;
    for &b in pb {
        if b == b'\'' {
            take_next = true;
            continue;
        }
        if take_next {
            take_next = false;
            let lhs = if t9 { ascii_to_t9_digit(b) } else { b };
            if lhs != qb[qi] {
                return false;
            }
            qi += 1;
            if qi == qb.len() {
                return true;
            }
        }
    }
    false
}

impl ImeDict for StaticPinyinDict {
    fn query<'a>(
        &'a self,
        query: &str,
        t9: bool,
        offset: usize,
        out: &mut [&'a str],
    ) -> (usize, bool) {
        if query.is_empty() || out.is_empty() {
            return (0, false);
        }
        let mut matched_idx = 0usize;
        let mut filled = 0usize;
        let phr_len = self.phrases.len();
        let exact_syls = self.syllables.exact_range(query, t9);
        let prefix_syls = self.syllables.prefix_range(query, t9);

        macro_rules! push_cand {
            ($cand:expr) => {{
                if matched_idx < offset {
                    matched_idx += 1;
                } else if filled < out.len() {
                    out[filled] = $cand;
                    filled += 1;
                    matched_idx += 1;
                } else {
                    return (filled, true);
                }
            }};
        }

        // Pass 1: exact phrases
        for i in 0..phr_len {
            let (py, word) = self.phrases.get(i);
            if !pinyin_matches(py, query, t9, true) {
                continue;
            }
            if (0..i).any(|j| {
                let (p2, w2) = self.phrases.get(j);
                w2 == word && pinyin_matches(p2, query, t9, true)
            }) {
                continue;
            }
            push_cand!(word);
        }

        // Pass 2: first char of each exact syllable
        for i in exact_syls.clone() {
            let (py, chars) = self.syllables.get(i);
            if !pinyin_matches(py, query, t9, true) {
                continue;
            }
            if let Some(ch) = chars.chars().next() {
                let word = &chars[..ch.len_utf8()];
                if self.exact_phrase_has(query, t9, word)
                    || (exact_syls.start..i).any(|j| {
                        let (p2, c2) = self.syllables.get(j);
                        pinyin_matches(p2, query, t9, true) && c2.starts_with(ch)
                    })
                {
                    continue;
                }
                push_cand!(word);
            }
        }

        // Pass 3: up to 2 strict-prefix phrases (prioritizing exact first-syllable boundary matches)
        let mut prefix_phrase_emitted = 0usize;
        let mut a_resume = phr_len;
        let mut b_resume = 0usize;
        for i in 0..phr_len {
            let (py, word) = self.phrases.get(i);
            if !pinyin_first_syllable_exact(py, query, t9) {
                continue;
            }
            if self.exact_phrase_has(query, t9, word)
                || (word.chars().count() == 1
                    && self.exact_first_char_has(query, t9, word.chars().next().unwrap()))
                || (0..i).any(|j| {
                    let (p2, w2) = self.phrases.get(j);
                    w2 == word && pinyin_first_syllable_exact(p2, query, t9)
                })
            {
                continue;
            }
            push_cand!(word);
            prefix_phrase_emitted += 1;
            if prefix_phrase_emitted == 2 {
                a_resume = i + 1;
                break;
            }
        }
        if prefix_phrase_emitted < 2 {
            b_resume = phr_len;
            for i in 0..phr_len {
                let (py, word) = self.phrases.get(i);
                if !pinyin_matches(py, query, t9, false)
                    || pinyin_first_syllable_exact(py, query, t9)
                {
                    continue;
                }
                if self.exact_phrase_has(query, t9, word)
                    || (word.chars().count() == 1
                        && self.exact_first_char_has(query, t9, word.chars().next().unwrap()))
                    || (0..phr_len).any(|j| {
                        let (pa, wa) = self.phrases.get(j);
                        wa == word && pinyin_first_syllable_exact(pa, query, t9)
                    })
                    || (0..i).any(|j| {
                        let (p2, w2) = self.phrases.get(j);
                        w2 == word
                            && pinyin_matches(p2, query, t9, false)
                            && !pinyin_first_syllable_exact(p2, query, t9)
                    })
                {
                    continue;
                }
                push_cand!(word);
                prefix_phrase_emitted += 1;
                if prefix_phrase_emitted == 2 {
                    b_resume = i + 1;
                    break;
                }
            }
        }

        // Pass 4: remaining chars of exact syllables
        for i in exact_syls.clone() {
            let (py, chars) = self.syllables.get(i);
            if !pinyin_matches(py, query, t9, true) {
                continue;
            }
            for (b, ch) in chars.char_indices().skip(1) {
                if chars[..b].contains(ch) {
                    continue;
                }
                let word = &chars[b..b + ch.len_utf8()];
                if self.exact_phrase_has(query, t9, word)
                    || self.exact_first_char_has(query, t9, ch)
                    || self.prefix_phrase_has(query, t9, word, 2)
                    || (exact_syls.start..i).any(|j| {
                        let (p2, c2) = self.syllables.get(j);
                        pinyin_matches(p2, query, t9, true) && tail_contains(c2, ch)
                    })
                {
                    continue;
                }
                push_cand!(word);
            }
        }

        // Pass 5: remaining strict-prefix phrases (remaining exact-boundary first, then partial-boundary)
        for i in a_resume..phr_len {
            let (py, word) = self.phrases.get(i);
            if !pinyin_first_syllable_exact(py, query, t9) {
                continue;
            }
            if self.exact_phrase_has(query, t9, word)
                || (word.chars().count() == 1
                    && self.exact_any_char_has(query, t9, word.chars().next().unwrap()))
                || (0..i).any(|j| {
                    let (p2, w2) = self.phrases.get(j);
                    w2 == word && pinyin_first_syllable_exact(p2, query, t9)
                })
            {
                continue;
            }
            push_cand!(word);
        }
        for i in b_resume..phr_len {
            let (py, word) = self.phrases.get(i);
            if !pinyin_matches(py, query, t9, false) || pinyin_first_syllable_exact(py, query, t9) {
                continue;
            }
            if self.exact_phrase_has(query, t9, word)
                || (word.chars().count() == 1
                    && self.exact_any_char_has(query, t9, word.chars().next().unwrap()))
                || (0..phr_len).any(|j| {
                    let (pa, wa) = self.phrases.get(j);
                    wa == word && pinyin_first_syllable_exact(pa, query, t9)
                })
                || (0..i).any(|j| {
                    let (p2, w2) = self.phrases.get(j);
                    w2 == word
                        && pinyin_matches(p2, query, t9, false)
                        && !pinyin_first_syllable_exact(p2, query, t9)
                })
            {
                continue;
            }
            push_cand!(word);
        }

        // Pass 6: first char of each strict-prefix syllable
        for i in prefix_syls.clone() {
            let (py, chars) = self.syllables.get(i);
            if !pinyin_matches(py, query, t9, false) {
                continue;
            }
            if let Some(ch) = chars.chars().next() {
                let word = &chars[..ch.len_utf8()];
                if self.exact_any_char_has(query, t9, ch)
                    || self.exact_phrase_has(query, t9, word)
                    || self.prefix_phrase_has(query, t9, word, usize::MAX)
                    || (prefix_syls.start..i).any(|j| {
                        let (p2, c2) = self.syllables.get(j);
                        pinyin_matches(p2, query, t9, false) && c2.starts_with(ch)
                    })
                {
                    continue;
                }
                push_cand!(word);
            }
        }

        // Pass 7: remaining chars of strict-prefix syllables
        for i in prefix_syls.clone() {
            let (py, chars) = self.syllables.get(i);
            if !pinyin_matches(py, query, t9, false) {
                continue;
            }
            for (b, ch) in chars.char_indices().skip(1) {
                if chars[..b].contains(ch) {
                    continue;
                }
                let word = &chars[b..b + ch.len_utf8()];
                if self.exact_any_char_has(query, t9, ch)
                    || self.prefix_first_char_has(query, t9, ch)
                    || self.exact_phrase_has(query, t9, word)
                    || self.prefix_phrase_has(query, t9, word, usize::MAX)
                    || (prefix_syls.start..i).any(|j| {
                        let (p2, c2) = self.syllables.get(j);
                        pinyin_matches(p2, query, t9, false) && tail_contains(c2, ch)
                    })
                {
                    continue;
                }
                push_cand!(word);
            }
        }

        // Pass 8: phrase initials (简拼), e.g. "nh" -> "你好", "sb" -> "设备"
        if matched_idx == 0 && query.len() >= 2 {
            for i in 0..phr_len {
                let (py, word) = self.phrases.get(i);
                if !initials_match(py, query, t9) {
                    continue;
                }
                if (0..i).any(|j| {
                    let (p2, w2) = self.phrases.get(j);
                    w2 == word && initials_match(p2, query, t9)
                }) {
                    continue;
                }
                push_cand!(word);
            }
        }

        (filled, false)
    }

    fn query_with_prefix<'a>(
        &'a self,
        query: &str,
        t9: bool,
        offset: usize,
        out: &mut [&'a str],
    ) -> (usize, bool, usize) {
        if query.is_empty() || out.is_empty() {
            return (0, false, query.len());
        }
        let (n, more) = self.query(query, t9, offset, out);
        if n > 0 {
            return (n, more, query.len());
        }
        if offset > 0 {
            let mut probe = [""; 1];
            if self.query(query, t9, 0, &mut probe).0 > 0 {
                return (0, false, query.len());
            }
        }
        let mut plen = query.len();
        while plen > 0 {
            plen -= 1;
            while plen > 0 && !query.is_char_boundary(plen) {
                plen -= 1;
            }
            if plen == 0 {
                break;
            }
            let sub = &query[..plen];
            let (sn, smore) = self.exact_only_query(sub, t9, offset, out);
            if sn > 0 {
                return (sn, smore, plen);
            }
            if offset > 0 {
                let mut probe = [""; 1];
                if self.exact_only_query(sub, t9, 0, &mut probe).0 > 0 {
                    return (0, false, plen);
                }
            }
        }
        (0, false, query.len())
    }
}

/// Built-in 411-syllable Mandarin Pinyin/T9 dictionary + common phrases in `.rodata`.
pub const DEFAULT_PINYIN_DICT: StaticPinyinDict = StaticPinyinDict {
    phrases: DictSource::Packed {
        entries: DEFAULT_PHRASES,
        sorted_keys: false,
    },
    syllables: DictSource::Packed {
        entries: DEFAULT_SYLLABLES,
        sorted_keys: true,
    },
};

// ---------------------------------------------------------------------------
// 3. ImeState — Multi-mode keyboard state machine
// ---------------------------------------------------------------------------

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum InputMode {
    #[default]
    ZhPinyin = 0,
    ZhT9 = 1,
    EnLower = 2,
    EnUpper = 3,
    Numeric = 4,
    Symbols = 5,
}

impl InputMode {
    #[inline]
    pub const fn is_chinese(self) -> bool {
        matches!(self, Self::ZhPinyin | Self::ZhT9)
    }

    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ZhPinyin => "Pin",
            Self::ZhT9 => "T9",
            Self::EnLower => "en",
            Self::EnUpper => "EN",
            Self::Numeric => "123",
            Self::Symbols => "Sym",
        }
    }
}

/// Logical output event produced by `ImeState` or `SoftKeyboard`.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum ImeEvent<'a> {
    None,
    Text(TextInput<'a>),
    /// Commit chosen prefix candidate while leaving remaining Pinyin/T9 preedit active.
    CommitCompose {
        commit: &'a str,
        compose: &'a str,
    },
    Done,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum HitAction {
    Mode(InputMode),
    Candidate(u8),
    PrevPage,
    NextPage,
    KeyboardPage(u8),
    Char(&'static str),
    Shift,
    Backspace,
    Space,
    ClearCode,
    CursorLeft,
    ToggleZhEn,
    Done,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
struct HitButton<'a> {
    rect: Rect,
    action: HitAction,
    label: &'a str,
    accent: bool,
    secondary: bool,
}

/// Customizable labels for `SoftKeyboard` functional keys.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct SoftKeyLabels<'a> {
    pub done: &'a str,
    pub space: &'a str,
    pub backspace: &'a str,
    pub clear: &'a str,
    pub pinyin: &'a str,
    pub t9: &'a str,
    pub en_lower: &'a str,
    pub en_upper: &'a str,
    pub numeric: &'a str,
    pub symbols: &'a str,
    pub shift: &'a str,
    pub shift_active: &'a str,
    pub zh_en: &'a str,
    pub en_zh: &'a str,
}

impl SoftKeyLabels<'static> {
    pub const DEFAULT: Self = Self {
        done: "OK",
        space: "Space",
        backspace: "Del",
        clear: "Clr",
        pinyin: "Pin",
        t9: "T9",
        en_lower: "En",
        en_upper: "ABC",
        numeric: "123",
        symbols: "Sym",
        shift: "Cap",
        shift_active: "cap",
        zh_en: "Zh/En",
        en_zh: "En/Zh",
    };
}

impl Default for SoftKeyLabels<'static> {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[derive(Clone, Eq, PartialEq, Debug)]
pub struct ImeState {
    mode: InputMode,
    code: [u8; MAX_CODE_BYTES],
    code_len: usize,
    page: u8,
    shift_once: bool,
    pressed_action: Option<HitAction>,
    cursor_idx: u16,
    keyboard_page: u8,
    key_line_height: core::cell::Cell<u16>,
    pointer_activated: bool,
    layout_size: core::cell::Cell<Size>,
    size_measured: core::cell::Cell<bool>,
    labels: SoftKeyLabels<'static>,
    rev: u32,
}

impl ImeState {
    pub const fn new(mode: InputMode) -> Self {
        Self {
            mode,
            code: [0; MAX_CODE_BYTES],
            code_len: 0,
            page: 0,
            shift_once: false,
            pressed_action: None,
            cursor_idx: 0,
            keyboard_page: 0,
            key_line_height: core::cell::Cell::new(0),
            pointer_activated: false,
            layout_size: core::cell::Cell::new(Size::new(320, 160)),
            size_measured: core::cell::Cell::new(false),
            labels: SoftKeyLabels::DEFAULT,
            rev: 1,
        }
    }

    #[inline]
    pub fn layout_size(&self) -> Size {
        self.layout_size.get()
    }

    #[inline]
    pub const fn with_layout_size(mut self, size: Size) -> Self {
        self.layout_size = core::cell::Cell::new(size);
        self.size_measured = core::cell::Cell::new(size.width > 0 && size.height > 0);
        self
    }

    #[inline]
    pub fn set_layout_size(&mut self, size: Size) {
        if size.width > 0 && size.height > 0 {
            self.layout_size.set(size);
            self.size_measured.set(true);
        }
    }

    #[inline]
    pub const fn cursor_idx(&self) -> usize {
        self.cursor_idx as usize
    }

    #[inline]
    pub const fn pointer_activated(&self) -> bool {
        self.pointer_activated
    }

    #[inline]
    pub const fn labels(&self) -> SoftKeyLabels<'static> {
        self.labels
    }

    #[inline]
    pub const fn with_labels(mut self, labels: SoftKeyLabels<'static>) -> Self {
        self.labels = labels;
        self
    }

    #[inline]
    pub fn set_labels(&mut self, labels: SoftKeyLabels<'static>) {
        self.labels = labels;
        self.bump();
    }

    #[inline]
    pub const fn mode(&self) -> InputMode {
        self.mode
    }

    #[inline]
    pub fn code(&self) -> &str {
        core::str::from_utf8(&self.code[..self.code_len]).unwrap_or("")
    }

    #[inline]
    pub const fn revision(&self) -> u32 {
        self.rev
    }

    #[inline]
    fn bump(&mut self) {
        self.rev = self.rev.wrapping_add(1).max(1);
    }

    pub fn set_mode(&mut self, mode: InputMode) -> ImeEvent<'static> {
        let cancel = self.code_len > 0;
        self.code_len = 0;
        self.page = 0;
        self.mode = mode;
        self.keyboard_page = 0;
        self.shift_once = false;
        self.cursor_idx = 0;
        self.bump();
        if cancel {
            ImeEvent::Text(TextInput::Cancel)
        } else {
            ImeEvent::None
        }
    }

    pub fn clear_composing(&mut self) -> ImeEvent<'static> {
        if self.code_len > 0 {
            self.code_len = 0;
            self.page = 0;
            self.bump();
            ImeEvent::Text(TextInput::Cancel)
        } else {
            ImeEvent::None
        }
    }

    pub fn press_char(&mut self, s: &'static str) -> ImeEvent<'_> {
        if self.mode == InputMode::ZhPinyin && s.len() == 1 && s.as_bytes()[0].is_ascii_lowercase()
        {
            if self.code_len < MAX_CODE_BYTES {
                self.code[self.code_len] = s.as_bytes()[0];
                self.code_len += 1;
                self.page = 0;
                self.bump();
            }
            let code_str = core::str::from_utf8(&self.code[..self.code_len]).unwrap_or("");
            return ImeEvent::Text(TextInput::Compose(code_str));
        }

        let cancel_first = self.code_len > 0;
        if cancel_first {
            self.code_len = 0;
            self.page = 0;
        }
        if self.shift_once && self.mode == InputMode::EnUpper {
            self.mode = InputMode::EnLower;
            self.shift_once = false;
        }
        self.bump();
        ImeEvent::Text(TextInput::Commit(s))
    }

    pub fn press_t9_digit(&mut self, digit: u8) -> ImeEvent<'_> {
        if self.mode == InputMode::ZhT9 && (b'2'..=b'9').contains(&digit) {
            if self.code_len < MAX_CODE_BYTES {
                self.code[self.code_len] = digit;
                self.code_len += 1;
                self.page = 0;
                self.bump();
            }
            let code_str = core::str::from_utf8(&self.code[..self.code_len]).unwrap_or("");
            return ImeEvent::Text(TextInput::Compose(code_str));
        }
        ImeEvent::None
    }

    pub fn press_backspace(&mut self) -> ImeEvent<'_> {
        if self.code_len > 0 {
            self.code_len -= 1;
            self.page = 0;
            self.bump();
            if self.code_len == 0 {
                return ImeEvent::Text(TextInput::Cancel);
            }
            let code_str = core::str::from_utf8(&self.code[..self.code_len]).unwrap_or("");
            return ImeEvent::Text(TextInput::Compose(code_str));
        }
        self.bump();
        ImeEvent::Text(TextInput::Backspace)
    }

    pub fn select_candidate<'a, D: ImeDict>(
        &'a mut self,
        slot_idx: usize,
        dict: &'a D,
    ) -> ImeEvent<'a> {
        if !D::SUPPORTS_CJK || self.code_len == 0 || !self.mode.is_chinese() {
            return ImeEvent::None;
        }
        let mut cands = [""; MAX_CANDS_SHOWN];
        let offset = usize::from(self.page) * MAX_CANDS_SHOWN;
        let query = core::str::from_utf8(&self.code[..self.code_len]).unwrap_or("");
        let t9 = self.mode == InputMode::ZhT9;
        let (n, _, consumed) = dict.query_with_prefix(query, t9, offset, &mut cands);
        let Some(&chosen) = cands[..n].get(slot_idx) else {
            return ImeEvent::None;
        };
        let consumed = consumed.min(self.code_len);
        if consumed < self.code_len {
            let rem = self.code_len - consumed;
            self.code.copy_within(consumed..self.code_len, 0);
            self.code_len = rem;
            self.page = 0;
            self.bump();
            let compose = core::str::from_utf8(&self.code[..self.code_len]).unwrap_or("");
            ImeEvent::CommitCompose {
                commit: chosen,
                compose,
            }
        } else {
            self.code_len = 0;
            self.page = 0;
            self.bump();
            ImeEvent::Text(TextInput::Commit(chosen))
        }
    }

    pub fn press_space<'a, D: ImeDict>(&'a mut self, dict: &'a D) -> ImeEvent<'a> {
        if D::SUPPORTS_CJK && self.code_len > 0 && self.mode.is_chinese() {
            let mut probe = [""; 1];
            let offset = usize::from(self.page) * MAX_CANDS_SHOWN;
            let query = core::str::from_utf8(&self.code[..self.code_len]).unwrap_or("");
            let t9 = self.mode == InputMode::ZhT9;
            if dict.query_with_prefix(query, t9, offset, &mut probe).0 > 0 {
                return self.select_candidate(0, dict);
            }
            self.code_len = 0;
            self.page = 0;
            self.bump();
            return ImeEvent::Text(TextInput::Cancel);
        }
        self.bump();
        ImeEvent::Text(TextInput::Commit(" "))
    }

    pub fn prev_page(&mut self) -> bool {
        if self.page > 0 {
            self.page -= 1;
            self.bump();
            true
        } else {
            false
        }
    }

    pub fn next_page<D: ImeDict>(&mut self, dict: &D) -> bool {
        if !D::SUPPORTS_CJK || self.code_len == 0 || !self.mode.is_chinese() {
            return false;
        }
        let mut cands = [""; MAX_CANDS_SHOWN];
        let offset = usize::from(self.page) * MAX_CANDS_SHOWN;
        let query = core::str::from_utf8(&self.code[..self.code_len]).unwrap_or("");
        let t9 = self.mode == InputMode::ZhT9;
        let (_, more, _) = dict.query_with_prefix(query, t9, offset, &mut cands);
        if more {
            self.page = self.page.saturating_add(1);
            self.bump();
            true
        } else {
            false
        }
    }

    pub fn toggle_shift(&mut self) {
        self.mode = match self.mode {
            InputMode::EnLower => {
                self.shift_once = true;
                InputMode::EnUpper
            }
            InputMode::EnUpper => {
                self.shift_once = false;
                InputMode::EnLower
            }
            _ => self.mode,
        };
        self.bump();
    }

    pub fn toggle_zh_en(&mut self) -> ImeEvent<'static> {
        let next = match self.mode {
            InputMode::ZhPinyin | InputMode::ZhT9 => InputMode::EnLower,
            _ => InputMode::ZhPinyin,
        };
        self.set_mode(next)
    }

    fn apply_action<'a, D: ImeDict>(&'a mut self, act: HitAction, dict: &'a D) -> ImeEvent<'a> {
        if !D::SUPPORTS_CJK && self.mode.is_chinese() {
            self.mode = InputMode::EnLower;
            self.code_len = 0;
            self.page = 0;
        }
        match act {
            HitAction::Mode(m) => self.set_mode(if !D::SUPPORTS_CJK && m.is_chinese() {
                InputMode::EnLower
            } else {
                m
            }),
            HitAction::Candidate(idx) => self.select_candidate(usize::from(idx), dict),
            HitAction::KeyboardPage(page) => {
                self.keyboard_page = page;
                self.bump();
                ImeEvent::None
            }
            HitAction::PrevPage => {
                self.prev_page();
                ImeEvent::None
            }
            HitAction::NextPage => {
                self.next_page(dict);
                ImeEvent::None
            }
            HitAction::Char(s) => {
                if D::SUPPORTS_CJK
                    && self.mode == InputMode::ZhT9
                    && s.len() == 1
                    && (b'2'..=b'9').contains(&s.as_bytes()[0])
                {
                    return self.press_t9_digit(s.as_bytes()[0]);
                }
                self.press_char(s)
            }
            HitAction::Shift => {
                self.toggle_shift();
                ImeEvent::None
            }
            HitAction::Backspace => self.press_backspace(),
            HitAction::Space => self.press_space(dict),
            HitAction::ClearCode => self.clear_composing(),
            HitAction::CursorLeft => {
                self.code_len = 0;
                self.page = 0;
                self.bump();
                ImeEvent::Text(TextInput::Left)
            }
            HitAction::ToggleZhEn => {
                if D::SUPPORTS_CJK {
                    self.toggle_zh_en()
                } else {
                    self.toggle_shift();
                    ImeEvent::None
                }
            }
            HitAction::Done => ImeEvent::Done,
        }
    }

    /// Lookup the widget-local rectangle of the keycap or candidate chip matching `label`.
    pub fn key_rect(&self, dict: &impl ImeDict, size: Size, label: &str) -> Option<Rect> {
        let mut found = None;
        let _ = emit_keyboard_layout(self, dict, size, |btn| {
            if found.is_none() && btn.label == label {
                found = Some(btn.rect);
            }
            Ok(())
        });
        found
    }
}

impl Default for ImeState {
    fn default() -> Self {
        Self::new(InputMode::ZhPinyin)
    }
}

// ---------------------------------------------------------------------------
// 4. Single-Node TextBox & SoftKeyboard Widgets
// ---------------------------------------------------------------------------

/// Declare a single-node focusable, scrollable, touch-editable UTF-8 `TextBox` (caret tracks focus/editing).
#[track_caller]
pub fn text_box<const CAP: usize>(
    ui: &mut Children<'_, '_>,
    key: Key,
    editor: &FixedTextEditor<CAP>,
    placeholder: &str,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    text_box_with_focus(ui, key, editor, placeholder, false, theme)
}

/// Declare a single-node UTF-8 `TextBox` with explicit active/caret visibility for multi-field forms.
#[track_caller]
pub fn text_box_with_focus<const CAP: usize>(
    ui: &mut Children<'_, '_>,
    key: Key,
    editor: &FixedTextEditor<CAP>,
    placeholder: &str,
    active: bool,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let text_ref = if editor.is_empty() {
        ui.text_dyn(placeholder)?
    } else {
        let mut tmp = [0u8; MAX_DISPLAY_BYTES];
        let (disp, _, _, _) = editor.format_display(&mut tmp);
        ui.text_dyn(disp)?
    };
    ui.custom(key, text_box_props(theme).text(text_ref).checked(active))?;
    ui.set_custom_rev(key, editor.revision())
}

/// Geometry, interaction and appearance of a single-line text box.
/// A model-backed output can supply text, caret visibility and revision on this leaf.
pub fn text_box_props(theme: &Theme) -> NodeProps {
    let h = u32::from(theme.density.control_height.max(16).max(
        if theme.font() == FontId::Display28 {
            crate::font_min_line_height(FontId::Display28).saturating_add(4)
        } else {
            0
        },
    ));
    NodeProps {
        bg: Some(theme.surface),
        fg: theme.text,
        accent: theme.accent,
        focus_color: theme.focus,
        focus_ring: theme.interaction.focus,
        border_color: Some(theme.border),
        border_width: theme.shape.border_width,
        overlay_color: theme.border,
        radius: theme.shape.radius_md,
        smooth_corners: theme.shape.smooth_corners,
        font: theme.font(),
        width: Length::Fill(1),
        height: Length::Px(h),
        monochrome: Some(theme.is_monochrome()),
        style_source: theme.source.declared(),
        parts: theme.parts.resolve(crate::WidgetClass::TEXT_INPUT),
        ..NodeProps::new().input(InputSpec::TRIGGER.with_pointer_capture(PointerCaptureMode::Free))
    }
}

/// Paint a `TextBox` (border, scrolled display text, preedit underline, and 2 px focus caret).
pub fn paint_text_box<const CAP: usize>(
    editor: &FixedTextEditor<CAP>,
    props: &StoredProps,
    state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    if sz.width < 8 || sz.height < 10 {
        return Ok(());
    }
    let show_caret = state.focused || state.checked || state.editing;
    let active_border =
        (state.focused && !props.focus_ring().enabled) || state.checked || state.editing;
    let border_col = if active_border {
        props.focus_color
    } else {
        props.border_color().unwrap_or(props.accent)
    };
    let bg = props.bg().unwrap_or(Rgb565::new(3, 5, 8));
    let bw = if canvas.parts().has_painter() {
        0
    } else {
        props.border_width
    };
    canvas.body_surface(Some(bg), (bw > 0).then_some(border_col), bw)?;

    let inner = Rect::new(
        TEXT_BOX_PAD_X,
        2,
        sz.width.saturating_sub((TEXT_BOX_PAD_X * 2) as u32),
        sz.height.saturating_sub(4),
    );
    if inner.w == 0 || inner.h == 0 {
        return Ok(());
    }

    let font = props.font();
    let line_h = canvas.line_height(font).max(8).min(inner.h);
    let text_y = inner.y + ((inner.h.saturating_sub(line_h)) / 2) as i32;

    canvas.push_clip(inner);
    if editor.is_empty() {
        let placeholder_col = if canvas.is_monochrome() {
            props.fg
        } else {
            blend_muted(props.fg, bg)
        };
        canvas.node_text(
            Rect::new(inner.x, text_y, inner.w, line_h),
            props,
            placeholder_col,
            TextAlign::Start,
        )?;
        if show_caret {
            canvas.fill(Rect::new(inner.x, text_y, 2, line_h), props.accent)?;
        }
    } else {
        let mut tmp = [0u8; MAX_DISPLAY_BYTES];
        let (disp, pre_start_b, pre_end_b, caret_b) = editor.format_display(&mut tmp);
        let measure_span = |s: &str| -> i32 {
            canvas
                .measure_text_full(
                    font,
                    s,
                    u32::MAX / 4,
                    1,
                    EllipsisMode::None,
                    TextAlign::Start,
                    WrapMode::None,
                    0,
                    0,
                )
                .size
                .width as i32
        };
        let pre_start_x = measure_span(&disp[..pre_start_b]);
        let pre_end_x = measure_span(&disp[..pre_end_b]);
        let caret_x = measure_span(&disp[..caret_b]);
        let total_w = measure_span(disp);
        let scroll_x = (caret_x + 3 - inner.w as i32).max(0);

        let draw_w = (total_w.max(0) as u32).saturating_add(16).max(inner.w);
        canvas.node_text(
            Rect::new(inner.x - scroll_x, text_y, draw_w, line_h),
            props,
            props.fg,
            TextAlign::Start,
        )?;

        if !editor.preedit().is_empty() && pre_end_x > pre_start_x {
            let x0 = pre_start_x - scroll_x;
            let x1 = pre_end_x - scroll_x;
            let uy = (text_y + line_h as i32).min(inner.y + inner.h as i32 - 1);
            if x1 > x0 {
                canvas.line(
                    Point::new(inner.x + x0, uy),
                    Point::new(inner.x + x1, uy),
                    props.accent,
                    1,
                    false,
                )?;
            }
        }
        if show_caret {
            let w = inner.w.min(2);
            let cx = (inner.x + caret_x - scroll_x).clamp(inner.x, inner.x + (inner.w - w) as i32);
            canvas.fill(Rect::new(cx, text_y, w, line_h), props.accent)?;
        }
    }
    canvas.pop_clip();
    Ok(())
}

/// Handle touch press on `TextBox` to reposition cursor.
pub fn text_box_on_pointer<const CAP: usize>(
    editor: &mut FixedTextEditor<CAP>,
    ev: PointerEvent,
    font: Option<&Lf4Font<'_>>,
) -> bool {
    if ev.phase != PointerPhase::Down {
        return false;
    }
    let inner_w = ev.size.width.saturating_sub((TEXT_BOX_PAD_X * 2) as u32) as i32;
    let (_, _, _, caret_x) = measure_editor_spans(editor, font);
    let scroll_x = (caret_x + 3 - inner_w).max(0);
    editor.place_display_cursor(ev.local.x, scroll_x, font)
}

/// Handle touch press on `TextBox` using an arbitrary [`TextMeasurer`] for exact proportional/CJK metrics.
pub fn text_box_on_pointer_measured<const CAP: usize>(
    editor: &mut FixedTextEditor<CAP>,
    ev: PointerEvent,
    font: FontId,
    measurer: &dyn liuli::core::layout::TextMeasurer,
) -> bool {
    if ev.phase != PointerPhase::Down {
        return false;
    }
    let measure_w = |s: &str| -> i32 {
        measurer
            .measure_text(font, s, u32::MAX / 4, 1, false, TextAlign::Start)
            .size
            .width as i32
    };
    let mut tmp = [0u8; MAX_DISPLAY_BYTES];
    let (disp, _, _, caret_b) = editor.format_display(&mut tmp);
    let caret_x = measure_w(&disp[..caret_b]);
    let inner_w = ev.size.width.saturating_sub((TEXT_BOX_PAD_X * 2) as u32) as i32;
    let scroll_x = (caret_x + 3 - inner_w).max(0);
    let target_x = ev
        .local
        .x
        .saturating_sub(TEXT_BOX_PAD_X)
        .saturating_add(scroll_x)
        .max(0);

    let text = editor.text();
    let cur = editor.cursor().min(text.len());
    let pre = editor.preedit();
    let masked = editor.password;
    let mut disp_bytes = 0usize;
    let mut pos = 0usize;
    let mut best_pos = 0usize;
    let mut best_dist = target_x.abs();
    let mut rem_budget = disp.len();

    let mut step_slice = |slice: &str, committed: bool, mask_chars: bool| {
        for (idx, ch) in slice.char_indices() {
            let step_bytes = if mask_chars { 1 } else { ch.len_utf8() };
            if step_bytes > rem_budget {
                break;
            }
            rem_budget -= step_bytes;
            disp_bytes += step_bytes;
            if committed {
                pos += ch.len_utf8();
            }
            let boundary_x = measure_w(&disp[..disp_bytes]);
            let dist = (target_x - boundary_x).abs();
            let is_tail = committed && idx + ch.len_utf8() == slice.len() && pre.is_empty();
            if dist < best_dist || (is_tail && dist == best_dist) {
                best_dist = dist;
                best_pos = pos;
            }
        }
    };
    step_slice(&text[..cur], true, masked);
    step_slice(pre, false, editor.masks_preedit());
    step_slice(&text[cur..], true, masked);

    editor.set_cursor_at_committed(best_pos)
}

/// Synchronized controller bundling [`FixedTextEditor`] + [`ImeState`] with automatic preedit sync.
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct ImeController<const CAP: usize> {
    pub editor: FixedTextEditor<CAP>,
    pub ime: ImeState,
}

impl<const CAP: usize> ImeController<CAP> {
    pub const fn new(mode: InputMode) -> Self {
        Self {
            editor: FixedTextEditor::new(),
            ime: ImeState::new(mode),
        }
    }

    pub const fn with_editor(mode: InputMode, editor: FixedTextEditor<CAP>) -> Self {
        Self {
            editor,
            ime: ImeState::new(mode),
        }
    }

    /// Cancel any active composing state in both [`ImeState`] and [`FixedTextEditor`].
    pub fn cancel_preedit(&mut self) -> bool {
        let ime_had = !self.ime.code().is_empty();
        let _ = self.ime.clear_composing();
        let ed_had = self.editor.apply(TextInput::Cancel);
        ime_had || ed_had
    }

    /// Apply an [`ImeEvent`] to the editor, returning `(changed, done)`.
    pub fn apply_event(&mut self, ev: ImeEvent<'_>) -> (bool, bool) {
        match ev {
            ImeEvent::None => (false, false),
            ImeEvent::Done => (self.cancel_preedit(), true),
            other => (self.editor.apply_ime(other), false),
        }
    }

    /// Reposition cursor via `TextBox` pointer event and synchronize/cancel any active IME composition.
    pub fn on_textbox_pointer(&mut self, ev: PointerEvent, font: Option<&Lf4Font<'_>>) -> bool {
        let mut changed = text_box_on_pointer(&mut self.editor, ev, font);
        if ev.phase == PointerPhase::Down && !self.ime.code().is_empty() {
            let _ = self.ime.clear_composing();
            changed = true;
        }
        changed
    }

    /// Reposition cursor via measured `TextBox` pointer event and cancel any active IME composition.
    pub fn on_textbox_pointer_measured(
        &mut self,
        ev: PointerEvent,
        font: FontId,
        measurer: &dyn liuli::core::layout::TextMeasurer,
    ) -> bool {
        let mut changed = text_box_on_pointer_measured(&mut self.editor, ev, font, measurer);
        if ev.phase == PointerPhase::Down && !self.ime.code().is_empty() {
            let _ = self.ime.clear_composing();
            changed = true;
        }
        changed
    }

    /// Route a pointer event on [`soft_keyboard`] into both [`ImeState`] and [`FixedTextEditor`].
    pub fn on_keyboard_pointer<D: ImeDict>(&mut self, dict: &D, ev: PointerEvent) -> (bool, bool) {
        let before = self.ime.revision();
        let (edited, done) = match soft_keyboard_on_pointer(&mut self.ime, dict, ev) {
            ImeEvent::None => (false, false),
            ImeEvent::Done => (self.cancel_preedit(), true),
            other => (self.editor.apply_ime(other), false),
        };
        (edited || before != self.ime.revision(), done)
    }

    /// Route 2D D-pad / tab navigation onto [`soft_keyboard`].
    pub fn on_keyboard_nav<D: ImeDict>(&mut self, dict: &D, dir: NavDir) -> bool {
        soft_keyboard_on_nav(&mut self.ime, dict, dir)
    }

    /// Route rotary/button [`ActionKind`] onto [`soft_keyboard`], returning `(changed, done)`.
    pub fn on_keyboard_action<D: ImeDict>(&mut self, dict: &D, action: ActionKind) -> (bool, bool) {
        let before = self.ime.revision();
        let (edited, done) = match soft_keyboard_on_action(&mut self.ime, dict, action) {
            ImeEvent::None => (false, false),
            ImeEvent::Done => (self.cancel_preedit(), true),
            other => (self.editor.apply_ime(other), false),
        };
        (edited || before != self.ime.revision(), done)
    }
}

#[inline]
fn blend_muted(fg: Rgb565, bg: Rgb565) -> Rgb565 {
    use liuli::core::geometry::{IntoStorage, RawU16};
    let f = fg.into_storage();
    let b = bg.into_storage();
    let r = (((f >> 11) + (b >> 11)) / 2) & 0x1F;
    let g = ((((f >> 5) & 0x3F) + ((b >> 5) & 0x3F)) / 2) & 0x3F;
    let bl = (((f & 0x1F) + (b & 0x1F)) / 2) & 0x1F;
    Rgb565::from(RawU16::new((r << 11) | (g << 5) | bl))
}

/// Height for the candidate bar and four key rows using the actual Small12 face.
pub fn soft_keyboard_min_height(fonts: &dyn liuli::core::layout::TextMeasurer) -> u16 {
    keyboard_full_height(fonts.line_height(FontId::Small12).max(1))
}

fn keyboard_full_height(line: u32) -> u16 {
    // One pixel of breathing room on each side of each label, two-pixel outer
    // padding and four two-pixel gaps between the five rows.
    line.saturating_add(2)
        .saturating_mul(5)
        .saturating_add(12)
        .min(u32::from(u16::MAX)) as u16
}

/// Fit the keyboard into the height remaining alongside the active field.
/// At less than the full measured height the same keys are paged, with touchable
/// previous/next controls that can also be selected by keypad or encoder.
/// Reserve at least one Small12 line plus four pixels for a readable compact row.
#[track_caller]
pub fn soft_keyboard_measured(
    ui: &mut Children<'_, '_>,
    key: Key,
    state: &ImeState,
    max_height: u16,
    fonts: &dyn liuli::core::layout::TextMeasurer,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    let line = fonts
        .line_height(FontId::Small12)
        .clamp(1, u32::from(u16::MAX)) as u16;
    state.key_line_height.set(line);
    declare_soft_keyboard(
        ui,
        key,
        state,
        max_height.min(keyboard_full_height(u32::from(line))),
        theme.borrow(),
    )
}

/// Declare the single-node `SoftKeyboard` widget (candidate bar + multi-mode keycap grid).
#[track_caller]
pub fn soft_keyboard(
    ui: &mut Children<'_, '_>,
    key: Key,
    state: &ImeState,
    height: u16,
    theme: impl core::borrow::Borrow<Theme>,
) -> Result<(), BuildError> {
    state.key_line_height.set(0);
    declare_soft_keyboard(ui, key, state, height, theme.borrow())
}

fn declare_soft_keyboard(
    ui: &mut Children<'_, '_>,
    key: Key,
    state: &ImeState,
    height: u16,
    theme: &Theme,
) -> Result<(), BuildError> {
    if !state.size_measured.get() {
        let vp_w = ui.viewport_size().width;
        if vp_w > 0 && height > 0 {
            state.layout_size.set(Size::new(vp_w, u32::from(height)));
        }
    }
    ui.custom(
        key,
        NodeProps {
            bg: Some(theme.surface),
            fg: theme.text,
            accent: theme.accent,
            focus_color: theme.focus,
            focus_ring: theme.interaction.focus,
            focus_scope: FocusScope::ScopeCycle,
            border_color: Some(theme.border),
            border_width: theme.shape.border_width,
            radius: theme.shape.radius_sm,
            font: FontId::Small12,
            width: Length::Fill(1),
            height: Length::Px(height.into()),
            monochrome: Some(theme.is_monochrome()),
            style_source: theme.source.declared(),
            ..NodeProps::new().input(
                InputSpec::TRIGGER
                    .with_pointer_capture(PointerCaptureMode::Free)
                    .with_editable(true)
                    .with_nav_2d(true),
            )
        },
    )?;
    ui.set_custom_rev(key, state.revision())
}

fn emit_key_row<'a>(
    w: i32,
    pad: i32,
    gap: i32,
    ry: i32,
    row_h: i32,
    specs: &[(&'a str, HitAction, u8, bool, bool)],
    emit: &mut impl FnMut(HitButton<'a>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    let count = specs.len() as i32;
    let total_units: i32 = specs.iter().map(|s| i32::from(s.2)).sum();
    let avail = (w - pad * 2 - gap * (count - 1)).max(count);
    let mut x = pad;
    for (idx, &(lbl, act, units, accent, secondary)) in specs.iter().enumerate() {
        let kw = if idx + 1 == specs.len() {
            (w - pad - x).max(4)
        } else {
            (avail * i32::from(units) / total_units.max(1)).max(4)
        };
        emit(HitButton {
            rect: Rect::new(x, ry, kw as u32, row_h as u32),
            action: act,
            label: lbl,
            accent,
            secondary,
        })?;
        x += kw + gap;
    }
    Ok(())
}

fn emit_keyboard_layout<'a, D: ImeDict>(
    state: &'a ImeState,
    dict: &'a D,
    size: Size,
    mut emit: impl FnMut(HitButton<'a>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    let line = u32::from(state.key_line_height.get());
    if line == 0 || size.height >= u32::from(keyboard_full_height(line)) {
        return emit_full_keyboard(state, dict, size, emit);
    }
    if size.width < 24 || size.height < line + 4 {
        return Ok(());
    }

    // Reuse the ordered keys (including candidates) from the full keyboard.
    // Generate them on demand rather than storing another key map in MCU RAM.
    let virtual_size = Size::new(
        size.width.max(320),
        u32::from(keyboard_full_height(line)).max(160),
    );
    let mut count = 0usize;
    emit_full_keyboard(state, dict, virtual_size, |_| {
        count += 1;
        Ok(())
    })?;
    let arrow_w = (line + 2).min(size.width / 4);
    let available = size.width - (arrow_w + 2) * 2;
    let columns = (available / (line * 3 + 4)).max(1);
    let rows = ((size.height - 2) / (line + 2)).max(1);
    let per_page = (rows * columns) as usize;
    let pages = count.div_ceil(per_page).max(1);
    let page = usize::from(state.keyboard_page).min(pages - 1);
    let page_first = page * per_page;
    let row_h = (size.height - 2) / rows;
    let x_start = arrow_w + 2;
    let mut index = 0;
    emit_full_keyboard(state, dict, virtual_size, |mut button| {
        let k = index;
        index += 1;
        if k >= page_first && k - page_first < per_page {
            let local = (k - page_first) as u32;
            let column = local % columns;
            let x = x_start + column * available / columns;
            let right = x_start + (column + 1) * available / columns;
            button.rect = Rect::new(
                x as i32,
                (1 + (local / columns) * row_h) as i32,
                right - x - 1,
                row_h - 1,
            );
            emit(button)?;
        }
        Ok(())
    })?;
    for (x, label, target) in [
        (1, "<", (page + pages - 1) % pages),
        (size.width - 1 - arrow_w, ">", (page + 1) % pages),
    ] {
        emit(HitButton {
            rect: Rect::new(x as i32, 1, arrow_w, size.height - 2),
            action: HitAction::KeyboardPage(target as u8),
            label,
            accent: false,
            secondary: true,
        })?;
    }
    Ok(())
}

fn emit_full_keyboard<'a, D: ImeDict>(
    state: &'a ImeState,
    dict: &'a D,
    size: Size,
    mut emit: impl FnMut(HitButton<'a>) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    let w = size.width as i32;
    let h = size.height as i32;
    if w < 48 || h < 32 {
        return Ok(());
    }
    let compact = w < 140 || h < 80;
    let pad = if compact { 1i32 } else { 3i32 };
    let gap = if compact { 1i32 } else { 2i32 };
    let bar_h = if compact {
        (h / 5).clamp(9, 18)
    } else {
        ((h / 5).clamp(22, 30)) - 2
    };
    let measured = state.key_line_height.get() != 0;
    let (pad, gap, bar_h) = if measured {
        (2, 2, (h - 12) / 5)
    } else {
        (pad, gap, bar_h)
    };
    let bar_y = pad;
    let grid_y = bar_y + bar_h + gap + i32::from(!compact && !measured);
    let grid_h = (h - grid_y - pad).max(16);
    let row_h = ((grid_h - gap * 3) / 4).max(4);

    // Top bar: candidate strip when Chinese composing, otherwise quick mode switcher + OK.
    let effective_mode = if !D::SUPPORTS_CJK && state.mode.is_chinese() {
        InputMode::EnLower
    } else {
        state.mode
    };
    let mut cands = [""; MAX_CANDS_SHOWN];
    let query = state.code();
    let has_cands = if D::SUPPORTS_CJK && !query.is_empty() && effective_mode.is_chinese() {
        let offset = usize::from(state.page) * MAX_CANDS_SHOWN;
        let (cnt, has_more, _) =
            dict.query_with_prefix(query, effective_mode == InputMode::ZhT9, offset, &mut cands);
        let inner_w = (w - pad * 2).max(16);
        let pager_w = 20.min((inner_w / 5).max(8));
        let max_code_w = (inner_w / 3).max(12);
        let code_w = ((query.len() as i32) * 8 + 12).clamp(12, max_code_w);
        emit(HitButton {
            rect: Rect::new(pad, bar_y, code_w as u32, bar_h as u32),
            action: HitAction::ClearCode,
            label: query,
            accent: false,
            secondary: true,
        })?;
        let prev_x = pad + code_w + gap;
        emit(HitButton {
            rect: Rect::new(prev_x, bar_y, pager_w as u32, bar_h as u32),
            action: HitAction::PrevPage,
            label: "<",
            accent: false,
            secondary: true,
        })?;
        let next_x = w - pad - pager_w;
        let area_x = prev_x + pager_w + gap;
        let area_w = (next_x - gap - area_x).max(0);
        if cnt > 0 && area_w > 10 {
            let slot_w = (area_w - gap * (cnt as i32 - 1)) / (cnt as i32);
            for (i, &cand) in cands[..cnt].iter().enumerate() {
                let cx = area_x + (i as i32) * (slot_w + gap);
                emit(HitButton {
                    rect: Rect::new(cx, bar_y, slot_w.max(1) as u32, bar_h as u32),
                    action: HitAction::Candidate(i as u8),
                    label: cand,
                    accent: i == 0,
                    secondary: false,
                })?;
            }
        }
        emit(HitButton {
            rect: Rect::new(next_x, bar_y, pager_w as u32, bar_h as u32),
            action: HitAction::NextPage,
            label: if has_more { ">" } else { "." },
            accent: false,
            secondary: true,
        })?;
        true
    } else {
        false
    };

    if !has_cands {
        let lbls = state.labels;
        let cjk_tabs: [(InputMode, &str); 5] = [
            (InputMode::ZhPinyin, lbls.pinyin),
            (InputMode::ZhT9, lbls.t9),
            (InputMode::EnLower, lbls.en_lower),
            (InputMode::Numeric, lbls.numeric),
            (InputMode::Symbols, lbls.symbols),
        ];
        let ascii_tabs: [(InputMode, &str); 3] = [
            (InputMode::EnLower, lbls.en_lower),
            (InputMode::Numeric, lbls.numeric),
            (InputMode::Symbols, lbls.symbols),
        ];
        let tabs: &[(InputMode, &str)] = if D::SUPPORTS_CJK {
            &cjk_tabs
        } else {
            &ascii_tabs
        };
        let cols = (tabs.len() + 1) as i32;
        let avail = w - pad * 2 - gap * (cols - 1);
        let cw = (avail / cols).max(8);
        for (i, &(m, lbl)) in tabs.iter().enumerate() {
            let active = match (m, effective_mode) {
                (InputMode::EnLower, InputMode::EnLower | InputMode::EnUpper) => true,
                _ => m == effective_mode,
            };
            let x = pad + (i as i32) * (cw + gap);
            emit(HitButton {
                rect: Rect::new(x, bar_y, cw as u32, bar_h as u32),
                action: HitAction::Mode(m),
                label: lbl,
                accent: active,
                secondary: true,
            })?;
        }
        let ok_x = pad + (tabs.len() as i32) * (cw + gap);
        let ok_w = (w - pad - ok_x).max(8);
        emit(HitButton {
            rect: Rect::new(ok_x, bar_y, ok_w as u32, bar_h as u32),
            action: HitAction::Done,
            label: state.labels.done,
            accent: true,
            secondary: false,
        })?;
    }

    let row_y = |r: i32| grid_y + r * (row_h + gap);

    match effective_mode {
        InputMode::ZhPinyin | InputMode::EnLower | InputMode::EnUpper => {
            let upper = effective_mode == InputMode::EnUpper;
            let r0 = if upper {
                [
                    ("Q", HitAction::Char("Q"), 2, false, false),
                    ("W", HitAction::Char("W"), 2, false, false),
                    ("E", HitAction::Char("E"), 2, false, false),
                    ("R", HitAction::Char("R"), 2, false, false),
                    ("T", HitAction::Char("T"), 2, false, false),
                    ("Y", HitAction::Char("Y"), 2, false, false),
                    ("U", HitAction::Char("U"), 2, false, false),
                    ("I", HitAction::Char("I"), 2, false, false),
                    ("O", HitAction::Char("O"), 2, false, false),
                    ("P", HitAction::Char("P"), 2, false, false),
                ]
            } else {
                [
                    ("q", HitAction::Char("q"), 2, false, false),
                    ("w", HitAction::Char("w"), 2, false, false),
                    ("e", HitAction::Char("e"), 2, false, false),
                    ("r", HitAction::Char("r"), 2, false, false),
                    ("t", HitAction::Char("t"), 2, false, false),
                    ("y", HitAction::Char("y"), 2, false, false),
                    ("u", HitAction::Char("u"), 2, false, false),
                    ("i", HitAction::Char("i"), 2, false, false),
                    ("o", HitAction::Char("o"), 2, false, false),
                    ("p", HitAction::Char("p"), 2, false, false),
                ]
            };
            emit_key_row(w, pad, gap, row_y(0), row_h, &r0, &mut emit)?;

            let r1 = if upper {
                [
                    ("A", HitAction::Char("A"), 2, false, false),
                    ("S", HitAction::Char("S"), 2, false, false),
                    ("D", HitAction::Char("D"), 2, false, false),
                    ("F", HitAction::Char("F"), 2, false, false),
                    ("G", HitAction::Char("G"), 2, false, false),
                    ("H", HitAction::Char("H"), 2, false, false),
                    ("J", HitAction::Char("J"), 2, false, false),
                    ("K", HitAction::Char("K"), 2, false, false),
                    ("L", HitAction::Char("L"), 2, false, false),
                ]
            } else {
                [
                    ("a", HitAction::Char("a"), 2, false, false),
                    ("s", HitAction::Char("s"), 2, false, false),
                    ("d", HitAction::Char("d"), 2, false, false),
                    ("f", HitAction::Char("f"), 2, false, false),
                    ("g", HitAction::Char("g"), 2, false, false),
                    ("h", HitAction::Char("h"), 2, false, false),
                    ("j", HitAction::Char("j"), 2, false, false),
                    ("k", HitAction::Char("k"), 2, false, false),
                    ("l", HitAction::Char("l"), 2, false, false),
                ]
            };
            // Half-key horizontal inset for staggered middle QWERTY row.
            let mid_inset = (w / 22).max(4);
            let ry1 = row_y(1);
            let avail1 = (w - (pad + mid_inset) * 2 - gap * 8).max(9);
            let mut x1 = pad + mid_inset;
            let kw1 = avail1 / 9;
            for (idx, &(lbl, act, _, accent, secondary)) in r1.iter().enumerate() {
                let wk = if idx == 8 {
                    w - pad - mid_inset - x1
                } else {
                    kw1
                };
                emit(HitButton {
                    rect: Rect::new(x1, ry1, wk.max(4) as u32, row_h as u32),
                    action: act,
                    label: lbl,
                    accent,
                    secondary,
                })?;
                x1 += wk + gap;
            }

            let lbls = state.labels;
            let r2 = if upper {
                [
                    (lbls.shift_active, HitAction::Shift, 3, true, true),
                    ("Z", HitAction::Char("Z"), 2, false, false),
                    ("X", HitAction::Char("X"), 2, false, false),
                    ("C", HitAction::Char("C"), 2, false, false),
                    ("V", HitAction::Char("V"), 2, false, false),
                    ("B", HitAction::Char("B"), 2, false, false),
                    ("N", HitAction::Char("N"), 2, false, false),
                    ("M", HitAction::Char("M"), 2, false, false),
                    (lbls.backspace, HitAction::Backspace, 3, false, true),
                ]
            } else {
                let first_lbl = if D::SUPPORTS_CJK && effective_mode == InputMode::ZhPinyin {
                    lbls.t9
                } else {
                    lbls.shift
                };
                let first_act = if D::SUPPORTS_CJK && effective_mode == InputMode::ZhPinyin {
                    HitAction::Mode(InputMode::ZhT9)
                } else {
                    HitAction::Shift
                };
                [
                    (first_lbl, first_act, 3, false, true),
                    ("z", HitAction::Char("z"), 2, false, false),
                    ("x", HitAction::Char("x"), 2, false, false),
                    ("c", HitAction::Char("c"), 2, false, false),
                    ("v", HitAction::Char("v"), 2, false, false),
                    ("b", HitAction::Char("b"), 2, false, false),
                    ("n", HitAction::Char("n"), 2, false, false),
                    ("m", HitAction::Char("m"), 2, false, false),
                    (lbls.backspace, HitAction::Backspace, 3, false, true),
                ]
            };
            emit_key_row(w, pad, gap, row_y(2), row_h, &r2, &mut emit)?;

            let (lang_lbl, lang_act) = if D::SUPPORTS_CJK {
                (
                    if effective_mode == InputMode::ZhPinyin {
                        lbls.zh_en
                    } else {
                        lbls.en_zh
                    },
                    HitAction::ToggleZhEn,
                )
            } else {
                (
                    if upper { lbls.en_lower } else { lbls.en_upper },
                    HitAction::Shift,
                )
            };
            let r3 = [
                (
                    lbls.numeric,
                    HitAction::Mode(InputMode::Numeric),
                    3,
                    false,
                    true,
                ),
                (lang_lbl, lang_act, 3, false, true),
                (lbls.space, HitAction::Space, 8, false, false),
                (
                    lbls.symbols,
                    HitAction::Mode(InputMode::Symbols),
                    3,
                    false,
                    true,
                ),
                (lbls.done, HitAction::Done, 3, true, false),
            ];
            emit_key_row(w, pad, gap, row_y(3), row_h, &r3, &mut emit)?;
        }
        InputMode::ZhT9 => {
            if D::SUPPORTS_CJK {
                let lbls = state.labels;
                emit_key_row(
                    w,
                    pad,
                    gap,
                    row_y(0),
                    row_h,
                    &[
                        ("1 ,.", HitAction::Char(","), 2, false, true),
                        ("2 ABC", HitAction::Char("2"), 2, false, false),
                        ("3 DEF", HitAction::Char("3"), 2, false, false),
                        (lbls.backspace, HitAction::Backspace, 2, false, true),
                    ],
                    &mut emit,
                )?;
                emit_key_row(
                    w,
                    pad,
                    gap,
                    row_y(1),
                    row_h,
                    &[
                        ("4 GHI", HitAction::Char("4"), 2, false, false),
                        ("5 JKL", HitAction::Char("5"), 2, false, false),
                        ("6 MNO", HitAction::Char("6"), 2, false, false),
                        (lbls.clear, HitAction::ClearCode, 2, false, true),
                    ],
                    &mut emit,
                )?;
                emit_key_row(
                    w,
                    pad,
                    gap,
                    row_y(2),
                    row_h,
                    &[
                        ("7 PQRS", HitAction::Char("7"), 2, false, false),
                        ("8 TUV", HitAction::Char("8"), 2, false, false),
                        ("9 WXYZ", HitAction::Char("9"), 2, false, false),
                        (
                            lbls.pinyin,
                            HitAction::Mode(InputMode::ZhPinyin),
                            2,
                            false,
                            true,
                        ),
                    ],
                    &mut emit,
                )?;
                emit_key_row(
                    w,
                    pad,
                    gap,
                    row_y(3),
                    row_h,
                    &[
                        (
                            lbls.numeric,
                            HitAction::Mode(InputMode::Numeric),
                            2,
                            false,
                            true,
                        ),
                        (lbls.space, HitAction::Space, 2, false, false),
                        ("<", HitAction::CursorLeft, 2, false, true),
                        (lbls.done, HitAction::Done, 2, true, false),
                    ],
                    &mut emit,
                )?;
            }
        }
        InputMode::Numeric => {
            let lbls = state.labels;
            emit_key_row(
                w,
                pad,
                gap,
                row_y(0),
                row_h,
                &[
                    ("1", HitAction::Char("1"), 2, false, false),
                    ("2", HitAction::Char("2"), 2, false, false),
                    ("3", HitAction::Char("3"), 2, false, false),
                    (lbls.backspace, HitAction::Backspace, 2, false, true),
                ],
                &mut emit,
            )?;
            emit_key_row(
                w,
                pad,
                gap,
                row_y(1),
                row_h,
                &[
                    ("4", HitAction::Char("4"), 2, false, false),
                    ("5", HitAction::Char("5"), 2, false, false),
                    ("6", HitAction::Char("6"), 2, false, false),
                    ("-", HitAction::Char("-"), 2, false, true),
                ],
                &mut emit,
            )?;
            emit_key_row(
                w,
                pad,
                gap,
                row_y(2),
                row_h,
                &[
                    ("7", HitAction::Char("7"), 2, false, false),
                    ("8", HitAction::Char("8"), 2, false, false),
                    ("9", HitAction::Char("9"), 2, false, false),
                    (".", HitAction::Char("."), 2, false, true),
                ],
                &mut emit,
            )?;
            let num_alt = if D::SUPPORTS_CJK {
                (
                    lbls.pinyin,
                    HitAction::Mode(InputMode::ZhPinyin),
                    2,
                    false,
                    true,
                )
            } else {
                (
                    lbls.en_lower,
                    HitAction::Mode(InputMode::EnLower),
                    2,
                    false,
                    true,
                )
            };
            emit_key_row(
                w,
                pad,
                gap,
                row_y(3),
                row_h,
                &[
                    num_alt,
                    ("0", HitAction::Char("0"), 2, false, false),
                    (":", HitAction::Char(":"), 2, false, true),
                    (lbls.done, HitAction::Done, 2, true, false),
                ],
                &mut emit,
            )?;
        }
        InputMode::Symbols => {
            let lbls = state.labels;
            emit_key_row(
                w,
                pad,
                gap,
                row_y(0),
                row_h,
                &[
                    (".", HitAction::Char("."), 2, false, false),
                    (",", HitAction::Char(","), 2, false, false),
                    ("?", HitAction::Char("?"), 2, false, false),
                    ("!", HitAction::Char("!"), 2, false, false),
                    (":", HitAction::Char(":"), 2, false, false),
                    ("-", HitAction::Char("-"), 2, false, false),
                    ("/", HitAction::Char("/"), 2, false, false),
                ],
                &mut emit,
            )?;
            emit_key_row(
                w,
                pad,
                gap,
                row_y(1),
                row_h,
                &[
                    ("(", HitAction::Char("("), 2, false, false),
                    (")", HitAction::Char(")"), 2, false, false),
                    ("@", HitAction::Char("@"), 2, false, false),
                    ("#", HitAction::Char("#"), 2, false, false),
                    ("%", HitAction::Char("%"), 2, false, false),
                    ("+", HitAction::Char("+"), 2, false, false),
                    ("*", HitAction::Char("*"), 2, false, false),
                ],
                &mut emit,
            )?;
            emit_key_row(
                w,
                pad,
                gap,
                row_y(2),
                row_h,
                &[
                    ("=", HitAction::Char("="), 2, false, false),
                    ("_", HitAction::Char("_"), 2, false, false),
                    ("[", HitAction::Char("["), 2, false, false),
                    ("]", HitAction::Char("]"), 2, false, false),
                    ("~", HitAction::Char("~"), 2, false, false),
                    (lbls.backspace, HitAction::Backspace, 4, false, true),
                ],
                &mut emit,
            )?;
            let sym_alt = if D::SUPPORTS_CJK {
                (
                    lbls.pinyin,
                    HitAction::Mode(InputMode::ZhPinyin),
                    3,
                    false,
                    true,
                )
            } else {
                (
                    lbls.en_upper,
                    HitAction::Mode(InputMode::EnUpper),
                    3,
                    false,
                    true,
                )
            };
            emit_key_row(
                w,
                pad,
                gap,
                row_y(3),
                row_h,
                &[
                    sym_alt,
                    (
                        lbls.en_lower,
                        HitAction::Mode(InputMode::EnLower),
                        2,
                        false,
                        true,
                    ),
                    (lbls.space, HitAction::Space, 5, false, false),
                    (
                        lbls.numeric,
                        HitAction::Mode(InputMode::Numeric),
                        3,
                        false,
                        true,
                    ),
                    (lbls.done, HitAction::Done, 3, true, false),
                ],
                &mut emit,
            )?;
        }
    }
    Ok(())
}

/// Paint the multi-mode `SoftKeyboard` into a `WidgetCanvas`.
pub fn paint_soft_keyboard<D: ImeDict>(
    state: &ImeState,
    dict: &D,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    state.layout_size.set(sz);
    state.size_measured.set(true);
    let surface = props
        .bg()
        .unwrap_or_else(|| liuli::core::color::invert_rgb565(props.fg));
    let border_col = props.border_color().unwrap_or(props.fg);
    let mono = canvas.is_monochrome();
    canvas.rounded_rect(
        Rect::new(0, 0, sz.width, sz.height),
        surface,
        props.radius,
        props.border_color(),
        props.border_width,
    )?;

    let key_r = if mono { props.radius.min(1) } else { 4 };
    let on_accent = crate::canvas_ext::contrast_text_on(props.accent, props.fg, surface);
    let on_focus = crate::canvas_ext::contrast_text_on(props.focus_color, surface, props.fg);
    let secondary_bg = if mono {
        surface
    } else {
        mix_rgb565(surface, props.fg, 22)
    };
    let normal_bg = if mono {
        surface
    } else {
        mix_rgb565(surface, props.fg, 44)
    };
    let key_focused = canvas.state.focused || canvas.state.editing || canvas.is_focused();
    let mut btn_idx = 0usize;
    emit_keyboard_layout(state, dict, sz, |btn| {
        let is_pressed = state.pressed_action == Some(btn.action);
        let is_cursor =
            key_focused && !state.pointer_activated && btn_idx == usize::from(state.cursor_idx);
        btn_idx += 1;
        let (bg, fg, border, bw) = if is_pressed {
            (props.focus_color, on_focus, Some(props.focus_color), 1u8)
        } else if is_cursor {
            let bw = if mono { 2 } else { 2 };
            if mono {
                (props.fg, surface, Some(props.focus_color), bw)
            } else if btn.accent {
                (props.accent, on_accent, Some(props.focus_color), bw)
            } else if btn.secondary {
                (secondary_bg, props.fg, Some(props.focus_color), bw)
            } else {
                (normal_bg, props.fg, Some(props.focus_color), bw)
            }
        } else if btn.accent {
            (props.accent, on_accent, None, 0u8)
        } else if btn.secondary {
            (secondary_bg, props.fg, Some(border_col), 1u8)
        } else {
            (normal_bg, props.fg, Some(border_col), 1u8)
        };
        canvas.rounded_rect(btn.rect, bg, key_r, border, bw)?;
        let content = btn.rect.inset(1, 1, 1, 1);
        canvas.centered_text(content, btn.label, fg, props.font())?;
        Ok(())
    })
}

fn collect_keyboard_buttons<D: ImeDict>(
    state: &ImeState,
    dict: &D,
) -> ([(HitAction, Rect); 64], usize) {
    let mut out = [(HitAction::Done, Rect::new(0, 0, 0, 0)); 64];
    let mut n = 0usize;
    let _ = emit_keyboard_layout(state, dict, state.layout_size(), |btn| {
        if n < out.len() {
            out[n] = (btn.action, btn.rect);
            n += 1;
        }
        Ok(())
    });
    (out, n)
}

/// Navigate `SoftKeyboard` keycap focus in 2D (`Up`/`Down`/`Left`/`Right`/`Prev`/`Next`).
/// Returns `false` when stepping past an edge so focus navigation can leave the keyboard.
pub fn soft_keyboard_on_nav<D: ImeDict>(state: &mut ImeState, dict: &D, dir: NavDir) -> bool {
    let (btns, count) = collect_keyboard_buttons(state, dict);
    if count == 0 {
        return false;
    }
    let cur = usize::from(state.cursor_idx).min(count - 1);
    let cur_rect = btns[cur].1;
    let cur_cx = cur_rect.x + (cur_rect.w as i32) / 2;
    let next = match dir {
        NavDir::Prev => {
            if cur == 0 {
                return false;
            }
            cur - 1
        }
        NavDir::Next => {
            if cur + 1 >= count {
                return false;
            }
            cur + 1
        }
        NavDir::Left => {
            if cur > 0 && btns[cur - 1].1.y == cur_rect.y {
                cur - 1
            } else {
                return false;
            }
        }
        NavDir::Right => {
            if cur + 1 < count && btns[cur + 1].1.y == cur_rect.y {
                cur + 1
            } else {
                return false;
            }
        }
        NavDir::Up => {
            let mut target_y = None;
            for &(_, r) in &btns[..count] {
                if r.y < cur_rect.y && target_y.is_none_or(|ty| r.y > ty) {
                    target_y = Some(r.y);
                }
            }
            let Some(ty) = target_y else {
                return false;
            };
            let mut best = cur;
            let mut best_dist = i32::MAX;
            for (i, &(_, r)) in btns[..count].iter().enumerate() {
                if r.y == ty {
                    let cx = r.x + (r.w as i32) / 2;
                    let d = (cx - cur_cx).abs();
                    if d < best_dist {
                        best_dist = d;
                        best = i;
                    }
                }
            }
            best
        }
        NavDir::Down => {
            let mut target_y = None;
            for &(_, r) in &btns[..count] {
                if r.y > cur_rect.y && target_y.is_none_or(|ty| r.y < ty) {
                    target_y = Some(r.y);
                }
            }
            let Some(ty) = target_y else {
                return false;
            };
            let mut best = cur;
            let mut best_dist = i32::MAX;
            for (i, &(_, r)) in btns[..count].iter().enumerate() {
                if r.y == ty {
                    let cx = r.x + (r.w as i32) / 2;
                    let d = (cx - cur_cx).abs();
                    if d < best_dist {
                        best_dist = d;
                        best = i;
                    }
                }
            }
            best
        }
    };
    let changed = state.cursor_idx != next as u16 || state.pointer_activated;
    state.cursor_idx = next as u16;
    state.pointer_activated = false;
    if changed {
        state.bump();
    }
    true
}

/// Handle rotary/keypad actions (`Adjust` to move cursor, `Activate` to press focused keycap, `Dismiss` to cancel code).
pub fn soft_keyboard_on_action<'a, D: ImeDict>(
    state: &'a mut ImeState,
    dict: &'a D,
    action: ActionKind,
) -> ImeEvent<'a> {
    let (btns, count) = collect_keyboard_buttons(state, dict);
    if count == 0 {
        return ImeEvent::None;
    }
    let cur = usize::from(state.cursor_idx).min(count - 1);
    match action {
        ActionKind::Adjust(steps) => {
            if steps != 0 {
                let next = (cur as i32 + i32::from(steps)).rem_euclid(count as i32) as u16;
                state.cursor_idx = next;
            } else {
                state.cursor_idx = cur as u16;
            }
            state.pointer_activated = false;
            state.bump();
            ImeEvent::None
        }
        ActionKind::Activate => {
            state.cursor_idx = cur as u16;
            state.pointer_activated = false;
            state.bump();
            let act = btns[cur].0;
            state.apply_action(act, dict)
        }
        ActionKind::Dismiss => state.clear_composing(),
        ActionKind::Nav(dir) => {
            if matches!(
                dir,
                NavDir::Up
                    | NavDir::Down
                    | NavDir::Left
                    | NavDir::Right
                    | NavDir::Prev
                    | NavDir::Next
            ) {
                let _ = soft_keyboard_on_nav(state, dict, dir);
            }
            ImeEvent::None
        }
        _ => ImeEvent::None,
    }
}

/// Handle pointer events routed to `SoftKeyboard`, returning an `ImeEvent` on release.
pub fn soft_keyboard_on_pointer<'a, D: ImeDict>(
    state: &'a mut ImeState,
    dict: &'a D,
    ev: PointerEvent,
) -> ImeEvent<'a> {
    state.set_layout_size(ev.size);
    let mut hit: Option<(HitAction, usize)> = None;
    let mut idx = 0usize;
    let _ = emit_keyboard_layout(state, dict, ev.size, |btn| {
        if hit.is_none() && btn.rect.contains_point(ev.local) {
            hit = Some((btn.action, idx));
        }
        idx += 1;
        Ok(())
    });

    match ev.phase {
        PointerPhase::Down | PointerPhase::Move => {
            let hit_act = hit.map(|(a, _)| a);
            if let Some((_, bidx)) = hit {
                state.cursor_idx = bidx as u16;
            }
            state.pointer_activated = true;
            if state.pressed_action != hit_act {
                state.pressed_action = hit_act;
                state.bump();
            }
            ImeEvent::None
        }
        PointerPhase::Up => {
            let prev = state.pressed_action.take();
            if let Some((_, bidx)) = hit {
                state.cursor_idx = bidx as u16;
            }
            state.pointer_activated = true;
            let target = hit.map(|(a, _)| a).or(prev);
            if let Some(act) = target {
                if prev.is_some() {
                    state.bump();
                }
                state.apply_action(act, dict)
            } else {
                state.bump();
                ImeEvent::None
            }
        }
        PointerPhase::Cancel => {
            if state.pressed_action.take().is_some() {
                state.bump();
            }
            ImeEvent::None
        }
    }
}
