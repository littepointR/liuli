# LF4 Bitmap Font Format (v1 & v2)

LF4 (`LLF4` versions 1 and 2) is a little-endian binary bitmap font format designed for `include_bytes!` Flash storage without runtime allocation or rasterization.

## Header (24 bytes in v1; 32 bytes in v2)

| Offset | Size | Type | Field | Description |
|---|---|---|---|---|
| 0 | 4 | `[u8; 4]` | `magic` | `"LLF4"` |
| 4 | 2 | `u16` | `version` | `1` (v1) or `2` (v2) |
| 6 | 2 | `u16` | `count` | Number of glyph records (`>= 1`) |
| 8 | 2 | `i16` | `ascent` | Typographic ascent above baseline (e.g. `14`) |
| 10 | 2 | `u16` | `descent` | Typographic descent below baseline (e.g. `2`) |
| 12 | 2 | `u16` | `line_gap` | Inter-line spacing (e.g. `2`) |
| 14 | 2 | `u16` | `fallback_index` | Glyph index for missing codepoints (`□`, `< count`) |
| 16 | 4 | `u32` | `table_offset` | Byte offset to glyph index table (`>= 24` in v1, `>= 32` in v2) |
| 20 | 4 | `u32` | `bitmap_offset` | Byte offset to packed glyph bitmaps |
| 24 | 1 | `u8` | `format` *(v2)* | `GlyphFormat`: `1`=`A1`, `2`=`A2`, `4`=`A4`, `8`=`A8`, `12`=`LcdRgb` |
| 25 | 1 | `u8` | `encoding` *(v2)* | `GlyphEncoding`: `0`=`Raw`, `1`=`Rle` |
| 26 | 1 | `u8` | `flags` *(v2)* | Bit 0: compact 12B index; bits 1..2: subpixel phases (`0=>1, 1=>2, 2=>4`); bit 3: Q2 `advance` |
| 27 | 1 | `u8` | `reserved` *(v2)* | `0` |
| 28 | 4 | `u32` | `kern_offset` *(v2)* | Byte offset to kerning table (`0` if absent; placed between header and `table_offset`) |

## Glyph Record (20 bytes standard, or 12 bytes compact in v2; sorted by ascending `unicode`)

| Offset | Size | Type | Field | Description |
|---|---|---|---|---|
| 0 | 4 | `u32` | `unicode` | Valid Unicode scalar value |
| 4 | 2 | `u16` | `advance` | Horizontal pen advance in pixels (or Q2 units if v2 flag bit 3 set) |
| 6 | 2 | `i16` | `bearing_x` | Horizontal bearing from pen x to glyph left |
| 8 | 2 | `i16` | `bearing_y` | Vertical bearing from baseline up to glyph top |
| 10 | 2 | `u16` | `width` | Bitmap width in pixels |
| 12 | 2 | `u16` | `height` | Bitmap height in pixels |
| 14 | 2 | `u16` | `reserved` | `0` |
| 16 | 4 | `u32` | `data_offset` | Offset from `bitmap_offset` |

When v2 `flags` bit `0x01` (`compact`) is set, each record is 12 bytes: `unicode: u32` (`0..4`), `advance: u8` (`4`), `bearing_x: i8` (`5`), `bearing_y: i8` (`6`), `width: u8` (`7`), `height: u8` (`8`), and 24-bit little-endian `data_offset` (`9..12`).

When `kern_offset != 0` in v2, the kerning table begins with a `u32` pair count followed by 12-byte sorted `(left: u32, right: u32, kern: i16, reserved: u16)` records.

## Pixel Encoding & Blending

In standard `A4` (`GlyphFormat::A4`), each glyph row stores `ceil(width / 2)` bytes of 4-bit coverage values (`0..=15`) (v2 also supports `A1`, `A2`, `A8`, `LcdRgb`, and `Rle` row compression):

- High nibble (`byte >> 4`) is even pixel `x`; low nibble (`byte & 0x0F`) is odd pixel `x + 1`.
- For odd `width`, the trailing low nibble of each row is zero.
- Packed directly from 4x supersampled monochrome PBM (`apps/settings/font-source/atlas.pbm`): each `4x4` block with `n` (`0..=16`) set bits maps to `a = (15 * n + 8) / 16`.
- RGB565 channel blend: `out = (fg * a + bg * (15 - a) + 7) / 15` independently across R5, G6, B5.

## Multi-Slot Fonts (`FontSet` & `FontId`)

`liuli` supports configurable compile-time `LF4 v1/v2` slots via `LIULI_FONT_SLOTS` (default **4** slots: `FontId::Body16`, `FontId::Small12`, `FontId::Title20`, `FontId::Display28`, plus `FontId::from_raw(n)` up to `256` slots) grouped in `FontSet<'f>`:
- Line wrapping supports `\n` / `\r\n`, optional ellipsis truncation (`max_lines`), negative horizontal bearings, and horizontal alignment (`TextAlign::Start`, `TextAlign::Center`, `TextAlign::End`).
- Missing codepoints fall back deterministically to the font's `fallback_index` glyph (`□`) or an optional fallback face (`FontSet::with_fallback`).

## CLI Tool & Embedded Assets (`tools/fontpack`)

Font projects declare their byte `budget` and inputs in `fonts.toml`. Use `[[font]]` for a scalable font (`source`, `output`, `px`, `fallback`, optional `charset`, `unicode_ranges`, `skip_missing`, `face_index`, `format` [`a1|a2|a4|a8|lcd_rgb`], `rle`, `compact`, `subpixel_phases`, `kerning`, `y_hint`, `stem_darken`, `dedup`, `v2`), or `[[atlas]]` with `bitmap`, `metrics`, `charset` and `output` for a 4× PBM atlas. Each path is relative to the project file. An atlas can set `required_antialias_range` to an inclusive pair of Unicode codepoints. Use `--project` to select a file explicitly. Without that option, the CLI searches the current directory and its parents for `fonts.toml` or a Cargo workspace's `metadata.liuli-fontpack.project`. This workspace selects the Settings font project.

- `cargo run -p liuli-fontpack --locked -- pack`: rebuilds both `apps/settings/assets/settings.lf4` (Body16) and `apps/settings/assets/small12.lf4` (Small12) reproducibly from 4x supersampled PBM/TSV sources (`apps/settings/font-source/RECIPE.md` + `rasterize-dwrite.ps1`).
- `cargo run -p liuli-fontpack --locked -- inspect <file.lf4>`: prints header, encoding, kerning, and byte-breakdown diagnostics for any LF4 v1 or v2 asset.
- `cargo run -p liuli-fontpack --locked -- verify`: rebuilds both slots in memory, validates charset completeness (`charset.txt` / `charset_small12.txt`) and A4 packing constraints, verifies combined size `<= 32,768` bytes, and asserts byte-for-byte equality with checked-in `.lf4` binaries:
  - `Body16` (`apps/settings/assets/settings.lf4`): `221` glyphs, `16,331` bytes, `117` CJK glyphs with intermediate A4 coverage (`SHA256: F59EAB982B4F76203B035782CAEA82871B20114CD423A55D6398A56F6D4F407C`).
  - `Small12` (`apps/settings/assets/small12.lf4`): `178` glyphs, `10,915` bytes, `74` CJK glyphs with intermediate A4 coverage (`SHA256: BB5D667AA62450F5F4F7360E82E72BC1B4B4BB4AF4D8DA3FE42857E109309CEE`).
  - **Combined LF4 payload**: `27,246 / 32,768` bytes (`26.61 KiB`).
