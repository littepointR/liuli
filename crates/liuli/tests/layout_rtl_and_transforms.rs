use core::sync::atomic::{AtomicI32, Ordering};
use liuli::prelude::*;

const SETTINGS_LF4: &[u8] = include_bytes!("assets/body16.lf4");

fn fonts() -> FontSet<'static> {
    FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).expect("valid font"))
}

#[cfg(all(feature = "layers", feature = "surfaces"))]
use core::convert::Infallible;
#[cfg(all(feature = "layers", feature = "surfaces"))]
use embedded_graphics_core::Pixel;
#[cfg(all(feature = "layers", feature = "surfaces"))]
use embedded_graphics_core::draw_target::DrawTarget;
#[cfg(all(feature = "layers", feature = "surfaces"))]
use embedded_graphics_core::geometry::{OriginDimensions, Size as EgSize};
#[cfg(all(feature = "layers", feature = "surfaces"))]
use embedded_graphics_core::pixelcolor::Rgb565;

#[cfg(all(feature = "layers", feature = "surfaces"))]
struct NullTarget(Size);

#[cfg(all(feature = "layers", feature = "surfaces"))]
impl OriginDimensions for NullTarget {
    fn size(&self) -> EgSize {
        EgSize::new(self.0.width, self.0.height)
    }
}

#[cfg(all(feature = "layers", feature = "surfaces"))]
impl DrawTarget for NullTarget {
    type Color = Rgb565;
    type Error = Infallible;
    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let _ = pixels.into_iter().count();
        Ok(())
    }
    fn fill_contiguous<I>(
        &mut self,
        _area: &embedded_graphics_core::primitives::Rectangle,
        colors: I,
    ) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Self::Color>,
    {
        let _ = colors.into_iter().count();
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 1. CustomContainer inside ScrollY: no accumulated offset drift on relayout
// ---------------------------------------------------------------------------

struct CustomScrollApp;

impl App for CustomScrollApp {
    type Model = ();
    type ViewState = ();
    type Msg = ();

    fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
        None
    }

    fn update(_: &mut Self::Model, _: Self::Msg, _: InstantMs) -> Change {
        Change::Unchanged
    }

    fn layout_custom(
        _: &Self::Model,
        key: Key,
        child_sizes: &[Size],
        _available: Size,
        out_rects: &mut [Rect],
    ) -> Size {
        if key == Key(3) && !child_sizes.is_empty() {
            out_rects[0] = Rect::new(8, 4, child_sizes[0].width, child_sizes[0].height);
            return Size::new(160, 180);
        }
        Size::zero()
    }

    fn view(_: &Self::Model) -> impl Scene {
        layout(
            Key(1),
            Props::new().width(Length::Fill(1)).height(Length::Fill(1)),
            |root| {
                root.scroll_y(
                    Key(2),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Fill(1))
                        .scroll_policy(ScrollPolicy::FREE),
                    |sv| {
                        sv.custom_container(
                            Key(3),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(180)),
                            |cc| {
                                cc.label(
                                    Key(10),
                                    Props::new()
                                        .width(Length::Px(60))
                                        .height(Length::Px(24))
                                        .text(TextRef::Static("Item")),
                                )?;
                                cc.set_offset(Key(10), 12, 0)
                            },
                        )
                    },
                )
            },
        )
    }
}

#[test]
fn custom_container_in_scroll_y_preserves_child_offset_across_scroll_steps() {
    let mut storage = Storage::new();
    let mut engine = Engine::<CustomScrollApp>::new_in_place_with_profile(
        &mut storage,
        (),
        fonts(),
        Rect::new(0, 0, 160, 80),
        InstantMs(0),
        InputProfile::DESKTOP,
    )
    .unwrap();

    let x0 = engine
        .active_tree()
        .node_by_key(Key(10))
        .unwrap()
        .layout_rect
        .x;
    let y0 = engine
        .active_tree()
        .node_by_key(Key(10))
        .unwrap()
        .layout_rect
        .y;
    assert_eq!(x0, 20);
    assert_eq!(y0, 4);

    for step in 1..=5i16 {
        engine
            .dispatch(
                RawInput::PointerWheel {
                    pos: Point::new(80, 40),
                    delta: Point::new(0, 10),
                },
                InstantMs(u64::from(step as u16) * 16),
                false,
            )
            .unwrap();
        let node = engine.active_tree().node_by_key(Key(10)).unwrap();
        assert_eq!(
            node.layout_rect.x, 20,
            "step={step}: scroll relayout must not accumulate offset_x"
        );
        assert_eq!(node.layout_rect.y, 4 - i32::from(step) * 10);
    }
}

// ---------------------------------------------------------------------------
// 2. unbounded_clip escape & per-edge FocusOutline clamping
// ---------------------------------------------------------------------------

static UNBOUNDED_TAPPED: AtomicI32 = AtomicI32::new(0);

struct ClipApp;

impl App for ClipApp {
    type Model = ();
    type ViewState = ();
    type Msg = Key;

    fn on_action(_: &Self::Model, a: UiAction) -> Option<Self::Msg> {
        matches!(a.kind, ActionKind::Activate).then_some(a.key)
    }

    fn update(_: &mut Self::Model, k: Key, _: InstantMs) -> Change {
        if k == Key(11) {
            UNBOUNDED_TAPPED.fetch_add(1, Ordering::SeqCst);
        }
        Change::Unchanged
    }

    fn view(_: &Self::Model) -> impl Scene {
        layout(
            Key(1),
            Props::new().width(Length::Fill(1)).height(Length::Fill(1)),
            |root| {
                root.column(
                    Key(3),
                    Props::new()
                        .width(Length::Px(100))
                        .height(Length::Px(90))
                        .gap(8),
                    |col| {
                        col.button(
                            Key(10),
                            Props::new()
                                .width(Length::Px(100))
                                .height(Length::Px(24))
                                .focusable(true)
                                .clickable(true)
                                .text(TextRef::Static("Clipped")),
                        )?;
                        col.set_offset(Key(10), 20, 0)?;
                        col.leaf(
                            Key(11),
                            NodeKind::Button,
                            NodeProps::new()
                                .width(Length::Px(100))
                                .height(Length::Px(24))
                                .focusable(true)
                                .clickable(true)
                                .unbounded_clip(true)
                                .text(TextRef::Static("Escape")),
                        )?;
                        col.set_offset(Key(11), 20, 0)?;
                        col.leaf(
                            Key(12),
                            NodeKind::Button,
                            NodeProps {
                                focus_ring: FocusRingStyle {
                                    offset: 4,
                                    width: 2,
                                    ..FocusRingStyle::DEFAULT
                                },
                                ..NodeProps::new()
                                    .width(Length::Px(60))
                                    .height(Length::Px(22))
                                    .focusable(true)
                                    .clickable(true)
                                    .text(TextRef::Static("Edge"))
                            },
                        )
                    },
                )
            },
        )
    }
}

#[test]
fn unbounded_clip_escapes_ordinary_column_and_focus_outline_clamps_per_edge() {
    UNBOUNDED_TAPPED.store(0, Ordering::SeqCst);
    let mut storage = Storage::new();
    let mut engine = Engine::<ClipApp>::new_in_place_with_profile(
        &mut storage,
        (),
        fonts(),
        Rect::new(0, 0, 200, 120),
        InstantMs(0),
        InputProfile::DESKTOP,
    )
    .unwrap();

    let n10 = engine.active_tree().node_by_key(Key(10)).unwrap();
    let n11 = engine.active_tree().node_by_key(Key(11)).unwrap();
    assert_eq!(
        n10.clip_rect.w, 100,
        "ordinary child stays clipped by Column"
    );
    if cfg!(any(
        feature = "overlays",
        feature = "surfaces",
        feature = "interactions"
    )) {
        assert!(
            n11.clip_rect.right64() >= 180,
            "unbounded child escapes Column clip"
        );

        // Tap shifted Key(11) at x = 110 (inside [20..120], outside Column [0..100]).
        let y11 = n11.layout_rect.y + 12;
        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(0),
                    pos: Point::new(110, y11),
                },
                InstantMs(16),
                false,
            )
            .unwrap();
        engine
            .dispatch(
                RawInput::PointerUp {
                    id: PointerId(0),
                    pos: Point::new(110, y11),
                },
                InstantMs(32),
                false,
            )
            .unwrap();
        assert_eq!(UNBOUNDED_TAPPED.load(Ordering::SeqCst), 1);
    }

    // Key(12) touches x=0 on the left, but has room on top/right/bottom -> per-edge FocusOutline expands!
    let n12 = engine.active_tree().node_by_key(Key(12)).unwrap();
    let outline = engine.active_tree().focus_outline(Key(12)).unwrap();
    assert_eq!(outline.bounds.x, 0);
    assert!(
        outline.outer > 0,
        "left-edge contact must not collapse top/right/bottom ring"
    );
    assert!(outline.bounds.w > n12.layout_rect.w);
    assert!(outline.bounds.h > n12.layout_rect.h);
}

// ---------------------------------------------------------------------------
// 3. ScrollPolicy::bounce_px overscrolls and rebounds smoothly
// ---------------------------------------------------------------------------

struct BounceApp;

impl App for BounceApp {
    type Model = ();
    type ViewState = ();
    type Msg = ();

    fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
        None
    }

    fn update(_: &mut Self::Model, _: Self::Msg, _: InstantMs) -> Change {
        Change::Unchanged
    }

    fn view(_: &Self::Model) -> impl Scene {
        layout(
            Key(1),
            Props::new().width(Length::Fill(1)).height(Length::Fill(1)),
            |root| {
                root.scroll_y(
                    Key(2),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Fill(1))
                        .scroll_policy(ScrollPolicy::FREE.with_bounce(24)),
                    |sv| {
                        sv.label(
                            Key(10),
                            Props::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(220))
                                .text(TextRef::Static("Tall")),
                        )
                    },
                )
            },
        )
    }
}

#[test]
fn scroll_policy_bounce_overscrolls_and_rebounds_to_rest() {
    let mut storage = Storage::new();
    let mut engine = Engine::<BounceApp>::new_in_place_with_profile(
        &mut storage,
        (),
        fonts(),
        Rect::new(0, 0, 160, 100),
        InstantMs(0),
        InputProfile::TOUCH_ONLY,
    )
    .unwrap();

    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(0),
                pos: Point::new(80, 20),
            },
            InstantMs(10),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(0),
                pos: Point::new(80, 50),
            },
            InstantMs(26),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(0),
                pos: Point::new(80, 80),
            },
            InstantMs(42),
            false,
        )
        .unwrap();

    let overscrolled = engine.active_tree().node_by_key(Key(2)).unwrap().scroll_y;
    assert!(
        overscrolled < 0 && overscrolled >= -24,
        "expected negative bounce overscroll within [-24, 0), got {overscrolled}"
    );

    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(0),
                pos: Point::new(80, 80),
            },
            InstantMs(58),
            false,
        )
        .unwrap();

    let mut settled = overscrolled;
    for step in 1..=60 {
        let _ = engine
            .try_advance(InstantMs(58 + step * 16), false)
            .unwrap();
        settled = engine.active_tree().node_by_key(Key(2)).unwrap().scroll_y;
        if settled == 0
            && engine.next_wakeup(InstantMs(58 + step * 16), false) == NextWakeup::OnEvent
        {
            break;
        }
    }
    assert_eq!(settled, 0, "overscroll must rebound cleanly back to rest 0");
}

// ---------------------------------------------------------------------------
// 4. Scaled Layer hit-test, local delta scaling & Mask::Circular rejection
// ---------------------------------------------------------------------------

#[cfg(all(feature = "layers", feature = "surfaces"))]
mod layer_test {
    use super::*;

    static LAST_LOCAL_DELTA_X: AtomicI32 = AtomicI32::new(i32::MIN);
    static MASKED_TAPS: AtomicI32 = AtomicI32::new(0);

    pub(super) struct ScaledApp;

    impl App for ScaledApp {
        type Model = ();
        type ViewState = ();
        type Msg = (Key, i32);

        fn on_pointer(_: &Self::Model, key: Key, ev: PointerEvent) -> Option<Self::Msg> {
            (key == Key(10) && matches!(ev.phase, PointerPhase::Move)).then_some((key, ev.delta.x))
        }

        fn on_action(_: &Self::Model, act: UiAction) -> Option<Self::Msg> {
            (act.key == Key(20) && matches!(act.kind, ActionKind::Activate)).then_some((act.key, 1))
        }

        fn update(_: &mut Self::Model, (key, val): Self::Msg, _: InstantMs) -> Change {
            if key == Key(10) {
                LAST_LOCAL_DELTA_X.store(val, Ordering::SeqCst);
            } else if key == Key(20) {
                MASKED_TAPS.fetch_add(1, Ordering::SeqCst);
            }
            Change::Unchanged
        }

        fn paint_override(
            _: &Self::Model,
            _: Key,
            _: NodeKind,
            _: &StoredProps,
            _: PaintState,
            _: &mut WidgetCanvas<'_>,
        ) -> Result<PaintOverride, BuildError> {
            Ok(PaintOverride::Default)
        }

        fn view(_: &Self::Model) -> impl Scene {
            layout(
                Key(1),
                Props::new().width(Length::Fill(1)).height(Length::Fill(1)),
                |root| {
                    root.column(
                        Key(2),
                        Props::new().width(Length::Px(200)).height(Length::Px(140)),
                        |col| {
                            col.column(
                                Key(3),
                                Props::new().width(Length::Px(120)).height(Length::Px(80)),
                                |panel| {
                                    panel.custom(
                                        Key(10),
                                        NodeProps::new()
                                            .width(Length::Px(120))
                                            .height(Length::Px(80))
                                            .input(InputSpec::CANVAS_2D),
                                    )
                                },
                            )?;
                            col.animate_layer_transform(Key(3), 15, 0, 500)?;
                            col.button(
                                Key(20),
                                Props::new()
                                    .width(Length::Px(60))
                                    .height(Length::Px(60))
                                    .focusable(true)
                                    .clickable(true)
                                    .text(TextRef::Static("Circle")),
                            )?;
                            col.decorate(Key(20), SurfaceStyle::FLAT.reveal(500, 500, 15))
                        },
                    )
                },
            )
        }
    }

    #[test]
    pub fn scaled_layer_hit_test_local_delta_and_circular_mask_rejection() {
        LAST_LOCAL_DELTA_X.store(i32::MIN, Ordering::SeqCst);
        MASKED_TAPS.store(0, Ordering::SeqCst);
        let mut storage = Storage::new();
        let mut engine = Engine::<ScaledApp>::new_in_place_with_profile(
            &mut storage,
            (),
            fonts(),
            Rect::new(0, 0, 200, 140),
            InstantMs(0),
            InputProfile::TOUCH_ONLY,
        )
        .unwrap();
        let mut target = NullTarget(Size::new(200, 140));
        let mut scratch = [0u16; 200 * 8];
        engine.present_sync(&mut target, &mut scratch).unwrap();

        // Key(3) is 120x80 at (0,0), scaled 500 permille around its center (60,40), so visible [30..90, 20..60].
        // Pointer down at (60,40) then move +10px -> (70,40): local delta must scale 2x to +20!
        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(0),
                    pos: Point::new(60, 40),
                },
                InstantMs(16),
                false,
            )
            .unwrap();
        engine
            .dispatch(
                RawInput::PointerMove {
                    id: PointerId(0),
                    pos: Point::new(70, 40),
                },
                InstantMs(32),
                false,
            )
            .unwrap();
        assert_eq!(LAST_LOCAL_DELTA_X.load(Ordering::SeqCst), 20);
        engine
            .dispatch(
                RawInput::PointerUp {
                    id: PointerId(0),
                    pos: Point::new(70, 40),
                },
                InstantMs(48),
                false,
            )
            .unwrap();

        // Key(20) is 60x60 below Key(3) at y=80..140, center (30, 110), circular mask radius 15px.
        let corner = Point::new(4, 84);
        let center = Point::new(30, 110);
        for (idx, pt) in [corner, center].into_iter().enumerate() {
            let base = 64 + (idx as u64) * 32;
            engine
                .dispatch(
                    RawInput::PointerDown {
                        id: PointerId(1),
                        pos: pt,
                    },
                    InstantMs(base),
                    false,
                )
                .unwrap();
            engine
                .dispatch(
                    RawInput::PointerUp {
                        id: PointerId(1),
                        pos: pt,
                    },
                    InstantMs(base + 16),
                    false,
                )
                .unwrap();
        }
        assert_eq!(MASKED_TAPS.load(Ordering::SeqCst), 1);
    }
}

// ---------------------------------------------------------------------------
// 5. Inherited LayoutDir::Rtl & CLDR 6-category PluralForm
// ---------------------------------------------------------------------------

struct RtlModel {
    slider: i16,
    toggled: bool,
}

struct RtlApp;

impl App for RtlApp {
    type Model = RtlModel;
    type ViewState = ();
    type Msg = UiAction;

    fn on_action(_: &Self::Model, a: UiAction) -> Option<Self::Msg> {
        Some(a)
    }

    fn update(m: &mut Self::Model, act: UiAction, _: InstantMs) -> Change {
        match act.kind {
            ActionKind::SetValue(v) if act.key == Key(20) => {
                m.slider = v;
                Change::View
            }
            ActionKind::Toggle if act.key == Key(22) => {
                m.toggled = !m.toggled;
                Change::View
            }
            _ => Change::Unchanged,
        }
    }

    fn view(m: &Self::Model) -> impl Scene {
        let val = m.slider;
        let chk = m.toggled;
        layout(
            Key(1),
            Props::new()
                .width(Length::Fill(1))
                .height(Length::Fill(1))
                .dir(LayoutDir::Rtl),
            move |root| {
                root.column(
                    Key(2),
                    Props::new()
                        .width(Length::Fill(1))
                        .height(Length::Fill(1))
                        .gap(6),
                    |col| {
                        col.row(
                            Key(3),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(28))
                                .gap(4),
                            |row| {
                                row.button(
                                    Key(10),
                                    Props::new()
                                        .input(InputSpec::READ_ONLY)
                                        .width(Length::Px(40))
                                        .height(Length::Px(24))
                                        .text(TextRef::Static("A")),
                                )?;
                                row.button(
                                    Key(11),
                                    Props::new()
                                        .input(InputSpec::READ_ONLY)
                                        .width(Length::Px(40))
                                        .height(Length::Px(24))
                                        .text(TextRef::Static("B")),
                                )?;
                                row.button(
                                    Key(12),
                                    Props::new()
                                        .input(InputSpec::READ_ONLY)
                                        .width(Length::Px(40))
                                        .height(Length::Px(24))
                                        .text(TextRef::Static("C")),
                                )
                            },
                        )?;
                        col.slider(
                            Key(20),
                            Props::new()
                                .width(Length::Px(120))
                                .height(Length::Px(24))
                                .range(0, 100, 10)
                                .value(val)
                                .input(InputSpec::LINEAR_X),
                        )?;
                        col.progress_bar(
                            Key(21),
                            NodeProps::new()
                                .width(Length::Px(120))
                                .height(Length::Px(12))
                                .range(0, 100, 1)
                                .value(val),
                        )?;
                        col.toggle(
                            Key(22),
                            NodeProps::new()
                                .width(Length::Px(48))
                                .height(Length::Px(24))
                                .checked(chk)
                                .input(InputSpec::TRIGGER),
                        )
                    },
                )
            },
        )
    }
}

#[test]
fn inherited_rtl_mirrors_containers_controls_insets_and_cldr_plurals() {
    let mut storage = Storage::new();
    let mut engine = Engine::<RtlApp>::new_in_place_with_profile(
        &mut storage,
        RtlModel {
            slider: 20,
            toggled: true,
        },
        fonts(),
        Rect::new(0, 0, 200, 140),
        InstantMs(0),
        InputProfile::HYBRID,
    )
    .unwrap();

    // Row [A, B, C] laid out right-to-left starting from x = 200
    let a = engine
        .active_tree()
        .node_by_key(Key(10))
        .unwrap()
        .layout_rect;
    let b = engine
        .active_tree()
        .node_by_key(Key(11))
        .unwrap()
        .layout_rect;
    let c = engine
        .active_tree()
        .node_by_key(Key(12))
        .unwrap()
        .layout_rect;
    assert_eq!(a.right64(), 200);
    assert_eq!(b.right64(), i64::from(a.x) - 4);
    assert_eq!(c.right64(), i64::from(b.x) - 4);

    // Slider & ProgressBar & Toggle aligned on right side of Column under inherited RTL
    let sl = engine.active_tree().node_by_key(Key(20)).unwrap();
    assert!(sl.props.is_rtl());
    assert_eq!(sl.layout_rect.right64(), 200);

    // Tapping near the RIGHT edge of RTL slider sets min (0); LEFT edge sets max (100)!
    let sy = sl.layout_rect.y + 12;
    let s_right = sl.layout_rect.right64() as i32 - 4;
    let s_left = sl.layout_rect.x + 4;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(0),
                pos: Point::new(s_right, sy),
            },
            InstantMs(16),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().slider, 0);
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(0),
                pos: Point::new(s_right, sy),
            },
            InstantMs(32),
            false,
        )
        .unwrap();

    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(0),
                pos: Point::new(s_left, sy),
            },
            InstantMs(48),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().slider, 100);
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(0),
                pos: Point::new(s_left, sy),
            },
            InstantMs(64),
            false,
        )
        .unwrap();

    // Activate edit on RTL Slider and press NavDir::Right -> decrements; NavDir::Left -> increments!
    engine
        .dispatch(RawInput::Activate, InstantMs(80), false)
        .unwrap();
    engine
        .dispatch(RawInput::Nav(NavDir::Right), InstantMs(96), false)
        .unwrap();
    assert_eq!(engine.model().slider, 90);
    engine
        .dispatch(RawInput::Nav(NavDir::Left), InstantMs(112), false)
        .unwrap();
    assert_eq!(engine.model().slider, 100);

    // Logical insets & CLDR Plurals
    assert_eq!(
        EdgeInsets::inline(4, 1, 12, 2, LayoutDir::Rtl),
        EdgeInsets {
            top: 1,
            right: 4,
            bottom: 2,
            left: 12,
        }
    );
    assert_eq!(locale_layout_dir("ar-SA"), LayoutDir::Rtl);
    assert_eq!(locale_layout_dir("he"), LayoutDir::Rtl);
    assert_eq!(locale_layout_dir("en-US"), LayoutDir::Ltr);

    assert_eq!(plural_for_locale("ar-EG", 0), PluralForm::Zero);
    assert_eq!(plural_for_locale("ar-EG", 1), PluralForm::One);
    assert_eq!(plural_for_locale("ar-EG", 2), PluralForm::Two);
    assert_eq!(plural_for_locale("ar-EG", 5), PluralForm::Few);
    assert_eq!(plural_for_locale("ar-EG", 15), PluralForm::Many);
    assert_eq!(plural_for_locale("ar-EG", 100), PluralForm::Other);
    assert_eq!(plural_for_locale("ru_RU", 1), PluralForm::One);
    assert_eq!(plural_for_locale("ru_RU", 3), PluralForm::Few);
    assert_eq!(plural_for_locale("ru_RU", 12), PluralForm::Many);
}

#[test]
fn rtl_scroll_x_wheel_and_tab_bar_reveal_work_across_clip_and_tools() {
    use liuli::core::view::TabLayout;
    struct RtlScrollModel {
        active_tab: u32,
    }
    struct RtlScrollApp;
    impl App for RtlScrollApp {
        type Model = RtlScrollModel;
        type ViewState = ();
        type Msg = u32;

        fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
            match action.kind {
                ActionKind::Activate if (20..=23).contains(&action.key.0) => Some(action.key.0),
                _ => None,
            }
        }

        fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
            m.active_tab = msg;
            Change::View
        }

        fn view(m: &Self::Model) -> impl Scene {
            layout(
                Key(1),
                Props::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .dir(LayoutDir::Rtl),
                |ui| {
                    ui.scroll_y(
                        Key(2),
                        NodeProps::new()
                            .size(Length::Fill(1), Length::Fill(1))
                            .gap(6),
                        |sy| {
                            sy.tab_bar(
                                Key(10),
                                TabLayout::Scroll,
                                NodeProps::new()
                                    .width(Length::Fill(1))
                                    .height(Length::Content)
                                    .gap(4),
                                |bar| {
                                    for id in 20..=23u32 {
                                        bar.leaf(
                                            Key(id),
                                            NodeKind::Tab,
                                            NodeProps::new()
                                                .width(Length::Px(56))
                                                .height(Length::Px(24))
                                                .text(TextRef::Static("Tab"))
                                                .checked(m.active_tab == id)
                                                .focusable(true)
                                                .clickable(true),
                                        )?;
                                    }
                                    bar.button(
                                        Key(29),
                                        Props::new()
                                            .input(InputSpec::READ_ONLY)
                                            .size(Length::Px(32), Length::Px(24))
                                            .focusable(true),
                                    )
                                },
                            )?;
                            sy.scroll_x(
                                Key(30),
                                NodeProps::new()
                                    .width(Length::Fill(1))
                                    .height(Length::Px(40))
                                    .gap(4),
                                |sx| {
                                    for id in 31..=35u32 {
                                        sx.button(
                                            Key(id),
                                            Props::new()
                                                .size(Length::Px(50), Length::Px(30))
                                                .focusable(true)
                                                .clickable(true),
                                        )?;
                                    }
                                    Ok(())
                                },
                            )
                        },
                    )
                },
            )
        }
    }

    let mut storage = Storage::new();
    let mut engine = Engine::<RtlScrollApp>::new_in_place_with_profile(
        &mut storage,
        RtlScrollModel { active_tab: 20 },
        fonts(),
        Rect::new(0, 0, 160, 120),
        InstantMs(0),
        InputProfile::DESKTOP,
    )
    .unwrap();

    // 1. RTL inline trailing tool Key(29) sits on the left and must not overlap tab viewport.
    let tool = engine
        .active_tree()
        .node_by_key(Key(29))
        .unwrap()
        .layout_rect;
    let first_tab = engine
        .active_tree()
        .node_by_key(Key(20))
        .unwrap()
        .layout_rect;
    assert!(tool.right64() <= first_tab.x as i64);

    // 2. Navigate through offscreen tabs in RTL TabBar -> reveal increases scroll_y smoothly.
    assert_eq!(engine.focus().focused_key(), Some(Key(20)));
    for _ in 0..3 {
        engine
            .dispatch(RawInput::Nav(NavDir::Next), InstantMs(10), false)
            .unwrap();
    }
    assert!(
        engine.active_tree().node_by_key(Key(10)).unwrap().scroll_y > 0,
        "RTL TabBar should scroll positive offset to reveal leftmost tabs"
    );

    // 3. RTL ScrollX wheel with leftward delta (dx < 0) scrolls positive (moving right to reveal left content).
    let sx_pt = {
        let r = engine
            .active_tree()
            .node_by_key(Key(30))
            .unwrap()
            .layout_rect;
        Point::new(r.x + 20, r.y + 10)
    };
    engine
        .dispatch(
            RawInput::PointerWheel {
                pos: sx_pt,
                delta: Point::new(-24, 0),
            },
            InstantMs(20),
            false,
        )
        .unwrap();
    assert!(engine.active_tree().node_by_key(Key(30)).unwrap().scroll_y > 0);
}
