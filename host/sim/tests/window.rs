use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::{Point as EgPoint, Size as EgSize};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use liuli::prelude::*;
use liuli::render::DisplaySink;
use liuli::scene::Scene;
use liuli::text::misc_fixed::MEDIUM_6X10;
use liuli_sim::screen::MemoryScreen;
use liuli_sim::session::AppSession;
use liuli_sim::window::{
    ClientHit, DisplayFilter, HudStatus, ViewportLayout, WindowCompositor, WindowConfig,
    WindowFramebuffer,
};

struct TinyTestApp;

impl App for TinyTestApp {
    type Model = bool;
    type ViewState = ();
    type Msg = ();

    fn update(active: &mut bool, _: (), _: InstantMs) -> Change {
        *active = !*active;
        Change::View
    }

    fn view(active: &bool) -> impl Scene {
        let on = *active;
        let bg = Rgb565::BLACK;
        let fg = Rgb565::WHITE;
        scene(
            Key(1),
            Props::new()
                .size(Length::Px(128), Length::Px(64))
                .padding(EdgeInsets::all(8))
                .bg(bg),
            liuli::component::leaf(Key(2), NodeKind::Button, move || {
                NodeProps::new()
                    .size(Length::Px(96), Length::Px(24))
                    .focusable(true)
                    .fg(if on { bg } else { fg })
                    .bg(if on { fg } else { bg })
                    .border(fg, 1)
                    .text(TextRef::Static(if on { "STATE: ON" } else { "STATE: OFF" }))
            }),
        )
    }

    fn on_action(_: &bool, ev: UiAction) -> Option<()> {
        (ev.key == Key(2) && ev.kind == ActionKind::Activate).then_some(())
    }
}

#[test]
fn window_framebuffer_display_sink_matches_memory_screen() {
    let mut storage_a = Box::new(Storage::new());
    let mut storage_b = Box::new(Storage::new());
    let rect = Rect::new(0, 0, 128, 64);

    let mut engine_fb =
        Engine::<TinyTestApp>::new_in_place(&mut storage_a, false, MEDIUM_6X10, rect, InstantMs(0))
            .unwrap();
    let mut engine_ref =
        Engine::<TinyTestApp>::new_in_place(&mut storage_b, false, MEDIUM_6X10, rect, InstantMs(0))
            .unwrap();
    engine_fb.set_focus_ring_visible(true);
    engine_ref.set_focus_ring_visible(true);

    let mut fb = WindowFramebuffer::new(128, 64);
    let mut ref_screen = MemoryScreen::new(128, 64);
    let mut scratch = [0u16; 128 * DEFAULT_BAND_HEIGHT];

    assert_eq!(
        engine_fb.present(&mut fb, &mut scratch).unwrap(),
        PresentStatus::Presented
    );
    assert_eq!(
        engine_ref
            .present_sync(&mut ref_screen, &mut scratch)
            .unwrap(),
        PresentStatus::Presented
    );
    assert_eq!(fb.frames(), 1);
    let initial_bands = fb.take_dirty_bands();
    assert!(!initial_bands.is_empty());
    assert!(fb.take_dirty_bands().is_empty());
    assert_eq!(fb.screen().words(), ref_screen.words());

    engine_fb
        .try_dispatch(RawInput::Activate, InstantMs(16), false)
        .unwrap();
    engine_ref
        .try_dispatch(RawInput::Activate, InstantMs(16), false)
        .unwrap();

    assert_eq!(
        engine_fb.present(&mut fb, &mut scratch).unwrap(),
        PresentStatus::Presented
    );
    assert_eq!(
        engine_ref
            .present_sync(&mut ref_screen, &mut scratch)
            .unwrap(),
        PresentStatus::Presented
    );
    assert_eq!(fb.frames(), 2);
    let dirty_bands = fb.take_dirty_bands();
    assert!(!dirty_bands.is_empty());
    assert_eq!(fb.screen().diff_first_mismatch(&ref_screen), None);

    // Direct DrawTarget exercise (`fill_solid` + `draw_iter`).
    fb.fill_solid(
        &Rectangle::new(EgPoint::new(4, 4), EgSize::new(8, 8)),
        Rgb565::WHITE,
    )
    .unwrap();
    fb.draw_iter([Pixel(EgPoint::new(5, 5), Rgb565::BLACK)])
        .unwrap();
    fb.flush_rect(Rect::new(0, 0, 0, 0), &[]).unwrap();
    fb.finish_frame().unwrap();
    assert_eq!(fb.frames(), 3);
    assert_eq!(fb.screen().pixel(4, 4), 0xFFFF);
    assert_eq!(fb.screen().pixel(5, 5), 0x0000);
}

#[test]
fn viewport_layout_scaling_and_hit_testing() {
    // 128x64 fills 6x in 768x412 (768x384 panel + 28px HUD).
    let layout = ViewportLayout::compute(768, 412, 128, 64, true);
    assert_eq!(layout.scale, 6);
    assert_eq!(layout.dest, Rect::new(0, 0, 768, 384));
    assert_eq!(layout.hud, Some(Rect::new(0, 384, 768, 28)));

    for (btn, rect, _) in layout.hud_buttons() {
        assert_eq!(layout.hit_test(rect.x + 2, rect.y + 2), ClientHit::Hud(btn));
    }
    assert_eq!(
        layout.hit_test(layout.dest.x + 12, layout.dest.y + 18),
        ClientHit::Panel(Point::new(2, 3))
    );
    assert_eq!(
        layout.hit_test(
            layout.dest.x + layout.dest.w as i32 - 1,
            layout.dest.y + layout.dest.h as i32 - 1
        ),
        ClientHit::Panel(Point::new(127, 63))
    );
    assert_eq!(layout.hit_test(700, 390), ClientHit::None);

    // Portrait 240x536 centers cleanly in 800x564 with 28px HUD below.
    let portrait = ViewportLayout::compute(800, 564, 240, 536, true);
    assert_eq!(portrait.scale, 1);
    assert_eq!(portrait.dest, Rect::new(280, 0, 240, 536));
    assert_eq!(portrait.hit_test(100, 100), ClientHit::None);
    assert_eq!(
        portrait.hit_test(320, 200),
        ClientHit::Panel(Point::new(40, 200))
    );

    // Compact shrunk window falls back to aspect-preserving fit (scale = 0).
    let shrunk = ViewportLayout::compute(100, 80, 240, 536, false);
    assert_eq!(shrunk.scale, 0);
    assert!(shrunk.dest.w > 0 && shrunk.dest.w <= 100);
    assert!(shrunk.dest.h > 0 && shrunk.dest.h <= 80);

    let cfg = WindowConfig::new("Demo").with_filter(DisplayFilter::OledWhite);
    let (init_w, init_h) = cfg.initial_client_size(128, 64);
    assert!(init_w >= 440 && init_h > 64);
}

#[test]
fn display_filters_and_compositor_overlays() {
    assert_eq!(DisplayFilter::ALL.len(), 6);
    assert_eq!(DisplayFilter::from_name("rgb"), Ok(DisplayFilter::Rgb565));
    assert_eq!(
        DisplayFilter::from_name("oled"),
        Ok(DisplayFilter::OledWhite)
    );
    assert_eq!(
        DisplayFilter::from_name("oled-cyan"),
        Ok(DisplayFilter::OledCyan)
    );
    assert_eq!(
        DisplayFilter::from_name("amber"),
        Ok(DisplayFilter::OledAmber)
    );
    assert_eq!(
        DisplayFilter::from_name("lcd"),
        Ok(DisplayFilter::LcdReflective)
    );
    assert_eq!(
        DisplayFilter::from_name("eink"),
        Ok(DisplayFilter::EInkPaper)
    );
    assert!(DisplayFilter::from_name("unknown").is_err());

    let mut cycled = DisplayFilter::Rgb565;
    for _ in 0..DisplayFilter::ALL.len() {
        cycled = cycled.next();
    }
    assert_eq!(cycled, DisplayFilter::Rgb565);

    assert_eq!(DisplayFilter::Rgb565.map_word(0xF800), 0x00FF_0000);
    assert_eq!(DisplayFilter::Rgb565.map_word(0x07E0), 0x0000_FF00);
    assert_eq!(DisplayFilter::Rgb565.map_word(0x001F), 0x0000_00FF);

    for filter in [
        DisplayFilter::OledWhite,
        DisplayFilter::OledCyan,
        DisplayFilter::OledAmber,
        DisplayFilter::LcdReflective,
        DisplayFilter::EInkPaper,
    ] {
        let on = filter.map_word(0xFFFF);
        let off = filter.map_word(0x0000);
        assert_ne!(on, off);
        assert_eq!(filter.map_with_threshold(0x8410, 200), off);
        assert_eq!(filter.map_word(0x0841), off);
        assert_eq!(filter.map_word(0x8410), on);
    }

    // Compose a 4x4 panel at 6x scale with OLED grid, overlays, and HUD.
    let mut comp = WindowCompositor::new();
    let layout = ViewportLayout::compute(440, 200, 4, 4, true);
    assert!(layout.scale >= 4);
    let words = [0xFFFFu16; 16];
    let damage = [Rect::new(1, 1, 2, 2)];
    let status = HudStatus {
        filter: DisplayFilter::OledWhite,
        frame_id: 7,
        now_ms: 120,
        paused: false,
        rate: 4,
        button_hold_ms: Some(350),
        button_down: true,
        focus_rect: Some(Rect::new(0, 0, 4, 4)),
        hover_rect: Some(Rect::new(2, 2, 2, 2)),
        damage: &damage,
    };

    let px = comp.compose(&layout, &words, &status);
    let cw = layout.client_w as usize;
    let px_len = px.len();
    assert_eq!(px_len, cw * layout.client_h as usize);

    // Interior texel of pixel (0, 2) vs right subpixel grid gap should differ.
    let s = layout.scale as usize;
    let sample_y = layout.dest.y as usize + 2 * s + 1;
    let sample_x = layout.dest.x as usize + 1;
    let grid_x = layout.dest.x as usize + s - 1;
    assert_ne!(
        px[sample_y * cw + sample_x],
        px[sample_y * cw + grid_x],
        "expected emissive OLED grid gap at subpixel edge"
    );

    // Focus inspector outline wraps dest (0, 0, 4, 4).
    assert_eq!(
        px[layout.dest.y as usize * cw + layout.dest.x as usize],
        0x0028_E0FF
    );
    assert_eq!(comp.pixels().len(), px_len);
}

#[test]
fn button_emulator_debounce_and_hold_thresholds() {
    let mut button = SingleButton::new();
    assert!(!button.is_pressed());
    assert_eq!(button.next_deadline(), NextWakeup::OnEvent);

    // Glitch shorter than 30ms debounce is ignored.
    assert_eq!(button.sample_transition(true, InstantMs(0)), (None, None));
    assert_eq!(button.next_deadline(), NextWakeup::At(InstantMs(30)));
    assert_eq!(button.sample_transition(false, InstantMs(15)), (None, None));
    assert_eq!(button.sample_transition(false, InstantMs(60)), (None, None));
    assert!(!button.is_pressed());

    // Short press (<600ms) -> Nav(Next) on release.
    assert_eq!(button.sample_transition(true, InstantMs(100)), (None, None));
    assert_eq!(
        button.sample_transition(true, InstantMs(130)),
        (Some(true), None)
    );
    assert!(button.is_pressed());
    assert_eq!(button.hold_duration_ms(InstantMs(300)), Some(170));
    assert_eq!(
        button.sample_transition(false, InstantMs(400)),
        (None, None)
    );
    assert_eq!(
        button.sample_transition(false, InstantMs(430)),
        (Some(false), Some(RawInput::Nav(NavDir::Next)))
    );
    assert!(!button.is_pressed());
    assert_eq!(button.hold_duration_ms(InstantMs(500)), None);

    // Mid hold (600..2000ms) -> Activate on release.
    assert_eq!(
        button.sample_transition(true, InstantMs(1000)),
        (None, None)
    );
    assert_eq!(
        button.sample_transition(true, InstantMs(1030)),
        (Some(true), None)
    );
    assert_eq!(
        button.sample_transition(false, InstantMs(1700)),
        (None, None)
    );
    assert_eq!(
        button.sample_transition(false, InstantMs(1730)),
        (Some(false), Some(RawInput::Activate))
    );

    // Long hold (>=2000ms) -> Back on release.
    assert_eq!(
        button.sample_transition(true, InstantMs(3000)),
        (None, None)
    );
    assert_eq!(
        button.sample_transition(true, InstantMs(3030)),
        (Some(true), None)
    );
    assert_eq!(
        button.sample_transition(false, InstantMs(5030)),
        (None, None)
    );
    assert_eq!(
        button.sample_transition(false, InstantMs(5060)),
        (Some(false), Some(RawInput::Back))
    );
}

#[test]
fn hidpi_viewport_layout_and_band_overlays() {
    let layout = ViewportLayout::compute_with_dpi(1536, 824, 128, 64, true, 2);
    assert_eq!(layout.hud_scale, 2);
    assert_eq!(layout.scale, 12);
    assert_eq!(layout.dest, Rect::new(0, 0, 1536, 768));
    assert_eq!(layout.hud, Some(Rect::new(0, 768, 1536, 56)));

    for (btn, rect, _) in layout.hud_buttons() {
        assert_eq!(layout.hit_test(rect.x + 4, rect.y + 4), ClientHit::Hud(btn));
    }

    let mut comp = WindowCompositor::new();
    let compact = ViewportLayout::compute_with_dpi(880, 400, 8, 8, true, 2);
    let words = [0x0000u16; 64];
    let bands = [Rect::new(0, 0, 8, 4)];
    let damage = [Rect::new(2, 2, 4, 4)];
    let status = HudStatus {
        filter: DisplayFilter::Rgb565,
        frame_id: 1,
        now_ms: 16,
        paused: false,
        rate: 1,
        button_hold_ms: None,
        button_down: false,
        focus_rect: None,
        hover_rect: None,
        damage: &damage,
    };
    let px = comp.compose_with_bands(&compact, &words, &status, &bands);
    let cw = compact.client_w as usize;
    assert_eq!(
        px[compact.dest.y as usize * cw + compact.dest.x as usize],
        0x0000_DCFF
    );
    let dmg_x = compact.dest.x + ((2 * compact.dest.w as i32) / 8);
    let dmg_y = compact.dest.y + ((2 * compact.dest.h as i32) / 8);
    assert_eq!(px[dmg_y as usize * cw + dmg_x as usize], 0x00FF_38B8);
}

#[test]
fn trace_roundtrip_replays_nav_directions_and_activate() {
    let mut storage = Box::new(Storage::new());
    let mut session = AppSession::<TinyTestApp>::new(
        &mut storage,
        false,
        FontSet::single(MEDIUM_6X10),
        Size::new(128, 64),
        InstantMs(0),
        true,
    )
    .unwrap();
    assert!(!*session.engine().model());
    let trace = "\
liuli-trace 1
16 kind=nav_down
32 kind=nav_up
48 kind=nav_left
64 kind=nav_right
80 kind=activate
96 tick
";
    liuli_sim::preview::replay_trace(&mut session, trace).unwrap();
    assert!(*session.engine().model());
}

#[test]
fn trace_roundtrip_replays_metadata_wheel_and_resize() {
    use liuli_sim::trace::Trace;

    let mut storage = Box::new(Storage::new());
    let mut session = AppSession::<TinyTestApp>::new(
        &mut storage,
        false,
        FontSet::single(MEDIUM_6X10),
        Size::new(128, 64),
        InstantMs(0),
        true,
    )
    .unwrap();
    let mut trace = Trace::with_metadata(Size::new(128, 64), InputProfile::TOUCH_ENCODER);
    trace.record_raw(
        InstantMs(16),
        RawInput::PointerWheel {
            pos: Point::new(20, 20),
            delta: Point::new(0, 1),
        },
    );
    trace.record_resize(InstantMs(32), 160, 96);
    trace.record_raw(InstantMs(48), RawInput::Activate);

    let text = trace.as_str();
    assert!(
        text.contains("# meta size=128x64 profile=touch_encoder\n"),
        "{text}"
    );
    assert!(
        text.contains("16 kind=wheel&x=20&y=20&dx=0&dy=1\n"),
        "{text}"
    );
    assert!(text.contains("32 kind=resize&x=160&y=96\n"), "{text}");

    liuli_sim::preview::replay_trace(&mut session, text).unwrap();
    assert!(*session.engine().model());
    assert_eq!(session.screen().width(), 160);
    assert_eq!(session.screen().height(), 96);
    assert_eq!(
        session.engine().input_profile(),
        InputProfile::TOUCH_ENCODER
    );
}
