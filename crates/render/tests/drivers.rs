#![cfg(feature = "drivers")]

use liuli_core::color::PixelFormat;
use liuli_core::geometry::{Point, Rect, Rotation};
use liuli_core::input::TouchPoint;
use liuli_render::{
    AlignedBand, AlignedBand4, AlignedBand8, AlignedBand16, AlignedBand64, ByteOrder,
    ByteWindowSink, Cst816Decoder, DisplayCmdBus, DisplaySink, EpdRefreshMode, Ft3168Decoder,
    Gc9a01, Gt911Decoder, Ili9341, Ili9488, InitCommand, PanelConfig, Rm67162, Sh1106, Ssd1306,
    Ssd1680, St7565, St7789, Xpt2046Calibrator,
};

#[derive(Default)]
struct MockCmdBus {
    cmds: Vec<(u8, Vec<u8>)>,
    pixels: Vec<u8>,
    delays: Vec<u32>,
}

impl DisplayCmdBus for MockCmdBus {
    type Error = ();

    fn write_command(&mut self, cmd: u8, data: &[u8]) -> Result<(), Self::Error> {
        self.cmds.push((cmd, data.to_vec()));
        Ok(())
    }

    fn write_pixels(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
        self.pixels.extend_from_slice(bytes);
        Ok(())
    }

    fn delay_ms(&mut self, ms: u32) {
        self.delays.push(ms);
    }
}

#[test]
fn panel_drivers_init_rotate_set_window_and_stream_pixels() {
    let mut st = St7789::new(
        MockCmdBus::default(),
        PanelConfig::new(240, 320)
            .with_offset(0, 20)
            .with_rotation(Rotation::Deg90)
            .with_bgr(true)
            .with_invert(true),
    );
    assert_eq!(st.bounds(), Rect::new(0, 0, 320, 240));
    st.init().unwrap();
    // Includes INVON (0x21) and MADCTL (0x36 = 0x60 | 0x08 = 0x68)
    assert!(st.bus().cmds.iter().any(|(c, _)| *c == 0x21));
    assert!(
        st.bus()
            .cmds
            .iter()
            .any(|(c, d)| *c == 0x36 && d == &[0x68])
    );

    let mut wire_buf = [0u8; 64];
    let bounds = st.bounds();
    let mut sink = ByteWindowSink::new(st, bounds, ByteOrder::BigEndian, &mut wire_buf).unwrap();
    sink.flush_rect(Rect::new(10, 5, 2, 1), &[0xF800, 0x001F])
        .unwrap();
    let bus = sink.into_bus();
    assert_eq!(bus.bus().pixels, vec![0xF8, 0x00, 0x00, 0x1F]);

    // Check ILI9341, GC9A01, RM67162 init & rotation
    let mut ili = Ili9341::new(MockCmdBus::default(), PanelConfig::new(240, 320));
    ili.init().unwrap();
    assert!(
        ili.bus()
            .cmds
            .iter()
            .any(|(c, d)| *c == 0x36 && d == &[0x40])
    );

    let mut gc = Gc9a01::new(
        MockCmdBus::default(),
        PanelConfig::new(240, 240).with_invert(true),
    );
    gc.init().unwrap();
    assert!(gc.bus().cmds.iter().any(|(c, _)| *c == 0xEF));

    let mut rm = Rm67162::new(MockCmdBus::default(), PanelConfig::new(240, 536));
    rm.init().unwrap();
    rm.set_brightness(180).unwrap();
    assert!(rm.bus().cmds.iter().any(|(c, d)| *c == 0x51 && d == &[180]));

    // ILI9488 defaults to 18-bit RGB666 COLMOD 0x66 for SPI compatibility
    let mut ili9488 = Ili9488::new(MockCmdBus::default(), PanelConfig::new(320, 480));
    assert_eq!(ili9488.pixel_format(), PixelFormat::Rgb666);
    ili9488.init().unwrap();
    assert!(
        ili9488
            .bus()
            .cmds
            .iter()
            .any(|(c, d)| *c == 0x3A && d == &[0x66])
    );

    // Explicit pixel_format on ST7789 overrides COLMOD (0x66) and enables BGR MADCTL bit
    let mut st666 = St7789::new(
        MockCmdBus::default(),
        PanelConfig::new(240, 320).with_pixel_format(PixelFormat::Bgr888),
    );
    assert_eq!(st666.pixel_format(), PixelFormat::Bgr888);
    st666.init().unwrap();
    assert!(
        st666
            .bus()
            .cmds
            .iter()
            .any(|(c, d)| *c == 0x3A && d == &[0x66])
    );
    assert!(
        st666
            .bus()
            .cmds
            .iter()
            .any(|(c, d)| *c == 0x36 && (d[0] & 0x08) != 0)
    );
}

#[test]
fn touch_decoders_and_xpt2046_calibration_decode_accurately() {
    // GT911 not ready vs 2-point ready
    assert_eq!(Gt911Decoder::decode(0x02, &[0; 16], &mut []), None);
    let mut gt_buf = [0u8; 16];
    gt_buf[0] = 3;
    gt_buf[1..3].copy_from_slice(&120u16.to_le_bytes());
    gt_buf[3..5].copy_from_slice(&240u16.to_le_bytes());
    gt_buf[8] = 5;
    gt_buf[9..11].copy_from_slice(&300u16.to_le_bytes());
    gt_buf[11..13].copy_from_slice(&80u16.to_le_bytes());
    let mut out = [TouchPoint::new(0, Point::new(0, 0)); 4];
    let n = Gt911Decoder::decode(0x82, &gt_buf, &mut out).unwrap();
    assert_eq!(n, 2);
    assert_eq!(out[0], TouchPoint::new(3, Point::new(120, 240)));
    assert_eq!(out[1], TouchPoint::new(5, Point::new(300, 80)));

    // FT3168: Lift-Up in slot 0 does not block active slot 1, Reserved & duplicate IDs skipped,
    // 3+ contacts decode up to out.len(), and bezel coordinates clamp cleanly.
    let ft_buf = [
        0x02, // TD_STATUS = 2
        0x40,
        0x10, // Lift up (event = 1) in slot 0 -> ignored
        0x10,
        0x10,
        0,
        0,
        0x80 | 0x01,
        0x2C, // Contact, X = 300 in slot 1 -> written
        0x20,
        0xC8, // ID = 2, Y = 200
        0,
        0,
    ];
    let fn_cnt = Ft3168Decoder::decode(&ft_buf, &mut out[..1]);
    assert_eq!(fn_cnt, 1);
    assert_eq!(out[0], TouchPoint::new(2, Point::new(300, 200)));

    let ft_multi_buf = [
        0x03, // TD_STATUS = 3 contacts with Reserved + duplicate ID + bezel coords
        0x00, 240, // Press Down, id=0, x=240 (bezel on 240px width)
        0x02, 0x18, // id=0, y=536 (bezel on 536px height)
        0, 0, 0xC0, 10, // event=3 (Reserved) -> ignored
        0x10, 20, 0, 0, 0x80, 50, // Contact id=0 (duplicate of slot 0) -> skipped
        0x00, 60, 0, 0, 0x80,
        120, // Contact id=3, x=120, y=200 (fits 2nd output slot if decoded, or ignored if only 3 reported)
        0x30, 200, 0, 0,
    ];
    let mut out2 = [TouchPoint::new(0, Point::new(0, 0)); 2];
    let c3 = Ft3168Decoder::decode_clamped(&ft_multi_buf, 240, 536, &mut out2);
    assert_eq!(c3, 1);
    assert_eq!(out2[0], TouchPoint::new(0, Point::new(239, 535)));

    let ft_three_valid = [
        0x03, 0x00, 10, 0x00, 20, 0, 0, 0x80, 30, 0x10, 40, 0, 0, 0x80, 50, 0x20, 60, 0, 0,
    ];
    assert_eq!(Ft3168Decoder::decode(&ft_three_valid, &mut out2), 2);
    assert_eq!(out2[0], TouchPoint::new(0, Point::new(10, 20)));
    assert_eq!(out2[1], TouchPoint::new(1, Point::new(30, 40)));

    // CST816
    assert_eq!(Cst816Decoder::decode(&[0, 0, 0, 0, 0, 0]), None);
    let pt = Cst816Decoder::decode(&[0x05, 0x01, 0x81, 0x04, 0x00, 0x90]).unwrap();
    assert_eq!(pt, TouchPoint::new(0, Point::new(260, 144)));

    // XPT2046 2-point & 3-point affine calibration (including rotated touchscreen)
    let cal2 = Xpt2046Calibrator::from_two_points(
        (200, 3800),
        (3800, 200),
        Point::new(0, 0),
        Point::new(320, 240),
    )
    .unwrap();
    assert_eq!(cal2.map(2000, 2000), Point::new(160, 120));

    let cal3 = Xpt2046Calibrator::from_three_points(
        [(300, 300), (3500, 350), (320, 3500)],
        [Point::new(20, 20), Point::new(20, 300), Point::new(220, 20)],
    )
    .unwrap();
    assert_eq!(cal3.map(300, 300), Point::new(20, 20));
    assert_eq!(cal3.map(3500, 350), Point::new(20, 300));
    assert_eq!(cal3.map(320, 3500), Point::new(220, 20));
}

#[test]
fn monochrome_oled_cog_and_epd_drivers_emit_valid_sequences_and_dirty_spans() {
    // 1. SSD1306 128x64: init, dirty column span diff, and RGB565 8px band conversion
    let mut ssd = Ssd1306::new(MockCmdBus::default(), 128, 64);
    ssd.init().unwrap();
    let bus_cmds: Vec<u8> = ssd.bus().cmds.iter().map(|(c, _)| *c).collect();
    assert!(bus_cmds.starts_with(&[0xAE, 0xD5, 0x80, 0xA8, 63]));
    assert!(bus_cmds.contains(&0x8D) && bus_cmds.contains(&0xAF));

    let prev = [[0u8; 128]; 8];
    let mut next = [[0u8; 128]; 8];
    next[2][10] = 0xAA;
    next[2][19] = 0x55;
    let sent = ssd.flush_pages_diff(&prev, &next).unwrap();
    assert_eq!(sent, 10); // columns 10..=19
    assert_eq!(ssd.bus().pixels.len(), 10);
    assert!(ssd.bus().cmds.iter().any(|(c, _)| *c == 0xB2));

    // RGB565 8px band directly packed into page 0 (128 cols)
    let mut ssd_band = Ssd1306::new(MockCmdBus::default(), 128, 32);
    let mut pixels = [0u16; 128 * 8];
    pixels[0] = 0xFFFF; // (x=0, y=0) -> bit 0
    pixels[3 * 128 + 5] = 0xFFFF; // (x=5, y=3) -> bit 3
    let mut scratch = [0u8; 128];
    ssd_band
        .flush_rgb565_band(Rect::new(0, 0, 128, 8), &pixels, &mut scratch, 128)
        .unwrap();
    assert_eq!(ssd_band.bus().pixels.len(), 128);
    assert_eq!(ssd_band.bus().pixels[0], 0x01);
    assert_eq!(ssd_band.bus().pixels[5], 0x08);

    // 2. SH1106 adds col_offset = 2 for 132-col GRAM
    let mut sh = Sh1106::new(MockCmdBus::default(), 128, 64);
    sh.init().unwrap();
    let mut next_sh = [[0u8; 128]; 8];
    next_sh[0][0] = 0xFF;
    let sh_sent = sh.flush_pages_diff(&prev, &next_sh).unwrap();
    assert_eq!(sh_sent, 1);
    // Page 0 (0xB0), col_offset 2 => lower nibble 0x02, upper nibble 0x10
    let tail: Vec<u8> = sh
        .bus()
        .cmds
        .iter()
        .rev()
        .take(3)
        .map(|(c, _)| *c)
        .collect();
    assert_eq!(tail, vec![0x10, 0x02, 0xB0]);

    // 3. ST7565 COG LCD
    let mut cog = St7565::new(MockCmdBus::default(), 128, 64).with_contrast(0x20);
    cog.init().unwrap();
    assert!(cog.bus().cmds.iter().any(|(c, _)| *c == 0xE2));
    assert!(cog.bus().cmds.iter().any(|(c, _)| *c == 0xAF));
    assert_eq!(cog.bus().delays, vec![5]);

    // 4. SSD1680 E-Paper full + partial refresh
    let mut epd = Ssd1680::new(MockCmdBus::default(), 128, 250);
    epd.init().unwrap();
    let bw = [0xAAu8; 16 * 8]; // 128px wide * 8 rows
    epd.flush_bw_rect(Rect::new(0, 16, 128, 8), &bw, EpdRefreshMode::Partial)
        .unwrap();
    assert!(
        epd.bus()
            .cmds
            .iter()
            .any(|(c, d)| *c == 0x22 && d == &[0xFF])
    );
    assert_eq!(epd.bus().pixels.len(), bw.len());
    // X window end byte must be inclusive byte index (128 / 8 - 1 = 0x0F, not 0x10).
    assert!(
        epd.bus()
            .cmds
            .iter()
            .any(|(c, d)| *c == 0x44 && d == &[0x00, 0x0F]),
        "expected SSD1680 0x44 end byte 0x0F, got {:?}",
        epd.bus().cmds
    );
}

#[test]
fn paged_mono_chunks_narrow_page_buf_and_touch_decoders_filter_bad_packets() {
    use liuli_core::capacity::PresentError;
    use liuli_core::damage::DamageSet;
    use liuli_core::paint::{CommandList, SliceSceneResources};
    use liuli_text::{FontSet, Lf4Font};

    let settings_lf4 = include_bytes!("assets/body16.lf4");
    let font = FontSet::single(Lf4Font::from_bytes(settings_lf4).unwrap());

    let mut oled = Ssd1306::new(MockCmdBus::default(), 32, 16);
    let mut page_buf = [0u8; 8];
    let pixels = vec![0xFFFFu16; 32 * 8];
    {
        let mut sink = oled.as_sink(&mut page_buf, 128);
        sink.flush_rect(Rect::new(0, 0, 32, 8), &pixels).unwrap();
    }
    // 32 cols chunked by 8-byte page_buf => 4 page span transmissions of 8 bytes each = 32 bytes.
    assert_eq!(oled.bus().pixels.len(), 32);

    // Sub-page scratch buffer (< 8 rows) must error cleanly on multi-page paged sink.
    let mut short_scratch = vec![0u16; 32 * 4];
    let mut dmg = DamageSet::new();
    let screen = Rect::new(0, 0, 32, 16);
    dmg.mark_full_screen(screen);
    let mut oled2 = Ssd1306::new(MockCmdBus::default(), 32, 16);
    let mut pb2 = [0u8; 32];
    let mut cmds = CommandList::new();
    cmds.screen = screen;
    let err = liuli_render::present_sink(
        &mut oled2.as_sink(&mut pb2, 128),
        &mut short_scratch,
        screen,
        8,
        &cmds,
        &mut dmg,
        &SliceSceneResources::EMPTY,
        &font,
    );
    assert!(matches!(
        err,
        Err(liuli_render::FrameError::Display(
            PresentError::BufferTooSmall
        ))
    ));

    assert!(Cst816Decoder::decode(&[0xFF; 6]).is_none());
    let mut out = [TouchPoint::new(0, Point::zero()); 4];
    assert!(Gt911Decoder::decode(0x8F, &[0x80u8; 64], &mut out).is_none());
    let mut gt_buf = [0u8; 16];
    gt_buf[0] = 0x01;
    gt_buf[1] = 10;
    gt_buf[3] = 20;
    gt_buf[8] = 0x01; // duplicate id=1
    gt_buf[9] = 99;
    assert_eq!(Gt911Decoder::decode(0x82, &gt_buf, &mut out), Some(1));
    assert_eq!(out[0].pos, Point::new(10, 20));
}

#[test]
fn round2_rotated_paged_mono_ssd1680_and_vector_invariants() {
    use liuli_core::geometry::{Rgb565, Size};
    use liuli_core::paint::GRADIENT_VERTICAL;
    use liuli_render::BandTarget;
    use liuli_render::display::RotatedDisplaySink;
    use liuli_render::vector::{
        draw_gradient_border, draw_gradient_rect, draw_smooth_rounded_rect,
    };

    // 1. Deg180 RotatedDisplaySink over PagedMonoSink preserves sibling rows at MAX_PIXELS = 512
    let mut ssd = Ssd1306::new(MockCmdBus::default(), 128, 64);
    let mut page_buf = [0u8; 128];
    let mut rot180 = RotatedDisplaySink::<_, 512>::new(
        ssd.as_sink(&mut page_buf, 128),
        Size::new(128, 64),
        Rotation::Deg180,
    );
    assert_eq!(rot180.y_align(), 8);
    rot180
        .flush_rect(Rect::new(0, 0, 128, 8), &[0xFFFF; 128 * 8])
        .unwrap();
    let ssd_inner = rot180.into_inner();
    assert_eq!(ssd_inner.y_align(), 8);

    // Deg90 over PagedMonoSink advertises x_align = 8 so DamageSet expands to full page cols
    let mut ssd90 = Ssd1306::new(MockCmdBus::default(), 128, 64);
    let mut pb90 = [0u8; 128];
    let rot90 = RotatedDisplaySink::<_, 1024>::new(
        ssd90.as_sink(&mut pb90, 128),
        Size::new(128, 64),
        Rotation::Deg90,
    );
    assert_eq!(rot90.x_align(), 8);

    // 2. Ssd1680 ignores empty/offscreen rects without writing 0x24
    let mut epd = Ssd1680::new(MockCmdBus::default(), 128, 250);
    epd.flush_bw_rect(Rect::new(0, 0, 0, 8), &[0xAA; 8], EpdRefreshMode::Partial)
        .unwrap();
    epd.flush_bw_rect(Rect::new(-16, 0, 8, 8), &[0xAA; 8], EpdRefreshMode::Partial)
        .unwrap();
    assert!(epd.bus().cmds.is_empty());

    // 3. Vector rasterizers do not overflow i32 on huge rects
    let mut words = [0u16; 32 * 16];
    let mut target = BandTarget::new::<()>(&mut words, Rect::new(0, 0, 32, 16)).unwrap();
    let black = Rgb565::new(0, 0, 0);
    let white = Rgb565::new(31, 63, 31);
    draw_gradient_rect(
        &mut target,
        Rect::new(0, 0, 32, 16),
        Rect::new(0, -10_000_000, 32, 20_000_000),
        Rect::new(0, 0, 32, 16),
        black,
        white,
        GRADIENT_VERTICAL,
        0,
    );
    draw_smooth_rounded_rect(
        &mut target,
        Rect::new(0, 0, 32, 16),
        Rect::new(10, 0, i32::MAX as u32, 16),
        Rect::new(0, 0, 32, 16),
        Some(white),
        None,
        [2; 4],
        0,
        false,
        15,
    );
    draw_gradient_border(
        &mut target,
        Rect::new(0, 0, 32, 16),
        Rect::new(10, 0, i32::MAX as u32, 16),
        Rect::new(0, 0, 32, 16),
        black,
        white,
        GRADIENT_VERTICAL,
        [2; 4],
        1,
        15,
    );
}

#[test]
fn drivers_support_extra_init_init_override_and_explicit_band_alignments() {
    static EXTRA_CMDS: [InitCommand; 2] = [
        InitCommand::new(0xE0, &[0x01, 0x02]),
        InitCommand::new(0xE1, &[0xAA]),
    ];
    static OVERRIDE_CMDS: [InitCommand; 2] = [
        InitCommand {
            cmd: 0x01,
            data: &[],
        },
        InitCommand {
            cmd: 0x29,
            data: &[0x11],
        },
    ];

    // MIPI-DCS: with_extra_init appends after standard init + rotation.
    let mut st_extra =
        St7789::new(MockCmdBus::default(), PanelConfig::new(240, 320)).with_extra_init(&EXTRA_CMDS);
    st_extra.init().unwrap();
    let cmds = &st_extra.bus().cmds;
    assert!(cmds.len() > 2);
    assert_eq!(cmds[cmds.len() - 2], (0xE0, vec![0x01, 0x02]));
    assert_eq!(cmds[cmds.len() - 1], (0xE1, vec![0xAA]));

    // MIPI-DCS: with_init_override replaces the built-in init sequence.
    let mut ili_override = Ili9341::new(MockCmdBus::default(), PanelConfig::new(240, 320))
        .with_init_override(&OVERRIDE_CMDS);
    ili_override.init().unwrap();
    assert_eq!(
        ili_override.bus().cmds,
        vec![(0x01, vec![]), (0x29, vec![0x11])]
    );

    // Override + extra_init across other MIPI-DCS drivers (ILI9488, GC9A01, RM67162).
    let mut ili9488 = Ili9488::new(MockCmdBus::default(), PanelConfig::new(320, 480))
        .with_init_override(&OVERRIDE_CMDS)
        .with_extra_init(&EXTRA_CMDS);
    ili9488.init().unwrap();
    assert_eq!(
        ili9488.bus().cmds,
        vec![
            (0x01, vec![]),
            (0x29, vec![0x11]),
            (0xE0, vec![0x01, 0x02]),
            (0xE1, vec![0xAA]),
        ]
    );

    let mut gc = Gc9a01::new(MockCmdBus::default(), PanelConfig::new(240, 240))
        .with_init_override(&OVERRIDE_CMDS);
    gc.init().unwrap();
    assert_eq!(gc.bus().cmds, vec![(0x01, vec![]), (0x29, vec![0x11])]);

    let mut rm = Rm67162::new(MockCmdBus::default(), PanelConfig::new(240, 536))
        .with_extra_init(&EXTRA_CMDS[..1]);
    rm.init().unwrap();
    assert_eq!(rm.bus().cmds.last().unwrap(), &(0xE0, vec![0x01, 0x02]));

    // Monochrome OLED / COG & EPD drivers: with_init_override and with_extra_init.
    let mut ssd = Ssd1306::new(MockCmdBus::default(), 128, 64)
        .with_init_override(&OVERRIDE_CMDS)
        .with_extra_init(&EXTRA_CMDS[..1]);
    ssd.init().unwrap();
    assert_eq!(
        ssd.bus().cmds,
        vec![(0x01, vec![]), (0x29, vec![0x11]), (0xE0, vec![0x01, 0x02])]
    );

    let mut sh = Sh1106::new(MockCmdBus::default(), 128, 64).with_extra_init(&EXTRA_CMDS[1..]);
    sh.init().unwrap();
    assert_eq!(sh.bus().cmds.last().unwrap(), &(0xE1, vec![0xAA]));

    let mut st7565 =
        St7565::new(MockCmdBus::default(), 128, 64).with_init_override(&OVERRIDE_CMDS[..1]);
    st7565.init().unwrap();
    assert_eq!(st7565.bus().cmds, vec![(0x01, vec![])]);

    let mut ssd1680 = Ssd1680::new(MockCmdBus::default(), 128, 250)
        .with_init_override(&OVERRIDE_CMDS)
        .with_extra_init(&EXTRA_CMDS);
    ssd1680.init().unwrap();
    assert_eq!(
        ssd1680.bus().cmds,
        vec![
            (0x01, vec![]),
            (0x29, vec![0x11]),
            (0xE0, vec![0x01, 0x02]),
            (0xE1, vec![0xAA]),
        ]
    );

    // Explicit DMA band alignments.
    assert_eq!(core::mem::align_of::<AlignedBand4<16>>(), 4);
    assert_eq!(core::mem::align_of::<AlignedBand8<16>>(), 8);
    assert_eq!(core::mem::align_of::<AlignedBand16<16>>(), 16);
    assert_eq!(core::mem::align_of::<AlignedBand<16>>(), 32);
    assert_eq!(core::mem::align_of::<AlignedBand64<16>>(), 64);
}
