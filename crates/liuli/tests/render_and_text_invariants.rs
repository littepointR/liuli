use core::cell::Cell;
use core::convert::Infallible;
use core::sync::atomic::{AtomicUsize, Ordering};

use embedded_graphics_core::pixelcolor::RgbColor;
#[cfg(feature = "surfaces")]
use liuli::core::composition::get_a4;
use liuli::core::damage::DamageSet;
use liuli::core::dither::DitherMode;
#[cfg(all(feature = "layers", feature = "surfaces"))]
use liuli::core::effects::{Layer, SurfaceStyle};
#[cfg(feature = "scroll-copy")]
use liuli::core::geometry::Point;
#[cfg(all(feature = "layers", feature = "surfaces"))]
use liuli::core::geometry::u16_to_rgb565;
use liuli::core::geometry::{Rect, Rgb565, Rotation, Size, rgb565_to_u16};
use liuli::core::layout::TextMeasurer;
#[cfg(feature = "scroll-copy")]
use liuli::core::paint::GRADIENT_VERTICAL;
#[cfg(feature = "surfaces")]
use liuli::core::paint::INVERT_ALPHA;
use liuli::core::paint::{CommandList, PaintCmd, SceneResources, TextId};
use liuli::prelude::*;
#[cfg(any(feature = "scroll-copy", feature = "drivers"))]
use liuli::render::present_sink;
use liuli::render::{
    BandSlot, ByteWindowBus, ByteWindowSink, DisplaySink, DmaCoordinator, DrawAccel, PollOutcome,
    ReadyBand, SoftAccel, StartOutcome,
};
use liuli::render::{BandTarget, render_band};
#[cfg(feature = "drivers")]
use liuli::render::{DisplayCmdBus, Ssd1306};
use liuli::text::{
    BlockCache, GlyphEncoding, GlyphFormat, ProviderLayoutStyle, ReadAt, StoredFont, StreamingFont,
    TextLayoutOptions, coverage::rgb565_luma, visit_layout_glyphs_provider,
};

const SETTINGS_LF4: &[u8] = include_bytes!("../../../apps/settings/assets/settings.lf4");
const ALARMS_LF4: &[u8] = include_bytes!("../../../apps/alarms/assets/body.lf4");

struct EmptyRes;
impl SceneResources for EmptyRes {
    fn text(&self, _: TextId) -> &str {
        ""
    }
    fn sparkline(&self, _: u8) -> &[i16] {
        &[]
    }
}

#[cfg(any(feature = "layers", feature = "scroll-copy"))]
struct FrameSink {
    w: usize,
    pixels: Vec<u16>,
}
#[cfg(any(feature = "layers", feature = "scroll-copy"))]
impl FrameSink {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            pixels: vec![0; w * h],
        }
    }
}
#[cfg(any(feature = "layers", feature = "scroll-copy"))]
impl DisplaySink for FrameSink {
    type Error = Infallible;
    fn flush_rect(&mut self, rect: Rect, src: &[u16]) -> Result<(), Self::Error> {
        for py in 0..rect.h as usize {
            for px in 0..rect.w as usize {
                let gx = rect.x as usize + px;
                let gy = rect.y as usize + py;
                self.pixels[gy * self.w + gx] = src[py * rect.w as usize + px];
            }
        }
        Ok(())
    }
}

#[test]
fn gray8_neutral_rgb666_white_and_luma_weights() {
    for g in 0u8..=254 {
        let c = gray8_to_rgb565(Gray8(g));
        assert_eq!(c.g(), c.r() * 2, "neutral green balance failed at g={g}");
        assert_eq!(c.r(), c.b());
    }
    assert_eq!(rgb565_to_u16(gray8_to_rgb565(Gray8(255))), 0xFFFF);

    let mut dst_bytes = [0u8; 2];
    SoftAccel
        .convert_row(
            &[0xFC, 0xFC, 0xFC],
            PixelFormat::Rgb666,
            &mut dst_bytes,
            PixelFormat::Rgb565Le,
            1,
            DitherMode::None,
            0,
        )
        .unwrap();
    assert_eq!(u16::from_le_bytes(dst_bytes), 0xFFFF);

    let pure_red = rgb565_to_u16(Rgb565::new(31, 0, 0));
    let dark_blue = rgb565_to_u16(Rgb565::new(0, 12, 31));
    assert!(rgb565_luma(pure_red) > rgb565_luma(dark_blue));
}

#[cfg(feature = "surfaces")]
#[test]
fn alpha_band_invert_sets_opaque_alpha() {
    let mut color = [0u16; 16];
    let mut alpha = [0u8; 8];
    let mut cmds = CommandList::new();
    cmds.push(PaintCmd::SmoothRoundedRect {
        rect: Rect::new(0, 0, 4, 4),
        clip: Rect::new(0, 0, 4, 4),
        fill: Some(Rgb565::new(31, 63, 31)),
        border_color: None,
        radii: [0; 4],
        border_width: 0,
        smooth: false,
        alpha: INVERT_ALPHA,
    })
    .unwrap();
    let fonts = FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).unwrap());
    let mut target =
        BandTarget::new_with_alpha::<()>(&mut color, &mut alpha, Rect::new(0, 0, 4, 4)).unwrap();
    render_band(&mut target, &cmds, &EmptyRes, &fonts);
    for px in 0..16 {
        assert_eq!(get_a4(&alpha, px), 15);
        assert_eq!(color[px], 0xFFFF);
    }
}

#[cfg(feature = "layers")]
#[test]
fn mask_group_gamma_matches_across_band_heights() {
    struct ClippedTextApp;
    impl App for ClippedTextApp {
        type Model = ();
        type Msg = ();
        fn on_action(_: &(), _: UiAction) -> Option<()> {
            None
        }
        fn update(_: &mut (), _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn view(_: &()) -> impl Scene {
            layout(
                Key(1),
                NodeProps::new()
                    .width(Length::Px(48))
                    .height(Length::Px(32)),
                |root| {
                    root.column(
                        Key(2),
                        NodeProps::new()
                            .width(Length::Px(48))
                            .height(Length::Px(32))
                            .bg(Rgb565::new(30, 60, 30))
                            .radius(10)
                            .clip_children(true),
                        |c| {
                            c.label(
                                Key(3),
                                NodeProps::new()
                                    .text(TextRef::Static("Ag"))
                                    .fg(Rgb565::new(0, 0, 0))
                                    .text_gamma(TextGamma::Perceptual),
                            )
                        },
                    )
                },
            )
        }
    }

    let fonts = FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).unwrap());
    let render_with_bh = |bh: u32| -> Vec<u16> {
        let mut storage = Storage::new();
        let mut engine = Engine::<ClippedTextApp>::new_in_place_with_fonts(
            &mut storage,
            (),
            fonts,
            Rect::new(0, 0, 48, 32),
            InstantMs(0),
        )
        .unwrap();
        engine.set_band_height(bh);
        let mut sink = FrameSink::new(48, 32);
        let mut scratch = [0u16; 48 * 32];
        engine.present(&mut sink, &mut scratch).unwrap();
        sink.pixels
    };

    let ref_fb = render_with_bh(32);
    for bh in [1, 3, 8] {
        assert_eq!(render_with_bh(bh), ref_fb, "band_h={bh} mismatch");
    }
}

#[cfg(all(feature = "layers", feature = "surfaces"))]
#[test]
fn nested_group_backdrop_captures_root_bg_and_clamps_blur_radius() {
    struct NestedBackdropApp;
    impl App for NestedBackdropApp {
        type Model = ();
        type Msg = ();
        fn on_action(_: &(), _: UiAction) -> Option<()> {
            None
        }
        fn update(_: &mut (), _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn view(_: &()) -> impl Scene {
            layout(
                Key(1),
                NodeProps::new()
                    .width(Length::Px(40))
                    .height(Length::Px(40))
                    .bg(Rgb565::new(0, 0, 31)),
                |root| {
                    root.column(
                        Key(2),
                        NodeProps::new()
                            .width(Length::Px(40))
                            .height(Length::Px(40)),
                        |outer| {
                            outer.column(
                                Key(3),
                                NodeProps::new()
                                    .width(Length::Px(24))
                                    .height(Length::Px(24))
                                    .bg(Rgb565::new(31, 63, 31)),
                                |_| Ok(()),
                            )?;
                            outer.decorate(
                                Key(3),
                                SurfaceStyle::FLAT.with_layer(Layer {
                                    opacity: 4,
                                    backdrop_radius: 12,
                                    ..Layer::OPAQUE
                                }),
                            )
                        },
                    )?;
                    root.decorate(
                        Key(2),
                        SurfaceStyle::FLAT.with_layer(Layer {
                            opacity: 14,
                            ..Layer::OPAQUE
                        }),
                    )
                },
            )
        }
    }

    let fonts = FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).unwrap());
    let mut storage = Storage::new();
    let mut engine = Engine::<NestedBackdropApp>::new_in_place_with_fonts(
        &mut storage,
        (),
        fonts,
        Rect::new(0, 0, 40, 40),
        InstantMs(0),
    )
    .unwrap();
    let mut sink = FrameSink::new(40, 40);
    let mut scratch = [0u16; 40 * 8];
    engine.present(&mut sink, &mut scratch).unwrap();
    let px = u16_to_rgb565(sink.pixels[12 * 40 + 12]);
    assert!(
        px.b() > 15,
        "expected blue root background preserved in nested backdrop blur, got {px:?}"
    );
}

#[cfg(feature = "scroll-copy")]
#[test]
fn scroll_copy_allows_inline_text_and_respects_bayer_phase() {
    use liuli::core::damage::PresentCost;
    use liuli::render::scroll_copy::{ScrollCopyCost, ScrollHistory};

    struct InlineRes(Point);
    impl SceneResources for InlineRes {
        fn text(&self, _: TextId) -> &str {
            ""
        }
        fn sparkline(&self, _: u8) -> &[i16] {
            &[]
        }
        fn visit_scrolls(&self, f: &mut dyn FnMut(Key, Rect, Point)) {
            f(Key(1), Rect::new(2, 2, 60, 44), self.0);
        }
    }

    struct CopySink {
        history: ScrollHistory,
        present: PresentCost,
        copies: usize,
        front: Vec<u16>,
        next: Vec<u16>,
    }
    impl CopySink {
        fn new() -> Self {
            Self {
                history: ScrollHistory::new(ScrollCopyCost {
                    redraw_pixel: 8,
                    blend_pixel: 0,
                    copy_pixel: 1,
                    copy_row: 0,
                    copy_setup: 0,
                }),
                present: PresentCost::default(),
                copies: 0,
                front: vec![0; 64 * 48],
                next: vec![0; 64 * 48],
            }
        }
    }
    impl DisplaySink for CopySink {
        type Error = Infallible;
        fn present_cost(&self) -> PresentCost {
            self.present
        }
        fn scroll_history(&mut self) -> Option<&mut ScrollHistory> {
            Some(&mut self.history)
        }
        fn copy_from_committed(&mut self, from: Rect, to: Rect) -> Result<bool, Self::Error> {
            self.copies += 1;
            for ry in 0..to.h as usize {
                let s = (from.y as usize + ry) * 64 + from.x as usize;
                let d = (to.y as usize + ry) * 64 + to.x as usize;
                self.next[d..d + to.w as usize]
                    .copy_from_slice(&self.front[s..s + from.w as usize]);
            }
            Ok(true)
        }
        fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), Self::Error> {
            for py in 0..rect.h as usize {
                let d = (rect.y as usize + py) * 64 + rect.x as usize;
                let s = py * rect.w as usize;
                self.next[d..d + rect.w as usize].copy_from_slice(&pixels[s..s + rect.w as usize]);
            }
            Ok(())
        }
        fn finish_frame(&mut self) -> Result<(), Self::Error> {
            self.front.copy_from_slice(&self.next);
            Ok(())
        }
    }

    let fonts = FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).unwrap());
    let screen = Rect::new(0, 0, 64, 48);
    let view = Rect::new(2, 2, 60, 44);
    let mut scratch = [0u16; 64 * 8];
    let build_inline = |cmds: &mut CommandList, scroll_y: i32| {
        cmds.reset();
        cmds.screen = screen;
        cmds.push(PaintCmd::FillRect {
            rect: view,
            clip: view,
            color: Rgb565::new(0, 0, 0),
        })
        .unwrap();
        cmds.push(PaintCmd::InlineText {
            pos: Point::new(4, 24 - scroll_y),
            clip: view,
            color: Rgb565::new(31, 63, 31),
            wrap_width: 48,
            font: FontId::Body16,
            packed_style: 0,
            len: 2,
            bytes: *b"Hi\0\0\0\0\0\0\0\0\0\0",
        })
        .unwrap();
    };

    let mut sink = CopySink::new();
    let mut cmds = CommandList::new();
    let mut dmg = DamageSet::default();
    dmg.mark_full_screen(screen);
    build_inline(&mut cmds, 0);
    present_sink(
        &mut sink,
        &mut scratch,
        screen,
        8,
        &cmds,
        &mut dmg,
        &InlineRes(Point::new(0, 0)),
        &fonts,
    )
    .unwrap();

    dmg.add(view, screen);
    build_inline(&mut cmds, 8);
    let (_, m) = present_sink(
        &mut sink,
        &mut scratch,
        screen,
        8,
        &cmds,
        &mut dmg,
        &InlineRes(Point::new(0, 8)),
        &fonts,
    )
    .unwrap();
    assert!(
        sink.copies > 0 && m.pixels_copied > 0,
        "InlineText must scroll_copy"
    );

    let build_grad = |cmds: &mut CommandList, dy: i32| {
        cmds.reset();
        cmds.screen = screen;
        cmds.push(PaintCmd::GradientRect {
            rect: Rect::new(2, 2 - dy, 60, 60),
            clip: view,
            start: Rgb565::new(0, 0, 0),
            end: Rgb565::new(31, 63, 31),
            direction: GRADIENT_VERTICAL,
            radius: 0,
        })
        .unwrap();
    };
    let mut gsink = CopySink::new();
    dmg.mark_full_screen(screen);
    build_grad(&mut cmds, 0);
    present_sink(
        &mut gsink,
        &mut scratch,
        screen,
        8,
        &cmds,
        &mut dmg,
        &InlineRes(Point::new(0, 0)),
        &fonts,
    )
    .unwrap();

    dmg.add(view, screen);
    build_grad(&mut cmds, 3);
    present_sink(
        &mut gsink,
        &mut scratch,
        screen,
        8,
        &cmds,
        &mut dmg,
        &InlineRes(Point::new(0, 3)),
        &fonts,
    )
    .unwrap();
    assert_eq!(
        gsink.copies, 0,
        "non-4-aligned GradientRect must not scroll_copy"
    );

    dmg.add(view, screen);
    build_grad(&mut cmds, 7);
    present_sink(
        &mut gsink,
        &mut scratch,
        screen,
        8,
        &cmds,
        &mut dmg,
        &InlineRes(Point::new(0, 7)),
        &fonts,
    )
    .unwrap();
    assert!(
        gsink.copies > 0,
        "4-aligned GradientRect delta=4 must scroll_copy"
    );
}

#[cfg(feature = "mono")]
#[test]
fn mono_text_ink_clear_and_invert() {
    use liuli::render::mono::{MonoFont, MonoFrame, MonoInk};

    // Synthetic LF4 v2 A1 Raw 1-phase font containing '0' and fallback '□' (20B entries).
    let mut a1_bytes = Vec::new();
    a1_bytes.extend_from_slice(b"LLF4");
    a1_bytes.extend_from_slice(&2u16.to_le_bytes()); // v2
    a1_bytes.extend_from_slice(&2u16.to_le_bytes()); // count = 2
    a1_bytes.extend_from_slice(&8i16.to_le_bytes()); // ascent
    a1_bytes.extend_from_slice(&2u16.to_le_bytes()); // descent
    a1_bytes.extend_from_slice(&0u16.to_le_bytes()); // gap
    a1_bytes.extend_from_slice(&1u16.to_le_bytes()); // fallback idx
    a1_bytes.extend_from_slice(&32u32.to_le_bytes()); // table_offset
    a1_bytes.extend_from_slice(&(32u32 + 40).to_le_bytes()); // bitmap_offset
    a1_bytes.push(1); // GlyphFormat::A1
    a1_bytes.push(0); // GlyphEncoding::Raw
    a1_bytes.push(0); // flags: full index, 1 phase, integer advance
    a1_bytes.push(0); // pad
    a1_bytes.extend_from_slice(&0u32.to_le_bytes()); // kern_offset
    for (i, ch) in ['0', '□'].iter().enumerate() {
        a1_bytes.extend_from_slice(&(*ch as u32).to_le_bytes());
        a1_bytes.extend_from_slice(&6u16.to_le_bytes()); // adv
        a1_bytes.extend_from_slice(&0i16.to_le_bytes()); // bx
        a1_bytes.extend_from_slice(&6i16.to_le_bytes()); // by
        a1_bytes.extend_from_slice(&4u16.to_le_bytes()); // w
        a1_bytes.extend_from_slice(&4u16.to_le_bytes()); // h
        a1_bytes.extend_from_slice(&0u16.to_le_bytes()); // pad
        a1_bytes.extend_from_slice(&((i as u32) * 4).to_le_bytes());
    }
    a1_bytes.extend_from_slice(&[0xF0, 0x90, 0x90, 0xF0]); // '0' 4x4 A1
    a1_bytes.extend_from_slice(&[0xF0, 0x90, 0x90, 0xF0]); // '□'

    let face = MonoFont::new(Lf4Font::from_bytes(&a1_bytes).unwrap()).unwrap();
    let mut frame = MonoFrame::<32, 3>::new();
    let bounds = frame.bounds();
    frame.canvas(bounds).fill(bounds, MonoInk::Set);
    frame
        .canvas(bounds)
        .text_ink(2, 2, "0", face, MonoInk::Clear);
    let cleared_bits: u32 = frame
        .0
        .iter()
        .flat_map(|row| row.iter())
        .map(|b| b.count_zeros())
        .sum();
    assert!(cleared_bits > 0, "MonoInk::Clear should clear glyph pixels");

    let mut inv_frame = MonoFrame::<32, 3>::new();
    let inv_bounds = inv_frame.bounds();
    inv_frame
        .canvas(inv_bounds)
        .text_ink(2, 2, "0", face, MonoInk::Invert);
    let inv_bits: u32 = inv_frame
        .0
        .iter()
        .flat_map(|row| row.iter())
        .map(|b| b.count_ones())
        .sum();
    assert!(inv_bits > 0, "MonoInk::Invert should toggle glyph pixels");
}

#[test]
fn rotated_sink_subtiles_narrow_scratch_and_byte_window_prechecks() {
    #[derive(Default)]
    struct CollectSink(Vec<(Rect, Vec<u16>)>);
    impl DisplaySink for CollectSink {
        type Error = Infallible;
        fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), Self::Error> {
            self.0.push((rect, pixels.to_vec()));
            Ok(())
        }
    }

    let mut rot = RotatedDisplaySink::<CollectSink, 4>::new(
        CollectSink::default(),
        Size::new(10, 10),
        Rotation::Deg90,
    );
    let logical_pixels: Vec<u16> = (0..60).collect();
    rot.flush_rect(Rect::new(0, 0, 10, 6), &logical_pixels)
        .unwrap();
    assert!(!rot.inner().0.is_empty());
    assert!(
        rot.inner()
            .0
            .iter()
            .all(|(r, px)| r.w <= 4 && px.len() <= 4)
    );

    struct SpyBus {
        windows: usize,
    }
    impl ByteWindowBus for SpyBus {
        type Error = Infallible;
        fn set_window(&mut self, _: Rect) -> Result<(), Self::Error> {
            self.windows += 1;
            Ok(())
        }
        fn write_bytes(&mut self, _: &[u8]) -> Result<(), Self::Error> {
            Ok(())
        }
    }

    let mut tiny_chunk = [0u8; 2];
    assert!(
        ByteWindowSink::with_format(
            SpyBus { windows: 0 },
            Rect::new(0, 0, 8, 8),
            PixelFormat::Rgb888,
            DitherMode::None,
            &mut tiny_chunk,
        )
        .is_err()
    );

    let mut ok_chunk = [0u8; 32];
    let mut short_buf_sink = ByteWindowSink::with_format(
        SpyBus { windows: 0 },
        Rect::new(0, 0, 8, 8),
        PixelFormat::Rgb565Be,
        DitherMode::None,
        &mut ok_chunk,
    )
    .unwrap();
    short_buf_sink
        .flush_rect(Rect::new(0, 0, 4, 2), &[0xFFFF; 2])
        .unwrap();
    assert_eq!(short_buf_sink.bus().windows, 0);
}

#[cfg(feature = "drivers")]
#[test]
fn ssd1306_as_sink_preserves_page_siblings_via_y_align() {
    #[derive(Default)]
    struct PageSpy {
        pages: [[u8; 16]; 2],
        col: usize,
        page: usize,
    }
    impl DisplayCmdBus for PageSpy {
        type Error = Infallible;
        fn write_command(&mut self, cmd: u8, _: &[u8]) -> Result<(), Self::Error> {
            if (0xB0..=0xBF).contains(&cmd) {
                self.page = usize::from(cmd - 0xB0);
            } else if cmd <= 0x0F {
                self.col = (self.col & 0xF0) | usize::from(cmd & 0x0F);
            } else if (0x10..=0x1F).contains(&cmd) {
                self.col = (self.col & 0x0F) | (usize::from(cmd & 0x0F) << 4);
            }
            Ok(())
        }
        fn write_pixels(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
            for (i, &b) in bytes.iter().enumerate() {
                if self.page < 2 && self.col + i < 16 {
                    self.pages[self.page][self.col + i] = b;
                }
            }
            Ok(())
        }
        fn delay_ms(&mut self, _: u32) {}
    }

    let fonts = FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).unwrap());
    let mut ssd = Ssd1306::new(PageSpy::default(), 16, 16);
    let mut page_buf = [0u8; 16];
    let mut scratch = [0u16; 16 * 8];
    let screen = Rect::new(0, 0, 16, 16);
    let mut cmds = CommandList::new();
    cmds.push(PaintCmd::FillRect {
        rect: Rect::new(0, 0, 16, 4),
        clip: screen,
        color: Rgb565::new(31, 63, 31),
    })
    .unwrap();
    cmds.push(PaintCmd::FillRect {
        rect: Rect::new(0, 5, 16, 2),
        clip: screen,
        color: Rgb565::new(31, 63, 31),
    })
    .unwrap();
    let mut dmg = DamageSet::default();
    dmg.add(Rect::new(0, 5, 16, 2), screen);
    {
        let mut sink = ssd.as_sink(&mut page_buf, 128);
        assert_eq!(sink.y_align(), 8);
        present_sink(
            &mut sink,
            &mut scratch,
            screen,
            8,
            &cmds,
            &mut dmg,
            &EmptyRes,
            &fonts,
        )
        .unwrap();
    }
    assert_eq!(ssd.bus().pages[0][0], 0b0110_1111);
}

#[test]
fn dma_begin_frame_draining_preserves_midflight_damage() {
    struct CompleteDmaSink<'a>(Option<ReadyBand<'a>>);
    impl<'a> liuli::render::DmaSink<'a> for CompleteDmaSink<'a> {
        type Error = Infallible;
        fn try_start(&mut self, band: ReadyBand<'a>) -> StartOutcome<'a, Self::Error> {
            self.0 = Some(band);
            StartOutcome::Started
        }
        fn poll_complete(&mut self) -> PollOutcome<'a, Self::Error> {
            if let Some(b) = self.0.take() {
                let m = b.meta();
                PollOutcome::Completed {
                    slot: m.slot,
                    frame: m.frame,
                    seq: m.seq,
                    band: b.into_in_flight().confirm_stopped(),
                }
            } else {
                PollOutcome::Pending
            }
        }
    }

    let fonts = FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).unwrap());
    let mut a = [0u16; 64];
    let mut b = [0u16; 64];
    let mut dma = DmaCoordinator::new(&mut a, &mut b);
    let screen = Rect::new(0, 0, 8, 8);
    let mut live_damage = DamageSet::default();
    live_damage.add(Rect::new(0, 0, 8, 4), screen);
    dma.begin_frame_draining::<Infallible>(&mut live_damage, screen, 8, 1, Default::default())
        .unwrap();
    assert!(live_damage.is_empty());

    live_damage.add(Rect::new(0, 4, 8, 4), screen);
    let mut sink = CompleteDmaSink(None);
    let mut cmds = CommandList::new();
    cmds.push(PaintCmd::FillRect {
        rect: screen,
        clip: screen,
        color: Rgb565::new(0, 0, 0),
    })
    .unwrap();
    for _ in 0..4 {
        let (st, _) = dma
            .step(&mut sink, &cmds, &mut live_damage, &EmptyRes, &fonts)
            .unwrap();
        if matches!(st, PresentStatus::Presented) {
            break;
        }
    }
    assert_eq!(live_damage.as_slice(), &[Rect::new(0, 4, 8, 4)]);
    let _ = BandSlot::A;
}

#[test]
fn streaming_font_error_is_uncacheable_and_rle_open_avoids_random_bitmap_reads() {
    struct GuardedRead<'a> {
        data: &'a [u8],
        fail_table: &'a Cell<bool>,
        reads_beyond: &'a AtomicUsize,
        tbl_off: usize,
        bmp_off: usize,
    }
    impl ReadAt for GuardedRead<'_> {
        type Error = ();
        fn byte_len(&self) -> usize {
            self.data.len()
        }
        fn read_at(&mut self, pos: usize, out: &mut [u8]) -> Result<usize, Self::Error> {
            if pos >= self.bmp_off {
                self.reads_beyond.fetch_add(1, Ordering::Relaxed);
            }
            if self.fail_table.get() && pos >= self.tbl_off {
                return Err(());
            }
            let n = out.len().min(self.data.len().saturating_sub(pos));
            out[..n].copy_from_slice(&self.data[pos..pos + n]);
            Ok(n)
        }
    }

    let bmp_off = u32::from_le_bytes(ALARMS_LF4[20..24].try_into().unwrap()) as usize;
    let reads_beyond = AtomicUsize::new(0);
    let fail = Cell::new(false);
    let mut blk_buf = [0u8; 256];
    let opened = StoredFont::open(BlockCache::<_, 4>::new(
        GuardedRead {
            data: ALARMS_LF4,
            fail_table: &fail,
            reads_beyond: &reads_beyond,
            tbl_off: usize::MAX,
            bmp_off,
        },
        &mut blk_buf,
    ));
    assert!(opened.is_ok());
    assert_eq!(reads_beyond.load(Ordering::Relaxed), 0);

    let s_tbl = u32::from_le_bytes(SETTINGS_LF4[16..20].try_into().unwrap()) as usize;
    let s_bmp = u32::from_le_bytes(SETTINGS_LF4[20..24].try_into().unwrap()) as usize;
    let dummy_reads = AtomicUsize::new(0);
    let mut blk_mem = [0u8; 64];
    let mut glyph_mem = [0u8; 256];
    let mut scratch_mem = [0u8; 256];
    let sf = StreamingFont::<_, 4, 4, 4, 1>::open(
        GuardedRead {
            data: SETTINGS_LF4,
            fail_table: &fail,
            reads_beyond: &dummy_reads,
            tbl_off: s_tbl,
            bmp_off: s_bmp,
        },
        &mut blk_mem,
        &mut glyph_mem,
        &mut scratch_mem,
    )
    .unwrap();
    fail.set(true);
    let tm_bad = sf.measure(
        "Hello",
        liuli::core::layout::TextMeasureSpec::new(FontId::Body16, 100),
    );
    assert!(!tm_bad.cacheable);

    fail.set(false);
    let tm_ok = sf.measure(
        "Hello",
        liuli::core::layout::TextMeasureSpec::new(FontId::Body16, 100),
    );
    assert!(tm_ok.cacheable && tm_ok.size.width > 0);
    let _ = (GlyphEncoding::Raw, GlyphFormat::A4);
}

#[test]
fn combining_mark_ignores_letter_spacing_and_start_ellipsis_keeps_diacritic() {
    let mut font_bytes = Vec::new();
    font_bytes.extend_from_slice(b"LLF4");
    font_bytes.extend_from_slice(&1u16.to_le_bytes());
    let glyphs: &[(char, u16, &[u8])] = &[
        ('.', 2, &[0xF0]),
        ('e', 6, &[0xF0]),
        ('x', 6, &[0xF0]),
        ('\u{0301}', 0, &[0xF0]),
        ('□', 6, &[0xF0]),
    ];
    let fallback_idx = (glyphs.len() - 1) as u16;
    font_bytes.extend_from_slice(&(glyphs.len() as u16).to_le_bytes());
    font_bytes.extend_from_slice(&10i16.to_le_bytes());
    font_bytes.extend_from_slice(&2u16.to_le_bytes());
    font_bytes.extend_from_slice(&0u16.to_le_bytes());
    font_bytes.extend_from_slice(&fallback_idx.to_le_bytes());
    font_bytes.extend_from_slice(&24u32.to_le_bytes());
    let table_bytes = glyphs.len() * 20;
    font_bytes.extend_from_slice(&((24 + table_bytes) as u32).to_le_bytes());

    let mut offset = 0u32;
    for &(ch, adv, bmp) in glyphs {
        font_bytes.extend_from_slice(&(ch as u32).to_le_bytes());
        font_bytes.extend_from_slice(&adv.to_le_bytes());
        font_bytes.extend_from_slice(&0i16.to_le_bytes());
        font_bytes.extend_from_slice(&8i16.to_le_bytes());
        font_bytes.extend_from_slice(&1u16.to_le_bytes());
        font_bytes.extend_from_slice(&1u16.to_le_bytes());
        font_bytes.extend_from_slice(&0u16.to_le_bytes());
        font_bytes.extend_from_slice(&offset.to_le_bytes());
        offset += bmp.len() as u32;
    }
    for &(_, _, bmp) in glyphs {
        font_bytes.extend_from_slice(bmp);
    }

    let font = Lf4Font::from_bytes(&font_bytes).unwrap();
    let fonts = FontSet::single(font);
    let mut xs_no_ls = Vec::new();
    visit_layout_glyphs_provider(
        &fonts,
        FontId::Body16,
        "e\u{0301}",
        TextLayoutOptions {
            max_width: 100,
            max_lines: 1,
            ellipsis: false,
            align: TextAlign::Start,
        },
        ProviderLayoutStyle {
            letter_spacing: 5,
            ..ProviderLayoutStyle::default()
        },
        |g| xs_no_ls.push((g.metrics.unicode, g.x)),
        |_| {},
    )
    .unwrap();
    assert_eq!(xs_no_ls, vec![('e' as u32, 0), ('\u{0301}' as u32, 6)]);

    let mut suffix_glyphs = Vec::new();
    visit_layout_glyphs_provider(
        &fonts,
        FontId::Body16,
        "xe\u{0301}x",
        TextLayoutOptions {
            max_width: 14,
            max_lines: 1,
            ellipsis: true,
            align: TextAlign::Start,
        },
        ProviderLayoutStyle {
            ellipsis_mode: Some(EllipsisMode::Start),
            ..ProviderLayoutStyle::default()
        },
        |g| suffix_glyphs.push(g.metrics.unicode),
        |_| {},
    )
    .unwrap();
    assert!(!suffix_glyphs.contains(&('\u{0301}' as u32)));
}

#[cfg(feature = "surfaces")]
#[test]
fn mask_group_row_direct_never_leaks_wider_child_horizontally() {
    use liuli::core::composition::{Mask, SurfaceComposition};

    const COMP: SurfaceComposition = SurfaceComposition {
        mask: Mask::Opaque,
        clip_content: false,
        ..SurfaceComposition::DEFAULT
    };

    let mut cmds = CommandList::new();
    let fonts = FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).unwrap());
    let bg = Rgb565::new(0, 0, 0);
    let fill = Rgb565::new(31, 0, 0);
    let screen = Rect::new(0, 0, 32, 8);
    cmds.push(PaintCmd::MaskGroup {
        slot: 0,
        rect: Rect::new(8, 0, 10, 8),
        clip: Rect::new(8, 0, 10, 8),
        composition: &COMP,
        radius: 0,
        end: 2,
    })
    .unwrap();
    // Child fill spans wider than MaskGroup's rect (x = 0..32 vs x = 8..18).
    cmds.push(PaintCmd::FillRect {
        rect: Rect::new(0, 0, 32, 8),
        clip: Rect::new(0, 0, 32, 8),
        color: fill,
    })
    .unwrap();
    let mut band = vec![rgb565_to_u16(bg); 32 * 8];
    let mut target = BandTarget::new::<()>(&mut band, screen).unwrap();
    render_band(&mut target, &cmds, &EmptyRes, &fonts);
    for x in 0..8 {
        assert_eq!(band[x], rgb565_to_u16(bg), "left pixel {x} leaked");
    }
    for x in 8..18 {
        assert_eq!(band[x], rgb565_to_u16(fill), "inside pixel {x} missing");
    }
    for x in 18..32 {
        assert_eq!(band[x], rgb565_to_u16(bg), "right pixel {x} leaked");
    }
}

#[test]
fn bit_matrix_clamps_beyond_168_bits_without_panicking() {
    let mut cmds = CommandList::new();
    let fonts = FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).unwrap());
    let bg = Rgb565::new(0, 0, 0);
    let fg = Rgb565::new(31, 63, 31);
    let screen = Rect::new(0, 0, 32, 32);
    cmds.push(PaintCmd::FillRect {
        rect: screen,
        clip: screen,
        color: bg,
    })
    .unwrap();
    cmds.push(PaintCmd::BitMatrix {
        x: 0,
        y: 0,
        clip: liuli::core::geometry::CompactRect::from_rect(screen),
        fg,
        scale: 2,
        cols: 16,
        rows: 16,
        bits: [0xFF; 21],
    })
    .unwrap();
    let mut frame = vec![rgb565_to_u16(bg); 32 * 32];
    for band_y in (0..32).step_by(8) {
        let band_rect = Rect::new(0, band_y, 32, 8);
        let row_start = (band_y as usize) * 32;
        let mut target =
            BandTarget::new::<()>(&mut frame[row_start..row_start + 32 * 8], band_rect).unwrap();
        render_band(&mut target, &cmds, &EmptyRes, &fonts);
    }
    // Cell (r=10, c=7) is bit index 167 (last valid bit in [u8; 21]) -> filled with fg.
    assert_eq!(frame[(10 * 2) * 32 + (7 * 2)], rgb565_to_u16(fg));
    // Cell (r=10, c=8) is bit index 168 (out of [u8; 21]) and row 15 -> left at background.
    assert_eq!(frame[(10 * 2) * 32 + (8 * 2)], rgb565_to_u16(bg));
    assert_eq!(frame[(15 * 2) * 32], rgb565_to_u16(bg));
}
