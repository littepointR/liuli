#![forbid(unsafe_code)]

mod atlas;
mod pack;
mod project;

use std::path::{Path, PathBuf};

fn default_project() -> Result<PathBuf, String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    for dir in cwd.ancestors() {
        let project = dir.join("fonts.toml");
        if project.is_file() {
            return Ok(project);
        }
        let manifest = dir.join("Cargo.toml");
        if manifest.is_file() {
            let contents = std::fs::read_to_string(&manifest).map_err(|e| e.to_string())?;
            let cargo: toml::Table = toml::from_str(&contents).map_err(|e| e.to_string())?;
            if let Some(path) = cargo
                .get("workspace")
                .and_then(|w| w.get("metadata"))
                .and_then(|m| m.get("liuli-fontpack"))
                .and_then(|f| f.get("project"))
                .and_then(|p| p.as_str())
            {
                return Ok(dir.join(path));
            }
        }
    }
    Err("supply --project <fonts.toml> or create a fonts.toml in the project".into())
}

fn run(args: &[String]) -> Result<(), String> {
    let op = args.first().map(String::as_str).unwrap_or("verify");
    match (op, args.get(1..).unwrap_or_default()) {
        ("inspect", [path]) => {
            println!("{}", project::inspect_path(Path::new(path))?);
            Ok(())
        }
        ("pack" | "verify", []) => project::run(&default_project()?, op == "verify"),
        ("pack" | "verify", [flag, path]) if flag == "--project" => {
            project::run(Path::new(path), op == "verify")
        }
        _ => Err(
            "usage: liuli-fontpack [pack|verify] [--project fonts.toml] or inspect <file.lf4>"
                .into(),
        ),
    }
}

fn main() {
    if let Err(err) = run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        eprintln!("liuli-fontpack: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use atlas::{Atlas, SourceGlyph, parse_pbm};
    use pack::{pack_lf4, verify_lf4_invariants};

    #[test]
    fn pbm_dimension_overflow_is_rejected_without_allocation() {
        let p4_ovf = parse_pbm(b"P4\n4294967296 4294967296\n");
        assert!(p4_ovf.is_err());

        let p1_huge = parse_pbm(b"P1\n10000 10000\n");
        assert!(p1_huge.is_err());
    }

    #[test]
    fn lf4_verify_checks_length_odd_nibble_and_cjk_range() {
        // 2 glyphs: fallback '□' (3x1 odd width, cell 0,0) and '设' U+8BBE (1x1 cell 12,0)
        // Make 12x4 atlas so both 4x cells fit cleanly: cell1=4x (12x4 -> step 4), cell2 at (12,0) => width=16
        let mut pixels = vec![false; 16 * 4];
        // For '□' at (0,0) width=3px (12x4 subpixels): 8 lit subpixels in col 0 => cov=8 (even/odd OK)
        for sx in 0..4 {
            for sy in 0..2 {
                pixels[sy * 16 + sx] = true;
            }
        }
        // For '设' at (12,0) width=1px (4x4 subpixels): 6 lit subpixels => intermediate cov=6
        for sy in 0..2 {
            for sx in 12..15 {
                pixels[sy * 16 + sx] = true;
            }
        }

        let atlas = Atlas {
            width: 16,
            _height: 4,
            pixels,
            ascent: 10,
            descent: 2,
            line_gap: 2,
            glyphs: vec![
                SourceGlyph {
                    unicode: 0x25A1,
                    cell_x: 0,
                    cell_y: 0,
                    width_px: 3,
                    height_px: 1,
                    bearing_x: 0,
                    bearing_y: 1,
                    advance: 4,
                },
                SourceGlyph {
                    unicode: 0x8BBE,
                    cell_x: 12,
                    cell_y: 0,
                    width_px: 1,
                    height_px: 1,
                    bearing_x: 0,
                    bearing_y: 1,
                    advance: 12,
                },
            ],
        };

        let bytes = pack_lf4(&atlas).unwrap();
        let cjk = Some([0x4E00, 0x9FFF]);
        verify_lf4_invariants(&bytes, &atlas, cjk).unwrap();

        // Non-zero low trailing nibble on odd-width glyph must fail
        let mut bad_nibble = bytes.clone();
        let last_glyph1_byte = pack::HEADER_SIZE + 2 * pack::ENTRY_SIZE + 1;
        bad_nibble[last_glyph1_byte] |= 0x05;
        assert!(verify_lf4_invariants(&bad_nibble, &atlas, cjk).is_err());

        // Length formula mismatch (trailing byte) must fail
        let mut extra_byte = bytes.clone();
        extra_byte.push(0);
        assert!(verify_lf4_invariants(&extra_byte, &atlas, cjk).is_err());

        // Non-CJK >= 0xF900 scalar must NOT satisfy CJK range check (0x4E00..=0x9FFF)
        let mut only_ff = atlas.clone();
        only_ff.glyphs[1].unicode = 0xFF1F;
        let bytes = pack_lf4(&only_ff).unwrap();
        verify_lf4_invariants(&bytes, &only_ff, None).unwrap();
        assert!(verify_lf4_invariants(&bytes, &only_ff, cjk).is_err());
    }
}
