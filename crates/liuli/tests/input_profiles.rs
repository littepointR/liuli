use core::convert::Infallible;
use liuli::prelude::*;
use liuli::render::DisplaySink;

struct NullSink;

impl DisplaySink for NullSink {
    type Error = Infallible;
    fn flush_rect(&mut self, _rect: Rect, _pixels: &[u16]) -> Result<(), Self::Error> {
        Ok(())
    }
}

const SETTINGS_LF4: &[u8] = include_bytes!("assets/body16.lf4");

fn fonts() -> FontSet<'static> {
    FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).expect("valid font"))
}

const KEY_ROOT: Key = Key(1);
const KEY_SCROLL: Key = Key(2);
const KEY_OPEN_MODAL: Key = Key(10);
const KEY_SAVE_BTN: Key = Key(11);
const KEY_TEXT_BOX: Key = Key(12);
const KEY_MODAL: Key = Key(20);
const KEY_MODAL_PANEL: Key = Key(21);
const KEY_MODAL_TITLE: Key = Key(22);
const KEY_MODAL_SLIDER: Key = Key(23);

struct ProfileModel {
    modal_open: bool,
    brightness: i16,
    saves: u32,
    typed: u32,
}

enum ProfileMsg {
    OpenModal,
    CloseModal,
    SetBrightness(i16),
    Save,
}

struct ProfileApp;

impl App for ProfileApp {
    type Model = ProfileModel;
    type ViewState = ();
    type Msg = ProfileMsg;

    fn accepts_text(_: &Self::Model, key: Key) -> bool {
        key == KEY_TEXT_BOX
    }

    fn update_text(
        m: &mut Self::Model,
        key: Key,
        input: TextInput<'_>,
        _: InstantMs,
    ) -> Option<Change> {
        if key == KEY_TEXT_BOX && matches!(input, TextInput::Commit(_)) {
            m.typed += 1;
            Some(Change::View)
        } else {
            None
        }
    }

    fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
        match (action.key, action.kind) {
            (KEY_OPEN_MODAL, ActionKind::Activate) => Some(ProfileMsg::OpenModal),
            (KEY_SAVE_BTN, ActionKind::Activate) => Some(ProfileMsg::Save),
            (KEY_MODAL, ActionKind::Dismiss) => Some(ProfileMsg::CloseModal),
            (KEY_MODAL_SLIDER, ActionKind::SetValue(v)) => Some(ProfileMsg::SetBrightness(v)),
            _ => None,
        }
    }

    fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
        match msg {
            ProfileMsg::OpenModal => {
                m.modal_open = true;
                Change::View
            }
            ProfileMsg::CloseModal => {
                m.modal_open = false;
                Change::View
            }
            ProfileMsg::SetBrightness(v) => {
                m.brightness = v;
                Change::View
            }
            ProfileMsg::Save => {
                m.saves += 1;
                Change::View
            }
        }
    }

    fn view(m: &Self::Model) -> impl Scene {
        let modal_open = m.modal_open;
        let brightness = m.brightness;
        layout(
            KEY_ROOT,
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(Rgb565::new(2, 4, 6)),
            move |ui| {
                ui.scroll_y(
                    KEY_SCROLL,
                    NodeProps::new()
                        .size(Length::Fill(1), Length::Px(120))
                        .padding(EdgeInsets::all(6))
                        .gap(8),
                    |col| {
                        col.button(
                            KEY_OPEN_MODAL,
                            Props::new()
                                .size(Length::Fill(1), Length::Px(32))
                                .bg(Rgb565::new(6, 12, 20))
                                .fg(Rgb565::new(31, 63, 31))
                                .text(TextRef::Static("Brightness"))
                                .input(InputSpec::TRIGGER),
                        )?;
                        col.button(
                            KEY_SAVE_BTN,
                            Props::new()
                                .size(Length::Fill(1), Length::Px(32))
                                .bg(Rgb565::new(6, 12, 20))
                                .fg(Rgb565::new(31, 63, 31))
                                .text(TextRef::Static("Save"))
                                .input(InputSpec::TRIGGER),
                        )?;
                        col.custom(
                            KEY_TEXT_BOX,
                            NodeProps::new()
                                .size(Length::Fill(1), Length::Px(32))
                                .bg(Rgb565::new(4, 8, 12))
                                .fg(Rgb565::new(31, 63, 31))
                                .text(TextRef::Static("Input"))
                                .input(
                                    InputSpec::TRIGGER
                                        .with_pointer_capture(PointerCaptureMode::Free),
                                ),
                        )?;
                        col.label(Key(99), Props::new().size(Length::Fill(1), Length::Px(120)))
                    },
                )?;
                if ui.optional(modal_open) {
                    ui.modal(
                        KEY_MODAL,
                        NodeProps::new()
                            .size(Length::Fill(1), Length::Fill(1))
                            .stack_align(StackAlign::Center),
                        |ov| {
                            ov.column(
                                KEY_MODAL_PANEL,
                                Props::new()
                                    .size(Length::Px(180), Length::Content)
                                    .padding(EdgeInsets::all(8))
                                    .gap(6)
                                    .bg(Rgb565::new(5, 10, 16)),
                                |p| {
                                    p.label(
                                        KEY_MODAL_TITLE,
                                        Props::new()
                                            .size(Length::Fill(1), Length::Px(20))
                                            .fg(Rgb565::new(31, 63, 31))
                                            .text(TextRef::Static("Adjust")),
                                    )?;
                                    p.slider(
                                        KEY_MODAL_SLIDER,
                                        Props::new()
                                            .size(Length::Fill(1), Length::Px(28))
                                            .range(0, 100, 5)
                                            .value(brightness)
                                            .input(InputSpec::LINEAR_X.with_clickable(true)),
                                    )
                                },
                            )
                        },
                    )?;
                }
                Ok(())
            },
        )
    }
}

fn center_of(engine: &Engine<'_, 'static, ProfileApp>, key: Key) -> Point {
    let r = engine
        .active_tree()
        .node_by_key(key)
        .expect("node exists")
        .visible_rect;
    Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32)
}

#[test]
fn touch_only_profile_skips_focus_ring_preserves_text_target_and_modal_back() {
    let mut storage = Storage::new();
    let mut engine = Engine::<ProfileApp>::new_in_place_with_profile(
        &mut storage,
        ProfileModel {
            modal_open: false,
            brightness: 50,
            saves: 0,
            typed: 0,
        },
        fonts(),
        Rect::new(0, 0, 240, 200),
        InstantMs(0),
        InputProfile::TOUCH_ONLY,
    )
    .unwrap();

    // No startup focus search or focus ring on pure capacitive touch panels.
    assert_eq!(engine.focus().focused_key(), None);
    assert!(!engine.focus().ring_visible);

    // Discrete navigation keys are ignored under TOUCH_ONLY.
    assert!(
        !engine
            .dispatch(RawInput::Nav(NavDir::Next), InstantMs(10), false)
            .unwrap()
    );
    assert!(
        !engine
            .dispatch(RawInput::Activate, InstantMs(12), false)
            .unwrap()
    );
    assert_eq!(engine.focus().focused_key(), None);

    // Touching the text box still binds `text_target()` silently without lighting up a focus ring!
    let tb_pt = center_of(&engine, KEY_TEXT_BOX);
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: tb_pt,
            },
            InstantMs(20),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: tb_pt,
            },
            InstantMs(30),
            false,
        )
        .unwrap();
    assert!(!engine.focus().ring_visible);
    assert_eq!(engine.text_target(), Some(KEY_TEXT_BOX));
    assert!(
        engine
            .try_text(TextInput::Commit("hi"), InstantMs(35))
            .unwrap()
    );
    assert_eq!(engine.model().typed, 1);

    // Tapping OpenModal opens the modal without auto-focusing the slider, yet hardware Back still dismisses it.
    let btn_pt = center_of(&engine, KEY_OPEN_MODAL);
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(2),
                pos: btn_pt,
            },
            InstantMs(40),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(2),
                pos: btn_pt,
            },
            InstantMs(50),
            false,
        )
        .unwrap();
    assert!(engine.model().modal_open);
    assert!(!engine.focus().ring_visible);

    engine
        .dispatch(RawInput::Back, InstantMs(60), false)
        .unwrap();
    assert!(!engine.model().modal_open);
}

#[test]
fn encoder_profile_auto_edits_single_slider_modal_and_ignores_pointer() {
    let mut storage = Storage::new();
    let mut engine = Engine::<ProfileApp>::new_in_place_with_profile(
        &mut storage,
        ProfileModel {
            modal_open: false,
            brightness: 50,
            saves: 0,
            typed: 0,
        },
        fonts(),
        Rect::new(0, 0, 240, 200),
        InstantMs(0),
        InputProfile::ENCODER,
    )
    .unwrap();

    // Multi-control root scope keeps 2-stage navigation (`editing == false`), ring visible on frame 0.
    assert_eq!(engine.focus().focused_key(), Some(KEY_OPEN_MODAL));
    assert!(engine.focus().ring_visible);
    assert!(!engine.focus().editing);

    // Stray pointer touch is ignored when `profile.pointer == false`.
    let save_pt = center_of(&engine, KEY_SAVE_BTN);
    assert!(
        !engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(1),
                    pos: save_pt,
                },
                InstantMs(10),
                false,
            )
            .unwrap()
    );
    assert_eq!(engine.model().saves, 0);

    // Rotary `Adjust(1)` moves focus to Save, `Adjust(-1)` moves back to Brightness.
    engine
        .dispatch(RawInput::Adjust(1), InstantMs(16), false)
        .unwrap();
    assert_eq!(engine.focus().focused_key(), Some(KEY_SAVE_BTN));
    engine
        .dispatch(RawInput::Adjust(-1), InstantMs(24), false)
        .unwrap();
    assert_eq!(engine.focus().focused_key(), Some(KEY_OPEN_MODAL));

    // Pressing `Activate` opens the single-slider modal -> auto-enters `editing == true` immediately!
    engine
        .dispatch(RawInput::Activate, InstantMs(32), false)
        .unwrap();
    assert!(engine.model().modal_open);
    assert_eq!(engine.focus().focused_key(), Some(KEY_MODAL_SLIDER));
    assert!(
        engine.focus().editing,
        "ENCODER profile must auto-enter editing when modal contains a single editable control"
    );

    // Turning the encoder adjusts brightness immediately without an extra confirm press.
    engine
        .dispatch(RawInput::Adjust(3), InstantMs(40), false)
        .unwrap();
    assert_eq!(engine.model().brightness, 65);

    // Activate exits edit mode, Back dismisses modal and restores focus to KEY_OPEN_MODAL.
    engine
        .dispatch(RawInput::Activate, InstantMs(48), false)
        .unwrap();
    assert!(!engine.focus().editing);
    engine
        .dispatch(RawInput::Back, InstantMs(56), false)
        .unwrap();
    assert!(!engine.model().modal_open);
    assert_eq!(engine.focus().focused_key(), Some(KEY_OPEN_MODAL));
}

#[test]
fn custom_input_profile_drag_threshold_and_repeat_cadence_take_effect() {
    let glove_profile = InputProfile {
        drag_threshold_px: 12,
        repeat_delay_ms: 150,
        repeat_period_ms: 40,
        keep_focus_ring_on_pointer: true,
        initial_focus_ring: true,
        direct_adjust_single_editable: true,
        ..InputProfile::HYBRID
    };
    let mut storage = Storage::new();
    let mut engine = Engine::<ProfileApp>::new_in_place_with_profile(
        &mut storage,
        ProfileModel {
            modal_open: false,
            brightness: 40,
            saves: 0,
            typed: 0,
        },
        fonts(),
        Rect::new(0, 0, 240, 200),
        InstantMs(0),
        glove_profile,
    )
    .unwrap();

    // 1. An 8px vertical wobble (< 12px custom threshold, though > default 6px) must NOT cancel button tap!
    let save_pt = center_of(&engine, KEY_SAVE_BTN);
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: save_pt,
            },
            InstantMs(10),
            false,
        )
        .unwrap();
    let wobbled = Point::new(save_pt.x, save_pt.y - 8);
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(1),
                pos: wobbled,
            },
            InstantMs(20),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: wobbled,
            },
            InstantMs(30),
            false,
        )
        .unwrap();
    assert_eq!(
        engine.model().saves,
        1,
        "8px wobble below 12px threshold must still click Save"
    );
    assert!(
        engine.focus().ring_visible,
        "keep_focus_ring_on_pointer must preserve focus ring on touch"
    );

    // 2. Custom repeat timing (150ms delay + 40ms period) on held AdjustNext inside the slider modal.
    engine.set_input_profile(glove_profile);
    let open_pt = center_of(&engine, KEY_OPEN_MODAL);
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(2),
                pos: open_pt,
            },
            InstantMs(40),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(2),
                pos: open_pt,
            },
            InstantMs(50),
            false,
        )
        .unwrap();
    assert!(engine.model().modal_open);
    assert!(engine.focus().editing);

    let mut scratch = [0u16; 240 * 32];
    engine
        .dispatch(
            RawInput::KeyDown(HoldKey::AdjustNext),
            InstantMs(100),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().brightness, 45);
    engine.present(&mut NullSink, &mut scratch).unwrap();
    assert_eq!(
        engine.wakeup(InstantMs(100)),
        NextWakeup::At(InstantMs(250))
    );

    // At t=250 (100 + 150ms), first auto-repeat fires -> 50, next due at t=290 (250 + 40ms).
    engine.tick(InstantMs(250)).unwrap();
    assert_eq!(engine.model().brightness, 50);
    engine.present(&mut NullSink, &mut scratch).unwrap();
    assert_eq!(
        engine.wakeup(InstantMs(250)),
        NextWakeup::At(InstantMs(290))
    );
    engine.tick(InstantMs(290)).unwrap();
    assert_eq!(engine.model().brightness, 55);
    engine
        .dispatch(RawInput::KeyUp(HoldKey::AdjustNext), InstantMs(295), false)
        .unwrap();
}

#[derive(Default)]
struct PointerThresholdModel {
    last_threshold: u16,
    drag_recognized: bool,
    #[cfg(feature = "multitouch")]
    transform_phases: Vec<GesturePhase>,
}

enum PointerThresholdMsg {
    Pointer(PointerEvent),
    #[cfg(feature = "multitouch")]
    Transform(GesturePhase),
}

struct PointerThresholdApp;

impl App for PointerThresholdApp {
    type Model = PointerThresholdModel;
    type ViewState = ();
    type Msg = PointerThresholdMsg;

    fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
        None
    }

    fn on_pointer(_: &Self::Model, key: Key, event: PointerEvent) -> Option<Self::Msg> {
        (key == KEY_TEXT_BOX).then_some(PointerThresholdMsg::Pointer(event))
    }

    #[cfg(feature = "multitouch")]
    fn accepts_transform(_: &Self::Model, key: Key) -> bool {
        key == KEY_TEXT_BOX
    }

    #[cfg(feature = "multitouch")]
    fn on_transform(_: &Self::Model, key: Key, gesture: TransformGesture) -> Option<Self::Msg> {
        (key == KEY_TEXT_BOX).then_some(PointerThresholdMsg::Transform(gesture.phase))
    }

    fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
        match msg {
            PointerThresholdMsg::Pointer(ev) => {
                m.last_threshold = ev.drag_threshold_px;
                if ev.phase == PointerPhase::Down {
                    m.drag_recognized = false;
                } else if ev.phase == PointerPhase::Move && ev.drag_exceeded() {
                    m.drag_recognized = true;
                }
            }
            #[cfg(feature = "multitouch")]
            PointerThresholdMsg::Transform(phase) => {
                m.transform_phases.push(phase);
            }
        }
        Change::Unchanged
    }

    fn view(_: &Self::Model) -> impl Scene {
        layout(
            KEY_ROOT,
            Props::new().size(Length::Fill(1), Length::Fill(1)),
            |ui| {
                ui.custom(
                    KEY_TEXT_BOX,
                    NodeProps::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .input(InputSpec::TRIGGER.with_pointer_capture(PointerCaptureMode::Free)),
                )
            },
        )
    }
}

#[test]
fn custom_drag_threshold_propagates_to_pointer_event_and_drag_recognition() {
    let mut storage = Storage::new();
    let profile = InputProfile {
        drag_threshold_px: 12,
        ..InputProfile::HYBRID
    };
    let mut engine = Engine::<PointerThresholdApp>::new_in_place_with_profile(
        &mut storage,
        PointerThresholdModel::default(),
        fonts(),
        Rect::new(0, 0, 200, 120),
        InstantMs(0),
        profile,
    )
    .unwrap();

    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(50, 50),
            },
            InstantMs(10),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().last_threshold, 12);
    assert!(!engine.model().drag_recognized);

    // 8px exceeds default threshold (6px) but must NOT trigger drag under drag_threshold_px=12.
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(1),
                pos: Point::new(58, 50),
            },
            InstantMs(20),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().last_threshold, 12);
    assert!(!engine.model().drag_recognized);

    // Reaching 12px promotes to drag recognition.
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(1),
                pos: Point::new(62, 50),
            },
            InstantMs(30),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().last_threshold, 12);
    assert!(engine.model().drag_recognized);
}

#[cfg(feature = "multitouch")]
#[test]
fn custom_pinch_slop_propagates_to_touch_pair_and_delays_begin() {
    let mut storage = Storage::new();
    let profile = InputProfile {
        drag_threshold_px: 20,
        pinch_slop_px: 10,
        ..InputProfile::HYBRID
    };
    let mut engine = Engine::<PointerThresholdApp>::new_in_place_with_profile(
        &mut storage,
        PointerThresholdModel::default(),
        fonts(),
        Rect::new(0, 0, 200, 120),
        InstantMs(0),
        profile,
    )
    .unwrap();

    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(40, 50),
            },
            InstantMs(10),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(2),
                pos: Point::new(80, 50),
            },
            InstantMs(20),
            false,
        )
        .unwrap();
    assert!(
        engine.model().transform_phases.is_empty(),
        "pinch Begin must wait for pinch_slop_px=10 movement"
    );

    // Move second contact by 9px (< 10px pinch_slop_px): still buffered.
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(2),
                pos: Point::new(89, 50),
            },
            InstantMs(30),
            false,
        )
        .unwrap();
    assert!(engine.model().transform_phases.is_empty());

    // Move second contact to 10px from origin: GesturePhase::Begin fires.
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(2),
                pos: Point::new(90, 50),
            },
            InstantMs(40),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().transform_phases, [GesturePhase::Begin]);

    // Updating pinch_slop_px back to 0 via set_input_profile takes effect immediately.
    engine
        .dispatch(RawInput::CancelAll, InstantMs(50), false)
        .unwrap();
    engine.set_input_profile(InputProfile {
        drag_threshold_px: 20,
        pinch_slop_px: 0,
        ..InputProfile::HYBRID
    });
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(3),
                pos: Point::new(40, 50),
            },
            InstantMs(60),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(4),
                pos: Point::new(80, 50),
            },
            InstantMs(70),
            false,
        )
        .unwrap();
    assert_eq!(
        engine.model().transform_phases.last(),
        Some(&GesturePhase::Begin)
    );
}
