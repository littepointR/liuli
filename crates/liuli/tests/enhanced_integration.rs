#![cfg(feature = "enhanced")]

use core::convert::Infallible;
use liuli::core::geometry::{Point, Rect, Rgb565, rgb565_to_u16};
use liuli::core::input::{
    GesturePhase, InputProfile, PointerCaptureMode, PointerEvent, PointerId, PointerPhase,
    RawInput, TransformGesture,
};
use liuli::core::layout::TextMeasurer;
use liuli::core::view::{EllipsisMode, LayoutDir, WrapMode};
use liuli::enhanced::ShapingFont;
use liuli::prelude::*;
use liuli::render::DisplaySink;

const ARABIC_TTF: &[u8] = include_bytes!("../../enhanced/tests/fonts/Arabic.ttf");
const DEVANAGARI_TTF: &[u8] = include_bytes!("../../enhanced/tests/fonts/Devanagari.ttf");

struct FrameSink {
    w: usize,
    pixels: Vec<u16>,
}

impl FrameSink {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            pixels: vec![0; w * h],
        }
    }
}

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

fn make_shaped_fonts() -> ShapedFontSet<'static> {
    let ar = ShapingFont::from_bytes(ARABIC_TTF, 0).expect("valid Arabic.ttf");
    let dv = ShapingFont::from_bytes(DEVANAGARI_TTF, 0).expect("valid Devanagari.ttf");
    ShapedFontSet::new(vec![ar, dv], 16_384)
}

struct ShapedWidgetApp;

impl App for ShapedWidgetApp {
    type Model = ();
    type Msg = ();

    fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
        None
    }

    fn update(_: &mut Self::Model, _: Self::Msg, _: InstantMs) -> Change {
        Change::Unchanged
    }

    fn view(_: &Self::Model) -> impl Scene {
        let root_bg = Rgb565::new(2, 4, 6);
        let btn_bg = Rgb565::new(4, 10, 18);
        let fg = Rgb565::new(31, 63, 31);
        layout(
            Key(1),
            NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Fill(1))
                .padding(EdgeInsets::all(8))
                .gap(8)
                .bg(root_bg)
                .dir(LayoutDir::Rtl),
            move |root| {
                root.label(
                    Key(10),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .max_lines(2)
                        .wrap(WrapMode::Word)
                        .ellipsis(EllipsisMode::End)
                        .fg(fg)
                        .text(TextRef::Static(
                            "السلام عليكم ورحمة الله وبركاته هذا نص طويل",
                        )),
                )?;
                root.button(
                    Key(11),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Px(36))
                        .bg(btn_bg)
                        .fg(fg)
                        .text(TextRef::Static("क्षि سلام")),
                )
            },
        )
    }
}

#[test]
fn shaped_font_set_renders_standard_widgets_rtl_and_strips_identically() {
    let probe = make_shaped_fonts();
    let m = probe.measure(
        "سلام",
        liuli::core::layout::TextMeasureSpec::new(FontId(0), 200),
    );
    assert!(m.size.width > 0 && m.size.height > 0);

    let mut storage_full = Storage::new();
    let mut eng_full = Engine::<ShapedWidgetApp, ShapedFontSet>::new_in_place_with_profile(
        &mut storage_full,
        (),
        make_shaped_fonts(),
        Rect::new(0, 0, 200, 140),
        InstantMs(0),
        InputProfile::TOUCH_ONLY,
    )
    .unwrap();

    let mut sink_full = FrameSink::new(200, 140);
    let mut scratch_full = vec![0u16; 200 * 140];
    eng_full.present(&mut sink_full, &mut scratch_full).unwrap();

    let mut storage_strip = Storage::new();
    let mut eng_strip = Engine::<ShapedWidgetApp, ShapedFontSet>::new_in_place_with_profile(
        &mut storage_strip,
        (),
        make_shaped_fonts(),
        Rect::new(0, 0, 200, 140),
        InstantMs(0),
        InputProfile::TOUCH_ONLY,
    )
    .unwrap();

    let mut sink_strip = FrameSink::new(200, 140);
    let mut scratch_strip = vec![0u16; 200 * 8];
    eng_strip
        .present(&mut sink_strip, &mut scratch_strip)
        .unwrap();

    assert_eq!(
        sink_full.pixels, sink_strip.pixels,
        "ShapedFontSet full-frame and 8px strip rendering must match bit-for-bit"
    );

    let root_bg_u16 = rgb565_to_u16(Rgb565::new(2, 4, 6));
    let btn_bg_u16 = rgb565_to_u16(Rgb565::new(4, 10, 18));
    let lbl_rect = eng_full
        .active_tree()
        .node_by_key(Key(10))
        .unwrap()
        .layout_rect;
    let btn_rect = eng_full
        .active_tree()
        .node_by_key(Key(11))
        .unwrap()
        .layout_rect;

    let mut lbl_ink = 0usize;
    for y in lbl_rect.y.max(0) as usize..lbl_rect.bottom64().min(140) as usize {
        for x in lbl_rect.x.max(0) as usize..lbl_rect.right64().min(200) as usize {
            if sink_full.pixels[y * 200 + x] != root_bg_u16 {
                lbl_ink += 1;
            }
        }
    }
    assert!(
        lbl_ink > 20,
        "expected shaped Arabic label ink, got {lbl_ink}"
    );

    let mut btn_ink = 0usize;
    for y in btn_rect.y.max(0) as usize..btn_rect.bottom64().min(140) as usize {
        for x in btn_rect.x.max(0) as usize..btn_rect.right64().min(200) as usize {
            if sink_full.pixels[y * 200 + x] != btn_bg_u16 {
                btn_ink += 1;
            }
        }
    }
    assert!(
        btn_ink > 15,
        "expected shaped Devanagari+Arabic button ink, got {btn_ink}"
    );
}

#[derive(Default)]
struct DragModel {
    drag_active: bool,
    drag_moves: u32,
    drag_cancelled: bool,
    drag_ends: u32,
    transform_began: bool,
    transform_ended: bool,
}

enum DragMsg {
    Pointer(PointerEvent),
    Transform(TransformGesture),
}

struct DragCancelApp;

impl App for DragCancelApp {
    type Model = DragModel;
    type Msg = DragMsg;

    fn view(_: &Self::Model) -> impl Scene {
        layout(
            Key(1),
            NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Fill(1)),
            |root| {
                root.custom(
                    Key(10),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Fill(1))
                        .focusable(true)
                        .clickable(true)
                        .pointer_capture(PointerCaptureMode::Free),
                )
            },
        )
    }

    fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
        None
    }

    fn on_pointer(_: &Self::Model, key: Key, event: PointerEvent) -> Option<Self::Msg> {
        (key == Key(10)).then_some(DragMsg::Pointer(event))
    }

    fn accepts_transform(_: &Self::Model, key: Key) -> bool {
        key == Key(10)
    }

    fn on_transform(_: &Self::Model, key: Key, gesture: TransformGesture) -> Option<Self::Msg> {
        (key == Key(10)).then_some(DragMsg::Transform(gesture))
    }

    fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
        match msg {
            DragMsg::Pointer(ev) => match ev.phase {
                PointerPhase::Down => {
                    m.drag_active = true;
                    m.drag_cancelled = false;
                }
                PointerPhase::Move => {
                    m.drag_moves += 1;
                }
                PointerPhase::Cancel => {
                    m.drag_active = false;
                    m.drag_cancelled = true;
                }
                PointerPhase::Up => {
                    m.drag_active = false;
                    m.drag_ends += 1;
                }
            },
            DragMsg::Transform(g) => match g.phase {
                GesturePhase::Begin => m.transform_began = true,
                GesturePhase::End | GesturePhase::Cancel => m.transform_ended = true,
                GesturePhase::Update => {}
            },
        }
        Change::View
    }
}

#[test]
fn pointer_detach_cancels_drags_and_transforms_and_ignores_other_contacts() {
    let mut storage = Storage::new();
    let mut engine = Engine::<DragCancelApp>::new_in_place_with_profile(
        &mut storage,
        DragModel::default(),
        FontSet::single(
            Lf4Font::from_bytes(include_bytes!("../../../apps/settings/assets/settings.lf4"))
                .unwrap(),
        ),
        Rect::new(0, 0, 200, 120),
        InstantMs(0),
        InputProfile::ENCODER,
    )
    .unwrap();
    let down = |id| RawInput::PointerDown {
        id: PointerId(id),
        pos: Point::new(20 * i32::from(id), 40),
    };
    for id in [1, 2] {
        assert!(!engine.handle_input(down(id), InstantMs(1)).unwrap());
    }
    assert!(!engine.model().transform_began);
    engine.set_input_profile(InputProfile::TOUCH_ONLY);
    engine.handle_input(down(1), InstantMs(2)).unwrap();
    assert!(engine.model().drag_active);
    engine.set_input_profile(InputProfile::ENCODER);
    assert!(engine.model().drag_cancelled);
    assert!(!engine.model().drag_active);
    engine.set_input_profile(InputProfile::TOUCH_ONLY);
    engine.handle_input(down(1), InstantMs(3)).unwrap();
    engine.handle_input(down(2), InstantMs(4)).unwrap();
    assert!(engine.model().transform_began);
    engine.set_input_profile(InputProfile::ENCODER);
    assert!(engine.model().transform_ended);
    engine.set_input_profile(InputProfile::TOUCH_ONLY);
    engine.handle_input(down(1), InstantMs(5)).unwrap();
    assert!(engine.model().drag_active);
    assert_eq!(engine.model().drag_ends, 0);
}

#[test]
fn retrying_device_detach_or_focus_loss_publishes_failed_gesture_cancel_view_once() {
    struct PairApp;
    struct PairModel {
        cancels: i16,
        fail_once: core::cell::Cell<bool>,
    }
    impl App for PairApp {
        type Model = PairModel;
        type Msg = ();
        fn view(model: &PairModel) -> impl Scene {
            layout(Key(1), NodeProps::new(), move |ui| {
                if model.cancels != 0 && model.fail_once.replace(false) {
                    return Err(BuildError::Commands);
                }
                ui.button(
                    Key(2),
                    NodeProps::new()
                        .size(Length::Px(70), Length::Px(40))
                        .value(model.cancels),
                )
            })
        }
        fn on_action(_: &PairModel, _: UiAction) -> Option<()> {
            None
        }
        fn accepts_transform(_: &PairModel, key: Key) -> bool {
            key == Key(2)
        }
        fn on_transform(_: &PairModel, _: Key, gesture: TransformGesture) -> Option<()> {
            (gesture.phase == GesturePhase::Cancel).then_some(())
        }
        fn update(model: &mut PairModel, _: (), _: InstantMs) -> Change {
            model.cancels += 1;
            Change::View
        }
    }
    for detach in [true, false] {
        let mut storage = Storage::new();
        let mut engine = Engine::<PairApp>::new_in_place_with_profile(
            &mut storage,
            PairModel {
                cancels: 0,
                fail_once: true.into(),
            },
            FontSet::single(
                Lf4Font::from_bytes(include_bytes!("../../../apps/settings/assets/settings.lf4"))
                    .unwrap(),
            ),
            Rect::new(0, 0, 100, 80),
            InstantMs(0),
            InputProfile::HYBRID,
        )
        .unwrap();
        for id in [1, 2] {
            engine
                .handle_input(
                    RawInput::PointerDown {
                        id: PointerId(id),
                        pos: Point::new(10 + i32::from(id) * 5, 15),
                    },
                    InstantMs(u64::from(id)),
                )
                .unwrap();
        }
        let cancel = |engine: &mut Engine<'_, '_, PairApp>, now| {
            if detach {
                engine
                    .try_set_input_profile(InputProfile::ENCODER, now)
                    .map_err(|e| match e {
                        TransactionError::Build(e) => e,
                        other => panic!("{other:?}"),
                    })
            } else {
                engine
                    .handle_input(RawInput::CancelAll, now)
                    .map(|_| ())
                    .map_err(|e| match e {
                        TransactionError::Build(e) => e,
                        other => panic!("{other:?}"),
                    })
            }
        };
        assert_eq!(
            cancel(&mut engine, InstantMs(10)),
            Err(BuildError::Commands)
        );
        assert!(engine.view_pending());
        assert_eq!(engine.input_profile(), InputProfile::HYBRID);
        cancel(&mut engine, InstantMs(11)).unwrap();
        assert!(!engine.view_pending());
        assert_eq!(engine.model().cancels, 1);
        assert_eq!(
            engine
                .active_tree()
                .node_by_key(Key(2))
                .unwrap()
                .props
                .value,
            1
        );
    }
}

#[test]
fn multitouch_takeover_sends_pointer_cancel_to_active_custom_drag() {
    let mut storage = Storage::new();
    let mut engine = Engine::<DragCancelApp>::new_in_place_with_profile(
        &mut storage,
        DragModel::default(),
        FontSet::single(
            Lf4Font::from_bytes(include_bytes!("../../../apps/settings/assets/settings.lf4"))
                .unwrap(),
        ),
        Rect::new(0, 0, 200, 120),
        InstantMs(0),
        InputProfile::TOUCH_ONLY,
    )
    .unwrap();

    // First finger starts dragging Key(10).
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(40, 40),
            },
            InstantMs(10),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(1),
                pos: Point::new(50, 45),
            },
            InstantMs(20),
            false,
        )
        .unwrap();
    assert!(engine.model().drag_active);
    assert_eq!(engine.model().drag_moves, 1);
    assert!(!engine.model().drag_cancelled);

    // Second finger triggers GesturePhase::Begin -> Engine must deliver PointerCancel to Key(10).
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(2),
                pos: Point::new(100, 40),
            },
            InstantMs(30),
            false,
        )
        .unwrap();
    assert!(
        engine.model().drag_cancelled,
        "active drag must receive PointerCancel on multitouch Begin"
    );
    assert!(!engine.model().drag_active);
    assert!(engine.model().transform_began);

    // Lifting both fingers ends transform without leaking a spurious PointerUp to drag.
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(50, 45),
            },
            InstantMs(40),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(2),
                pos: Point::new(100, 40),
            },
            InstantMs(50),
            false,
        )
        .unwrap();
    assert!(engine.model().transform_ended);
    assert_eq!(engine.model().drag_ends, 0);

    // Next single-finger touch works cleanly.
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(40, 40),
            },
            InstantMs(60),
            false,
        )
        .unwrap();
    assert!(engine.model().drag_active);
}

#[test]
fn multitouch_second_finger_cancel_emits_unpress_damage() {
    #[derive(Default)]
    struct M;
    enum Msg {}
    struct PairBtnApp;
    impl App for PairBtnApp {
        type Model = M;
        type Msg = Msg;
        fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
            None
        }
        fn accepts_transform(_: &Self::Model, key: Key) -> bool {
            key == Key(10)
        }
        fn update(_: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
            match msg {}
        }
        fn view(_: &Self::Model) -> impl Scene {
            layout(
                Key(1),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Fill(1)),
                |root| {
                    root.column(
                        Key(10),
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Fill(1)),
                        |c| {
                            c.button(
                                Key(11),
                                NodeProps::new()
                                    .width(Length::Px(80))
                                    .height(Length::Px(32))
                                    .input(InputSpec::TRIGGER)
                                    .bg(Rgb565::new(6, 12, 20))
                                    .fg(Rgb565::new(31, 63, 31))
                                    .text(TextRef::Static("Tap")),
                            )
                        },
                    )
                },
            )
        }
    }

    let mut storage = Storage::new();
    let mut eng = Engine::<PairBtnApp, ShapedFontSet<'static>>::new_in_place_with_profile(
        &mut storage,
        M,
        make_shaped_fonts(),
        Rect::new(0, 0, 120, 80),
        InstantMs(0),
        InputProfile::HYBRID,
    )
    .unwrap();
    let mut sink = FrameSink::new(120, 80);
    let mut scratch = vec![0u16; 120 * 80];
    eng.present(&mut sink, &mut scratch).unwrap();

    let r = eng.active_tree().node_by_key(Key(11)).unwrap().layout_rect;
    let pt = Point::new(r.x + 10, r.y + 10);
    eng.try_dispatch(
        RawInput::PointerDown {
            id: PointerId(1),
            pos: pt,
        },
        InstantMs(10),
        false,
    )
    .unwrap();
    assert!(eng.active_tree().node_by_key(Key(11)).unwrap().pressed);
    eng.present(&mut sink, &mut scratch).unwrap();

    // Second finger cancels active pointer press: damage MUST NOT be wiped!
    eng.try_dispatch(
        RawInput::PointerDown {
            id: PointerId(2),
            pos: Point::new(pt.x + 20, pt.y),
        },
        InstantMs(20),
        false,
    )
    .unwrap();
    assert!(!eng.active_tree().node_by_key(Key(11)).unwrap().pressed);
    assert!(
        !eng.damage().is_empty(),
        "cancel_active_for_pair must preserve unpress damage"
    );
}

#[test]
fn rtl_container_aligns_shaped_labels_to_the_same_edge_for_mixed_paragraphs() {
    struct Labels;
    impl App for Labels {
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
                    .dir(LayoutDir::Rtl)
                    .bg(Rgb565::new(0, 0, 0)),
                |root| {
                    root.column(
                        Key(4),
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Fill(1)),
                        |column| {
                            for (key, align) in [(2, TextAlign::Start), (3, TextAlign::End)] {
                                column.label(
                                    Key(key),
                                    NodeProps::new()
                                        .width(Length::Px(120))
                                        .height(Length::Content)
                                        .max_lines(2)
                                        .text_align(align)
                                        .fg(Rgb565::new(31, 63, 31))
                                        .text(TextRef::Static("مرحبا\nक्षि")),
                                )?;
                            }
                            Ok(())
                        },
                    )
                },
            )
        }
    }
    for band_height in [1, 160] {
        let mut storage = Storage::new();
        let mut engine = Engine::<Labels, ShapedFontSet>::new_in_place_with_profile(
            &mut storage,
            (),
            make_shaped_fonts(),
            Rect::new(0, 0, 120, 160),
            InstantMs(0),
            InputProfile::TOUCH_ONLY,
        )
        .unwrap();
        let mut sink = FrameSink::new(120, 160);
        engine
            .present(&mut sink, &mut vec![0; 120 * band_height])
            .unwrap();
        for key in [2, 3] {
            let r = engine
                .active_tree()
                .node_by_key(Key(key))
                .unwrap()
                .layout_rect;
            for half in 0..2 {
                let top = r.y as usize + half * r.h as usize / 2;
                let bottom = r.y as usize + (half + 1) * r.h as usize / 2;
                let columns: Vec<_> = (0..120)
                    .filter(|&x| (top..bottom).any(|y| sink.pixels[y * 120 + x] != 0))
                    .collect();
                assert!(
                    !columns.is_empty(),
                    "missing label {key} line {half}, rect {r:?}"
                );
                assert!(
                    columns
                        .iter()
                        .all(|&x| if key == 2 { x >= 60 } else { x < 60 }),
                    "label {key} line {half} painted at {columns:?}"
                );
            }
        }
    }
}

#[test]
fn fitted_rtl_label_keeps_the_glyphs_at_their_aligned_positions() {
    struct Label;
    impl App for Label {
        type Model = (bool, FontId);
        type Msg = ();
        fn on_action(_: &Self::Model, _: UiAction) -> Option<()> {
            None
        }
        fn update(_: &mut Self::Model, _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn view(&(fit, font): &Self::Model) -> impl Scene {
            layout(
                Key(1),
                NodeProps::new().bg(Rgb565::new(0, 0, 0)),
                move |root| {
                    root.label(
                        Key(2),
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Px(50))
                            .font(font)
                            .fit_font(fit)
                            .max_lines(1)
                            .text_align(TextAlign::Start)
                            .fg(Rgb565::new(31, 63, 31))
                            .text(TextRef::Static("مرحبا")),
                    )
                },
            )
        }
    }
    let render = |fit, font, width: usize| {
        let mut storage = Storage::new();
        let mut engine = Engine::<Label, ShapedFontSet>::new_in_place_with_profile(
            &mut storage,
            (fit, font),
            make_shaped_fonts(),
            Rect::new(0, 0, width as u32, 50),
            InstantMs(0),
            InputProfile::TOUCH_ONLY,
        )
        .unwrap();
        let selected = engine
            .active_commands()
            .as_slice()
            .iter()
            .find_map(|cmd| {
                if let liuli::core::paint::PaintCmd::Text { font, .. } = cmd {
                    Some(*font)
                } else {
                    None
                }
            })
            .expect("label must emit text");
        let mut sink = FrameSink::new(width, 50);
        engine.present(&mut sink, &mut vec![0; width]).unwrap();
        (selected, sink.pixels)
    };
    for width in [180, 54] {
        let (selected, fitted) = render(true, FontId::Display28, width);
        assert_eq!(selected == FontId::Display28, width == 180);
        let (_, reference) = render(false, selected, width);
        assert!(reference.iter().any(|&p| p != 0));
        assert_eq!(fitted, reference);
    }
}
