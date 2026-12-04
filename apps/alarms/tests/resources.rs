use liuli::text::{
    Lf4Font,
    storage::{Cached, ReadAt, ReadError, StoredFont},
};
const FONT: &[u8] = include_bytes!("../assets/body.lf4");
#[test]
fn seekable_reads_match_lf4_and_reuse_cached_bitmaps() {
    let mut cache = [0u8; 4096];
    let mut font = StoredFont::open(Cached::new(FONT, &mut cache)).unwrap();
    let mapped = Lf4Font::from_bytes(FONT).unwrap();
    for ch in ['警', '0', 'A'] {
        let mut scratch = [0; 512];
        let g = font.lookup(ch).unwrap().unwrap();
        assert_eq!(
            font.read_bitmap(g, &mut scratch).unwrap(),
            mapped.lookup_exact(ch).unwrap()
        );
        let previous = font.source().metrics().reads;
        font.read_bitmap(g, &mut scratch).unwrap();
        assert_eq!(font.source().metrics().reads, previous);
        assert!(matches!(
            font.read_bitmap(g, &mut []),
            Err(ReadError::Scratch { .. })
        ));
    }
    assert_eq!(font.lookup('🪼').unwrap(), None);
}
struct Broken(bool);
impl ReadAt for Broken {
    type Error = u8;
    fn byte_len(&self) -> usize {
        FONT.len()
    }
    fn read_at(&mut self, _: usize, _: &mut [u8]) -> Result<usize, u8> {
        if self.0 { Err(7) } else { Ok(0) }
    }
}
#[test]
fn distinguishes_format_io_and_truncated_reads() {
    assert!(matches!(
        StoredFont::open(Broken(true)),
        Err(ReadError::Io(7))
    ));
    assert!(matches!(
        StoredFont::open(Broken(false)),
        Err(ReadError::ShortRead)
    ));
    assert!(matches!(
        StoredFont::open(&[0u8; 24][..]),
        Err(ReadError::Format(_))
    ));
}

#[test]
fn font_io_failure_preserves_damage_for_retry() {
    use core::cell::Cell;
    use liuli::prelude::*;
    use liuli::render::sync::FrameError;
    use liuli::text::{FontProvider, GlyphEncoding, GlyphMetrics, ResolvedGlyph};
    use liuli_alarms::{AlarmApp, Model};
    use liuli_sim::screen::{MemoryScreen, render_reference_fullscreen};
    struct FailsAfter<'a, 'f>(&'a FontSet<'f>, Cell<usize>);
    impl FontProvider for FailsAfter<'_, '_> {
        type Error = u8;
        fn line_height(&self, s: FontId) -> u32 {
            self.0.line_height(s)
        }
        fn ascent(&self, s: FontId) -> i16 {
            self.0.ascent(s)
        }
        fn descent(&self, s: FontId) -> u16 {
            self.0.descent(s)
        }
        fn line_gap(&self, s: FontId) -> u16 {
            self.0.line_gap(s)
        }
        fn has_kerning(&self, s: FontId) -> bool {
            self.0.has_kerning(s)
        }
        fn kerning(&self, s: FontId, l: char, r: char) -> Result<i16, u8> {
            Ok(self.0.get(s).kerning(l, r))
        }
        fn has_exact_char(&self, s: FontId, ch: char) -> Result<bool, u8> {
            Ok(match self.0.has_exact_char(s, ch) {
                Ok(v) => v,
                Err(n) => match n {},
            })
        }
        fn resolve_char(&self, s: FontId, ch: char) -> Result<ResolvedGlyph, u8> {
            Ok(match self.0.resolve_char(s, ch) {
                Ok(v) => v,
                Err(n) => match n {},
            })
        }
        fn with_glyph_bytes<R>(
            &self,
            s: FontId,
            fb: bool,
            m: GlyphMetrics,
            f: impl FnOnce(&[u8], GlyphEncoding) -> R,
        ) -> Result<R, u8> {
            let left = self.1.get().checked_sub(1).ok_or(9u8)?;
            self.1.set(left);
            Ok(match self.0.with_glyph_bytes(s, fb, m, f) {
                Ok(v) => v,
                Err(n) => match n {},
            })
        }
    }
    let mut storage = Storage::new();
    let font = Lf4Font::from_bytes(FONT).unwrap();
    let mut app = Engine::<AlarmApp<{ liuli_alarms::viewport_for(536) }>>::new_in_place(
        &mut storage,
        Model::new(536),
        font,
        Rect::new(0, 0, 240, 536),
        InstantMs(0),
    )
    .unwrap();
    let fonts = *app.fonts();
    let mut screen = MemoryScreen::new(240, 536);
    let mut band = [0; 240 * 8];
    let failing = FailsAfter(&fonts, Cell::new(20));
    assert!(matches!(
        app.present_sync_with_font(&mut screen, &mut band, |_| Ok(()), &failing),
        Err(FrameError::Font(9))
    ));
    struct Truncated<'a, 'f>(&'a FontSet<'f>);
    impl FontProvider for Truncated<'_, '_> {
        type Error = ();
        fn line_height(&self, s: FontId) -> u32 {
            self.0.line_height(s)
        }
        fn ascent(&self, s: FontId) -> i16 {
            self.0.ascent(s)
        }
        fn descent(&self, s: FontId) -> u16 {
            self.0.descent(s)
        }
        fn line_gap(&self, s: FontId) -> u16 {
            self.0.line_gap(s)
        }
        fn has_kerning(&self, s: FontId) -> bool {
            self.0.has_kerning(s)
        }
        fn kerning(&self, s: FontId, l: char, r: char) -> Result<i16, ()> {
            Ok(self.0.get(s).kerning(l, r))
        }
        fn has_exact_char(&self, s: FontId, ch: char) -> Result<bool, ()> {
            Ok(match self.0.has_exact_char(s, ch) {
                Ok(v) => v,
                Err(n) => match n {},
            })
        }
        fn resolve_char(&self, s: FontId, ch: char) -> Result<ResolvedGlyph, ()> {
            Ok(match self.0.resolve_char(s, ch) {
                Ok(v) => v,
                Err(n) => match n {},
            })
        }
        fn with_glyph_bytes<R>(
            &self,
            s: FontId,
            fb: bool,
            m: GlyphMetrics,
            f: impl FnOnce(&[u8], GlyphEncoding) -> R,
        ) -> Result<R, ()> {
            Ok(
                match self.0.with_glyph_bytes(s, fb, m, |_, enc| f(&[], enc)) {
                    Ok(v) => v,
                    Err(n) => match n {},
                },
            )
        }
    }
    let truncated = Truncated(&fonts);
    assert!(
        matches!(app.present_sync_with_font(&mut screen,&mut band,|_|Ok(()),&truncated),
        Err(FrameError::ShortGlyph{needed,actual:0}) if needed>0)
    );
    assert!(!app.damage().is_empty());
    app.present_sync(&mut screen, &mut band).unwrap();
    assert!(app.damage().is_empty());
    assert_eq!(
        screen.words(),
        render_reference_fullscreen(app.active_commands(), app.active_tree(), app.fonts()).words()
    );
}
