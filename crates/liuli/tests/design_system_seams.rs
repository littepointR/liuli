#![cfg(feature = "design-system")]

use core::convert::Infallible;
use core::sync::atomic::{AtomicBool, AtomicU8, AtomicU16, Ordering};

use embedded_graphics_core::Pixel;
use embedded_graphics_core::draw_target::DrawTarget;
use embedded_graphics_core::geometry::{OriginDimensions, Size as EgSize};
use embedded_graphics_core::pixelcolor::{IntoStorage, Rgb565};
use liuli::core::paint::{CommandList, PaintCmd};
use liuli::prelude::*;

const SETTINGS_LF4: &[u8] = include_bytes!("assets/body16.lf4");

struct VecTarget {
    w: u32,
    h: u32,
    fb: Vec<u16>,
}

impl VecTarget {
    fn new(w: u32, h: u32) -> Self {
        Self {
            w,
            h,
            fb: vec![0; (w * h) as usize],
        }
    }
}

impl OriginDimensions for VecTarget {
    fn size(&self) -> EgSize {
        EgSize::new(self.w, self.h)
    }
}

impl DrawTarget for VecTarget {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.x < self.w as i32 && p.y >= 0 && p.y < self.h as i32 {
                self.fb[(p.y as usize) * (self.w as usize) + (p.x as usize)] = c.into_storage();
            }
        }
        Ok(())
    }
}

fn rect_center(r: Rect) -> Point {
    Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32)
}

// ---------------------------------------------------------------------------
// 1. Multi-layer overlays, anchors (flip/clamp), z-index, and modal focus stack
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct OverlayModel {
    show_popover: bool,
    show_modal_a: bool,
    show_modal_b: bool,
    show_modeless: bool,
    main_clicks: u16,
    modeless_clicks: u16,
    last_dismissed: Option<Key>,
}

struct OverlayApp;

impl App for OverlayApp {
    type Model = OverlayModel;
    type ViewState = ();
    type Msg = UiAction;

    fn update(model: &mut Self::Model, msg: Self::Msg, _now: InstantMs) -> Change {
        match (msg.key.0, msg.kind) {
            (10, ActionKind::Activate) => {
                model.main_clicks += 1;
                Change::View
            }
            (41, ActionKind::Activate) => {
                model.modeless_clicks += 1;
                Change::View
            }
            (k, ActionKind::Dismiss) => {
                model.last_dismissed = Some(Key(k));
                match k {
                    30 => model.show_popover = false,
                    50 => model.show_modal_b = false,
                    20 => model.show_modal_a = false,
                    _ => {}
                }
                Change::View
            }
            (51, ActionKind::Activate) => {
                model.show_modal_b = false;
                Change::View
            }
            (21, ActionKind::Activate) => {
                model.show_modal_a = false;
                Change::View
            }
            _ => Change::Unchanged,
        }
    }

    fn on_action(_model: &Self::Model, event: UiAction) -> Option<Self::Msg> {
        Some(event)
    }

    fn view(model: &Self::Model) -> impl Scene {
        layout(
            Key(1),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(Rgb565::new(2, 4, 8)),
            move |root| {
                root.button(
                    Key(10),
                    Props::new()
                        .width(Length::Px(80))
                        .height(Length::Px(32))
                        .text(TextRef::Static("Main"))
                        .fg(Rgb565::new(31, 63, 31))
                        .focusable(true)
                        .clickable(true)
                        .bg(Rgb565::new(6, 12, 20)),
                )?;
                root.button(
                    Key(11),
                    Props::new()
                        .width(Length::Px(90))
                        .height(Length::Px(28))
                        .text(TextRef::Static("Anchor"))
                        .fg(Rgb565::new(31, 63, 31))
                        .focusable(true)
                        .clickable(true)
                        .bg(Rgb565::new(8, 16, 8)),
                )?;
                root.set_offset(Key(11), 160, 200)?;

                // Overlapping siblings inside stack with explicit z_index (Key(42) declared AFTER Key(41), lower z).
                root.button(
                    Key(41),
                    Props::new()
                        .width(Length::Px(50))
                        .height(Length::Px(26))
                        .text(TextRef::Static("TopZ"))
                        .fg(Rgb565::new(31, 63, 31))
                        .focusable(true)
                        .clickable(true)
                        .bg(Rgb565::new(20, 10, 4)),
                )?;
                root.set_offset(Key(41), 100, 20)?;
                root.set_z_index(Key(41), 10)?;

                root.button(
                    Key(42),
                    Props::new()
                        .width(Length::Px(50))
                        .height(Length::Px(26))
                        .text(TextRef::Static("LowZ"))
                        .fg(Rgb565::new(31, 63, 31))
                        .focusable(true)
                        .clickable(true)
                        .bg(Rgb565::new(4, 10, 20)),
                )?;
                root.set_offset(Key(42), 100, 20)?;
                root.set_z_index(Key(42), 1)?;

                if root.optional(model.show_modeless) {
                    root.overlay(
                        Key(40),
                        OverlayPolicy::Modeless,
                        NodeProps {
                            width: Length::Px(70),
                            height: Length::Px(30),
                            bg: Some(Rgb565::new(10, 20, 30)),
                            ..NodeProps::new()
                        },
                        |ov| {
                            ov.label(
                                Key(43),
                                Props::new()
                                    .text(TextRef::Static("HUD"))
                                    .fg(Rgb565::new(31, 63, 31)),
                            )
                        },
                    )?;
                    root.set_offset(Key(40), 100, 100)?;
                }

                if root.optional(model.show_popover) {
                    root.overlay(
                        Key(30),
                        OverlayPolicy::LightDismiss,
                        NodeProps {
                            width: Length::Px(100),
                            height: Length::Px(48),
                            bg: Some(Rgb565::new(28, 56, 28)),
                            ..NodeProps::new()
                        },
                        |pop| {
                            pop.button(
                                Key(31),
                                Props::new()
                                    .width(Length::Fill(1))
                                    .height(Length::Px(24))
                                    .text(TextRef::Static("Pop"))
                                    .fg(Rgb565::new(0, 0, 0))
                                    .focusable(true)
                                    .clickable(true),
                            )
                        },
                    )?;
                    root.set_anchor(
                        Key(30),
                        AnchorSpec {
                            target: Key(11),
                            placement: AnchorPlacement::BottomStart,
                            gap: 4,
                            flip: true,
                            clamp_to_screen: true,
                        },
                    )?;
                }

                if root.optional(model.show_modal_a) {
                    root.overlay(
                        Key(20),
                        OverlayPolicy::Modal,
                        NodeProps {
                            width: Length::Fill(1),
                            height: Length::Fill(1),
                            overlay_alpha: 6,
                            ..NodeProps::new()
                        },
                        |m| {
                            m.button(
                                Key(21),
                                Props::new()
                                    .width(Length::Px(60))
                                    .height(Length::Px(28))
                                    .text(TextRef::Static("M1"))
                                    .fg(Rgb565::new(31, 63, 31))
                                    .focusable(true)
                                    .clickable(true),
                            )
                        },
                    )?;
                }

                if root.optional(model.show_modal_b) {
                    root.overlay(
                        Key(50),
                        OverlayPolicy::Modal,
                        NodeProps {
                            width: Length::Fill(1),
                            height: Length::Fill(1),
                            overlay_alpha: 6,
                            ..NodeProps::new()
                        },
                        |m| {
                            m.button(
                                Key(51),
                                Props::new()
                                    .width(Length::Px(60))
                                    .height(Length::Px(28))
                                    .text(TextRef::Static("M2"))
                                    .fg(Rgb565::new(31, 63, 31))
                                    .focusable(true)
                                    .clickable(true),
                            )
                        },
                    )?;
                }
                Ok(())
            },
        )
    }
}

#[test]
fn overlay_layers_anchors_z_index_and_focus_stack() {
    let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    let screen = Rect::new(0, 0, 240, 240);
    let mut storage = Storage::new();
    let mut engine = Engine::<OverlayApp>::new_in_place(
        &mut storage,
        OverlayModel {
            show_popover: true,
            show_modal_a: false,
            show_modal_b: false,
            show_modeless: true,
            main_clicks: 0,
            modeless_clicks: 0,
            last_dismissed: None,
        },
        font,
        screen,
        InstantMs(0),
    )
    .unwrap();

    let t = engine.active_tree();
    let anchor_r = t.node_by_key(Key(11)).unwrap().layout_rect;
    let pop_r = t.node_by_key(Key(30)).unwrap().layout_rect;
    // Key(11) is near y=200 of a 240px screen so BottomStart(h=48) flips above Key(11) and clamps inside x<=140.
    assert!(pop_r.y + pop_r.h as i32 <= anchor_r.y);
    assert!(pop_r.x + pop_r.w as i32 <= screen.w as i32);

    // Scrim click closes LightDismiss popover even when Modeless exists
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(5, 220),
            },
            InstantMs(10),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(5, 220),
            },
            InstantMs(20),
            false,
        )
        .unwrap();
    assert!(!engine.model().show_popover);
    assert_eq!(engine.model().last_dismissed, Some(Key(30)));

    // Overlapping Key(41) (z=10) vs Key(42) (z=1): higher z wins hit test
    let r41 = engine
        .active_tree()
        .node_by_key(Key(41))
        .unwrap()
        .layout_rect;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(2),
                pos: rect_center(r41),
            },
            InstantMs(30),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(2),
                pos: rect_center(r41),
            },
            InstantMs(40),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().modeless_clicks, 1);

    // Modeless still allows clicking main-tree button Key(10)
    let r10 = engine
        .active_tree()
        .node_by_key(Key(10))
        .unwrap()
        .layout_rect;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(3),
                pos: rect_center(r10),
            },
            InstantMs(50),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(3),
                pos: rect_center(r10),
            },
            InstantMs(60),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().main_clicks, 1);

    // Two stacked modals push & pop focus restoration
    assert_eq!(engine.focus().focused_key(), Some(Key(10)));
    let mut storage2 = Storage::new();
    let mut eng2 = Engine::<OverlayApp>::new_in_place(
        &mut storage2,
        OverlayModel {
            show_popover: false,
            show_modal_a: true,
            show_modal_b: true,
            show_modeless: false,
            main_clicks: 0,
            modeless_clicks: 0,
            last_dismissed: None,
        },
        Lf4Font::from_bytes(SETTINGS_LF4).unwrap(),
        screen,
        InstantMs(0),
    )
    .unwrap();
    assert_eq!(eng2.focus().focused_key(), Some(Key(51)));
    eng2.dispatch(RawInput::Back, InstantMs(10), false).unwrap();
    assert!(!eng2.model().show_modal_b);
    assert_eq!(eng2.focus().focused_key(), Some(Key(21)));
    eng2.dispatch(RawInput::Back, InstantMs(20), false).unwrap();
    assert!(!eng2.model().show_modal_a);
    assert_eq!(eng2.focus().focused_key(), Some(Key(10)));
}

// ---------------------------------------------------------------------------
// 2. Surfaces, asymmetrical CornerRadii, dual shadow, PressDepth::lift, Bitmap::cropped
// ---------------------------------------------------------------------------

// 4x4 uncompressed L565 v1 bitmap (little-endian)
const BITMAP_4X4: &[u8] = &[
    b'L', b'5', b'6', b'5', 1, 0, // magic, ver=1, flags=0
    4, 0, 4, 0, // w=4, h=4
    // row 0: red, green, blue, white
    0x00, 0xF8, 0xE0, 0x07, 0x1F, 0x00, 0xFF, 0xFF, // row 1
    0x1F, 0x00, 0xFF, 0xFF, 0x00, 0xF8, 0xE0, 0x07, // row 2
    0xE0, 0x07, 0x1F, 0x00, 0xFF, 0xFF, 0x00, 0xF8, // row 3
    0xFF, 0xFF, 0x00, 0xF8, 0xE0, 0x07, 0x1F, 0x00,
];
const SRC_BMP: Bitmap = Bitmap::from_asset(BITMAP_4X4).unwrap();
const CROPPED_BMP: Bitmap = SRC_BMP
    .cropped(ImageCrop {
        x: 1,
        y: 1,
        w: 2,
        h: 2,
    })
    .unwrap();
static CORNER_SURFACE: SurfaceComposition = SurfaceComposition {
    outline: Outline::Corners(CornerRadii::new(10, 4, 14, 0)),
    ..SurfaceComposition::DEFAULT
};

struct SurfacesApp;

impl App for SurfacesApp {
    type Model = ();
    type ViewState = ();
    type Msg = ();

    fn update(_: &mut (), _: (), _: InstantMs) -> Change {
        Change::Unchanged
    }
    fn on_action(_: &(), _: UiAction) -> Option<()> {
        None
    }

    fn paint_custom(
        key: Key,
        _props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if key == Key(20) {
            let sz = canvas.size();
            canvas.smooth_rounded_rect(
                Rect::new(0, 0, sz.width, sz.height),
                Some(Rgb565::new(8, 24, 16)),
                CornerRadii::new(10, 4, 14, 0),
                Some(Rgb565::new(31, 63, 31)),
                1,
                true,
            )?;
            let bmp = CROPPED_BMP;
            let static_ref: &'static Bitmap = &CROPPED_BMP;
            assert_eq!((bmp.width(), bmp.height()), (2, 2));
            canvas.bitmap_fit(Rect::new(4, 4, 16, 16), static_ref, ImageFit::Cover, 0, 15)?;
        }
        Ok(())
    }

    fn view(_: &()) -> impl Scene {
        layout(
            Key(1),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(Rgb565::new(2, 4, 6)),
            |root| {
                root.custom(
                    Key(20),
                    NodeProps {
                        width: Length::Px(80),
                        height: Length::Px(48),
                        focusable: true,
                        clickable: true,
                        ..NodeProps::new()
                    },
                )?;
                let mut eff = SurfaceStyle::FLAT
                    .with_composition(&CORNER_SURFACE)
                    .with_press_depth(PressDepth::lift(120, 6, Easing::EaseOutCubic));
                if liuli::core::capacity::SHADOWS {
                    eff = eff.with_dual_shadow(
                        Shadow {
                            color: Rgb565::new(0, 0, 0),
                            x: 0,
                            y: 3,
                            blur: 6,
                            opacity: 6,
                        },
                        Shadow {
                            color: Rgb565::new(0, 0, 0),
                            x: 0,
                            y: 1,
                            blur: 2,
                            opacity: 3,
                        },
                    );
                }
                if liuli::core::capacity::MASKS {
                    eff = eff.reveal(500, 500, 24);
                }
                root.decorate(Key(20), eff)
            },
        )
    }
}

#[test]
fn surfaces_radii_dual_shadows_lift_reveal_and_bitmap_crop() {
    assert!(core::mem::size_of::<PaintCmd>() <= 48);
    let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    let mut storage = Storage::new();
    let mut engine = Engine::<SurfacesApp>::new_in_place(
        &mut storage,
        (),
        font,
        Rect::new(0, 0, 120, 80),
        InstantMs(0),
    )
    .unwrap();

    let cmds = engine.active_commands().as_slice();
    assert!(
        cmds.iter()
            .any(|c| matches!(c, PaintCmd::SmoothRoundedRect { .. }))
    );
    assert!(cmds.iter().any(|c| matches!(c, PaintCmd::Bitmap { .. })));

    let shadow_blurs = |list: &CommandList| -> Vec<u8> {
        list.as_slice()
            .iter()
            .filter_map(|c| match c {
                PaintCmd::Shadow { shadow, .. }
                | PaintCmd::WideRoundShadow { shadow, .. }
                | PaintCmd::OutlineShadow { shadow, .. } => Some(shadow.blur),
                _ => None,
            })
            .collect()
    };
    if liuli::core::capacity::SHADOWS {
        let before = shadow_blurs(engine.active_commands());
        assert_eq!(before.len(), 2);
        let r20 = engine
            .active_tree()
            .node_by_key(Key(20))
            .unwrap()
            .layout_rect;
        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(1),
                    pos: rect_center(r20),
                },
                InstantMs(10),
                false,
            )
            .unwrap();
        engine.try_advance(InstantMs(150), false).unwrap();
        let after = shadow_blurs(engine.active_commands());
        assert!(after[0] > before[0]);
    }

    let mut target = VecTarget::new(120, 80);
    let mut scratch = [0u16; 120 * 8];
    engine.present_sync(&mut target, &mut scratch).unwrap();
}

// ---------------------------------------------------------------------------
// 3. PartPainter, WidgetBehavior, Hover, StateMotionMask, hit_slop, paint_overflow, press_origin
// ---------------------------------------------------------------------------

static BG_PAINTER_HITS: AtomicU16 = AtomicU16::new(0);
static FG_PAINTER_HITS: AtomicU16 = AtomicU16::new(0);
static SAW_POST_RELEASE_ORIGIN: AtomicBool = AtomicBool::new(false);
static SAW_HOVER: AtomicBool = AtomicBool::new(false);
static SAW_SIMULTANEOUS_CHANNELS: AtomicBool = AtomicBool::new(false);

fn multi_part_paint(
    part: PaintPart,
    _props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    if part.role == WidgetPart::Background {
        BG_PAINTER_HITS.fetch_add(1, Ordering::Relaxed);
    } else if part.role == WidgetPart::Foreground {
        FG_PAINTER_HITS.fetch_add(1, Ordering::Relaxed);
        if canvas.state.hovered {
            SAW_HOVER.store(true, Ordering::Relaxed);
        }
        if !canvas.state.pressed && canvas.state.press_origin.is_some() {
            SAW_POST_RELEASE_ORIGIN.store(true, Ordering::Relaxed);
        }
        let p_press = canvas.state_progress(MotionState::Pressed);
        let p_check = canvas.state_progress(MotionState::Checked);
        if p_press > 0 && p_press < 1000 && p_check > 0 && p_check < 1000 {
            SAW_SIMULTANEOUS_CHANNELS.store(true, Ordering::Relaxed);
        }
    }
    Ok(PaintOverride::Default)
}

static TEST_PAINTER: PartPainter = PartPainter(multi_part_paint);

fn bh_measure(
    props: &StoredProps,
    _metrics: PartMetrics,
    font: FontId,
    avail: Size,
    measurer: &dyn liuli::core::layout::TextMeasurer,
) -> Size {
    let _asc = measurer.ascent(font);
    let _lh = measurer.line_height(font);
    let _m = measurer.measure_text(font, "Hi", avail.width, 1, false, TextAlign::Start);
    Size::new(60.max(u32::from(props.value as u16)), 28)
}

fn bh_layout(_props: &StoredProps, children: &[Size], avail: Size, out: &mut [Rect]) -> Size {
    let mut x = 0i32;
    let mut max_h = 0u32;
    for (i, ch) in children.iter().enumerate() {
        out[i] = Rect::new(x, 0, ch.width, ch.height);
        x += ch.width as i32 + 4;
        max_h = max_h.max(ch.height);
    }
    Size::new((x as u32).min(avail.width), max_h)
}

fn bh_paint(
    props: &StoredProps,
    _state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    let _ = canvas.ascent(props.font());
    let _ = canvas.line_height(props.font());
    let _ = canvas.measure_text(props.font(), "ABCD", 100);
    canvas.with_unbounded_clip(|c| c.fill(Rect::new(-4, -2, 8, 8), Rgb565::new(31, 0, 0)))?;
    canvas.line_text(
        Point::new(0, 2),
        0,
        2,
        props.font(),
        Rgb565::new(31, 63, 31),
        100,
        TextAlign::Start,
    )?;
    Ok(PaintOverride::Handled)
}

fn bh_pointer(_props: &StoredProps, ev: PointerEvent) -> Option<ActionKind> {
    (ev.phase == PointerPhase::Up).then_some(ActionKind::Activate)
}

static TEST_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: Some(bh_measure),
    layout: Some(bh_layout),
    paint: Some(bh_paint),
    on_pointer: Some(bh_pointer),
};

#[derive(Clone, Copy)]
struct InteractionModel {
    checked: bool,
    last_clicked: u32,
    bh_taps: u16,
}

struct InteractionApp;

impl App for InteractionApp {
    type Model = InteractionModel;
    type ViewState = ();
    type Msg = Key;

    fn update(model: &mut Self::Model, msg: Self::Msg, _now: InstantMs) -> Change {
        model.last_clicked = msg.0;
        if msg == Key(10) {
            model.checked = !model.checked;
        }
        if msg == Key(30) {
            model.bh_taps += 1;
        }
        Change::View
    }

    fn on_action(_: &Self::Model, event: UiAction) -> Option<Self::Msg> {
        (event.kind == ActionKind::Activate).then_some(event.key)
    }

    fn view(model: &Self::Model) -> impl Scene {
        let mut style = Button::parts()
            .paint_with(&TEST_PAINTER)
            .background(PartStyle::new().on(
                VisualState::HOVERED,
                PartStyle::new().solid(Rgb565::new(12, 24, 30)),
            ))
            .resolved();
        style = style.with_behavior(Some(&TEST_BEHAVIOR));
        let btn_style = Button::parts()
            .paint_with(&TEST_PAINTER)
            .background(PartStyle::new().on(
                VisualState::HOVERED,
                PartStyle::new().solid(Rgb565::new(12, 32, 30)),
            ))
            .resolved();
        layout(
            Key(1),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .padding(EdgeInsets::all(20))
                .bg(Rgb565::new(1, 2, 4)),
            move |root| {
                // Button 10: multi-channel animations + hover + slop + overflow
                root.leaf(
                    Key(10),
                    NodeKind::Button,
                    NodeProps {
                        width: Length::Px(30),
                        height: Length::Px(24),
                        text: TextRef::Static("A"),
                        bg: Some(Rgb565::new(4, 8, 12)),
                        fg: Rgb565::new(31, 63, 31),
                        checked: model.checked,
                        focusable: true,
                        clickable: true,
                        ..NodeProps::new()
                    }
                    .state_motion_channels(
                        StateMotionMask::PRESSED.union(StateMotionMask::CHECKED),
                        200,
                        Easing::Linear,
                    ),
                )?;
                root.style_parts(Key(10), btn_style)?;
                root.set_hit_slop(Key(10), 12)?;
                root.set_paint_overflow(Key(10), 8)?;

                // Overlapping slop button B right beside A to verify nearest-center tiebreak
                root.button(
                    Key(11),
                    Props::new()
                        .width(Length::Px(30))
                        .height(Length::Px(24))
                        .text(TextRef::Static("B"))
                        .fg(Rgb565::new(31, 63, 31))
                        .focusable(true)
                        .clickable(true)
                        .bg(Rgb565::new(8, 8, 12)),
                )?;
                root.set_offset(Key(11), 38, 0)?;
                root.set_hit_slop(Key(11), 12)?;

                // CustomContainer using WidgetBehavior::layout
                root.custom_container(
                    Key(20),
                    NodeProps {
                        width: Length::Px(140),
                        height: Length::Px(40),
                        ..NodeProps::new()
                    },
                    |cc| {
                        cc.button(
                            Key(21),
                            Props::new()
                                .input(InputSpec::READ_ONLY)
                                .width(Length::Px(30))
                                .height(Length::Px(20)),
                        )?;
                        cc.button(
                            Key(22),
                            Props::new()
                                .input(InputSpec::READ_ONLY)
                                .width(Length::Px(30))
                                .height(Length::Px(20)),
                        )
                    },
                )?;
                root.style_parts(Key(20), style)?;
                root.set_offset(Key(20), 0, 50)?;

                // Custom leaf using WidgetBehavior::{measure, paint, on_pointer}
                root.custom(
                    Key(30),
                    NodeProps {
                        text: TextRef::Static("Hi"),
                        pointer_capture: PointerCaptureMode::Free,
                        focusable: true,
                        ..NodeProps::new()
                    },
                )?;
                root.style_parts(Key(30), style)?;
                root.set_offset(Key(30), 0, 100)
            },
        )
    }
}

#[test]
fn part_painters_behavior_hover_channels_hit_slop_overflow_and_ink_origin() {
    BG_PAINTER_HITS.store(0, Ordering::Relaxed);
    FG_PAINTER_HITS.store(0, Ordering::Relaxed);
    SAW_HOVER.store(false, Ordering::Relaxed);
    SAW_POST_RELEASE_ORIGIN.store(false, Ordering::Relaxed);
    SAW_SIMULTANEOUS_CHANNELS.store(false, Ordering::Relaxed);

    let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    let mut storage = Storage::new();
    let mut engine = Engine::<InteractionApp>::new_in_place(
        &mut storage,
        InteractionModel {
            checked: false,
            last_clicked: 0,
            bh_taps: 0,
        },
        font,
        Rect::new(0, 0, 200, 180),
        InstantMs(0),
    )
    .unwrap();

    // Check paint_overflow expands visible_rect beyond layout_rect, and CustomContainer layout ran
    let tree = engine.active_tree();
    let n10 = tree.node_by_key(Key(10)).unwrap();
    assert!(n10.visible_rect.w >= n10.layout_rect.w + 16);
    let r21 = tree.node_by_key(Key(21)).unwrap().layout_rect;
    let r22 = tree.node_by_key(Key(22)).unwrap().layout_rect;
    assert_eq!(r22.x, r21.x + r21.w as i32 + 4);
    assert_eq!(
        tree.node_by_key(Key(30)).unwrap().layout_rect.size(),
        Size::new(60, 28)
    );

    // Hover sets VisualState::HOVERED and triggers painter + hovered_bg
    let c10 = rect_center(n10.layout_rect);
    engine
        .dispatch(
            RawInput::PointerHover {
                id: PointerId(1),
                pos: c10,
            },
            InstantMs(10),
            false,
        )
        .unwrap();
    assert!(SAW_HOVER.load(Ordering::Relaxed));
    assert!(BG_PAINTER_HITS.load(Ordering::Relaxed) > 0);
    assert!(FG_PAINTER_HITS.load(Ordering::Relaxed) > 0);

    // Hit slop tiebreak: Key(10) ends at x=50, Key(11) starts at x=58.
    // x=56 is outside both rects, closer to Key(11)'s center than Key(10)'s!
    let r11 = engine
        .active_tree()
        .node_by_key(Key(11))
        .unwrap()
        .layout_rect;
    let slop_pos = Point::new(r11.x - 2, r11.y + 12);
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: slop_pos,
            },
            InstantMs(20),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: slop_pos,
            },
            InstantMs(30),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().last_clicked, 11);

    // Simultaneous Pressed release + Checked toggle animations + post-release press_origin
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(2),
                pos: c10,
            },
            InstantMs(40),
            false,
        )
        .unwrap();
    engine.try_advance(InstantMs(120), false).unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(2),
                pos: c10,
            },
            InstantMs(130),
            false,
        )
        .unwrap();
    assert!(engine.model().checked);
    for t in (150..=270).step_by(20) {
        engine.try_advance(InstantMs(t), false).unwrap();
    }
    assert!(SAW_POST_RELEASE_ORIGIN.load(Ordering::Relaxed));
    assert!(SAW_SIMULTANEOUS_CHANNELS.load(Ordering::Relaxed));

    // WidgetBehavior::on_pointer routes custom leaf tap -> ActionKind::Activate
    let r30 = engine
        .active_tree()
        .node_by_key(Key(30))
        .unwrap()
        .layout_rect;
    let p30 = rect_center(r30);
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(3),
                pos: p30,
            },
            InstantMs(300),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(3),
                pos: p30,
            },
            InstantMs(320),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().bh_taps, 1);

    let mut target = VecTarget::new(200, 180);
    let mut scratch = [0u16; 200 * 8];
    engine.present_sync(&mut target, &mut scratch).unwrap();
}

// ---------------------------------------------------------------------------
// 4. Baseline align, AspectRatio, sticky headers, Presence, HeroTransition, NESTED_SCROLL, SpringDetents
// ---------------------------------------------------------------------------

static PRESENCE_MOUNTED_COUNT: AtomicU8 = AtomicU8::new(0);

#[derive(Clone, Copy)]
struct LayoutModel {
    mounted: bool,
    presence: Presence,
    hero: HeroTransition,
    expanded_hero: bool,
    pre_scroll_calls: u16,
    overscroll_calls: u16,
    scroll_updates: u16,
    last_scroll_y: i32,
}

#[derive(Clone, Copy, Debug)]
enum LayoutMsg {
    SetPresent(bool),
    ToggleHero,
}

struct LayoutApp;

impl App for LayoutApp {
    type Model = LayoutModel;
    type ViewState = ();
    type Msg = LayoutMsg;

    const ADAPTIVE_LAYOUT: bool = true;
    const NESTED_SCROLL: bool = true;

    fn resolve_layout(model: &mut Self::Model, layout: &mut LayoutContext<'_>) -> bool {
        model
            .hero
            .capture_from_layout(Key(50), layout, 180, model.expanded_hero);
        false
    }

    fn animations(model: &mut Self::Model, visit: &mut dyn FnMut(Key, &mut dyn Animation)) {
        visit(Key(40), &mut model.presence);
        visit(Key(50), &mut model.hero);
    }

    fn on_pre_scroll(
        model: &mut Self::Model,
        _scroll_key: Key,
        delta: i32,
        _phase: ScrollPhase,
        _now: InstantMs,
    ) -> (i32, Change) {
        model.pre_scroll_calls += 1;
        if delta > 0 && model.last_scroll_y == 0 {
            (delta.min(10), Change::Unchanged)
        } else {
            (0, Change::Unchanged)
        }
    }

    fn on_overscroll(
        model: &mut Self::Model,
        _scroll_key: Key,
        _unconsumed_delta: i32,
        _at_end: bool,
        _phase: ScrollPhase,
        _now: InstantMs,
    ) -> Change {
        model.overscroll_calls += 1;
        Change::Unchanged
    }

    fn on_scroll_update(model: &mut Self::Model, update: ScrollUpdate, _now: InstantMs) -> Change {
        model.scroll_updates += 1;
        model.last_scroll_y = update.offset;
        Change::Unchanged
    }

    fn update(model: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
        match msg {
            LayoutMsg::SetPresent(v) => {
                model.mounted = v;
                model.presence.set_present(v, now);
                Change::View
            }
            LayoutMsg::ToggleHero => {
                model.expanded_hero = !model.expanded_hero;
                Change::View
            }
        }
    }

    fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
        None
    }

    fn view(model: &Self::Model) -> impl Scene {
        PRESENCE_MOUNTED_COUNT.store(u8::from(model.presence.is_mounted()), Ordering::Relaxed);
        layout(
            Key(1),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(Rgb565::new(2, 4, 6)),
            move |root| {
                // Row with Align::Baseline
                root.row(
                    Key(10),
                    NodeProps {
                        width: Length::Fill(1),
                        height: Length::Content,
                        align_cross: Align::Baseline,
                        gap: 8,
                        ..NodeProps::new()
                    },
                    |row| {
                        row.label(
                            Key(11),
                            Props::new()
                                .text(TextRef::Static("Tall"))
                                .height(Length::Px(36))
                                .fg(Rgb565::new(31, 63, 31))
                                .font(FontId::Body16)
                                .padding(EdgeInsets {
                                    left: 0,
                                    top: 12,
                                    right: 0,
                                    bottom: 0,
                                }),
                        )?;
                        row.label(
                            Key(12),
                            Props::new()
                                .text(TextRef::Static("Small"))
                                .height(Length::Px(16))
                                .fg(Rgb565::new(31, 63, 31))
                                .font(FontId::Body16),
                        )
                    },
                )?;

                // AspectRatio 16:9 leaf
                root.label(
                    Key(20),
                    Props::new()
                        .width(Length::Px(80))
                        .height(Length::Content)
                        .bg(Rgb565::new(8, 16, 24)),
                )?;
                root.set_aspect_ratio(Key(20), AspectRatio::new(16, 9))?;

                // ScrollY with sticky headers (Key(31), Key(33))
                root.scroll_y(
                    Key(30),
                    NodeProps {
                        width: Length::Fill(1),
                        height: Length::Px(80),
                        ..NodeProps::new()
                    },
                    |sc| {
                        sc.label(
                            Key(31),
                            Props::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(24))
                                .text(TextRef::Static("Section 1"))
                                .fg(Rgb565::new(31, 63, 31))
                                .bg(Rgb565::new(10, 20, 30)),
                        )?;
                        sc.set_sticky(Key(31), true)?;
                        sc.label(
                            Key(32),
                            Props::new().width(Length::Fill(1)).height(Length::Px(60)),
                        )?;
                        sc.label(
                            Key(33),
                            Props::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(24))
                                .text(TextRef::Static("Section 2"))
                                .fg(Rgb565::new(31, 63, 31))
                                .bg(Rgb565::new(15, 25, 30)),
                        )?;
                        sc.set_sticky(Key(33), true)?;
                        sc.label(
                            Key(34),
                            Props::new().width(Length::Fill(1)).height(Length::Px(120)),
                        )
                    },
                )?;

                // Presence animated mount/unmount subtree
                root.show(liuli::component::presence(
                    model.presence.is_mounted(),
                    liuli::component::leaf(Key(40), NodeKind::Label, || NodeProps {
                        width: Length::Px(40),
                        height: Length::Px(20),
                        text: TextRef::Static("Present"),
                        fg: Rgb565::new(31, 63, 31),
                        ..NodeProps::new()
                    }),
                ))?;

                // Hero layout motion target
                root.label(
                    Key(50),
                    Props::new()
                        .width(Length::Px(if model.expanded_hero { 120 } else { 40 }))
                        .height(Length::Px(if model.expanded_hero { 48 } else { 20 })),
                )?;
                root.set_layout_motion(
                    Key(50),
                    LayoutMotion::IDENTITY
                        .with_scale_xy(100, -50)
                        .with_pivot(-500, 500),
                )
            },
        )
    }
}

#[test]
fn baseline_aspect_sticky_hero_presence_nested_scroll_and_spring() {
    let linear = Curve::Builtin(Easing::Linear);
    let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    let mut storage = Storage::new();
    let mut engine = Engine::<LayoutApp>::new_in_place(
        &mut storage,
        LayoutModel {
            mounted: false,
            presence: Presence::new(false, 100, 160, DualCurve::new(linear, linear)),
            hero: HeroTransition::new(DualCurve::uniform(linear)),
            expanded_hero: false,
            pre_scroll_calls: 0,
            overscroll_calls: 0,
            scroll_updates: 0,
            last_scroll_y: 0,
        },
        font,
        Rect::new(0, 0, 240, 320),
        InstantMs(0),
    )
    .unwrap();

    // Align::Baseline: Key(12) has smaller padding/height and shifts down so baselines match Key(11)
    let tree = engine.active_tree();
    let r11 = tree.node_by_key(Key(11)).unwrap().layout_rect;
    let r12 = tree.node_by_key(Key(12)).unwrap().layout_rect;
    assert_eq!(r12.y, r11.y + 12);

    // AspectRatio 16:9 on w=80 -> h=45
    assert_eq!(tree.node_by_key(Key(20)).unwrap().layout_rect.h, 45);

    // Sticky headers pin cleanly & push up when scrolling
    let scroll_r = tree.node_by_key(Key(30)).unwrap().layout_rect;
    let sx = scroll_r.x + 20;
    let sy = scroll_r.y + 60;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(sx, sy),
            },
            InstantMs(10),
            false,
        )
        .unwrap();
    // Scroll down 72 px (10 px consumed by pre-scroll -> 62 px scroll): Section 2 enters push-up zone against Section 1 (y=84 - 62 = 22 < 24)!
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(1),
                pos: Point::new(sx, sy - 72),
            },
            InstantMs(30),
            false,
        )
        .unwrap();
    let n31 = engine.active_tree().node_by_key(Key(31)).unwrap();
    let h1 = n31.layout_rect;
    let h2 = engine
        .active_tree()
        .node_by_key(Key(33))
        .unwrap()
        .layout_rect;
    assert!(h1.y < scroll_r.y); // pushed partially above top edge by Section 2!
    assert_eq!(h1.y + h1.h as i32, h2.y);
    assert!(n31.visible_rect.h < 24);

    // Overscroll upward at top after releasing and dragging down past 0
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(1),
                pos: Point::new(sx, sy + 40),
            },
            InstantMs(50),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(sx, sy + 40),
            },
            InstantMs(70),
            false,
        )
        .unwrap();
    assert!(engine.model().pre_scroll_calls > 0);
    assert!(engine.model().overscroll_calls > 0);
    assert!(engine.model().scroll_updates > 0);

    // Presence: stay mounted during exit until duration elapses
    assert!(engine.active_tree().node_by_key(Key(40)).is_none());
    engine
        .try_message(LayoutMsg::SetPresent(true), InstantMs(100), false)
        .unwrap();
    assert!(engine.active_tree().node_by_key(Key(40)).is_some());
    engine.try_advance(InstantMs(220), false).unwrap();
    assert_eq!(engine.model().presence.phase(), PresencePhase::Visible);
    engine
        .try_message(LayoutMsg::SetPresent(false), InstantMs(230), false)
        .unwrap();
    engine.try_advance(InstantMs(290), false).unwrap();
    assert_eq!(engine.model().presence.phase(), PresencePhase::Exiting);
    assert!(engine.active_tree().node_by_key(Key(40)).is_some());
    engine.try_advance(InstantMs(420), false).unwrap();
    assert_eq!(engine.model().presence.phase(), PresencePhase::Hidden);
    assert!(engine.active_tree().node_by_key(Key(40)).is_none());

    // Hero transition capture from LayoutContext
    engine
        .try_message(LayoutMsg::ToggleHero, InstantMs(450), false)
        .unwrap();
    assert!(engine.model().expanded_hero);

    // SpringDetents deterministic convergence
    let mut sp = SpringDetents::new([0, 120, 300], 0);
    sp.release(1500, InstantMs(0));
    for t in (16..=1000).step_by(16) {
        sp.advance(InstantMs(t));
    }
    assert!(!sp.is_settling());
    assert!(matches!(sp.active_detent(), 1 | 2));
}

// ---------------------------------------------------------------------------
// 5. Scaled layers + backdrop material + radial/gradient border + corner morph
//    + proximity hover + left-edge pan preemption
// ---------------------------------------------------------------------------

static SEAM5_EDGE_PAN_PHASES: AtomicU16 = AtomicU16::new(0);
static SEAM5_PROX_LEFT_SEEN: AtomicBool = AtomicBool::new(false);
static SEAM5_PROX_RIGHT_SEEN: AtomicBool = AtomicBool::new(false);

fn seam5_proximity_painter(
    part: PaintPart,
    _props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    if part.role == WidgetPart::Foreground
        && let Some(ho) = canvas.hover_origin()
    {
        if ho.x > part.bounds.w as i32 {
            SEAM5_PROX_LEFT_SEEN.store(true, Ordering::Relaxed);
        }
        if ho.x < 0 {
            SEAM5_PROX_RIGHT_SEEN.store(true, Ordering::Relaxed);
        }
        canvas.radial_border(part.bounds, ho, 40, Rgb565::new(31, 63, 31), 12, 0, 1)?;
    }
    Ok(PaintOverride::Default)
}

fn seam5_gradient_painter(
    part: PaintPart,
    _props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    if part.role == WidgetPart::Foreground {
        canvas.radial_gradient(
            part.bounds,
            Point::new(15, 15),
            18,
            Rgb565::new(31, 63, 31),
            15,
            Rgb565::new(0, 0, 31),
            0,
            4,
        )?;
        canvas.gradient_border(
            part.bounds,
            Rgb565::new(31, 63, 31),
            Rgb565::new(4, 8, 4),
            GRADIENT_VERTICAL,
            4,
            1,
            15,
        )?;
    }
    Ok(PaintOverride::Default)
}

static SEAM5_PROX_PAINTER: PartPainter = PartPainter(seam5_proximity_painter);
static SEAM5_GRAD_PAINTER: PartPainter = PartPainter(seam5_gradient_painter);

#[derive(Clone, Copy)]
struct Seam5Model {
    inner_taps: u16,
    scaled_taps: u16,
    morph_checked: bool,
    pan_last_dx: i32,
}

#[derive(Clone, Copy, Debug)]
enum Seam5Msg {
    Action(UiAction),
    Pointer(PointerEvent),
}

struct Seam5App;

impl App for Seam5App {
    type Model = Seam5Model;
    type ViewState = ();
    type Msg = Seam5Msg;

    fn update(model: &mut Self::Model, msg: Self::Msg, _now: InstantMs) -> Change {
        match msg {
            Self::Msg::Action(a) => match (a.key.0, a.kind) {
                (11, ActionKind::Activate) => {
                    model.scaled_taps += 1;
                    Change::Unchanged
                }
                (21, ActionKind::Activate) => {
                    model.morph_checked = !model.morph_checked;
                    Change::View
                }
                (71, ActionKind::Activate) => {
                    model.inner_taps += 1;
                    Change::Unchanged
                }
                _ => Change::Unchanged,
            },
            Self::Msg::Pointer(ev) => {
                let bit = match ev.phase {
                    PointerPhase::Down => 1,
                    PointerPhase::Move => 2,
                    PointerPhase::Up => 4,
                    PointerPhase::Cancel => 8,
                };
                SEAM5_EDGE_PAN_PHASES.fetch_or(bit, Ordering::Relaxed);
                model.pan_last_dx = ev.delta.x;
                Change::Unchanged
            }
        }
    }

    fn on_action(_model: &Self::Model, event: UiAction) -> Option<Self::Msg> {
        Some(Self::Msg::Action(event))
    }

    fn on_pointer(_model: &Self::Model, key: Key, ev: PointerEvent) -> Option<Self::Msg> {
        if key == Key(70) {
            Some(Self::Msg::Pointer(ev))
        } else {
            None
        }
    }

    fn view(model: &Self::Model) -> impl Scene {
        let morph_checked = model.morph_checked;
        layout(
            Key(1),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(Rgb565::new(2, 4, 2)),
            move |root| {
                root.column(
                    Key(2),
                    Props::new()
                        .width(Length::Fill(1))
                        .height(Length::Fill(1))
                        .gap(6),
                    move |c| {
                        // Edge-pan container wrapping an inner clickable button (top-left)
                        c.row(
                            Key(70),
                            NodeProps {
                                width: Length::Px(240),
                                height: Length::Px(44),
                                gap: 8,
                                ..NodeProps::new()
                            }
                            .pointer_capture(PointerCaptureMode::LockX),
                            |p| {
                                p.button(
                                    Key(71),
                                    Props::new()
                                        .width(Length::Px(100))
                                        .height(Length::Px(36))
                                        .text(TextRef::Static("Inner"))
                                        .fg(Rgb565::new(31, 63, 31))
                                        .clickable(true)
                                        .focusable(true)
                                        .bg(Rgb565::new(4, 10, 12)),
                                )?;
                                // Radial gradient + gradient border test widget
                                p.row(
                                    Key(50),
                                    NodeProps {
                                        width: Length::Px(50),
                                        height: Length::Px(36),
                                        bg: Some(Rgb565::new(4, 8, 4)),
                                        ..NodeProps::new()
                                    },
                                    |_| Ok(()),
                                )?;
                                p.style_parts(
                                    Key(50),
                                    Button::parts().paint_with(&SEAM5_GRAD_PAINTER).resolved(),
                                )
                            },
                        )?;
                        c.set_edge_pan(Key(70), EdgeMask::LEFT, 24)?;

                        // Corner-morphing checkable button
                        c.leaf(
                            Key(21),
                            NodeKind::Button,
                            NodeProps {
                                width: Length::Px(80),
                                height: Length::Px(40),
                                radius: 20,
                                text: TextRef::Static("Morph"),
                                bg: Some(Rgb565::new(6, 20, 28)),
                                fg: Rgb565::new(31, 63, 31),
                                checked: morph_checked,
                                clickable: true,
                                focusable: true,
                                ..NodeProps::new()
                            }
                            .state_motion_channels(
                                StateMotionMask::PRESSED.union(StateMotionMask::CHECKED),
                                160,
                                Easing::Linear,
                            ),
                        )?;
                        c.style_parts(
                            Key(21),
                            Button::parts()
                                .background(
                                    PartStyle::new()
                                        .on(VisualState::PRESSED, PartStyle::new().radius(6))
                                        .on(VisualState::CHECKED, PartStyle::new().radius(4)),
                                )
                                .resolved(),
                        )?;

                        // Proximity hover sibling row
                        c.row(
                            Key(60),
                            NodeProps {
                                width: Length::Px(200),
                                height: Length::Px(40),
                                gap: 16,
                                ..NodeProps::new()
                            },
                            |row| {
                                row.button(
                                    Key(61),
                                    Props::new()
                                        .width(Length::Px(60))
                                        .height(Length::Px(36))
                                        .text(TextRef::Static("L"))
                                        .fg(Rgb565::new(31, 63, 31))
                                        .clickable(true)
                                        .focusable(true)
                                        .bg(Rgb565::new(4, 8, 10)),
                                )?;
                                row.style_parts(
                                    Key(61),
                                    Button::parts().paint_with(&SEAM5_PROX_PAINTER).resolved(),
                                )?;
                                row.set_proximity_hover(Key(61), 40)?;

                                row.button(
                                    Key(62),
                                    Props::new()
                                        .width(Length::Px(60))
                                        .height(Length::Px(36))
                                        .text(TextRef::Static("R"))
                                        .fg(Rgb565::new(31, 63, 31))
                                        .clickable(true)
                                        .focusable(true)
                                        .bg(Rgb565::new(4, 8, 10)),
                                )?;
                                row.style_parts(
                                    Key(62),
                                    Button::parts().paint_with(&SEAM5_PROX_PAINTER).resolved(),
                                )?;
                                row.set_proximity_hover(Key(62), 40)
                            },
                        )?;

                        // Scaled hit-testing container (`layers` feature)
                        c.row(
                            Key(10),
                            NodeProps {
                                width: Length::Px(100),
                                height: Length::Px(40),
                                bg: Some(Rgb565::new(8, 12, 16)),
                                ..NodeProps::new()
                            },
                            |p| {
                                p.button(
                                    Key(11),
                                    Props::new()
                                        .width(Length::Px(100))
                                        .height(Length::Px(40))
                                        .text(TextRef::Static("Scaled"))
                                        .fg(Rgb565::new(31, 63, 31))
                                        .clickable(true)
                                        .focusable(true)
                                        .bg(Rgb565::new(8, 16, 20)),
                                )
                            },
                        )?;
                        #[cfg(feature = "layers")]
                        c.animate_layer_transform(Key(10), 15, 0, 500)?;
                        #[cfg(feature = "layers")]
                        c.stack(
                            Key(80),
                            NodeProps {
                                width: Length::Px(80),
                                height: Length::Px(14),
                                ..NodeProps::new()
                            },
                            |st| {
                                use liuli::prelude::LayerBlend;
                                st.row(
                                    Key(81),
                                    NodeProps {
                                        width: Length::Px(80),
                                        height: Length::Px(14),
                                        bg: Some(Rgb565::new(20, 40, 6)),
                                        ..NodeProps::new()
                                    },
                                    |_| Ok(()),
                                )?;
                                st.row(
                                    Key(82),
                                    NodeProps {
                                        width: Length::Px(80),
                                        height: Length::Px(14),
                                        ..NodeProps::new()
                                    },
                                    |_| Ok(()),
                                )?;
                                st.decorate(
                                    Key(82),
                                    SurfaceStyle {
                                        layer: Some(Layer {
                                            opacity: 15,
                                            backdrop_radius: 16,
                                            tint_color: Rgb565::new(10, 20, 31),
                                            tint_alpha: 6,
                                            saturation_q3: 14,
                                            noise_alpha: 2,
                                            blend_mode: LayerBlend::PlusLighter,
                                            ..Layer::OPAQUE
                                        }),
                                        ..SurfaceStyle::FLAT
                                    },
                                )
                            },
                        )?;
                        Ok(())
                    },
                )
            },
        )
    }
}

#[test]
fn six_new_engine_seams_radial_morph_proximity_edge_pan_and_scaled_layer() {
    SEAM5_EDGE_PAN_PHASES.store(0, Ordering::Relaxed);
    SEAM5_PROX_LEFT_SEEN.store(false, Ordering::Relaxed);
    SEAM5_PROX_RIGHT_SEEN.store(false, Ordering::Relaxed);

    let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    let mut storage = Storage::new();
    let mut engine = Engine::<Seam5App>::new_in_place(
        &mut storage,
        Seam5Model {
            inner_taps: 0,
            scaled_taps: 0,
            morph_checked: false,
            pan_last_dx: 0,
        },
        font,
        Rect::new(0, 0, 240, 200),
        InstantMs(0),
    )
    .unwrap();

    let mut target = VecTarget::new(240, 200);
    let mut scratch = [0u16; 240 * 8];
    engine.present_sync(&mut target, &mut scratch).unwrap();

    // 1. GradientBorder + RadialGradient rendered on Key(50)
    let r50 = engine
        .active_tree()
        .node_by_key(Key(50))
        .unwrap()
        .layout_rect;
    let top_mid = target.fb[(r50.y as usize) * 240 + (r50.x as usize + r50.w as usize / 2)];
    let bot_mid = target.fb
        [((r50.y + r50.h as i32 - 1) as usize) * 240 + (r50.x as usize + r50.w as usize / 2)];
    assert_ne!(
        top_mid, bot_mid,
        "vertical gradient border should differ top vs bottom"
    );

    // 2. Corner morphing: resting rounded(20) corner pixel at (r21.x + 1, r21.y + 1) matches outer bg,
    //    then once toggled checked (with 4px radius), that pixel is filled by button bg!
    let r21 = engine
        .active_tree()
        .node_by_key(Key(21))
        .unwrap()
        .layout_rect;
    let c21_before = target.fb[((r21.y + 1) as usize) * 240 + (r21.x + 1) as usize];
    assert_eq!(c21_before, Rgb565::new(2, 4, 2).into_storage());
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: rect_center(r21),
            },
            InstantMs(10),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: rect_center(r21),
            },
            InstantMs(20),
            false,
        )
        .unwrap();
    assert!(engine.model().morph_checked);
    engine.try_advance(InstantMs(300), false).unwrap();
    engine.present_sync(&mut target, &mut scratch).unwrap();
    let c21_after = target.fb[((r21.y + 1) as usize) * 240 + (r21.x + 1) as usize];
    assert_eq!(c21_after, Rgb565::new(6, 20, 28).into_storage());

    // 3. Proximity hover in gap between Key(61) and Key(62) wakes both sibling painters
    let r61 = engine
        .active_tree()
        .node_by_key(Key(61))
        .unwrap()
        .layout_rect;
    let r62 = engine
        .active_tree()
        .node_by_key(Key(62))
        .unwrap()
        .layout_rect;
    let gap_mid = Point::new((r61.x + r61.w as i32 + r62.x) / 2, r61.y + 18);
    engine
        .dispatch(
            RawInput::PointerHover {
                id: PointerId(2),
                pos: gap_mid,
            },
            InstantMs(310),
            false,
        )
        .unwrap();
    engine.present_sync(&mut target, &mut scratch).unwrap();
    assert!(SEAM5_PROX_LEFT_SEEN.load(Ordering::Relaxed));
    assert!(SEAM5_PROX_RIGHT_SEEN.load(Ordering::Relaxed));

    // 4. Edge-pan preemption vs inner button tap on Key(70) / Key(71)
    let r71 = engine
        .active_tree()
        .node_by_key(Key(71))
        .unwrap()
        .layout_rect;
    let edge_pt = Point::new(r71.x + 8, r71.y + 18);
    // Quick tap activates inner button Key(71) without waking edge-pan Key(70)
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(3),
                pos: edge_pt,
            },
            InstantMs(320),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(3),
                pos: edge_pt,
            },
            InstantMs(330),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().inner_taps, 1);
    assert_eq!(SEAM5_EDGE_PAN_PHASES.load(Ordering::Relaxed), 0);

    // Rightward drag from left edge past drag threshold preempts Key(71) and drives Key(70)
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(4),
                pos: edge_pt,
            },
            InstantMs(340),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(4),
                pos: Point::new(edge_pt.x + 40, edge_pt.y),
            },
            InstantMs(350),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(4),
                pos: Point::new(edge_pt.x + 56, edge_pt.y),
            },
            InstantMs(360),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().inner_taps, 1);
    assert_eq!(SEAM5_EDGE_PAN_PHASES.load(Ordering::Relaxed) & 0b101, 0b101);
    assert!(engine.model().pan_last_dx >= 50);

    // 5. Scaled layer hit-testing unprojection (`layers` feature): 50% scaled Key(10)/(11)
    #[cfg(feature = "layers")]
    {
        let r11 = engine
            .active_tree()
            .node_by_key(Key(11))
            .unwrap()
            .layout_rect;
        // Outer edge (r11.x + 4) is outside the 50% scaled box centered at r11 center!
        let outer_edge = Point::new(r11.x + 4, r11.y + 20);
        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(5),
                    pos: outer_edge,
                },
                InstantMs(370),
                false,
            )
            .unwrap();
        engine
            .dispatch(
                RawInput::PointerUp {
                    id: PointerId(5),
                    pos: outer_edge,
                },
                InstantMs(380),
                false,
            )
            .unwrap();
        assert_eq!(engine.model().scaled_taps, 0);

        let scaled_center = rect_center(r11);
        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(6),
                    pos: scaled_center,
                },
                InstantMs(390),
                false,
            )
            .unwrap();
        engine
            .dispatch(
                RawInput::PointerUp {
                    id: PointerId(6),
                    pos: scaled_center,
                },
                InstantMs(400),
                false,
            )
            .unwrap();
        assert_eq!(engine.model().scaled_taps, 1);

        // Backdrop grading (r=16, saturation_q3=14, noise_alpha=2, PlusLighter) modified pixels vs base stripe
        let r82 = engine
            .active_tree()
            .node_by_key(Key(82))
            .unwrap()
            .layout_rect;
        let base_raw = Rgb565::new(20, 40, 6).into_storage();
        let p0 = target.fb[(r82.y as usize) * 240 + (r82.x as usize + 10)];
        let p1 = target.fb[(r82.y as usize + 5) * 240 + (r82.x as usize + 23)];
        assert_ne!(p0, base_raw);
        assert_ne!(
            p0, p1,
            "noise_alpha + PlusLighter backdrop should vary spatially"
        );
    }
}

#[test]
fn modal_with_isolating_layer_dims_pixels_outside_modal_bounds() {
    use liuli::core::effects::{Layer, SurfaceStyle};

    struct ModalScrimApp;
    impl App for ModalScrimApp {
        type Model = bool;
        type ViewState = ();
        type Msg = ();
        fn update(_: &mut Self::Model, _: Self::Msg, _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
            None
        }
        fn view(open: &Self::Model) -> impl Scene {
            let open = *open;
            layout(
                Key(1),
                Props::new()
                    .size(Length::Px(120), Length::Px(80))
                    .bg(Rgb565::new(30, 60, 30)),
                move |ui| {
                    if open {
                        ui.modal(
                            Key(2),
                            NodeProps {
                                width: Length::Px(40),
                                height: Length::Px(30),
                                bg: Some(Rgb565::new(0, 0, 0)),
                                overlay_color: Rgb565::new(0, 0, 0),
                                overlay_alpha: 8,
                                ..NodeProps::new()
                            },
                            |_| Ok(()),
                        )?;
                        ui.decorate(
                            Key(2),
                            SurfaceStyle {
                                layer: Some(Layer {
                                    opacity: 12,
                                    ..Layer::OPAQUE
                                }),
                                ..SurfaceStyle::FLAT
                            },
                        )?;
                        ui.set_offset(Key(2), 40, 25)?;
                    }
                    Ok(())
                },
            )
        }
    }

    let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    let mut s_plain = Storage::new();
    let mut e_plain = Engine::<ModalScrimApp>::new_in_place(
        &mut s_plain,
        false,
        font,
        Rect::new(0, 0, 120, 80),
        InstantMs(0),
    )
    .unwrap();
    let mut t_plain = VecTarget::new(120, 80);
    let mut scratch = vec![0u16; 120 * 16];
    e_plain.present_sync(&mut t_plain, &mut scratch).unwrap();

    let mut s_modal = Storage::new();
    let mut e_modal = Engine::<ModalScrimApp>::new_in_place(
        &mut s_modal,
        true,
        font,
        Rect::new(0, 0, 120, 80),
        InstantMs(0),
    )
    .unwrap();
    let mut t_modal = VecTarget::new(120, 80);
    e_modal.present_sync(&mut t_modal, &mut scratch).unwrap();

    let mr = e_modal
        .active_tree()
        .node_by_key(Key(2))
        .unwrap()
        .layout_rect;
    assert!(mr.w == 40 && mr.h == 30 && mr.x > 0 && mr.y > 0);
    // Corner pixel at (2, 2) is outside centered modal bounds and must still be dimmed by scrim.
    assert_ne!(
        t_modal.fb[2 * 120 + 2],
        t_plain.fb[2 * 120 + 2],
        "modal fullscreen scrim must dim pixels outside isolating modal layer"
    );
}

#[test]
fn custom_icon_painter_renders_inside_button_slot_alongside_builtin_icons() {
    fn paint_custom_diamond(
        bounds: Rect,
        color: Rgb565,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let inset = bounds.inset(2, 2, 2, 2);
        canvas.fill(inset, color)
    }

    struct IconApp;
    impl App for IconApp {
        type Model = ();
        type ViewState = ();
        type Msg = ();

        fn view(_: &()) -> impl Scene {
            let custom_parts = Button::parts().icon(
                PartStyle::new()
                    .size(14, 14)
                    .gap(4)
                    .solid(Rgb565::new(0, 63, 0))
                    .painter(IconPainter(paint_custom_diamond)),
            );
            layout(
                Key(1),
                Props::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .bg(Rgb565::new(0, 0, 0)),
                move |ui| {
                    ui.column(
                        Key(2),
                        Props::new()
                            .size(Length::Fill(1), Length::Fill(1))
                            .padding(EdgeInsets::all(4))
                            .gap(4),
                        move |col| {
                            col.button(
                                Key(3),
                                Props::new()
                                    .size(Length::Px(100), Length::Px(28))
                                    .bg(Rgb565::new(2, 4, 6))
                                    .fg(Rgb565::new(31, 63, 31))
                                    .icon(IconKind::Custom)
                                    .with_parts(custom_parts)
                                    .text(TextRef::Static("Go")),
                            )?;
                            col.button(
                                Key(4),
                                Props::new()
                                    .size(Length::Px(100), Length::Px(28))
                                    .bg(Rgb565::new(2, 4, 6))
                                    .fg(Rgb565::new(31, 63, 31))
                                    .icon(IconKind::Plus)
                                    .with_parts(
                                        Button::parts()
                                            .icon(PartStyle::new().solid(Rgb565::new(31, 0, 0))),
                                    )
                                    .text(TextRef::Static("Add")),
                            )
                        },
                    )
                },
            )
        }

        fn update(_: &mut (), _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }

        fn on_action(_: &(), _: UiAction) -> Option<()> {
            None
        }
    }

    let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    let mut storage = Storage::new();
    let mut engine = Engine::<IconApp>::new_in_place(
        &mut storage,
        (),
        font,
        Rect::new(0, 0, 120, 80),
        InstantMs(0),
    )
    .unwrap();
    let mut target = VecTarget::new(120, 80);
    let mut scratch = vec![0u16; 120 * 16];
    engine.present_sync(&mut target, &mut scratch).unwrap();

    let b_custom = engine
        .active_tree()
        .node_by_key(Key(3))
        .unwrap()
        .layout_rect;
    let green = liuli::core::geometry::rgb565_to_u16(Rgb565::new(0, 63, 0));
    let mut green_pixels = 0usize;
    for y in b_custom.y..b_custom.y + b_custom.h as i32 {
        for x in b_custom.x..b_custom.x + b_custom.w as i32 {
            if target.fb[y as usize * 120 + x as usize] == green {
                green_pixels += 1;
            }
        }
    }
    assert_eq!(
        green_pixels, 100,
        "14x14 icon inset by 2px must render 10x10 = 100 custom icon pixels"
    );

    let b_plus = engine
        .active_tree()
        .node_by_key(Key(4))
        .unwrap()
        .layout_rect;
    let red = liuli::core::geometry::rgb565_to_u16(Rgb565::new(31, 0, 0));
    let mut red_pixels = 0usize;
    for y in b_plus.y..b_plus.y + b_plus.h as i32 {
        for x in b_plus.x..b_plus.x + b_plus.w as i32 {
            if target.fb[y as usize * 120 + x as usize] == red {
                red_pixels += 1;
            }
        }
    }
    assert!(
        red_pixels > 0,
        "built-in IconKind::Plus button must continue rendering normally"
    );
}
