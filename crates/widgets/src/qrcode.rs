use core::borrow::Borrow;

use liuli::prelude::*;

use crate::Theme;
use crate::canvas_ext::contrast_text_on;

/// Reed-Solomon error correction level for [`QrCode`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum QrEcc {
    /// ~7% recovery; maximizes byte capacity on micro screens (V1 fits `17` bytes).
    #[default]
    Low = 0,
    /// ~15% recovery; recommended standard balance (V1 fits `14` bytes, V4 fits `62` bytes).
    Medium = 1,
}

#[derive(Clone, Copy)]
struct VersionSpec {
    version: u8,
    size: u8,
    data_cw: u8,
    ec_cw_per_block: u8,
    blocks: u8,
}

// ISO/IEC 18004 V1..V4 byte-mode capacity + RS block specs (`<= 62` bytes ECC-M, `<= 78` bytes ECC-L).
const SPECS_L: [VersionSpec; 4] = [
    VersionSpec {
        version: 1,
        size: 21,
        data_cw: 19,
        ec_cw_per_block: 7,
        blocks: 1,
    },
    VersionSpec {
        version: 2,
        size: 25,
        data_cw: 34,
        ec_cw_per_block: 10,
        blocks: 1,
    },
    VersionSpec {
        version: 3,
        size: 29,
        data_cw: 55,
        ec_cw_per_block: 15,
        blocks: 1,
    },
    VersionSpec {
        version: 4,
        size: 33,
        data_cw: 80,
        ec_cw_per_block: 20,
        blocks: 1,
    },
];

const SPECS_M: [VersionSpec; 4] = [
    VersionSpec {
        version: 1,
        size: 21,
        data_cw: 16,
        ec_cw_per_block: 10,
        blocks: 1,
    },
    VersionSpec {
        version: 2,
        size: 25,
        data_cw: 28,
        ec_cw_per_block: 16,
        blocks: 1,
    },
    VersionSpec {
        version: 3,
        size: 29,
        data_cw: 44,
        ec_cw_per_block: 26,
        blocks: 1,
    },
    VersionSpec {
        version: 4,
        size: 33,
        data_cw: 64,
        ec_cw_per_block: 18,
        blocks: 2,
    },
];

#[inline]
const fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut r = 0u8;
    let mut bit = 0;
    while bit < 8 {
        if (b & 1) != 0 {
            r ^= a;
        }
        let hi = a & 0x80;
        a <<= 1;
        if hi != 0 {
            a ^= 0x1D; // x^8 + x^4 + x^3 + x^2 + 1 reduced byte (0x11D & 0xFF)
        }
        b >>= 1;
        bit += 1;
    }
    r
}

const fn rs_compute_ec(
    data: &[u8],
    data_start: usize,
    data_len: usize,
    ec_len: usize,
    out_ec: &mut [u8],
    out_start: usize,
) {
    let mut r#gen = [0u8; 27];
    r#gen[0] = 1;
    let mut root = 1u8;
    let mut degree = 0usize;
    while degree < ec_len {
        let mut j = degree + 1;
        while j >= 1 {
            r#gen[j] = r#gen[j - 1] ^ gf_mul(r#gen[j], root);
            j -= 1;
        }
        r#gen[0] = gf_mul(r#gen[0], root);
        root = gf_mul(root, 2);
        degree += 1;
    }

    // Notice `r#gen[ec_len]` holds the leading x^ec_len coefficient (`1`), and `r#gen[0..ec_len]`
    // holds lower terms in ascending order `g_0 + g_1 x + ...`.
    let mut z = 0usize;
    while z < ec_len {
        out_ec[out_start + z] = 0;
        z += 1;
    }
    let mut k = 0usize;
    while k < data_len {
        let factor = data[data_start + k] ^ out_ec[out_start];
        let mut i = 0usize;
        while i + 1 < ec_len {
            out_ec[out_start + i] =
                out_ec[out_start + i + 1] ^ gf_mul(r#gen[ec_len - 1 - i], factor);
            i += 1;
        }
        out_ec[out_start + ec_len - 1] = gf_mul(r#gen[0], factor);
        k += 1;
    }
}

const fn compute_format_bits(ecc: QrEcc, mask: u8) -> u16 {
    let fmt_ec = match ecc {
        QrEcc::Low => 0b01u16,
        QrEcc::Medium => 0b00u16,
    };
    let data = (fmt_ec << 3) | ((mask as u16) & 7);
    let mut rem = data << 10;
    let poly = 0x537u16;
    let mut bit = 14i32;
    while bit >= 10 {
        if ((rem >> bit) & 1) != 0 {
            rem ^= poly << (bit - 10);
        }
        bit -= 1;
    }
    ((data << 10) | rem) ^ 0x5412u16
}

#[inline]
const fn set_func(grid: &mut [u8; 33 * 33], n: usize, x: usize, y: usize, dark: bool) {
    if x < n && y < n {
        grid[y * n + x] = 0b10 | (if dark { 1 } else { 0 });
    }
}

#[inline]
const fn push_bits(buf: &mut [u8; 100], bi: &mut usize, val: u32, width: usize) {
    let mut s = width;
    while s > 0 {
        s -= 1;
        if ((val >> s) & 1) != 0 {
            buf[*bi >> 3] |= 0x80 >> (*bi & 7);
        }
        *bi += 1;
    }
}

/// Zero-heap ISO/IEC 18004 QR Code matrix (`Version 1..=4`, `21x21 .. 33x33` modules, `144 B`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QrCode {
    version: u8,
    size: u8,
    rev: u32,
    modules: [u8; 137],
}

impl QrCode {
    pub const MAX_PAYLOAD_LOW: usize = 78;
    pub const MAX_PAYLOAD_MEDIUM: usize = 62;

    /// Side dimension in modules (`21`, `25`, `29`, or `33`).
    #[inline]
    pub const fn size(&self) -> u8 {
        self.size
    }

    #[inline]
    pub const fn version(&self) -> u8 {
        self.version
    }

    /// Returns `true` when module `(x, y)` is dark (`0 <= x, y < size()`).
    #[inline]
    pub const fn module(&self, x: u8, y: u8) -> bool {
        if x >= self.size || y >= self.size {
            return false;
        }
        let idx = (y as usize) * (self.size as usize) + (x as usize);
        ((self.modules[idx >> 3] >> (idx & 7)) & 1) != 0
    }

    /// Derive a stable 32-bit revision tag for retained `NodeKind::Custom` updates.
    #[inline]
    pub const fn revision(&self) -> u32 {
        self.rev
    }

    /// Encode UTF-8 / binary `payload` into a `Version 1..=4` QR matrix with zero heap allocation.
    #[inline(never)]
    pub const fn encode_bytes(payload: &[u8], ecc: QrEcc) -> Option<Self> {
        let specs = match ecc {
            QrEcc::Low => &SPECS_L,
            QrEcc::Medium => &SPECS_M,
        };
        let mut spec_idx = 0usize;
        let mut spec = SPECS_L[0];
        let mut found = false;
        while spec_idx < specs.len() {
            if payload.len() + 2 <= specs[spec_idx].data_cw as usize {
                spec = specs[spec_idx];
                found = true;
                break;
            }
            spec_idx += 1;
        }
        if !found {
            return None;
        }

        let n = spec.size as usize;
        // Bit 0: value (dark=1), Bit 1: function-module lock (`is_func`).
        let mut grid = [0u8; 33 * 33];

        // 1. Finder patterns (top-left, top-right, bottom-left) + 1-module separators.
        let finders = [(0usize, 0usize), (n - 7, 0), (0, n - 7)];
        let mut fi = 0usize;
        while fi < finders.len() {
            let (fx, fy) = finders[fi];
            let mut dy = -1isize;
            while dy <= 7 {
                let mut dx = -1isize;
                while dx <= 7 {
                    let gx = fx as isize + dx;
                    let gy = fy as isize + dy;
                    if gx >= 0 && gy >= 0 && gx < n as isize && gy < n as isize {
                        let dark = dx >= 0
                            && dx < 7
                            && dy >= 0
                            && dy < 7
                            && (dx == 0
                                || dx == 6
                                || dy == 0
                                || dy == 6
                                || (dx >= 2 && dx <= 4 && dy >= 2 && dy <= 4));
                        set_func(&mut grid, n, gx as usize, gy as usize, dark);
                    }
                    dx += 1;
                }
                dy += 1;
            }
            fi += 1;
        }

        // 2. Timing strips.
        let mut i = 8usize;
        while i < n - 8 {
            let dark = i % 2 == 0;
            set_func(&mut grid, n, i, 6, dark);
            set_func(&mut grid, n, 6, i, dark);
            i += 1;
        }

        // 3. Dark module.
        set_func(&mut grid, n, 8, n - 8, true);

        // 4. Alignment pattern for Version 2..=4 (`center = n - 7`).
        if spec.version >= 2 {
            let ac = n - 7;
            let mut dy = -2isize;
            while dy <= 2 {
                let mut dx = -2isize;
                while dx <= 2 {
                    let ax = if dx < 0 { -dx } else { dx };
                    let ay = if dy < 0 { -dy } else { dy };
                    let max_d = if ax > ay { ax } else { ay };
                    set_func(
                        &mut grid,
                        n,
                        (ac as isize + dx) as usize,
                        (ac as isize + dy) as usize,
                        max_d != 1,
                    );
                    dx += 1;
                }
                dy += 1;
            }
        }

        // 5. Reserve 15-bit format strips so data placer skips them.
        let mut fmt_i = 0usize;
        while fmt_i <= 8 {
            if fmt_i != 6 {
                set_func(&mut grid, n, 8, fmt_i, false);
                set_func(&mut grid, n, fmt_i, 8, false);
            }
            fmt_i += 1;
        }
        let mut fmt_j = 0usize;
        while fmt_j < 7 {
            set_func(&mut grid, n, 8, n - 1 - fmt_j, false);
            fmt_j += 1;
        }
        let mut fmt_k = 0usize;
        while fmt_k < 8 {
            set_func(&mut grid, n, n - 8 + fmt_k, 8, false);
            fmt_k += 1;
        }

        // 6. Build byte-mode data stream (`<= 80` data codewords) + RS ECC blocks.
        let data_len = spec.data_cw as usize;
        let mut codewords = [0u8; 100];
        let mut bit_idx = 0usize;
        push_bits(&mut codewords, &mut bit_idx, 0b0100, 4); // Byte mode
        push_bits(&mut codewords, &mut bit_idx, payload.len() as u32, 8);
        let mut pi = 0usize;
        while pi < payload.len() {
            push_bits(&mut codewords, &mut bit_idx, payload[pi] as u32, 8);
            pi += 1;
        }
        let max_bits = data_len * 8;
        let rem_bits = max_bits.saturating_sub(bit_idx);
        let term = if rem_bits < 4 { rem_bits } else { 4 };
        push_bits(&mut codewords, &mut bit_idx, 0, term);
        while bit_idx % 8 != 0 {
            bit_idx += 1;
        }
        let mut pad_byte = 0xECu8;
        while bit_idx < max_bits {
            codewords[bit_idx >> 3] = pad_byte;
            bit_idx += 8;
            pad_byte ^= 0xEC ^ 0x11;
        }

        let blocks = spec.blocks as usize;
        let ec_len = spec.ec_cw_per_block as usize;
        let blk_data = data_len / blocks;
        let mut final_stream = [0u8; 100];
        let mut ec_buf = [0u8; 56];
        let mut b = 0usize;
        while b < blocks {
            let start = b * blk_data;
            rs_compute_ec(&codewords, start, blk_data, ec_len, &mut ec_buf, b * ec_len);
            b += 1;
        }
        let mut f_pos = 0usize;
        let mut di = 0usize;
        while di < blk_data {
            let mut bi = 0usize;
            while bi < blocks {
                final_stream[f_pos] = codewords[bi * blk_data + di];
                f_pos += 1;
                bi += 1;
            }
            di += 1;
        }
        let mut ei = 0usize;
        while ei < ec_len {
            let mut bi = 0usize;
            while bi < blocks {
                final_stream[f_pos] = ec_buf[bi * ec_len + ei];
                f_pos += 1;
                bi += 1;
            }
            ei += 1;
        }

        // 7. Place codeword bits along standard upward/downward zig-zag columns.
        let mut stream_bit = 0usize;
        let total_bits = f_pos * 8;
        let mut right = (n as isize) - 1;
        while right >= 1 {
            if right == 6 {
                right = 5;
            }
            let upward = ((n - 1 - right as usize) / 2) % 2 == 0;
            let mut step = 0usize;
            while step < n {
                let y = if upward { n - 1 - step } else { step };
                let mut dx = 0usize;
                while dx <= 1 {
                    let x = right as usize - dx;
                    if (grid[y * n + x] & 0b10) == 0 {
                        let dark = stream_bit < total_bits
                            && ((final_stream[stream_bit >> 3] >> (7 - (stream_bit & 7))) & 1) != 0;
                        grid[y * n + x] = if dark { 1 } else { 0 };
                        stream_bit += 1;
                    }
                    dx += 1;
                }
                step += 1;
            }
            right -= 2;
        }

        // 8. Select lowest-penalty mask `0..=7`.
        let mut best_mask = 0u8;
        let mut best_score = u32::MAX;
        let mut mask = 0u8;
        while mask < 8 {
            let fmt = compute_format_bits(ecc, mask);
            let score = evaluate_masked_penalty(&grid, n, mask, fmt);
            if score < best_score {
                best_score = score;
                best_mask = mask;
            }
            mask += 1;
        }

        // 9. Commit final masked grid + format info into compact bit-packed `[u8; 137]`.
        let best_fmt = compute_format_bits(ecc, best_mask);
        let mut packed = [0u8; 137];
        let mut y = 0usize;
        while y < n {
            let mut x = 0usize;
            while x < n {
                if is_masked_or_fmt_dark(&grid, n, best_mask, best_fmt, x, y) {
                    let idx = y * n + x;
                    packed[idx >> 3] |= 1u8 << (idx & 7);
                }
                x += 1;
            }
            y += 1;
        }

        let mut h = 0x811c_9dc5u32 ^ (spec.size as u32);
        let mut i = 0usize;
        while i < packed.len() {
            h ^= packed[i] as u32;
            h = h.wrapping_mul(0x0100_0193);
            i += 1;
        }
        let rev = if h == 0 { 1 } else { h };

        Some(Self {
            version: spec.version,
            size: spec.size,
            rev,
            modules: packed,
        })
    }
}

#[inline]
const fn mask_bit(mask: u8, x: usize, y: usize) -> bool {
    match mask {
        0 => (y + x) % 2 == 0,
        1 => y % 2 == 0,
        2 => x % 3 == 0,
        3 => (y + x) % 3 == 0,
        4 => ((y / 2) + (x / 3)) % 2 == 0,
        5 => ((y * x) % 2) + ((y * x) % 3) == 0,
        6 => (((y * x) % 2) + ((y * x) % 3)) % 2 == 0,
        _ => (((y + x) % 2) + ((y * x) % 3)) % 2 == 0,
    }
}

#[inline]
const fn format_bit_at(n: usize, fmt: u16, x: usize, y: usize) -> Option<bool> {
    if y == 8 && x < 9 && x != 6 {
        let bit_idx = if x < 6 { 14 - x } else { 15 - x }; // x=7 -> 8, x=8 -> 7
        return Some(((fmt >> bit_idx) & 1) != 0);
    }
    if x == 8 && y < 9 && y != 6 {
        let bit_idx = if y < 6 { y } else { 6 }; // y=7 -> 6, y=5..0 -> 5..0
        return Some(((fmt >> bit_idx) & 1) != 0);
    }
    if x == 8 && y >= n - 7 {
        let bit_idx = 14 - (n - 1 - y);
        return Some(((fmt >> bit_idx) & 1) != 0);
    }
    if y == 8 && x >= n - 8 {
        let bit_idx = n - 1 - x;
        return Some(((fmt >> bit_idx) & 1) != 0);
    }
    None
}

#[inline]
const fn is_masked_or_fmt_dark(
    grid: &[u8; 33 * 33],
    n: usize,
    mask: u8,
    fmt: u16,
    x: usize,
    y: usize,
) -> bool {
    if let Some(b) = format_bit_at(n, fmt, x, y) {
        return b;
    }
    let cell = grid[y * n + x];
    let dark = (cell & 1) != 0;
    if (cell & 0b10) == 0 && mask_bit(mask, x, y) {
        !dark
    } else {
        dark
    }
}

#[inline]
const fn qr_module_dark(
    grid: &[u8; 33 * 33],
    n: usize,
    mask: u8,
    fmt: u16,
    fixed: usize,
    pos: isize,
    horizontal: bool,
) -> bool {
    if pos < 0 || pos >= n as isize {
        return false;
    }
    let idx = pos as usize;
    if horizontal {
        is_masked_or_fmt_dark(grid, n, mask, fmt, idx, fixed)
    } else {
        is_masked_or_fmt_dark(grid, n, mask, fmt, fixed, idx)
    }
}

#[inline]
const fn has_n3_core(
    grid: &[u8; 33 * 33],
    n: usize,
    mask: u8,
    fmt: u16,
    fixed: usize,
    start: isize,
    horizontal: bool,
) -> bool {
    qr_module_dark(grid, n, mask, fmt, fixed, start, horizontal)
        && !qr_module_dark(grid, n, mask, fmt, fixed, start + 1, horizontal)
        && qr_module_dark(grid, n, mask, fmt, fixed, start + 2, horizontal)
        && qr_module_dark(grid, n, mask, fmt, fixed, start + 3, horizontal)
        && qr_module_dark(grid, n, mask, fmt, fixed, start + 4, horizontal)
        && !qr_module_dark(grid, n, mask, fmt, fixed, start + 5, horizontal)
        && qr_module_dark(grid, n, mask, fmt, fixed, start + 6, horizontal)
}

const fn evaluate_masked_penalty(grid: &[u8; 33 * 33], n: usize, mask: u8, fmt: u16) -> u32 {
    let mut penalty = 0u32;
    let mut dark_count = 0u32;
    let mut y = 0usize;
    while y < n {
        let mut run = 0u32;
        let mut prev = false;
        let mut col_run = 0u32;
        let mut col_prev = false;
        let mut x = 0usize;
        while x < n {
            let rd = is_masked_or_fmt_dark(grid, n, mask, fmt, x, y);
            if rd {
                dark_count += 1;
            }
            if x > 0 && rd == prev {
                run += 1;
            } else {
                if run >= 5 {
                    penalty += run - 2;
                }
                run = 1;
                prev = rd;
            }
            let cd = is_masked_or_fmt_dark(grid, n, mask, fmt, y, x);
            if x > 0 && cd == col_prev {
                col_run += 1;
            } else {
                if col_run >= 5 {
                    penalty += col_run - 2;
                }
                col_run = 1;
                col_prev = cd;
            }
            x += 1;
        }
        if run >= 5 {
            penalty += run - 2;
        }
        if col_run >= 5 {
            penalty += col_run - 2;
        }
        y += 1;
    }

    let mut by = 0usize;
    while by + 1 < n {
        let mut bx = 0usize;
        while bx + 1 < n {
            let d = is_masked_or_fmt_dark(grid, n, mask, fmt, bx, by);
            if d == is_masked_or_fmt_dark(grid, n, mask, fmt, bx + 1, by)
                && d == is_masked_or_fmt_dark(grid, n, mask, fmt, bx, by + 1)
                && d == is_masked_or_fmt_dark(grid, n, mask, fmt, bx + 1, by + 1)
            {
                penalty += 3;
            }
            bx += 1;
        }
        by += 1;
    }

    // ISO/IEC 18004 N3 penalty (+40 per 1:1:3:1:1 finder-like core preceded or followed by 4 light modules).
    let mut line = 0usize;
    while line < n {
        let mut start = 0usize;
        while start + 7 <= n {
            let s = start as isize;
            let mut dir = 0u8;
            while dir < 2 {
                let horiz = dir == 0;
                if has_n3_core(grid, n, mask, fmt, line, s, horiz) {
                    let left_clear = !qr_module_dark(grid, n, mask, fmt, line, s - 1, horiz)
                        && !qr_module_dark(grid, n, mask, fmt, line, s - 2, horiz)
                        && !qr_module_dark(grid, n, mask, fmt, line, s - 3, horiz)
                        && !qr_module_dark(grid, n, mask, fmt, line, s - 4, horiz);
                    let right_clear = !qr_module_dark(grid, n, mask, fmt, line, s + 7, horiz)
                        && !qr_module_dark(grid, n, mask, fmt, line, s + 8, horiz)
                        && !qr_module_dark(grid, n, mask, fmt, line, s + 9, horiz)
                        && !qr_module_dark(grid, n, mask, fmt, line, s + 10, horiz);
                    if left_clear || right_clear {
                        penalty += 40;
                    }
                }
                dir += 1;
            }
            start += 1;
        }
        line += 1;
    }

    let total = (n * n) as i32;
    let pct = ((dark_count as i32) * 100) / total;
    penalty + ((pct - 50).unsigned_abs() / 5) * 10
}

/// Declare a [`QrCode`] widget backed by `NodeKind::Custom`.
#[track_caller]
#[cfg_attr(feature = "output-routing", liuli::core::output::page_widget)]
pub fn qr_code(
    ui: &mut Children<'_, '_>,
    key: Key,
    qr: &QrCode,
    side_px: u16,
    theme: impl Borrow<Theme>,
) -> Result<(), BuildError> {
    let theme = theme.borrow();
    let min_side = u16::from(qr.size()).saturating_add(6);
    let side = side_px.max(min_side);
    ui.custom(
        key,
        NodeProps::new()
            .width(Length::Px(u32::from(side)))
            .height(Length::Px(u32::from(side)))
            .bg(if theme.is_dark {
                theme.text
            } else {
                theme.surface
            })
            .fg(if theme.is_dark {
                theme.background
            } else {
                theme.text
            })
            .border(theme.border, 1)
            .monochrome(theme.is_monochrome()),
    )?;
    ui.set_custom_rev(key, qr.revision())
}

/// Paint crisp integer-scaled [`QrCode`] modules centered with quiet zone and merged horizontal runs.
pub fn paint_qr_code(
    qr: &QrCode,
    quiet_modules: u8,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    let sz = canvas.size();
    let n = u32::from(qr.size());
    let border_inset = u32::from(props.border_width) * 2;
    let avail_w = sz.width.saturating_sub(border_inset);
    let avail_h = sz.height.saturating_sub(border_inset);
    if n == 0 || avail_w < n || avail_h < n {
        return Ok(());
    }
    let min_dim = avail_w.min(avail_h);
    let total_modules = n + u32::from(quiet_modules) * 2;
    let (scale, eff_q) = if min_dim >= total_modules {
        ((min_dim / total_modules).max(1), u32::from(quiet_modules))
    } else {
        ((min_dim / n).max(1), (min_dim.saturating_sub(n)) / 2)
    };

    let bg = props.bg().unwrap_or(Rgb565::new(31, 63, 31));
    let fg = contrast_text_on(bg, props.fg, Rgb565::new(0, 0, 0));
    canvas.body_surface(Some(bg), props.border_color(), props.border_width)?;

    let matrix_px = n * scale;
    let inset = i32::from(props.border_width);
    let ox = inset + ((avail_w.saturating_sub(matrix_px)) / 2) as i32;
    let oy = inset + ((avail_h.saturating_sub(matrix_px)) / 2) as i32;
    let _ = eff_q;

    let rows_per_chunk = (168u8 / qr.size()).max(1);
    let mut row0 = 0u8;
    while row0 < qr.size() {
        let rows = (qr.size() - row0).min(rows_per_chunk);
        let mut bits = [0u8; 21];
        for r in 0..rows {
            for col in 0..qr.size() {
                if qr.module(col, row0 + r) {
                    let idx = usize::from(r) * usize::from(qr.size()) + usize::from(col);
                    bits[idx >> 3] |= 1u8 << (idx & 7);
                }
            }
        }
        canvas.bit_matrix_chunk(
            Point::new(ox, oy + i32::from(row0) * (scale as i32)),
            qr.size(),
            rows,
            scale.min(u32::from(u8::MAX)) as u8,
            fg,
            bits,
        )?;
        row0 += rows;
    }
    Ok(())
}
