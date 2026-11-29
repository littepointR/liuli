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
fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut r = 0u8;
    for _ in 0..8 {
        if (b & 1) != 0 {
            r ^= a;
        }
        let hi = a & 0x80;
        a <<= 1;
        if hi != 0 {
            a ^= 0x1D; // x^8 + x^4 + x^3 + x^2 + 1 reduced byte (0x11D & 0xFF)
        }
        b >>= 1;
    }
    r
}

fn rs_compute_ec(data: &[u8], ec_len: usize, out_ec: &mut [u8]) {
    let mut r#gen = [0u8; 27];
    r#gen[0] = 1;
    let mut root = 1u8;
    for degree in 0..ec_len {
        for j in (1..=degree + 1).rev() {
            r#gen[j] = r#gen[j - 1] ^ gf_mul(r#gen[j], root);
        }
        r#gen[0] = gf_mul(r#gen[0], root);
        root = gf_mul(root, 2);
    }

    // Notice `r#gen[ec_len]` holds the leading x^ec_len coefficient (`1`), and `r#gen[0..ec_len]`
    // holds lower terms in ascending order `g_0 + g_1 x + ...`.
    let rem = &mut out_ec[..ec_len];
    rem.fill(0);
    for &byte in data {
        let factor = byte ^ rem[0];
        for i in 0..ec_len - 1 {
            rem[i] = rem[i + 1] ^ gf_mul(r#gen[ec_len - 1 - i], factor);
        }
        rem[ec_len - 1] = gf_mul(r#gen[0], factor);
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

/// Zero-heap ISO/IEC 18004 QR Code matrix (`Version 1..=4`, `21x21 .. 33x33` modules, `140 B`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QrCode {
    version: u8,
    size: u8,
    modules: [u8; 140],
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
    pub fn module(&self, x: u8, y: u8) -> bool {
        if x >= self.size || y >= self.size {
            return false;
        }
        let idx = usize::from(y) * usize::from(self.size) + usize::from(x);
        ((self.modules[idx >> 3] >> (idx & 7)) & 1) != 0
    }

    /// Derive a stable 32-bit revision tag for retained `NodeKind::Custom` updates.
    pub const fn revision(&self) -> u32 {
        let mut h = 0x811c_9dc5u32 ^ (self.size as u32);
        let mut i = 0usize;
        while i < self.modules.len() {
            h ^= self.modules[i] as u32;
            h = h.wrapping_mul(0x0100_0193);
            i += 1;
        }
        if h == 0 { 1 } else { h }
    }

    /// Encode UTF-8 / binary `payload` into a `Version 1..=4` QR matrix with zero heap allocation.
    #[inline(never)]
    pub fn encode_bytes(payload: &[u8], ecc: QrEcc) -> Option<Self> {
        let specs = match ecc {
            QrEcc::Low => &SPECS_L,
            QrEcc::Medium => &SPECS_M,
        };
        let spec = specs
            .iter()
            .find(|s| payload.len() + 2 <= usize::from(s.data_cw))?;

        let n = spec.size as usize;
        // Bit 0: value (dark=1), Bit 1: function-module lock (`is_func`).
        let mut grid = [0u8; 33 * 33];
        let set_func = |g: &mut [u8], x: usize, y: usize, dark: bool| {
            if x < n && y < n {
                g[y * n + x] = 0b10 | u8::from(dark);
            }
        };

        // 1. Finder patterns (top-left, top-right, bottom-left) + 1-module separators.
        for &(fx, fy) in &[(0usize, 0usize), (n - 7, 0), (0, n - 7)] {
            for dy in -1isize..=7 {
                for dx in -1isize..=7 {
                    let gx = fx as isize + dx;
                    let gy = fy as isize + dy;
                    if gx < 0 || gy < 0 || gx >= n as isize || gy >= n as isize {
                        continue;
                    }
                    let dark = dx >= 0
                        && dx < 7
                        && dy >= 0
                        && dy < 7
                        && (dx == 0
                            || dx == 6
                            || dy == 0
                            || dy == 6
                            || ((2..=4).contains(&dx) && (2..=4).contains(&dy)));
                    set_func(&mut grid, gx as usize, gy as usize, dark);
                }
            }
        }

        // 2. Timing strips.
        for i in 8..n - 8 {
            set_func(&mut grid, i, 6, i.is_multiple_of(2));
            set_func(&mut grid, 6, i, i.is_multiple_of(2));
        }

        // 3. Dark module.
        set_func(&mut grid, 8, n - 8, true);

        // 4. Alignment pattern for Version 2..=4 (`center = n - 7`).
        if spec.version >= 2 {
            let ac = n - 7;
            for dy in -2isize..=2 {
                for dx in -2isize..=2 {
                    let dark = dx.abs().max(dy.abs()) != 1;
                    set_func(
                        &mut grid,
                        (ac as isize + dx) as usize,
                        (ac as isize + dy) as usize,
                        dark,
                    );
                }
            }
        }

        // 5. Reserve 15-bit format strips so data placer skips them.
        for i in 0..=8 {
            if i != 6 {
                set_func(&mut grid, 8, i, false);
                set_func(&mut grid, i, 8, false);
            }
        }
        for i in 0..7 {
            set_func(&mut grid, 8, n - 1 - i, false);
        }
        for i in 0..8 {
            set_func(&mut grid, n - 8 + i, 8, false);
        }

        // 6. Build byte-mode data stream (`<= 80` data codewords) + RS ECC blocks.
        let data_len = usize::from(spec.data_cw);
        let mut codewords = [0u8; 100];
        let mut bit_idx = 0usize;
        let push_bits = |buf: &mut [u8], bi: &mut usize, val: u32, width: usize| {
            for s in (0..width).rev() {
                if ((val >> s) & 1) != 0 {
                    buf[*bi >> 3] |= 0x80 >> (*bi & 7);
                }
                *bi += 1;
            }
        };
        push_bits(&mut codewords, &mut bit_idx, 0b0100, 4); // Byte mode
        push_bits(&mut codewords, &mut bit_idx, payload.len() as u32, 8);
        for &b in payload {
            push_bits(&mut codewords, &mut bit_idx, u32::from(b), 8);
        }
        let max_bits = data_len * 8;
        let term = max_bits.saturating_sub(bit_idx).min(4);
        push_bits(&mut codewords, &mut bit_idx, 0, term);
        while !bit_idx.is_multiple_of(8) {
            bit_idx += 1;
        }
        let mut pad_byte = 0xECu8;
        while bit_idx < max_bits {
            codewords[bit_idx >> 3] = pad_byte;
            bit_idx += 8;
            pad_byte ^= 0xEC ^ 0x11;
        }

        let blocks = usize::from(spec.blocks);
        let ec_len = usize::from(spec.ec_cw_per_block);
        let blk_data = data_len / blocks;
        let mut final_stream = [0u8; 100];
        let mut ec_buf = [0u8; 56];
        for b in 0..blocks {
            let start = b * blk_data;
            rs_compute_ec(
                &codewords[start..start + blk_data],
                ec_len,
                &mut ec_buf[b * ec_len..(b + 1) * ec_len],
            );
        }
        let mut f_pos = 0usize;
        for i in 0..blk_data {
            for b in 0..blocks {
                final_stream[f_pos] = codewords[b * blk_data + i];
                f_pos += 1;
            }
        }
        for i in 0..ec_len {
            for b in 0..blocks {
                final_stream[f_pos] = ec_buf[b * ec_len + i];
                f_pos += 1;
            }
        }

        // 7. Place codeword bits along standard upward/downward zig-zag columns.
        let mut stream_bit = 0usize;
        let total_bits = f_pos * 8;
        let mut right = (n as isize) - 1;
        while right >= 1 {
            if right == 6 {
                right = 5;
            }
            let upward = ((n - 1 - right as usize) / 2).is_multiple_of(2);
            for step in 0..n {
                let y = if upward { n - 1 - step } else { step };
                for dx in 0..=1usize {
                    let x = right as usize - dx;
                    if (grid[y * n + x] & 0b10) == 0 {
                        let dark = stream_bit < total_bits
                            && ((final_stream[stream_bit >> 3] >> (7 - (stream_bit & 7))) & 1) != 0;
                        grid[y * n + x] = u8::from(dark);
                        stream_bit += 1;
                    }
                }
            }
            right -= 2;
        }

        // 8. Select lowest-penalty mask `0..=7`.
        let mut best_mask = 0u8;
        let mut best_score = u32::MAX;
        for mask in 0..8u8 {
            let fmt = compute_format_bits(ecc, mask);
            let score = evaluate_masked_penalty(&grid, n, mask, fmt);
            if score < best_score {
                best_score = score;
                best_mask = mask;
            }
        }

        // 9. Commit final masked grid + format info into compact bit-packed `[u8; 140]`.
        let best_fmt = compute_format_bits(ecc, best_mask);
        let mut packed = [0u8; 140];
        for y in 0..n {
            for x in 0..n {
                if is_masked_or_fmt_dark(&grid, n, best_mask, best_fmt, x, y) {
                    let idx = y * n + x;
                    packed[idx >> 3] |= 1u8 << (idx & 7);
                }
            }
        }

        Some(Self {
            version: spec.version,
            size: spec.size,
            modules: packed,
        })
    }
}

#[inline]
fn mask_bit(mask: u8, x: usize, y: usize) -> bool {
    match mask {
        0 => (y + x).is_multiple_of(2),
        1 => y.is_multiple_of(2),
        2 => x.is_multiple_of(3),
        3 => (y + x).is_multiple_of(3),
        4 => ((y / 2) + (x / 3)).is_multiple_of(2),
        5 => ((y * x) % 2) + ((y * x) % 3) == 0,
        6 => (((y * x) % 2) + ((y * x) % 3)).is_multiple_of(2),
        _ => (((y + x) % 2) + ((y * x) % 3)).is_multiple_of(2),
    }
}

#[inline]
fn format_bit_at(n: usize, fmt: u16, x: usize, y: usize) -> Option<bool> {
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
fn is_masked_or_fmt_dark(grid: &[u8], n: usize, mask: u8, fmt: u16, x: usize, y: usize) -> bool {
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

fn evaluate_masked_penalty(grid: &[u8], n: usize, mask: u8, fmt: u16) -> u32 {
    let is_dark = |x: usize, y: usize| -> bool { is_masked_or_fmt_dark(grid, n, mask, fmt, x, y) };

    let mut penalty = 0u32;
    let mut dark_count = 0u32;
    for y in 0..n {
        let mut run = 0u32;
        let mut prev = false;
        let mut col_run = 0u32;
        let mut col_prev = false;
        for x in 0..n {
            let rd = is_dark(x, y);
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
            let cd = is_dark(y, x);
            if x > 0 && cd == col_prev {
                col_run += 1;
            } else {
                if col_run >= 5 {
                    penalty += col_run - 2;
                }
                col_run = 1;
                col_prev = cd;
            }
        }
        if run >= 5 {
            penalty += run - 2;
        }
        if col_run >= 5 {
            penalty += col_run - 2;
        }
    }

    for y in 0..n - 1 {
        for x in 0..n - 1 {
            let d = is_dark(x, y);
            if d == is_dark(x + 1, y) && d == is_dark(x, y + 1) && d == is_dark(x + 1, y + 1) {
                penalty += 3;
            }
        }
    }

    let total = (n * n) as i32;
    let pct = ((dark_count as i32) * 100) / total;
    penalty + ((pct - 50).unsigned_abs() / 5) * 10
}

/// Declare a [`QrCode`] widget backed by `NodeKind::Custom`.
#[track_caller]
pub fn qr_code(
    ui: &mut Children<'_, '_>,
    key: Key,
    qr: &QrCode,
    side_px: u16,
    theme: Theme,
) -> Result<(), BuildError> {
    let min_side = u16::from(qr.size()).saturating_add(4);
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
            .border(theme.border, 1),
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
    if n == 0 || sz.width < n || sz.height < n {
        return Ok(());
    }
    let min_dim = sz.width.min(sz.height);
    let total_modules = n + u32::from(quiet_modules) * 2;
    let (scale, eff_q) = if min_dim >= total_modules {
        ((min_dim / total_modules).max(1), u32::from(quiet_modules))
    } else {
        ((min_dim / n).max(1), (min_dim.saturating_sub(n)) / 2)
    };

    let bg = props.bg().unwrap_or(Rgb565::new(31, 63, 31));
    let fg = contrast_text_on(bg, props.fg, Rgb565::new(0, 0, 0));
    canvas.fill(Rect::new(0, 0, sz.width, sz.height), bg)?;

    let matrix_px = n * scale;
    let ox = ((sz.width.saturating_sub(matrix_px)) / 2) as i32;
    let oy = ((sz.height.saturating_sub(matrix_px)) / 2) as i32;
    let _ = eff_q;

    for row in 0..qr.size() {
        let mut col = 0u8;
        let y = oy + i32::from(row) * (scale as i32);
        while col < qr.size() {
            if !qr.module(col, row) {
                col += 1;
                continue;
            }
            let start = col;
            while col < qr.size() && qr.module(col, row) {
                col += 1;
            }
            let run = u32::from(col - start);
            canvas.fill(
                Rect::new(
                    ox + i32::from(start) * (scale as i32),
                    y,
                    run * scale,
                    scale,
                ),
                fg,
            )?;
        }
    }
    Ok(())
}
