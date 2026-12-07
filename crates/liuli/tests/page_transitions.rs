#![cfg(feature = "page-transitions")]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use liuli::prelude::*;
use liuli_render::DisplaySink;

const BODY_LF4: &[u8] = include_bytes!("assets/body16.lf4");

struct CaptureFb {
    w: usize,
    pixels: Vec<u16>,
}

impl CaptureFb {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            pixels: vec![0u16; w * h],
        }
    }

    fn px(&self, x: usize, y: usize) -> u16 {
        self.pixels[y * self.w + x]
    }
}

impl DisplaySink for CaptureFb {
    type Error = ();

    fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), Self::Error> {
        let rw = rect.w as usize;
        for row in 0..rect.h as usize {
            let dst = (rect.y as usize + row) * self.w + rect.x as usize;
            let src = row * rw;
            self.pixels[dst..dst + rw].copy_from_slice(&pixels[src..src + rw]);
        }
        Ok(())
    }
}

const HEADER_COLOR: Rgb565 = Rgb565::new(0, 48, 0);
const FOOTER_COLOR: Rgb565 = Rgb565::new(0, 32, 0);
const HOME_BG: Rgb565 = Rgb565::new(28, 4, 4);
const DETAIL_BG: Rgb565 = Rgb565::new(4, 8, 28);
const THIRD_BG: Rgb565 = Rgb565::new(24, 48, 4);
const MARK_A: Rgb565 = Rgb565::new(31, 63, 0);
const MARK_B: Rgb565 = Rgb565::new(0, 63, 31);
const MARK_C: Rgb565 = Rgb565::new(31, 63, 31);

#[derive(Clone)]
struct DualModel {
    page: u8,
    transition: Option<ActiveTransition>,
    home_color: Rgb565,
    home_extra_row: bool,
    detail_color: Rgb565,
    home_tick: u32,
    detail_tick: u32,
    dragging: bool,
    drag_start_x: i32,
    builds: Arc<AtomicUsize>,
}

impl Default for DualModel {
    fn default() -> Self {
        Self {
            page: 0,
            transition: None,
            home_color: MARK_A,
            home_extra_row: false,
            detail_color: MARK_B,
            home_tick: 0,
            detail_tick: 0,
            dragging: false,
            drag_start_x: 0,
            builds: Arc::new(AtomicUsize::new(0)),
        }
    }
}

#[derive(Debug)]
enum DualMsg {
    SetTransition(Option<ActiveTransition>),
    SetPage(u8),
    UpdateBothLive {
        home_color: Rgb565,
        home_extra_row: bool,
        detail_color: Rgb565,
    },
    Pointer(PointerEvent),
}

struct DualApp;

impl DualApp {
    fn root_props(page: u8) -> Props<Root> {
        let stage_bg = match page {
            0 => HOME_BG,
            1 => DETAIL_BG,
            _ => THIRD_BG,
        };
        Props::<Root>::new().bg(stage_bg)
    }

    fn build_page_children(
        model: &DualModel,
        page: u8,
        ui: &mut Children<'_, '_>,
    ) -> Result<(), BuildError> {
        model.builds.fetch_add(1, Ordering::Relaxed);
        let stage_bg = match page {
            0 => HOME_BG,
            1 => DETAIL_BG,
            _ => THIRD_BG,
        };
        let col = Props::<Column>::new()
            .width(Length::Fill(1))
            .height(Length::Fill(1));
        ui.column(Key(99), col, |ui| {
            // Stationary top header (16px)
            let mut hdr = NodeProps::default();
            hdr.width = Length::Fill(1);
            hdr.height = Length::Px(16);
            hdr.bg = Some(HEADER_COLOR);
            ui.leaf(Key(2), NodeKind::Label, hdr)?;

            // Transition stage (64px)
            let mut stg = NodeProps::default();
            stg.width = Length::Fill(1);
            stg.height = Length::Px(64);
            stg.bg = Some(stage_bg);
            stg.clip_children = true;
            ui.page_stage(Key(3), stg, |ui| {
                match page {
                    0 => {
                        // Home page content
                        let mut box_p = NodeProps::default();
                        box_p.width = Length::Fill(1);
                        box_p.height = Length::Px(24);
                        box_p.bg = Some(model.home_color);
                        box_p.text = ui.text_fmt(format_args!("H{}", model.home_tick))?;
                        box_p.fg = Rgb565::new(0, 0, 0);
                        ui.leaf(Key(10), NodeKind::Label, box_p)?;

                        // Structural insertion test on underlay!
                        if model.home_extra_row {
                            let mut extra = NodeProps::default();
                            extra.width = Length::Fill(1);
                            extra.height = Length::Px(24);
                            extra.bg = Some(MARK_C);
                            ui.leaf(Key(11), NodeKind::Label, extra)?;
                        }
                    }
                    1 => {
                        // Detail page with SwipeBack custom capture container
                        let mut swipe = NodeProps::default();
                        swipe.width = Length::Fill(1);
                        swipe.height = Length::Fill(1);
                        swipe.bg = Some(DETAIL_BG);
                        swipe.pointer_capture = PointerCaptureMode::Free;
                        ui.stack(Key(20), swipe, |ui| {
                            let mut box_p = NodeProps::default();
                            box_p.width = Length::Fill(1);
                            box_p.height = Length::Px(24);
                            box_p.bg = Some(model.detail_color);
                            box_p.text = ui.text_fmt(format_args!("D{}", model.detail_tick))?;
                            box_p.fg = Rgb565::new(0, 0, 0);
                            ui.leaf(Key(21), NodeKind::Label, box_p)?;
                            Ok(())
                        })?;
                    }
                    _ => {
                        let mut box_p = NodeProps::default();
                        box_p.width = Length::Fill(1);
                        box_p.height = Length::Px(32);
                        box_p.bg = Some(MARK_C);
                        ui.leaf(Key(30), NodeKind::Label, box_p)?;
                    }
                }
                Ok(())
            })?;

            // Stationary bottom footer (16px)
            let mut ftr = NodeProps::default();
            ftr.width = Length::Fill(1);
            ftr.height = Length::Px(16);
            ftr.bg = Some(FOOTER_COLOR);
            ui.leaf(Key(4), NodeKind::Label, ftr)?;
            Ok(())
        })
    }
}

impl App for DualApp {
    type Model = DualModel;
    type Msg = DualMsg;
    type ViewState = ();

    fn page_id(model: &Self::Model) -> u8 {
        model.page
    }

    fn transition(model: &Self::Model) -> Option<ActiveTransition> {
        model.transition
    }

    fn build_page(
        model: &Self::Model,
        page: PageToken,
        out: &mut ViewBuilder<'_>,
    ) -> Option<Result<(), BuildError>> {
        let p = page.as_page_id();
        Some(out.root(Key(1), Self::root_props(p), |ui| {
            Self::build_page_children(model, p, ui)
        }))
    }

    fn view(model: &Self::Model) -> impl Scene<Self::ViewState> {
        layout(Key(1), Self::root_props(model.page), |ui| {
            Self::build_page_children(model, model.page, ui)
        })
    }

    fn on_action(_model: &Self::Model, _action: UiAction) -> Option<Self::Msg> {
        None
    }

    fn on_pointer(_model: &Self::Model, key: Key, event: PointerEvent) -> Option<Self::Msg> {
        if key == Key(20) {
            Some(DualMsg::Pointer(event))
        } else {
            None
        }
    }

    fn update(model: &mut Self::Model, msg: Self::Msg, _now: InstantMs) -> Change {
        match msg {
            DualMsg::SetTransition(tr) => {
                model.transition = tr;
                // Progress-only updates return Change::Unchanged so Engine hits the zero-rebuild path!
                Change::Unchanged
            }
            DualMsg::SetPage(p) => {
                model.page = p;
                Change::View
            }
            DualMsg::UpdateBothLive {
                home_color,
                home_extra_row,
                detail_color,
            } => {
                model.home_color = home_color;
                model.home_extra_row = home_extra_row;
                model.detail_color = detail_color;
                model.home_tick += 1;
                model.detail_tick += 1;
                Change::View
            }
            DualMsg::Pointer(ev) => match ev.phase {
                PointerPhase::Down => {
                    if ev.local.x <= 24 {
                        model.dragging = true;
                        model.drag_start_x = ev.local.x;
                    }
                    Change::Unchanged
                }
                PointerPhase::Move if model.dragging => {
                    let dx = ev.delta.x.clamp(0, 120);
                    // progress 1000 = overlay full, 0 = underlay full
                    let prog = 1000u16.saturating_sub(((dx as u32 * 1000) / 120) as u16);
                    model.transition = Some(ActiveTransition::new(
                        PageToken::from_page_id(0),
                        PageToken::from_page_id(1),
                        DualTransitionStyle::PushLeft,
                        prog,
                    ));
                    Change::Unchanged
                }
                PointerPhase::Up | PointerPhase::Cancel if model.dragging => {
                    model.dragging = false;
                    let completed = model.transition.is_some_and(|t| t.progress_permille <= 500);
                    model.transition = None;
                    if completed {
                        model.page = 0;
                        Change::View
                    } else {
                        Change::Unchanged
                    }
                }
                _ => Change::Unchanged,
            },
        }
    }
}

#[test]
fn dual_push_preserves_stationary_chrome_and_zero_rebuilds_on_progress_ticks() {
    let font = Lf4Font::from_bytes(BODY_LF4).unwrap();
    let screen = Rect::new(0, 0, 120, 96);
    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<DualApp>::new_in_place(
        &mut storage,
        DualModel::default(),
        font,
        screen,
        InstantMs(0),
    )
    .unwrap();
    let mut fb = CaptureFb::new(120, 96);
    let mut scratch = vec![0u16; 120 * 16];
    engine.present(&mut fb, &mut scratch).unwrap();

    // Verify stationary header/footer and initial Home stage
    assert_eq!(fb.px(10, 4), rgb565_to_u16(HEADER_COLOR));
    assert_eq!(fb.px(10, 90), rgb565_to_u16(FOOTER_COLOR));
    assert_eq!(fb.px(10, 50), rgb565_to_u16(HOME_BG));

    // Enter PushLeft transition Home(0) -> Detail(1) at 50%.
    engine.send(DualMsg::SetPage(1), InstantMs(10)).unwrap();
    // Reset build counter after setting up, then start transition cleanly from page 0 -> 1.
    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<DualApp>::new_in_place(
        &mut storage,
        DualModel::default(),
        font,
        screen,
        InstantMs(0),
    )
    .unwrap();
    engine.present(&mut fb, &mut scratch).unwrap();

    let builds = engine.model().builds.clone();
    let builds_before = builds.load(Ordering::Relaxed);
    engine
        .send(
            DualMsg::SetTransition(Some(ActiveTransition::new(
                PageToken::from_page_id(0),
                PageToken::from_page_id(1),
                DualTransitionStyle::PushLeft,
                500,
            ))),
            InstantMs(16),
        )
        .unwrap();
    assert!(engine.is_transitioning());
    // Entering transition should only build the missing overlay page once (Home was frozen zero-copy)!
    let builds_after_enter = builds.load(Ordering::Relaxed);
    assert_eq!(builds_after_enter - builds_before, 1);

    engine.present(&mut fb, &mut scratch).unwrap();
    // Stationary header & footer untouched
    assert_eq!(fb.px(60, 4), rgb565_to_u16(HEADER_COLOR));
    assert_eq!(fb.px(60, 90), rgb565_to_u16(FOOTER_COLOR));
    // Left half of stage [0..60) shows Home (red bg, yellow marker row y=16..40)
    assert_eq!(fb.px(10, 55), rgb565_to_u16(HOME_BG));
    assert_eq!(fb.px(50, 28), rgb565_to_u16(MARK_A));
    // Right half of stage [60..120) shows Detail (blue bg, cyan marker row y=16..40)
    assert_eq!(fb.px(100, 55), rgb565_to_u16(DETAIL_BG));
    assert_eq!(fb.px(100, 28), rgb565_to_u16(MARK_B));

    // Advance progress 10 times with Change::Unchanged -> ZERO additional build_page calls!
    for step in 1..=10 {
        engine
            .send(
                DualMsg::SetTransition(Some(ActiveTransition::new(
                    PageToken::from_page_id(0),
                    PageToken::from_page_id(1),
                    DualTransitionStyle::PushLeft,
                    500 + step * 40,
                ))),
                InstantMs(16 + step as u64 * 16),
            )
            .unwrap();
        engine.present(&mut fb, &mut scratch).unwrap();
    }
    assert_eq!(builds.load(Ordering::Relaxed), builds_after_enter);

    // Finish transition on Detail(1)
    engine.send(DualMsg::SetPage(1), InstantMs(200)).unwrap();
    engine
        .send(DualMsg::SetTransition(None), InstantMs(216))
        .unwrap();
    assert!(!engine.is_transitioning());
    engine.present(&mut fb, &mut scratch).unwrap();
    assert_eq!(fb.px(10, 55), rgb565_to_u16(DETAIL_BG));
    assert_eq!(fb.px(100, 55), rgb565_to_u16(DETAIL_BG));
}

#[test]
fn interactive_swipe_back_keeps_capture_and_updates_both_pages_live_mid_drag() {
    let font = Lf4Font::from_bytes(BODY_LF4).unwrap();
    let screen = Rect::new(0, 0, 120, 96);
    let mut storage = Box::new(Storage::new());
    let mut model = DualModel::default();
    model.page = 1; // Start on Detail page
    let mut engine =
        Engine::<DualApp>::new_in_place(&mut storage, model, font, screen, InstantMs(0)).unwrap();
    let mut fb = CaptureFb::new(120, 96);
    let mut scratch = vec![0u16; 120 * 16];
    engine.present(&mut fb, &mut scratch).unwrap();

    // 1. Touch down near left edge inside stage (x=10, y=50) and drag right 60px (50% reveal).
    engine
        .handle_input(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(10, 50),
            },
            InstantMs(10),
        )
        .unwrap();
    engine
        .handle_input(
            RawInput::PointerMove {
                id: PointerId(1),
                pos: Point::new(70, 50),
            },
            InstantMs(26),
        )
        .unwrap();
    assert!(engine.is_transitioning());
    engine.present(&mut fb, &mut scratch).unwrap();

    // At 50% drag: left half [0..60) is Home (MARK_A at y=28, HOME_BG at y=50), right half [60..120) is Detail (MARK_B at y=28).
    assert_eq!(fb.px(50, 28), rgb565_to_u16(MARK_A));
    assert_eq!(fb.px(50, 50), rgb565_to_u16(HOME_BG));
    assert_eq!(fb.px(100, 28), rgb565_to_u16(MARK_B));

    // 2. While finger is STILL HELD DOWN, mutate BOTH pages (including structural node insertion on underlay!).
    let new_home_col = Rgb565::new(31, 0, 31); // magenta
    let new_detail_col = Rgb565::new(0, 63, 0); // green
    engine
        .send(
            DualMsg::UpdateBothLive {
                home_color: new_home_col,
                home_extra_row: true, // inserts Key(11) white row at y=40..64 on Home underlay!
                detail_color: new_detail_col,
            },
            InstantMs(42),
        )
        .unwrap();
    engine.present(&mut fb, &mut scratch).unwrap();

    // BOTH halves reflect the live update immediately!
    assert_eq!(fb.px(50, 28), rgb565_to_u16(new_home_col));
    assert_eq!(fb.px(50, 50), rgb565_to_u16(MARK_C)); // newly inserted structural row on underlay!
    assert_eq!(fb.px(100, 28), rgb565_to_u16(new_detail_col));

    // 3. Continue dragging with the SAME finger -> pointer capture was NEVER broken!
    engine
        .handle_input(
            RawInput::PointerMove {
                id: PointerId(1),
                pos: Point::new(100, 50), // dx=90 -> 75% revealed (progress=250)
            },
            InstantMs(58),
        )
        .unwrap();
    assert_eq!(
        engine.model().transition.map(|t| t.progress_permille),
        Some(250)
    );
    engine.present(&mut fb, &mut scratch).unwrap();
    // x=75 is now on Home underlay (showing the newly inserted white row!)
    assert_eq!(fb.px(75, 50), rgb565_to_u16(MARK_C));
    // x=110 is still on Detail overlay (showing the updated green row!)
    assert_eq!(fb.px(110, 28), rgb565_to_u16(new_detail_col));

    // 4. Lift finger -> commits back to Home(0), transition ends cleanly.
    engine
        .handle_input(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(100, 50),
            },
            InstantMs(74),
        )
        .unwrap();
    assert!(!engine.is_transitioning());
    assert_eq!(engine.model().page, 0);
    engine.present(&mut fb, &mut scratch).unwrap();
    assert_eq!(fb.px(100, 50), rgb565_to_u16(MARK_C));
}

#[test]
fn live_underlay_false_freezes_underlay_and_interruption_retargets_cleanly() {
    let font = Lf4Font::from_bytes(BODY_LF4).unwrap();
    let screen = Rect::new(0, 0, 120, 96);
    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<DualApp>::new_in_place(
        &mut storage,
        DualModel::default(),
        font,
        screen,
        InstantMs(0),
    )
    .unwrap();
    let mut fb = CaptureFb::new(120, 96);
    let mut scratch = vec![0u16; 120 * 16];
    engine.present(&mut fb, &mut scratch).unwrap();

    // Start CoverLeft with live_underlay = false
    engine
        .send(
            DualMsg::SetTransition(Some(
                ActiveTransition::new(
                    PageToken::from_page_id(0),
                    PageToken::from_page_id(1),
                    DualTransitionStyle::PushLeft,
                    500,
                )
                .live_underlay(false),
            )),
            InstantMs(16),
        )
        .unwrap();
    engine.present(&mut fb, &mut scratch).unwrap();
    assert_eq!(fb.px(50, 28), rgb565_to_u16(MARK_A));

    // Mutate both pages: overlay updates, underlay stays frozen because live_underlay == false!
    let new_home_col = Rgb565::new(31, 0, 31);
    let new_detail_col = Rgb565::new(0, 63, 0);
    engine
        .send(
            DualMsg::UpdateBothLive {
                home_color: new_home_col,
                home_extra_row: true,
                detail_color: new_detail_col,
            },
            InstantMs(32),
        )
        .unwrap();
    engine.present(&mut fb, &mut scratch).unwrap();
    assert_eq!(fb.px(50, 28), rgb565_to_u16(MARK_A)); // frozen!
    assert_eq!(fb.px(100, 28), rgb565_to_u16(new_detail_col)); // live!

    // Mid-flight interruption: jump directly from (0 -> 1) to (1 -> 2)
    engine
        .send(
            DualMsg::SetTransition(Some(ActiveTransition::new(
                PageToken::from_page_id(1),
                PageToken::from_page_id(2),
                DualTransitionStyle::PushLeft,
                500,
            ))),
            InstantMs(48),
        )
        .unwrap();
    engine.present(&mut fb, &mut scratch).unwrap();
    // Left half is now Detail (blue bg), right half is Page 2 (THIRD_BG)
    assert_eq!(fb.px(10, 55), rgb565_to_u16(DETAIL_BG));
    assert_eq!(fb.px(100, 55), rgb565_to_u16(THIRD_BG));
}

#[test]
fn dma_dual_transition_matches_sync_present_bit_for_bit() {
    struct MockDma<'a> {
        w: usize,
        fb: Vec<u16>,
        in_flight: Option<InFlightBand<'a>>,
    }
    impl<'a> DmaSink<'a> for MockDma<'a> {
        type Error = ();
        fn try_start(&mut self, band: ReadyBand<'a>) -> StartOutcome<'a, Self::Error> {
            let r = band.meta().rect;
            let px = band.pixels();
            for row in 0..r.h as usize {
                let dst = (r.y as usize + row) * self.w + r.x as usize;
                let src = row * r.w as usize;
                self.fb[dst..dst + r.w as usize].copy_from_slice(&px[src..src + r.w as usize]);
            }
            self.in_flight = Some(band.into_in_flight());
            StartOutcome::Started
        }
        fn poll_complete(&mut self) -> PollOutcome<'a, Self::Error> {
            if let Some(band) = self.in_flight.take() {
                let meta = band.meta();
                PollOutcome::Completed {
                    slot: meta.slot,
                    frame: meta.frame,
                    seq: meta.seq,
                    band: band.confirm_stopped(),
                }
            } else {
                PollOutcome::Pending
            }
        }
    }

    let font = Lf4Font::from_bytes(BODY_LF4).unwrap();
    let screen = Rect::new(0, 0, 120, 96);
    let tr = ActiveTransition::new(
        PageToken::from_page_id(0),
        PageToken::from_page_id(1),
        DualTransitionStyle::COVER_LEFT,
        500,
    );

    // Reference sync render
    let mut s_sync = Box::new(Storage::new());
    let mut e_sync = Engine::<DualApp>::new_in_place(
        &mut s_sync,
        DualModel::default(),
        font,
        screen,
        InstantMs(0),
    )
    .unwrap();
    e_sync
        .send(DualMsg::SetTransition(Some(tr)), InstantMs(16))
        .unwrap();
    let mut fb_sync = CaptureFb::new(120, 96);
    let mut scratch = vec![0u16; 120 * 16];
    e_sync.present(&mut fb_sync, &mut scratch).unwrap();

    // Async DMA render
    let mut s_dma = Box::new(Storage::new());
    let mut e_dma = Engine::<DualApp>::new_in_place(
        &mut s_dma,
        DualModel::default(),
        font,
        screen,
        InstantMs(0),
    )
    .unwrap();
    e_dma
        .send(DualMsg::SetTransition(Some(tr)), InstantMs(16))
        .unwrap();
    let mut buf_a = vec![0u16; 120 * 16];
    let mut buf_b = vec![0u16; 120 * 16];
    let mut coord = DmaCoordinator::new(&mut buf_a, &mut buf_b);
    let mut sink = MockDma {
        w: 120,
        fb: vec![0u16; 120 * 96],
        in_flight: None,
    };
    let mut saw_pending = false;
    loop {
        let status = e_dma.poll_dma(&mut coord, &mut sink).unwrap();
        if status == PresentStatus::Pending {
            saw_pending = true;
            // While DMA is in flight, mutations must be rejected with Busy.
            assert!(matches!(
                e_dma.try_message(DualMsg::SetPage(1), InstantMs(32), false),
                Err(TransactionError::Busy(_))
            ));
        } else if status == PresentStatus::Presented {
            break;
        }
    }
    assert!(saw_pending);
    assert_eq!(sink.fb, fb_sync.pixels);
}
