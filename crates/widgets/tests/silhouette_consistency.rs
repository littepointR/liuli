#![cfg(feature = "design-system")]

use liuli::prelude::*;
use liuli_sim::session::{AppSession, SessionOptions};
use liuli_widgets::{
    BottomSheet, ButtonVariant, PinInput, PinInputState, Theme, WeekdayRepeat, WeekdayRepeatState,
    paint_pin_input, paint_weekday_repeat, weekday_repeat, with_ink_ripple,
};

const SETTINGS_LF4: &[u8] = include_bytes!("assets/settings.lf4");
const WHITE: Rgb565 = Rgb565::new(31, 63, 31);
const BLUE: Rgb565 = Rgb565::new(4, 24, 31);
const RED: Rgb565 = Rgb565::new(31, 0, 0);

const TRI_PREP: PreparedPath<3> = match PreparedPath::prepare(
    &[
        PathVerb::Move(0, 0),
        PathVerb::Line(1024, 0),
        PathVerb::Line(0, 1024),
        PathVerb::Close,
    ],
    1,
) {
    Ok(p) => p,
    Err(_) => panic!("triangle path"),
};
const TRI_PATH: Path<'static> = TRI_PREP.path();

const CAPSULE_GEOM: WidgetGeometry = WidgetGeometry::new(Outline::Capsule);
const SEG_LEFT_GEOM: WidgetGeometry = WidgetGeometry::new(Outline::Corners(CornerRadii::left(12)));
const TRI_GEOM: WidgetGeometry = WidgetGeometry::new(Outline::Path(&TRI_PATH, FillRule::NonZero));

fn fonts() -> FontSet<'static> {
    let f = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    FontSet::new(f, f)
}

struct SilhouetteConsumer;

impl App for SilhouetteConsumer {
    type Model = ();
    type ViewState = ();
    type Msg = ();

    fn update(_: &mut (), _: (), _: InstantMs) -> Change {
        Change::Unchanged
    }

    fn on_action(_: &(), _: UiAction) -> Option<()> {
        None
    }

    fn view(_: &()) -> impl Scene {
        layout(
            Key(0),
            Props::new().bg(WHITE).padding(EdgeInsets::all(8)),
            |root| {
                root.column(Key(100), Props::new().gap(8), |ui| {
                    // Key(1): Rounded button (`radius = 12`)
                    ui.leaf(
                        Key(1),
                        NodeKind::Button,
                        with_ink_ripple(
                            NodeProps::new()
                                .size(Length::Px(80), Length::Px(36))
                                .bg(BLUE)
                                .radius(12)
                                .focusable(true)
                                .clickable(true),
                            RED,
                            200,
                        ),
                    )?;
                    // Key(2): Capsule button (`Outline::Capsule`, `props.radius = 0`)
                    ui.leaf(
                        Key(2),
                        NodeKind::Button,
                        with_ink_ripple(
                            NodeProps::new()
                                .size(Length::Px(80), Length::Px(36))
                                .bg(BLUE)
                                .geometry(&CAPSULE_GEOM)
                                .focusable(true)
                                .clickable(true),
                            RED,
                            200,
                        ),
                    )?;
                    // Key(3): Circular dial button inside a non-square 80x36 box (`36x36` centered circle)
                    ui.leaf(
                        Key(3),
                        NodeKind::Button,
                        with_ink_ripple(
                            NodeProps::new()
                                .size(Length::Px(80), Length::Px(36))
                                .bg(BLUE)
                                .geometry(&WidgetGeometry::DIAL)
                                .focusable(true)
                                .clickable(true),
                            RED,
                            200,
                        ),
                    )?;
                    // Key(4): Segmented left button (`Corners::left(12)` + `pressed_radius(6)`)
                    let seg_parts = Button::parts()
                        .background(
                            PartStyle::new().on(VisualState::PRESSED, PartStyle::new().radius(6)),
                        )
                        .resolved();
                    ui.leaf(
                        Key(4),
                        NodeKind::Button,
                        with_ink_ripple(
                            NodeProps::new()
                                .size(Length::Px(80), Length::Px(36))
                                .bg(BLUE)
                                .geometry(&SEG_LEFT_GEOM)
                                .with_parts(seg_parts)
                                .focusable(true)
                                .clickable(true),
                            RED,
                            200,
                        ),
                    )?;
                    // Key(5): Squircle button (`smooth_corners = true`, `radius = 14`)
                    ui.leaf(
                        Key(5),
                        NodeKind::Button,
                        with_ink_ripple(
                            NodeProps::new()
                                .size(Length::Px(80), Length::Px(36))
                                .bg(BLUE)
                                .radius(14)
                                .smooth_corners(true)
                                .focusable(true)
                                .clickable(true),
                            RED,
                            200,
                        ),
                    )?;
                    // Key(6): Custom `Outline::Path` triangle button WITHOUT `clip_content`
                    ui.leaf(
                        Key(6),
                        NodeKind::Button,
                        with_ink_ripple(
                            NodeProps::new()
                                .size(Length::Px(80), Length::Px(36))
                                .bg(BLUE)
                                .geometry(&TRI_GEOM)
                                .focusable(true)
                                .clickable(true),
                            RED,
                            200,
                        ),
                    )
                })
            },
        )
    }
}

#[test]
fn ink_ripple_hover_and_press_clip_strictly_to_all_button_silhouettes() {
    let mut storage = Storage::new();
    let mut app = AppSession::<SilhouetteConsumer>::new(
        &mut storage,
        (),
        fonts(),
        Size::new(120, 300),
        InstantMs(0),
        true,
    )
    .unwrap();
    let white = rgb565_to_u16(WHITE);
    let mut t = 10u64;

    for key_id in 1..=6u32 {
        let rect = app
            .engine()
            .active_tree()
            .node_by_key(Key(key_id))
            .unwrap()
            .layout_rect;
        let sample = if key_id == 6 {
            Point::new(rect.x + 12, rect.y + 8)
        } else {
            Point::new(rect.x + 40, rect.y + 18)
        };
        let rest_interior = app.screen().pixel(sample.x as u32, sample.y as u32);

        // 1. Hover state must tint interior while leaving exterior corners untouched.
        t += 20;
        app.step(
            InstantMs(t),
            Some(RawInput::PointerHover {
                id: PointerId(1),
                pos: sample,
            }),
            true,
        )
        .unwrap();
        let hover_interior = app.screen().pixel(sample.x as u32, sample.y as u32);
        assert_ne!(
            hover_interior, rest_interior,
            "Key({key_id}) interior pixel must show hover tint"
        );

        match key_id {
            1 | 2 | 5 => {
                for (cx, cy) in [
                    (rect.x, rect.y),
                    (rect.right64() as i32 - 1, rect.y),
                    (rect.x, rect.bottom64() as i32 - 1),
                    (rect.right64() as i32 - 1, rect.bottom64() as i32 - 1),
                ] {
                    assert_eq!(
                        app.screen().pixel(cx as u32, cy as u32),
                        white,
                        "Key({key_id}) hover leaked into exterior corner ({cx}, {cy})"
                    );
                }
            }
            3 => {
                // Non-square 80x36 box with centered 36x36 circle -> x+4 is 18px outside the circle!
                assert_eq!(
                    app.screen()
                        .pixel((rect.x + 4) as u32, (rect.y + 18) as u32),
                    white,
                    "Circle button hover leaked into non-square layout flank"
                );
            }
            4 => {
                // Segmented left: outer-left corners stay WHITE, inner-right square seam corners ARE tinted!
                assert_eq!(
                    app.screen().pixel(rect.x as u32, rect.y as u32),
                    white,
                    "Segmented left outer corner leaked on hover"
                );
                assert_ne!(
                    app.screen()
                        .pixel((rect.right64() as i32 - 1) as u32, rect.y as u32),
                    white,
                    "Segmented left inner square seam must be filled to corner"
                );
            }
            6 => {
                // Lower-right of upper-left triangle path is exterior!
                assert_eq!(
                    app.screen()
                        .pixel((rect.x + 70) as u32, (rect.y + 30) as u32),
                    white,
                    "Triangle Outline::Path hover leaked outside path silhouette"
                );
            }
            _ => {}
        }

        // 2. Press + full ripple expansion (`+160ms`) must ALSO clip strictly to the silhouette.
        t += 20;
        app.step(
            InstantMs(t),
            Some(RawInput::PointerDown {
                id: PointerId(1),
                pos: sample,
            }),
            true,
        )
        .unwrap();
        t += 160;
        app.step(InstantMs(t), None, true).unwrap();
        assert_ne!(
            app.screen().pixel(sample.x as u32, sample.y as u32),
            rest_interior,
            "Key({key_id}) interior pixel must show press ink disc"
        );

        match key_id {
            1 | 2 | 5 => {
                for (cx, cy) in [
                    (rect.x, rect.y),
                    (rect.right64() as i32 - 1, rect.y),
                    (rect.x, rect.bottom64() as i32 - 1),
                    (rect.right64() as i32 - 1, rect.bottom64() as i32 - 1),
                ] {
                    assert_eq!(
                        app.screen().pixel(cx as u32, cy as u32),
                        white,
                        "Key({key_id}) press ink disc leaked into exterior corner ({cx}, {cy})"
                    );
                }
            }
            3 => {
                assert_eq!(
                    app.screen()
                        .pixel((rect.x + 4) as u32, (rect.y + 18) as u32),
                    white,
                    "Circle button press ink leaked outside centered circle"
                );
            }
            4 => {
                assert_eq!(
                    app.screen().pixel(rect.x as u32, rect.y as u32),
                    white,
                    "Segmented left press ink leaked outside morphed outer corner"
                );
                // Inner seam corner `(right - 1, y)` must NOT morph away from 0 and expose WHITE!
                assert_ne!(
                    app.screen()
                        .pixel((rect.right64() as i32 - 1) as u32, rect.y as u32),
                    white,
                    "Segmented left inner seam corner gapped during pressed_radius morph"
                );
            }
            6 => {
                assert_eq!(
                    app.screen()
                        .pixel((rect.x + 70) as u32, (rect.y + 30) as u32),
                    white,
                    "Triangle Outline::Path press ink leaked outside path silhouette"
                );
            }
            _ => {}
        }

        t += 20;
        app.step(
            InstantMs(t),
            Some(RawInput::PointerUp {
                id: PointerId(1),
                pos: sample,
            }),
            true,
        )
        .unwrap();
        t += 250;
        app.step(InstantMs(t), None, true).unwrap();
    }
}

struct CompoundSilhouettesModel {
    pin: PinInputState<4>,
    repeat: WeekdayRepeatState,
    sheet: BottomSheet<3>,
}

struct CompoundSilhouettesApp;

impl App for CompoundSilhouettesApp {
    type Model = CompoundSilhouettesModel;
    type ViewState = ();
    type Msg = ();

    fn update(_: &mut Self::Model, _: (), _: InstantMs) -> Change {
        Change::Unchanged
    }

    fn on_action(_: &Self::Model, _: UiAction) -> Option<()> {
        None
    }

    fn view(m: &Self::Model) -> impl Scene {
        let theme = Theme::LIGHT.with_shape(liuli_widgets::Shape::SOFT);
        layout(
            Key(0),
            Props::new().bg(WHITE).padding(EdgeInsets::all(8)),
            move |root| {
                root.column(Key(100), Props::new().gap(8), |ui| {
                    ui.toggle(Key(10), theme.toggle(true))?;
                    ui.leaf(
                        Key(21),
                        NodeKind::Button,
                        NodeProps::from(theme.button(ButtonVariant::Secondary))
                            .geometry(&SEG_LEFT_GEOM),
                    )?;
                    PinInput::new(&m.pin, Length::Px(140)).show(ui, Key(30), theme)?;
                    weekday_repeat(ui, Key(40), m.repeat, Length::Px(160), theme)?;
                    m.sheet
                        .view(ui, [Key(90), Key(91), Key(92)], 220, theme, |_| Ok(()))
                })
            },
        )
    }

    fn paint_model(
        m: &Self::Model,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let st = canvas.state;
        match key.0 {
            30 => paint_pin_input(&m.pin, props, st, canvas),
            40 => paint_weekday_repeat(m.repeat, None, props, st, canvas),
            _ => Ok(()),
        }
    }
}

#[test]
fn toggle_capsule_segmented_seams_bottom_sheet_and_multicell_focus_match_silhouettes() {
    let mut sheet = BottomSheet::new([0, 90, 160], OverlayPolicy::LightDismiss);
    sheet.open_detent(1, InstantMs(0));
    let model = CompoundSilhouettesModel {
        pin: PinInputState::new(false),
        repeat: WeekdayRepeatState::new(WeekdayRepeat::WEEKDAYS),
        sheet,
    };
    let mut storage = Storage::new();
    let mut app = AppSession::<CompoundSilhouettesApp>::with_options(
        &mut storage,
        model,
        fonts(),
        Size::new(220, 240),
        InstantMs(0),
        SessionOptions {
            initial_focus: InitialFocusRing::Visible,
            verify_ref: true,
            on_frame: None,
        },
    )
    .unwrap();
    for step in 1..=20 {
        app.step(InstantMs(step * 20), None, true).unwrap();
    }

    let tree = app.engine().active_tree();

    // 1. Color Toggle focus outline hugs the centered 48x26 capsule track rather than the 52x38 box.
    let tog_node = tree.node_by_key(Key(10)).unwrap();
    let tog_fo = tree.focus_outline(Key(10)).unwrap();
    assert_eq!(tog_fo.shape, Outline::Capsule);
    assert!(tog_fo.body.w <= 48 && tog_fo.body.h <= 26);
    assert!(tog_fo.body.h < tog_node.layout_rect.h);

    // 2. Segmented control left segment keeps inner right corners at radius 0 on its focus outline.
    let seg_left_fo = tree.focus_outline(Key(21)).unwrap();
    let c = seg_left_fo.corners.expect("per-corner focus radii");
    assert!(c.top_left > 0 && c.bottom_left > 0);
    assert_eq!((c.top_right, c.bottom_right), (0, 0));

    // 3. Multi-cell PIN & WeekdayRepeat suppress outer wrapper focus ring so inter-cell gaps stay clean.
    assert!(
        !tree
            .node_by_key(Key(30))
            .unwrap()
            .props
            .focus_ring()
            .enabled
    );
    assert!(
        !tree
            .node_by_key(Key(40))
            .unwrap()
            .props
            .focus_ring()
            .enabled
    );

    // 4. BottomSheet panel rounds top corners while keeping bottom corners flush `0`.
    let sheet_parts = tree.part_style(Key(91));
    let expected_r = Theme::LIGHT
        .with_shape(liuli_widgets::Shape::SOFT)
        .shape
        .radius_lg;
    assert_eq!(
        sheet_parts.corner_radii(),
        Some(CornerRadii::new(expected_r, expected_r, 0, 0))
    );
}
