use core::convert::Infallible;
use core::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use embedded_graphics_core::Pixel;
use embedded_graphics_core::draw_target::DrawTarget;
use embedded_graphics_core::geometry::{OriginDimensions, Size as EgSize};
use embedded_graphics_core::pixelcolor::Rgb565;
use liuli::prelude::*;

struct NullSink;
impl OriginDimensions for NullSink {
    fn size(&self) -> EgSize {
        EgSize::new(200, 120)
    }
}
impl DrawTarget for NullSink {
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

const SETTINGS_LF4: &[u8] = include_bytes!("assets/body16.lf4");

fn fonts() -> FontSet<'static> {
    FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).expect("valid font"))
}

// ---------------------------------------------------------------------------
// 1. FocusScope (ScopeCycle / ScopeDirectionalExit) + Content-Space ScrollY
// ---------------------------------------------------------------------------

struct ScopeModel {
    panel_scope: FocusScope,
    active_tab: u8,
}

struct ScopeApp;

impl App for ScopeApp {
    type Model = ScopeModel;
    type ViewState = ();
    type Msg = u8;

    fn is_tab_key(key: Key) -> bool {
        matches!(key.0, 11 | 12)
    }

    fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
        if action.kind == ActionKind::Activate && matches!(action.key.0, 11 | 12) {
            Some((action.key.0 - 11) as u8)
        } else {
            None
        }
    }

    fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
        if m.active_tab != msg {
            m.active_tab = msg;
            Change::View
        } else {
            Change::Unchanged
        }
    }

    fn view(m: &Self::Model) -> impl Scene {
        let panel_scope = m.panel_scope;
        let active_tab = m.active_tab;
        layout(
            Key(1),
            Props::new().width(Length::Fill(1)).height(Length::Fill(1)),
            move |root| {
                root.column(
                    Key(2),
                    Props::new()
                        .width(Length::Fill(1))
                        .height(Length::Fill(1))
                        .gap(4),
                    |col| {
                        col.tab_bar(
                            Key(10),
                            liuli::core::view::TabLayout::Scroll,
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(28))
                                .gap(8),
                            |bar| {
                                bar.leaf(
                                    Key(11),
                                    NodeKind::Tab,
                                    NodeProps::new()
                                        .width(Length::Px(70))
                                        .height(Length::Px(24))
                                        .focusable(true)
                                        .checked(active_tab == 0)
                                        .text(TextRef::Static("Tab0")),
                                )?;
                                bar.leaf(
                                    Key(12),
                                    NodeKind::Tab,
                                    NodeProps::new()
                                        .width(Length::Px(70))
                                        .height(Length::Px(24))
                                        .focusable(true)
                                        .checked(active_tab == 1)
                                        .text(TextRef::Static("Tab1")),
                                )
                            },
                        )?;
                        let tab_key = if active_tab == 0 { Key(11) } else { Key(12) };
                        col.tab_panel(
                            Key(20),
                            tab_key,
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(100))
                                .focus_scope(panel_scope),
                            |panel| {
                                panel.scroll_y(
                                    Key(30),
                                    NodeProps::new()
                                        .width(Length::Fill(1))
                                        .height(Length::Fill(1))
                                        .gap(4),
                                    |list| {
                                        for i in 0..20u32 {
                                            list.button(
                                                Key(100 + i),
                                                Props::new()
                                                    .input(InputSpec::READ_ONLY)
                                                    .width(Length::Fill(1))
                                                    .height(Length::Px(28))
                                                    .focusable(true)
                                                    .text(TextRef::Static("Item")),
                                            )?;
                                        }
                                        Ok(())
                                    },
                                )
                            },
                        )?;
                        col.button(
                            Key(200),
                            Props::new()
                                .input(InputSpec::READ_ONLY)
                                .width(Length::Fill(1))
                                .height(Length::Px(28))
                                .focusable(true)
                                .text(TextRef::Static("Footer")),
                        )
                    },
                )
            },
        )
    }
}

#[test]
fn scrolled_panel_directional_exit_and_cycle_respect_content_space() {
    let mut storage = Storage::new();
    let mut engine = Engine::<ScopeApp>::new_in_place_with_profile(
        &mut storage,
        ScopeModel {
            panel_scope: FocusScope::ScopeDirectionalExit,
            active_tab: 0,
        },
        fonts(),
        Rect::new(0, 0, 240, 180),
        InstantMs(0),
        InputProfile::KEYPAD,
    )
    .unwrap();

    // `ScopeApp` marks Tabs via `is_tab_key`, so initial content focus lands on `Item 0` (`Key(100)`).
    // Step Up to verify ScopeDirectionalExit reaches active Tab0 (`Key(11)`), then Down back to `Item 0`.
    assert_eq!(engine.focus().focused_key(), Some(Key(100)));
    let mut t = 16u64;
    engine
        .dispatch(RawInput::Nav(NavDir::Up), InstantMs(t), false)
        .unwrap();
    assert_eq!(engine.focus().focused_key(), Some(Key(11)));
    t += 16;
    engine
        .dispatch(RawInput::Nav(NavDir::Down), InstantMs(t), false)
        .unwrap();
    assert_eq!(engine.focus().focused_key(), Some(Key(100)));

    for _ in 0..15 {
        t += 16;
        engine
            .dispatch(RawInput::Nav(NavDir::Down), InstantMs(t), false)
            .unwrap();
    }
    assert_eq!(engine.focus().focused_key(), Some(Key(115)));
    let scrolled = engine.active_tree().node_by_key(Key(30)).unwrap().scroll_y;
    assert!(
        scrolled > 150,
        "list must be scrolled deep past top items: scroll_y={scrolled}"
    );

    // Stepping Up must traverse Item 14, 13, ..., 0 sequentially WITHOUT jumping to Tab0 mid-list!
    for expected in (100..115).rev() {
        t += 16;
        engine
            .dispatch(RawInput::Nav(NavDir::Up), InstantMs(t), false)
            .unwrap();
        assert_eq!(
            engine.focus().focused_key(),
            Some(Key(expected)),
            "must traverse every list item in content space before exiting at Item 0"
        );
    }

    // Now at Item 0 (top edge): Up exits ScopeDirectionalExit to active Tab0 (never inactive Tab1).
    t += 16;
    engine
        .dispatch(RawInput::Nav(NavDir::Up), InstantMs(t), false)
        .unwrap();
    assert_eq!(engine.focus().focused_key(), Some(Key(11)));

    // Step Down back into panel, go to bottom Item 19, and exit Down to Footer.
    t += 16;
    engine
        .dispatch(RawInput::Nav(NavDir::Down), InstantMs(t), false)
        .unwrap();
    for _ in 0..19 {
        t += 16;
        engine
            .dispatch(RawInput::Nav(NavDir::Down), InstantMs(t), false)
            .unwrap();
    }
    assert_eq!(engine.focus().focused_key(), Some(Key(119)));
    t += 16;
    engine
        .dispatch(RawInput::Nav(NavDir::Down), InstantMs(t), false)
        .unwrap();
    assert_eq!(engine.focus().focused_key(), Some(Key(200)));

    // Entering panel backwards (Up from Footer) lands on Item 19, not panel_history!
    t += 16;
    engine
        .dispatch(RawInput::Nav(NavDir::Up), InstantMs(t), false)
        .unwrap();
    assert_eq!(engine.focus().focused_key(), Some(Key(119)));

    // Switch to ScopeCycle: Up/Down stay trapped in TabPanel loop, while Back escapes to Tab0.
    let mut storage2 = Storage::new();
    let mut cyc = Engine::<ScopeApp>::new_in_place_with_profile(
        &mut storage2,
        ScopeModel {
            panel_scope: FocusScope::ScopeCycle,
            active_tab: 0,
        },
        fonts(),
        Rect::new(0, 0, 240, 180),
        InstantMs(0),
        InputProfile::KEYPAD,
    )
    .unwrap();
    t = 16;
    assert_eq!(cyc.focus().focused_key(), Some(Key(100)));
    t += 16;
    cyc.dispatch(RawInput::Nav(NavDir::Up), InstantMs(t), false)
        .unwrap();
    assert_eq!(
        cyc.focus().focused_key(),
        Some(Key(119)),
        "ScopeCycle must wrap Item 0 -> Item 19 instead of escaping to TabBar"
    );
    t += 16;
    cyc.dispatch(RawInput::Nav(NavDir::Down), InstantMs(t), false)
        .unwrap();
    assert_eq!(cyc.focus().focused_key(), Some(Key(100)));
    t += 16;
    let consumed = cyc.dispatch(RawInput::Back, InstantMs(t), false).unwrap();
    assert!(consumed);
    assert_eq!(
        cyc.focus().focused_key(),
        Some(Key(11)),
        "Back inside ScopeCycle must return directly to active Tab"
    );
}

// ---------------------------------------------------------------------------
// 2. Generic FocusGroup single-entry across ALL NavDirs & policies
// ---------------------------------------------------------------------------

struct GroupModel {
    clamp_sel: u8,
    wrap_sel: u8,
    activations: u32,
}

struct GroupApp;

impl App for GroupApp {
    type Model = GroupModel;
    type ViewState = ();
    type Msg = Key;

    fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
        (action.kind == ActionKind::Activate).then_some(action.key)
    }

    fn update(m: &mut Self::Model, key: Key, _: InstantMs) -> Change {
        m.activations += 1;
        match key.0 {
            11..=13 => {
                m.clamp_sel = (key.0 - 11) as u8;
                Change::View
            }
            21..=23 => {
                m.wrap_sel = (key.0 - 21) as u8;
                Change::View
            }
            _ => Change::Unchanged,
        }
    }

    fn view(m: &Self::Model) -> impl Scene {
        let cs = m.clamp_sel;
        let ws = m.wrap_sel;
        layout(
            Key(1),
            Props::new().width(Length::Fill(1)).height(Length::Fill(1)),
            move |root| {
                root.column(
                    Key(2),
                    Props::new()
                        .width(Length::Fill(1))
                        .height(Length::Fill(1))
                        .gap(6),
                    |col| {
                        col.button(
                            Key(5),
                            Props::new()
                                .input(InputSpec::READ_ONLY)
                                .width(Length::Fill(1))
                                .height(Length::Px(28))
                                .focusable(true),
                        )?;
                        col.row(
                            Key(10),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(28))
                                .gap(4)
                                .focus_scope(FocusScope::GroupImmediateClamp),
                            |row| {
                                for i in 0..3u8 {
                                    row.leaf(
                                        Key(11 + u32::from(i)),
                                        NodeKind::Button,
                                        NodeProps::new()
                                            .width(Length::Px(70))
                                            .height(Length::Px(28))
                                            .focusable(true)
                                            .checked(cs == i),
                                    )?;
                                }
                                Ok(())
                            },
                        )?;
                        col.row(
                            Key(20),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(28))
                                .gap(4)
                                .focus_scope(FocusScope::GroupDeferredWrap),
                            |row| {
                                for i in 0..3u8 {
                                    row.leaf(
                                        Key(21 + u32::from(i)),
                                        NodeKind::Button,
                                        NodeProps::new()
                                            .width(Length::Px(70))
                                            .height(Length::Px(28))
                                            .focusable(true)
                                            .checked(ws == i),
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

#[test]
fn generic_focus_groups_collapse_all_directions_and_apply_wrap_activation_policies() {
    let mut storage = Storage::new();
    let mut engine = Engine::<GroupApp>::new_in_place_with_profile(
        &mut storage,
        GroupModel {
            clamp_sel: 1,
            wrap_sel: 0,
            activations: 0,
        },
        fonts(),
        Rect::new(0, 0, 240, 120),
        InstantMs(0),
        InputProfile::KEYPAD,
    )
    .unwrap();

    assert_eq!(engine.focus().focused_key(), Some(Key(5)));
    // NavDir::Down must enter GroupImmediateClamp at checked Button(12), NOT unchecked Button(11) at x=0.
    engine
        .dispatch(RawInput::Nav(NavDir::Down), InstantMs(16), false)
        .unwrap();
    assert_eq!(engine.focus().focused_key(), Some(Key(12)));

    // Left immediately activates Button(11); second Left clamps at Button(11).
    engine
        .dispatch(RawInput::Nav(NavDir::Left), InstantMs(32), false)
        .unwrap();
    assert_eq!(engine.focus().focused_key(), Some(Key(11)));
    assert_eq!(engine.model().clamp_sel, 0);
    assert_eq!(engine.model().activations, 1);

    let moved = engine
        .dispatch(RawInput::Nav(NavDir::Left), InstantMs(48), false)
        .unwrap();
    assert!(!moved);
    assert_eq!(engine.focus().focused_key(), Some(Key(11)));

    // Moving Down lands on GroupDeferredWrap's checked Button(21).
    engine
        .dispatch(RawInput::Nav(NavDir::Down), InstantMs(64), false)
        .unwrap();
    assert_eq!(engine.focus().focused_key(), Some(Key(21)));

    // Left wraps 21 -> 23 WITHOUT immediately activating (`Deferred`), then Activate selects Key(23).
    engine
        .dispatch(RawInput::Nav(NavDir::Left), InstantMs(80), false)
        .unwrap();
    assert_eq!(engine.focus().focused_key(), Some(Key(23)));
    assert_eq!(engine.model().wrap_sel, 0);
    assert_eq!(engine.model().activations, 1);

    engine
        .dispatch(RawInput::Activate, InstantMs(96), false)
        .unwrap();
    assert_eq!(engine.model().wrap_sel, 2);
    assert_eq!(engine.model().activations, 2);
}

// ---------------------------------------------------------------------------
// 3. PointerWheel scrolls under cursor (including nested handoff) without focus ring
// ---------------------------------------------------------------------------

struct WheelApp;

impl App for WheelApp {
    type Model = ();
    type ViewState = ();
    type Msg = ();

    fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
        None
    }

    fn update(_: &mut Self::Model, _: (), _: InstantMs) -> Change {
        Change::Unchanged
    }

    fn view(_: &Self::Model) -> impl Scene {
        layout(
            Key(1),
            Props::new().width(Length::Fill(1)).height(Length::Fill(1)),
            |root| {
                root.scroll_y(
                    Key(10),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Fill(1))
                        .gap(6),
                    |outer| {
                        outer.scroll_y(
                            Key(20),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(70))
                                .gap(4),
                            |inner| {
                                for i in 0..5u32 {
                                    inner.label(
                                        Key(30 + i),
                                        Props::new()
                                            .width(Length::Fill(1))
                                            .height(Length::Px(24))
                                            .text(TextRef::Static("Row")),
                                    )?;
                                }
                                Ok(())
                            },
                        )?;
                        for i in 0..8u32 {
                            outer.button(
                                Key(50 + i),
                                Props::new()
                                    .input(InputSpec::READ_ONLY)
                                    .width(Length::Fill(1))
                                    .height(Length::Px(28))
                                    .focusable(true)
                                    .text(TextRef::Static("Outer")),
                            )?;
                        }
                        Ok(())
                    },
                )
            },
        )
    }
}

#[test]
fn pointer_wheel_scrolls_nested_viewports_without_ring_or_focus_steal() {
    for profile in [InputProfile::TOUCH_ONLY, InputProfile::HYBRID] {
        let mut storage = Storage::new();
        let mut engine = Engine::<WheelApp>::new_in_place_with_profile(
            &mut storage,
            (),
            fonts(),
            Rect::new(0, 0, 200, 120),
            InstantMs(0),
            profile,
        )
        .unwrap();

        let initial_focus = engine.focus().focused_key();
        let initial_ring = engine.focus().ring_visible;

        // Scroll down over inner ScrollY (`y = 35`): inner consumes first.
        let handled = engine
            .dispatch(
                RawInput::PointerWheel {
                    pos: Point::new(50, 35),
                    delta: Point::new(0, 40),
                },
                InstantMs(16),
                false,
            )
            .unwrap();
        assert!(handled);
        assert_eq!(
            engine.active_tree().node_by_key(Key(20)).unwrap().scroll_y,
            40
        );
        assert_eq!(
            engine.active_tree().node_by_key(Key(10)).unwrap().scroll_y,
            0
        );
        assert_eq!(engine.focus().focused_key(), initial_focus);
        assert_eq!(engine.focus().ring_visible, initial_ring);

        // Pin inner to bottom, then another downward wheel hands off cleanly to outer ScrollY.
        engine
            .dispatch(
                RawInput::PointerWheel {
                    pos: Point::new(50, 35),
                    delta: Point::new(0, 200),
                },
                InstantMs(32),
                false,
            )
            .unwrap();
        engine
            .dispatch(
                RawInput::PointerWheel {
                    pos: Point::new(50, 35),
                    delta: Point::new(0, 36),
                },
                InstantMs(48),
                false,
            )
            .unwrap();
        assert_eq!(
            engine.active_tree().node_by_key(Key(10)).unwrap().scroll_y,
            36
        );
        assert_eq!(engine.focus().focused_key(), initial_focus);
        assert_eq!(engine.focus().ring_visible, initial_ring);
    }
}

// ---------------------------------------------------------------------------
// 4. Multi-modal ranged SetValue, edit_segment sync, auto-edit guard & Override
// ---------------------------------------------------------------------------

static BUTTON_BEHAVIOR_RAN: AtomicBool = AtomicBool::new(false);
static BUTTON_OVERRIDE_RAN: AtomicBool = AtomicBool::new(false);
static SEEN_EDIT_SEGMENT: AtomicU8 = AtomicU8::new(0xFF);

fn button_paint_behavior(
    _props: &StoredProps,
    _state: PaintState,
    _canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    BUTTON_BEHAVIOR_RAN.store(true, Ordering::SeqCst);
    Ok(PaintOverride::Handled)
}

static BUTTON_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: None,
    layout: None,
    paint: Some(button_paint_behavior),
    on_pointer: None,
};
static BUTTON_GEO: WidgetGeometry = WidgetGeometry::SURFACE.with_behavior(&BUTTON_BEHAVIOR);

struct MultiModel {
    ranged: i16,
}

struct MultiApp;

impl App for MultiApp {
    type Model = MultiModel;
    type ViewState = ();
    type Msg = UiAction;

    fn on_action(_: &Self::Model, a: UiAction) -> Option<Self::Msg> {
        Some(a)
    }

    fn update(m: &mut Self::Model, act: UiAction, _: InstantMs) -> Change {
        if act.key == Key(11)
            && let ActionKind::SetValue(v) = act.kind
        {
            m.ranged = v;
            return Change::View;
        }
        Change::Unchanged
    }

    fn paint_custom(
        key: Key,
        _props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if key == Key(12) {
            SEEN_EDIT_SEGMENT.store(canvas.state.edit_segment.unwrap_or(0xFE), Ordering::SeqCst);
        }
        Ok(())
    }

    fn paint_override(
        model: &Self::Model,
        key: Key,
        _kind: NodeKind,
        _props: &StoredProps,
        state: PaintState,
        _canvas: &mut WidgetCanvas<'_>,
    ) -> Result<PaintOverride, BuildError> {
        if key == Key(10) {
            BUTTON_OVERRIDE_RAN.store(true, Ordering::SeqCst);
        }
        if key == Key(12) {
            let _ = (model, state.edit_segment);
        }
        Ok(PaintOverride::Default)
    }

    fn view(m: &Self::Model) -> impl Scene {
        let ranged = m.ranged;
        layout(
            Key(1),
            Props::new().width(Length::Fill(1)).height(Length::Fill(1)),
            move |root| {
                root.column(
                    Key(2),
                    Props::new()
                        .width(Length::Fill(1))
                        .height(Length::Fill(1))
                        .gap(4),
                    |col| {
                        col.leaf(
                            Key(10),
                            NodeKind::Button,
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(28))
                                .focusable(true)
                                .paint_mode(PaintMode::Override)
                                .geometry(&BUTTON_GEO),
                        )?;
                        col.custom(
                            Key(11),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(28))
                                .range(0, 100, 5)
                                .ranged_value(true)
                                .value(ranged)
                                .input(InputSpec::CANVAS_2D),
                        )?;
                        col.custom(
                            Key(12),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(28))
                                .input(InputSpec::SCRUB_X.with_segments(4)),
                        )
                    },
                )
            },
        )
    }
}

#[test]
fn ranged_custom_set_value_auto_edit_guard_and_button_behavior_override() {
    BUTTON_BEHAVIOR_RAN.store(false, Ordering::SeqCst);
    BUTTON_OVERRIDE_RAN.store(false, Ordering::SeqCst);
    SEEN_EDIT_SEGMENT.store(0xFF, Ordering::SeqCst);
    let mut storage = Storage::new();
    let mut engine = Engine::<MultiApp>::new_in_place_with_profile(
        &mut storage,
        MultiModel { ranged: 20 },
        fonts(),
        Rect::new(0, 0, 200, 120),
        InstantMs(0),
        InputProfile::ENCODER,
    )
    .unwrap();
    let mut scratch = [0u16; 200 * 8];
    engine.present_sync(&mut NullSink, &mut scratch).unwrap();

    // Button(10) PaintMode::Override path executed cleanly even without any Slider in the scene!
    if cfg!(feature = "widget-behaviors") {
        assert!(BUTTON_BEHAVIOR_RAN.load(Ordering::SeqCst));
    } else {
        assert!(BUTTON_OVERRIDE_RAN.load(Ordering::SeqCst));
    }
    // With Button(10) + Custom(11) + Custom(12) present, ENCODER must NOT hijack focus onto Custom(11)!
    assert_eq!(engine.focus().focused_key(), Some(Key(10)));
    assert!(!engine.focus().editing);

    // Move rotary to ranged Custom(11), Activate -> enter editing -> Adjust(3) emits SetValue(35)!
    engine
        .dispatch(RawInput::Adjust(1), InstantMs(16), false)
        .unwrap();
    assert_eq!(engine.focus().focused_key(), Some(Key(11)));
    engine
        .dispatch(RawInput::Activate, InstantMs(32), false)
        .unwrap();
    assert!(engine.focus().editing);
    engine
        .dispatch(RawInput::Adjust(3), InstantMs(48), false)
        .unwrap();
    assert_eq!(engine.model().ranged, 35);
    engine
        .dispatch(RawInput::Activate, InstantMs(64), false)
        .unwrap();

    // Move to segmented Custom(12), enter editing, and sync segment index via Engine::set_edit_segment.
    engine
        .dispatch(RawInput::Adjust(1), InstantMs(80), false)
        .unwrap();
    assert_eq!(engine.focus().focused_key(), Some(Key(12)));
    engine
        .dispatch(RawInput::Activate, InstantMs(96), false)
        .unwrap();
    engine.present_sync(&mut NullSink, &mut scratch).unwrap();
    assert_eq!(engine.focus().edit_segment, 0);
    assert_eq!(SEEN_EDIT_SEGMENT.load(Ordering::SeqCst), 0);
    engine.set_edit_segment(2);
    assert_eq!(engine.focus().edit_segment, 2);
    engine.commit_view(InstantMs(112)).unwrap();
    engine.present_sync(&mut NullSink, &mut scratch).unwrap();
    assert_eq!(SEEN_EDIT_SEGMENT.load(Ordering::SeqCst), 2);
}

#[test]
fn nav_2d_single_button_wrap_modeless_focus_and_modal_capture_cancel() {
    #[derive(Clone, Default)]
    struct R1Model {
        nav_count: u8,
        ranged: i16,
        modal_open: bool,
        canceled: bool,
        modeless_clicked: bool,
    }

    #[derive(Debug)]
    enum R1Msg {
        Nav,
        SetVal(i16),
        CancelDrag,
        ModelessHit,
        OpenModal,
    }

    struct R1App;
    impl App for R1App {
        type Model = R1Model;
        type ViewState = ();
        type Msg = R1Msg;

        fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
            match (action.key.0, action.kind) {
                (10, ActionKind::Nav(_)) => Some(R1Msg::Nav),
                (11, ActionKind::SetValue(v)) => Some(R1Msg::SetVal(v)),
                (31, ActionKind::Activate) => Some(R1Msg::ModelessHit),
                _ => None,
            }
        }

        fn on_pointer(_: &Self::Model, key: Key, ev: PointerEvent) -> Option<Self::Msg> {
            (key == Key(12) && ev.phase == PointerPhase::Cancel).then_some(R1Msg::CancelDrag)
        }

        fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
            match msg {
                R1Msg::Nav => {
                    m.nav_count += 1;
                    Change::Unchanged
                }
                R1Msg::SetVal(v) => {
                    m.ranged = v;
                    Change::Unchanged
                }
                R1Msg::CancelDrag => {
                    m.canceled = true;
                    Change::Unchanged
                }
                R1Msg::ModelessHit => {
                    m.modeless_clicked = true;
                    Change::Unchanged
                }
                R1Msg::OpenModal => {
                    m.modal_open = true;
                    Change::View
                }
            }
        }

        fn view(m: &Self::Model) -> impl Scene {
            layout(
                Key(1),
                Props::new().size(Length::Fill(1), Length::Fill(1)),
                |ui| {
                    ui.column(
                        Key(2),
                        Props::new().size(Length::Fill(1), Length::Fill(1)).gap(4),
                        |col| {
                            col.custom(
                                Key(10),
                                NodeProps::new()
                                    .size(Length::Px(40), Length::Px(24))
                                    .input(InputSpec::CANVAS_2D.with_nav_2d(true))
                                    .stay_editing_on_activate(true),
                            )?;
                            col.custom(
                                Key(11),
                                NodeProps::new()
                                    .size(Length::Px(40), Length::Px(24))
                                    .range(0, 10, 5)
                                    .ranged_value(true)
                                    .value(m.ranged)
                                    .input(InputSpec::SCRUB_X),
                            )?;
                            col.custom(
                                Key(12),
                                NodeProps::new()
                                    .size(Length::Px(40), Length::Px(24))
                                    .input(InputSpec::POINTER_FREE),
                            )?;
                            col.overlay(
                                Key(20),
                                OverlayPolicy::Modal,
                                NodeProps::new()
                                    .visible(m.modal_open)
                                    .size(Length::Px(100), Length::Px(60)),
                                |ov| {
                                    ov.button(
                                        Key(21),
                                        Props::new()
                                            .input(InputSpec::READ_ONLY)
                                            .size(Length::Px(40), Length::Px(20)),
                                    )
                                },
                            )?;
                            col.overlay(
                                Key(30),
                                OverlayPolicy::Modeless,
                                NodeProps::new().size(Length::Px(80), Length::Px(24)),
                                |ov| {
                                    ov.button(
                                        Key(31),
                                        Props::new()
                                            .size(Length::Px(60), Length::Px(20))
                                            .focusable(true)
                                            .clickable(true),
                                    )
                                },
                            )
                        },
                    )
                },
            )
        }
    }

    let mut storage = Storage::new();
    let mut engine = Engine::<R1App>::new_in_place_with_profile(
        &mut storage,
        R1Model {
            ranged: 10,
            ..Default::default()
        },
        fonts(),
        Rect::new(0, 0, 200, 140),
        InstantMs(0),
        InputProfile::SINGLE_BUTTON,
    )
    .unwrap();

    // Hidden trapping modal must not block root or modeless overlay focusables.
    assert!(engine.active_tree().modal_key().is_none());
    assert_eq!(engine.active_tree().trapping_overlay_count(), 0);
    assert_eq!(engine.focus().focused_key(), Some(Key(10)));

    // nav_2d while editing routes directional Nav into UiAction::Nav.
    engine
        .dispatch(RawInput::Activate, InstantMs(10), false)
        .unwrap();
    assert!(engine.focus().editing);
    engine
        .dispatch(RawInput::Nav(NavDir::Right), InstantMs(20), false)
        .unwrap();
    assert_eq!(engine.model().nav_count, 1);
    // stay_editing_on_activate preserves editing = true after Activate, exited by Back.
    engine
        .dispatch(RawInput::Activate, InstantMs(25), false)
        .unwrap();
    assert!(engine.focus().editing);
    engine
        .dispatch(RawInput::Back, InstantMs(30), false)
        .unwrap();
    assert!(!engine.focus().editing);

    // SINGLE_BUTTON wraps ranged max -> min on positive Adjust.
    engine
        .dispatch(RawInput::Nav(NavDir::Next), InstantMs(40), false)
        .unwrap();
    assert_eq!(engine.focus().focused_key(), Some(Key(11)));
    engine
        .dispatch(RawInput::Activate, InstantMs(50), false)
        .unwrap();
    engine
        .dispatch(RawInput::Adjust(1), InstantMs(60), false)
        .unwrap();
    assert_eq!(engine.model().ranged, 0);
    engine
        .dispatch(RawInput::Back, InstantMs(70), false)
        .unwrap();

    // Modeless overlay button participates in focus ring traversal.
    engine
        .dispatch(RawInput::Nav(NavDir::Next), InstantMs(80), false)
        .unwrap();
    assert_eq!(engine.focus().focused_key(), Some(Key(31)));
    engine
        .dispatch(RawInput::Activate, InstantMs(90), false)
        .unwrap();
    assert!(engine.model().modeless_clicked);

    // CustomPointer drag active behind opening modal must receive PointerPhase::Cancel.
    engine.set_input_profile(InputProfile::HYBRID);
    let drag_pt = {
        let r = engine
            .active_tree()
            .node_by_key(Key(12))
            .unwrap()
            .layout_rect;
        Point::new(r.x + 10, r.y + 10)
    };
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: drag_pt,
            },
            InstantMs(100),
            false,
        )
        .unwrap();
    engine
        .try_message(R1Msg::OpenModal, InstantMs(110), false)
        .unwrap();
    assert!(engine.model().canceled);
}

#[test]
fn round2_core_seams_bitfields_portals_hold_and_wheel_work() {
    use embedded_graphics_core::pixelcolor::RgbColor;
    use liuli::core::view::{LayoutDir, SampleRing, TabLayout};

    #[derive(Default)]
    struct PackModel {
        ctrl: ScrollPhysics,
        trigger: bool,
        scaled: bool,
        anchor_hidden: bool,
        wheel_calls: u32,
        activates: u32,
        long_presses: u32,
        ranged: i16,
    }
    #[derive(Clone, Copy)]
    enum PackMsg {
        Act,
        Long,
        WheelScroll,
        Ranged(i16),
    }
    struct PackApp;
    impl App for PackApp {
        type Model = PackModel;
        type ViewState = ();
        type Msg = PackMsg;
        const ADAPTIVE_LAYOUT: bool = true;

        fn resolve_layout(model: &mut Self::Model, layout: &mut LayoutContext<'_>) -> bool {
            let sy = layout.tree.node_by_key(Key(40)).map_or(0, |n| n.scroll_y);
            assert_eq!(sy, model.ctrl.offset());
            false
        }

        fn scroll_controller(model: &mut Self::Model, key: Key) -> Option<&mut ScrollPhysics> {
            (key == Key(40)).then_some(&mut model.ctrl)
        }

        fn on_scroll(_model: &Self::Model, key: Key, _val: i32) -> Option<Self::Msg> {
            (key == Key(40)).then_some(PackMsg::WheelScroll)
        }

        fn on_action(_model: &Self::Model, act: UiAction) -> Option<Self::Msg> {
            match (act.key, act.kind) {
                (Key(60), ActionKind::Activate) => Some(PackMsg::Act),
                (Key(60), ActionKind::LongPress) => Some(PackMsg::Long),
                (Key(61), ActionKind::SetValue(v)) => Some(PackMsg::Ranged(v)),
                _ => None,
            }
        }

        fn update(m: &mut Self::Model, msg: Self::Msg, _now: InstantMs) -> Change {
            match msg {
                PackMsg::Act => m.activates += 1,
                PackMsg::Long => m.long_presses += 1,
                PackMsg::WheelScroll => m.wheel_calls += 1,
                PackMsg::Ranged(v) => m.ranged = v,
            }
            Change::View
        }

        fn view(m: &Self::Model) -> impl Scene {
            layout(
                Key(1),
                Props::new().width(Length::Fill(1)).height(Length::Fill(1)),
                |root| {
                    root.column(
                        Key(2),
                        Props::new()
                            .width(Length::Fill(1))
                            .height(Length::Fill(1))
                            .gap(2),
                        |col| {
                            let ring = {
                                let mut r = SampleRing::<4>::new();
                                for v in [10, 40, 20, 80] {
                                    r.push(v);
                                }
                                r
                            };
                            col.sparkline_ring(
                                Key(10),
                                &ring,
                                NodeProps {
                                    anim_easing: Easing::EaseInOutCubic,
                                    ..NodeProps::new()
                                        .width(Length::Px(60))
                                        .height(Length::Px(20))
                                        .reduced_motion(true)
                                        .fit_font(true)
                                        .fg(Rgb565::WHITE)
                                },
                            )?;
                            col.tab_bar(
                                Key(20),
                                TabLayout::Scroll,
                                NodeProps::new()
                                    .width(Length::Px(120))
                                    .height(Length::Px(24))
                                    .reduced_motion(true),
                                |bar| {
                                    bar.leaf(
                                        Key(21),
                                        NodeKind::Tab,
                                        NodeProps::new().text(TextRef::Static("A")),
                                    )?;
                                    bar.leaf(
                                        Key(22),
                                        NodeKind::Tab,
                                        NodeProps::new().text(TextRef::Static("B")),
                                    )
                                },
                            )?;
                            col.scroll_y(
                                Key(40),
                                NodeProps::new()
                                    .width(Length::Px(160))
                                    .height(Length::Px(80)),
                                |sv| {
                                    if sv.optional(!m.anchor_hidden) {
                                        sv.button(
                                            Key(41),
                                            Props::new()
                                                .input(InputSpec::READ_ONLY)
                                                .width(Length::Px(80))
                                                .height(Length::Px(30))
                                                .text(TextRef::Static("Anc")),
                                        )?;
                                    }
                                    sv.label(
                                        Key(42),
                                        Props::new()
                                            .width(Length::Px(80))
                                            .height(Length::Px(140))
                                            .text(TextRef::Static("Tall")),
                                    )?;
                                    // Portaled Fill Modal inside ScrollY must not trigger InvalidScrollFill!
                                    if sv.optional(m.trigger) {
                                        sv.modal(
                                            Key(50),
                                            NodeProps {
                                                overlay_alpha: 8,
                                                ..NodeProps::new()
                                                    .width(Length::Px(80))
                                                    .height(Length::Px(40))
                                                    .stack_align(StackAlign::BottomEnd)
                                                    .overlay_policy(OverlayPolicy::Modeless)
                                            },
                                            |m_ui| {
                                                m_ui.button(
                                                    Key(51),
                                                    Props::new()
                                                        .width(Length::Px(60))
                                                        .height(Length::Px(24))
                                                        .focusable(true)
                                                        .clickable(true)
                                                        .text(TextRef::Static("M")),
                                                )
                                            },
                                        )?;
                                        sv.modal(
                                            Key(52),
                                            NodeProps::new()
                                                .width(Length::Fill(1))
                                                .height(Length::Fill(1))
                                                .visible(false)
                                                .overlay_policy(OverlayPolicy::Modeless),
                                            |_| Ok(()),
                                        )?;
                                    }
                                    Ok(())
                                },
                            )?;
                            // HOLD_CONFIRM button + SINGLE_BUTTON ranged slider
                            col.button(
                                Key(60),
                                Props::new()
                                    .width(Length::Px(60))
                                    .height(Length::Px(24))
                                    .input(InputSpec::HOLD_CONFIRM)
                                    .text(TextRef::Static("Hold")),
                            )?;
                            col.slider(
                                Key(61),
                                Props::new()
                                    .size(Length::Px(60), Length::Px(24))
                                    .range(0, 10, 5)
                                    .focusable(true)
                                    .value(m.ranged),
                            )?;
                            let _ = (m.scaled, LayoutDir::Rtl);
                            Ok(())
                        },
                    )
                },
            )
        }
    }

    let mut storage = Storage::new();
    let mut eng = Engine::<PackApp, FontSet<'static>>::new_in_place_with_profile(
        &mut storage,
        PackModel {
            trigger: true,
            ranged: 10,
            ..Default::default()
        },
        fonts(),
        Rect::new(0, 0, 240, 240),
        InstantMs(0),
        InputProfile::SINGLE_BUTTON.with_repeat_timing(200, 50),
    )
    .unwrap();

    let spk = eng.active_tree().node_by_key(Key(10)).unwrap();
    assert!(spk.props.reduced_motion());
    assert_eq!(spk.props.series, 0);
    assert_eq!(spk.props.anim_easing(), Easing::EaseInOutCubic);

    let tb = eng.active_tree().node_by_key(Key(20)).unwrap();
    assert!(tb.props.reduced_motion());
    assert_eq!(tb.props.tab_layout(), TabLayout::Scroll);

    // 1. Focus starts on Key(60); HOLD_CONFIRM short tap fires Activate ONCE on KeyUp, hold fires LongPress ONCE
    assert_eq!(eng.focus().focused_key(), Some(Key(60)));
    eng.handle_input(RawInput::KeyDown(HoldKey::Activate), InstantMs(1))
        .unwrap();
    eng.handle_input(RawInput::KeyCancel(HoldKey::AdjustPrev), InstantMs(2))
        .unwrap();
    assert!(eng.repeat().is_active());
    eng.handle_input(RawInput::KeyCancel(HoldKey::Activate), InstantMs(3))
        .unwrap();
    assert!(!eng.repeat().is_active());
    assert!(!eng.active_tree().node_by_key(Key(60)).unwrap().pressed);
    eng.handle_input(RawInput::KeyUp(HoldKey::Activate), InstantMs(4))
        .unwrap();
    assert_eq!((eng.model().activates, eng.model().long_presses), (0, 0));
    eng.try_dispatch(RawInput::KeyDown(HoldKey::Activate), InstantMs(10), false)
        .unwrap();
    assert_eq!(eng.model().activates, 0);
    assert!(eng.active_tree().node_by_key(Key(60)).unwrap().pressed);
    eng.try_dispatch(RawInput::KeyUp(HoldKey::Activate), InstantMs(40), false)
        .unwrap();
    assert_eq!(eng.model().activates, 1);
    assert_eq!(eng.model().long_presses, 0);
    assert!(!eng.active_tree().node_by_key(Key(60)).unwrap().pressed);

    eng.try_dispatch(RawInput::KeyDown(HoldKey::Activate), InstantMs(50), false)
        .unwrap();
    assert!(eng.try_advance(InstantMs(300), false).unwrap());
    assert_eq!(eng.model().activates, 1);
    assert_eq!(eng.model().long_presses, 1);
    assert!(!eng.active_tree().node_by_key(Key(60)).unwrap().pressed);
    eng.try_dispatch(RawInput::KeyUp(HoldKey::Activate), InstantMs(320), false)
        .unwrap();
    assert_eq!(eng.model().activates, 1);

    // 2. TouchScroll::wheel updates controller even when !NESTED_SCROLL, and ADAPTIVE_LAYOUT sees controller offset
    eng.handle_input(RawInput::KeyDown(HoldKey::Activate), InstantMs(321))
        .unwrap();
    eng.try_set_input_profile(InputProfile::TOUCH_ONLY, InstantMs(322))
        .unwrap();
    assert!(!eng.repeat().is_active());
    assert!(!eng.active_tree().node_by_key(Key(60)).unwrap().pressed);
    assert_eq!((eng.model().activates, eng.model().long_presses), (1, 1));
    eng.set_input_profile(InputProfile::HYBRID);
    let sv_rect = eng.active_tree().node_by_key(Key(40)).unwrap().layout_rect;
    eng.try_dispatch(
        RawInput::PointerWheel {
            pos: Point::new(sv_rect.x + 10, sv_rect.y + 10),
            delta: Point::new(0, 24),
        },
        InstantMs(330),
        false,
    )
    .unwrap();
    assert_eq!(eng.active_tree().node_by_key(Key(40)).unwrap().scroll_y, 24);
    assert_eq!(eng.model().ctrl.offset(), 24);

    // 3. Key-repeat on SINGLE_BUTTON slider wraps max -> min
    eng.set_input_profile(InputProfile::SINGLE_BUTTON.with_repeat_timing(200, 50));
    eng.try_dispatch(RawInput::Nav(NavDir::Next), InstantMs(340), false)
        .unwrap();
    assert_eq!(eng.focus().focused_key(), Some(Key(61)));
    eng.try_dispatch(RawInput::Activate, InstantMs(350), false)
        .unwrap();
    eng.try_dispatch(
        RawInput::KeyDown(HoldKey::AdjustNext),
        InstantMs(360),
        false,
    )
    .unwrap();
    assert_eq!(eng.model().ranged, 0);
    eng.try_dispatch(RawInput::KeyUp(HoldKey::AdjustNext), InstantMs(370), false)
        .unwrap();
    eng.try_dispatch(RawInput::Back, InstantMs(380), false)
        .unwrap();

    // 4. Focusing button Key(51) inside portaled Fill modal must NOT scroll ScrollY(40)
    eng.try_dispatch(RawInput::Nav(NavDir::Next), InstantMs(390), false)
        .unwrap();
    assert_eq!(eng.focus().focused_key(), Some(Key(51)));
    assert_eq!(eng.active_tree().node_by_key(Key(40)).unwrap().scroll_y, 24);
}
