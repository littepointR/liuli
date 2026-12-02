use core::convert::Infallible;

use embedded_graphics_core::Pixel;
use embedded_graphics_core::draw_target::DrawTarget;
use embedded_graphics_core::geometry::{OriginDimensions, Size};
use embedded_graphics_core::pixelcolor::{IntoStorage, Rgb565};
use liuli::prelude::*;

const SETTINGS_LF4: &[u8] = include_bytes!("../../../apps/settings/assets/settings.lf4");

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
    fn size(&self) -> Size {
        Size::new(self.w, self.h)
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

#[derive(Clone, Copy, Eq, PartialEq, Debug)]
enum FaultMode {
    Normal,
    DuplicateKey,
    UnmatchedEnd,
    DepthOverflow,
    TextOverflow,
    NodeOverflow,
    KindChangedToLabel,
}

struct FaultModel {
    mode: FaultMode,
    counter: u16,
}

#[derive(Eq, PartialEq, Debug)]
enum FaultMsg {
    SetMode(FaultMode),
}

struct FaultApp;

#[test]
fn text_owner_distinguishes_reused_keys_across_pages_and_modals() {
    const EDITOR: Key = Key(2);
    const ROOT: Key = Key(1);
    const DIALOG: Key = Key(3);

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    enum EditorView {
        #[default]
        Field,
        Dialog,
        Button,
        DialogReusingRoot,
    }

    #[derive(Clone, Copy, Debug, Default)]
    struct Editors {
        page: u8,
        view: EditorView,
        disabled: bool,
        invalid: bool,
        paint_fails: bool,
        edits: u8,
    }

    impl App for Editors {
        type Model = Self;
        type Msg = Self;

        fn view(m: &Self) -> impl Scene {
            let root = if m.view == EditorView::DialogReusingRoot {
                Key(4)
            } else {
                ROOT
            };
            layout(root, NodeProps::new(), move |ui| {
                if m.invalid {
                    return Err(BuildError::InvalidRange);
                }
                let editor = NodeProps::new()
                    .size(Length::Px(10), Length::Px(10))
                    .focusable(true);
                // Keep a painter mounted when the editor changes kind.
                ui.custom(Key(5), NodeProps::new().size(Length::Px(1), Length::Px(1)))?;
                match m.view {
                    EditorView::Field => ui.custom(EDITOR, editor),
                    EditorView::Button => ui.button(EDITOR, editor),
                    EditorView::Dialog | EditorView::DialogReusingRoot => {
                        let modal = if m.view == EditorView::Dialog {
                            DIALOG
                        } else {
                            ROOT
                        };
                        ui.modal(modal, NodeProps::new(), |ui| ui.custom(EDITOR, editor))
                    }
                }
            })
        }
        fn page_id(m: &Self) -> u8 {
            m.page
        }
        fn accepts_text(m: &Self, key: Key) -> bool {
            key == EDITOR && !m.disabled
        }
        fn update_text(m: &mut Self, _: Key, _: TextInput<'_>, _: InstantMs) -> Option<Change> {
            m.edits += 1;
            Some(Change::Unchanged)
        }
        fn paint_model(
            m: &Self,
            _: Key,
            _: &StoredProps,
            _: &mut WidgetCanvas<'_>,
        ) -> Result<(), BuildError> {
            if m.paint_fails {
                Err(BuildError::InvalidRange)
            } else {
                Ok(())
            }
        }
        fn on_action(_: &Self, _: UiAction) -> Option<Self> {
            None
        }
        fn update(m: &mut Self, next: Self, _: InstantMs) -> Change {
            *m = next;
            Change::View
        }
    }

    let mut storage = Storage::new();
    let mut state = Editors::default();
    let mut engine = Engine::<Editors>::new_in_place(
        &mut storage,
        state,
        Lf4Font::from_bytes(SETTINGS_LF4).unwrap(),
        Rect::new(0, 0, 40, 24),
        InstantMs(0),
    )
    .unwrap();
    let original = engine.text_owner().unwrap();
    assert_eq!(
        (original.page, original.scope, original.key),
        (0, ROOT, EDITOR)
    );
    state.page = 1;
    state.invalid = true;
    assert!(engine.send(state, InstantMs(1)).is_err());
    assert_eq!(engine.text_owner(), None);
    assert_eq!(
        engine.try_text(TextInput::Commit("old page"), InstantMs(1)),
        Ok(false)
    );
    assert_eq!(engine.model().edits, 0);
    state.invalid = false;
    engine.send(state, InstantMs(2)).unwrap();
    let page = engine.text_owner().unwrap();
    assert_eq!((page.page, page.scope, page.key), (1, ROOT, EDITOR));
    assert_ne!(original, page);
    state.view = EditorView::Dialog;
    state.invalid = true;
    assert!(engine.send(state, InstantMs(3)).is_err());
    assert_eq!(engine.text_owner(), None);
    assert_eq!(engine.try_text(TextInput::Cancel, InstantMs(3)), Ok(false));
    state.invalid = false;
    state.paint_fails = true;
    assert!(engine.send(state, InstantMs(4)).is_err());
    assert_eq!(engine.text_owner(), None);
    assert_eq!(engine.try_text(TextInput::Cancel, InstantMs(4)), Ok(false));
    assert_eq!(engine.model().edits, 0);
    state.paint_fails = false;
    engine.send(state, InstantMs(5)).unwrap();
    let dialog = engine.text_owner().unwrap();
    assert_eq!((dialog.page, dialog.scope, dialog.key), (1, DIALOG, EDITOR));
    assert_ne!(page, dialog);
    state.paint_fails = true;
    assert!(engine.send(state, InstantMs(6)).is_err());
    assert_eq!(engine.text_owner(), Some(dialog));
    assert_eq!(
        engine.try_text(TextInput::Cancel, InstantMs(6)),
        Err(TransactionError::Build(BuildError::InvalidRange))
    );
    assert_eq!(engine.model().edits, 1);
    state.paint_fails = false;
    state.disabled = true;
    engine.send(state, InstantMs(7)).unwrap();
    assert_eq!(engine.text_owner(), None);

    // Replace either the editor or the active root while retaining their application keys.
    for view in [EditorView::Button, EditorView::DialogReusingRoot] {
        state = Editors::default();
        engine.send(state, InstantMs(8)).unwrap();
        let before = engine.text_owner().unwrap();
        state.view = view;
        state.paint_fails = true;
        assert!(engine.send(state, InstantMs(8)).is_err());
        assert_eq!(engine.text_owner(), None);
        assert_eq!(
            engine.try_text(TextInput::Commit("old"), InstantMs(8)),
            Ok(false)
        );
        assert_eq!(engine.model().edits, 0);
        state.paint_fails = false;
        engine.send(state, InstantMs(8)).unwrap();
        let after = engine.text_owner().unwrap();
        assert_eq!(
            (after.page, after.scope, after.key),
            (before.page, before.scope, before.key)
        );
        assert_ne!(after, before);
        assert_eq!(
            engine.try_text(TextInput::Commit("fresh"), InstantMs(8)),
            Ok(true)
        );
        assert_eq!(engine.model().edits, 1);
    }
}

#[test]
fn paint_only_clock_updates_custom_pixels_without_rebuilding_and_recovers_after_failure() {
    use core::cell::Cell;
    struct Dot;
    struct State {
        views: Cell<u32>,
        spring: SpringDetents<1>,
        fail: bool,
    }
    impl App for Dot {
        type Model = State;
        type Msg = bool;
        fn view(m: &State) -> impl Scene {
            m.views.set(m.views.get() + 1);
            layout(Key(1), NodeProps::new(), |v| {
                v.custom(
                    Key(2),
                    NodeProps::new().size(Length::Px(24), Length::Px(16)),
                )
            })
        }
        fn animations(m: &mut State, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
            bind(Key(2), &mut m.spring);
        }
        fn animation_paints_only(key: Key) -> bool {
            key == Key(2)
        }
        fn paint_model(
            m: &State,
            _: Key,
            _: &StoredProps,
            c: &mut WidgetCanvas<'_>,
        ) -> Result<(), BuildError> {
            if m.fail {
                return Err(BuildError::InvalidRange);
            }
            c.fill(
                Rect::new(m.spring.value(), 0, 2, 2),
                Rgb565::new(31, 63, 31),
            )
        }
        fn update(m: &mut State, fail: bool, _: InstantMs) -> Change {
            m.fail = fail;
            Change::Unchanged
        }
        fn on_action(_: &State, _: UiAction) -> Option<bool> {
            None
        }
    }
    let mut storage = Storage::new();
    let mut spring = SpringDetents::new([0], 0);
    spring.follow(18, InstantMs(0));
    let mut e = Engine::<Dot>::new_in_place(
        &mut storage,
        State {
            views: Cell::new(0),
            spring,
            fail: false,
        },
        Lf4Font::from_bytes(SETTINGS_LF4).unwrap(),
        Rect::new(0, 0, 40, 20),
        InstantMs(0),
    )
    .unwrap();
    let views = e.model().views.get();
    let mut pixels = VecTarget::new(40, 20);
    let mut band = [0; 800];
    e.present_sync(&mut pixels, &mut band).unwrap();
    let first = pixels.fb.clone();
    e.tick(InstantMs(64)).unwrap();
    assert_eq!(e.model().views.get(), views);
    assert!(!e.damage().is_empty());
    e.present_sync(&mut pixels, &mut band).unwrap();
    assert_ne!(pixels.fb, first);
    let before_failure = e.scene_version();
    e.try_message(true, InstantMs(65), false).unwrap();
    assert!(e.tick(InstantMs(96)).is_err());
    assert_eq!(e.scene_version(), before_failure);
    assert!(e.view_pending());
    let previous = pixels.fb.clone();
    e.try_message(false, InstantMs(97), false).unwrap();
    e.present_sync(&mut pixels, &mut band).unwrap();
    assert_ne!(pixels.fb, previous);
    assert!(!e.view_pending());
}

#[test]
fn custom_animation_accepts_overdue_absolute_deadlines() {
    struct Alarm(Option<InstantMs>);
    impl Animation for Alarm {
        fn next_wakeup(&self, _: InstantMs) -> NextWakeup {
            self.0.map_or(NextWakeup::OnEvent, NextWakeup::At)
        }
        fn advance(&mut self, _: InstantMs) -> bool {
            self.0.take().is_some()
        }
        fn cancel(&mut self, _: InstantMs) {
            self.0 = None;
        }
    }
    struct TimedApp;
    impl App for TimedApp {
        type Model = Alarm;
        type Msg = ();
        fn animations(m: &mut Alarm, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
            bind(Key(1), m);
        }
        fn view(_: &Alarm) -> impl Scene {
            layout(Key(1), NodeProps::new(), move |_| Ok(()))
        }
        fn update(_: &mut Alarm, (): (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &Alarm, _: UiAction) -> Option<()> {
            None
        }
    }
    let mut storage = Storage::new();
    let mut app = Engine::<TimedApp>::new_in_place(
        &mut storage,
        Alarm(Some(InstantMs(20))),
        Lf4Font::from_bytes(SETTINGS_LF4).unwrap(),
        Rect::new(0, 0, 80, 40),
        InstantMs(0),
    )
    .unwrap();
    app.tick(InstantMs(12)).unwrap();
    assert_eq!(app.model().0, Some(InstantMs(20)));
    app.tick(InstantMs(49)).unwrap();
    assert_eq!(app.model().0, None);
}

impl App for FaultApp {
    type Model = FaultModel;
    type Msg = FaultMsg;

    fn update(model: &mut Self::Model, msg: Self::Msg, _now: InstantMs) -> Change {
        match msg {
            FaultMsg::SetMode(m) => {
                model.mode = m;
                model.counter += 1;
                Change::View
            }
        }
    }

    fn view(model: &Self::Model) -> impl Scene {
        BrokenScene(model)
    }

    fn on_action(_model: &Self::Model, _event: UiAction) -> Option<Self::Msg> {
        None
    }
}

#[test]
fn failed_transactions_keep_active_frame_and_recover() {
    let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    let screen = Rect::new(0, 0, 120, 80);
    let mut storage = Box::new(Storage::new());
    let mut scratch = [0u16; 120 * 8];
    let mut target = VecTarget::new(120, 80);

    let mut engine = Engine::<FaultApp>::new_in_place(
        &mut storage,
        FaultModel {
            mode: FaultMode::Normal,
            counter: 0,
        },
        font,
        screen,
        InstantMs(0),
    )
    .unwrap();

    // Start pointer capture on button Key(10)
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(20, 15),
            },
            InstantMs(10),
            false,
        )
        .unwrap();
    engine.present_sync(&mut target, &mut scratch).unwrap();
    let baseline_fb = target.fb.clone();
    let id_before = engine.active_tree().get_id(Key(10)).unwrap();
    assert_eq!(engine.last_build_error(), None);

    for (mode, expected_err) in [
        (FaultMode::DuplicateKey, BuildError::DuplicateKey),
        (FaultMode::UnmatchedEnd, BuildError::UnclosedContainer),
        (FaultMode::DepthOverflow, BuildError::Depth),
        (FaultMode::TextOverflow, BuildError::TextBytes),
        (FaultMode::NodeOverflow, BuildError::Nodes),
    ] {
        engine
            .message(FaultMsg::SetMode(mode), InstantMs(20), false)
            .unwrap();
        assert!(engine.view_pending());
        assert_eq!(engine.last_build_error(), Some(expected_err));
        assert_eq!(
            engine
                .try_message(FaultMsg::SetMode(mode), InstantMs(20), false)
                .unwrap_err(),
            TransactionError::Build(expected_err)
        );
        assert_eq!(engine.last_build_error(), Some(expected_err));
        // Must NOT spin NextWakeup::Now when damage is empty & view failed!
        assert_eq!(
            engine.next_wakeup(InstantMs(20), false),
            NextWakeup::OnEvent
        );
        assert_eq!(engine.active_tree().get_id(Key(10)), Some(id_before));
        assert!(engine.pointer().captured_slot().is_some());
        assert!(engine.damage().is_empty());

        // Re-rendering active snapshot matches pixel-for-pixel
        let mut check_target = VecTarget::new(120, 80);
        let mut check_dmg = DamageSet::new();
        check_dmg.mark_full_screen(screen);
        liuli::render::present_sync(
            &mut check_target,
            &mut scratch,
            screen,
            8,
            engine.active_commands(),
            &mut check_dmg,
            engine.active_tree(),
            engine.fonts(),
        )
        .unwrap();
        assert_eq!(check_target.fb, baseline_fb);
    }

    // Recover with valid build
    engine
        .try_message(FaultMsg::SetMode(FaultMode::Normal), InstantMs(30), false)
        .unwrap();
    assert!(!engine.view_pending());
    assert_eq!(engine.last_build_error(), None);
    assert_eq!(engine.active_tree().get_id(Key(10)), Some(id_before));

    // Kind change clears pointer capture and issues new generation
    engine
        .try_message(
            FaultMsg::SetMode(FaultMode::KindChangedToLabel),
            InstantMs(40),
            false,
        )
        .unwrap();
    assert!(engine.pointer().captured_slot().is_none());
    let id_after = engine.active_tree().get_id(Key(10)).unwrap();
    assert_ne!(id_before, id_after);
    assert!(!engine.active_tree().is_id_valid(id_before));
    assert_eq!(engine.last_build_error(), None);
}

#[test]
fn try_dispatch_message_and_advance_surface_busy_time_and_build_errors() {
    let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    let screen = Rect::new(0, 0, 120, 80);
    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<FaultApp>::new_in_place(
        &mut storage,
        FaultModel {
            mode: FaultMode::Normal,
            counter: 0,
        },
        font,
        screen,
        InstantMs(100),
    )
    .unwrap();

    // DMA busy returns Busy(msg/input) without touching state
    assert!(matches!(
        engine.try_message(
            FaultMsg::SetMode(FaultMode::DuplicateKey),
            InstantMs(105),
            true
        ),
        Err(TransactionError::Busy(FaultMsg::SetMode(
            FaultMode::DuplicateKey
        )))
    ));
    assert_eq!(engine.last_build_error(), None);

    assert!(matches!(
        engine.try_dispatch(RawInput::Activate, InstantMs(105), true),
        Err(TransactionError::Busy(RawInput::Activate))
    ));

    // Backwards time returns WentBackwards
    assert_eq!(
        engine.try_message(FaultMsg::SetMode(FaultMode::Normal), InstantMs(99), false),
        Err(TransactionError::WentBackwards)
    );
    assert_eq!(
        engine.try_dispatch(RawInput::Activate, InstantMs(99), false),
        Err(TransactionError::WentBackwards)
    );
    assert_eq!(
        engine.try_advance(InstantMs(99), false),
        Err(TransactionError::WentBackwards)
    );

    // Clear initial damage then fail via try_message -> next_wakeup stays OnEvent
    let mut target = VecTarget::new(120, 80);
    let mut scratch = [0u16; 120 * 8];
    engine.present_sync(&mut target, &mut scratch).unwrap();
    assert!(engine.damage().is_empty());

    assert_eq!(
        engine.try_message(
            FaultMsg::SetMode(FaultMode::DepthOverflow),
            InstantMs(110),
            false
        ),
        Err(TransactionError::Build(BuildError::Depth))
    );
    assert!(engine.view_pending());
    assert_eq!(engine.last_build_error(), Some(BuildError::Depth));
    assert_eq!(
        engine.next_wakeup(InstantMs(110), false),
        NextWakeup::OnEvent
    );

    // try_advance with valid time succeeds and leaves last_build_error untouched while OnEvent holds
    assert_eq!(engine.try_advance(InstantMs(120), false), Ok(false));
    assert_eq!(engine.last_build_error(), Some(BuildError::Depth));

    // Valid message recovers cleanly
    engine
        .try_message(FaultMsg::SetMode(FaultMode::Normal), InstantMs(130), false)
        .unwrap();
    assert!(!engine.view_pending());
    assert_eq!(engine.last_build_error(), None);
}

struct DeferredDmaSink<'a> {
    in_flight: Option<InFlightBand<'a>>,
    ready_to_finish: bool,
    reject_next: bool,
}

impl<'a> DeferredDmaSink<'a> {
    fn new() -> Self {
        Self {
            in_flight: None,
            ready_to_finish: false,
            reject_next: false,
        }
    }
}

impl<'a> DmaSink<'a> for DeferredDmaSink<'a> {
    type Error = &'static str;

    fn try_start(&mut self, band: ReadyBand<'a>) -> StartOutcome<'a, Self::Error> {
        if self.reject_next {
            self.reject_next = false;
            return StartOutcome::Rejected("bus err", band);
        }
        if self.in_flight.is_some() {
            return StartOutcome::Busy(band);
        }
        self.in_flight = Some(band.into_in_flight());
        self.ready_to_finish = false;
        StartOutcome::Started
    }

    fn poll_complete(&mut self) -> PollOutcome<'a, Self::Error> {
        if !self.ready_to_finish {
            return PollOutcome::Pending;
        }
        let Some(band) = self.in_flight.take() else {
            return PollOutcome::Pending;
        };
        let m = band.meta();
        PollOutcome::Completed {
            slot: m.slot,
            frame: m.frame,
            seq: m.seq,
            band: band.confirm_stopped(),
        }
    }
}

#[test]
fn engine_dma_frame_lock_and_metrics_prevent_bypass() {
    let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    let screen = Rect::new(0, 0, 120, 80);
    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<FaultApp>::new_in_place(
        &mut storage,
        FaultModel {
            mode: FaultMode::Normal,
            counter: 0,
        },
        font,
        screen,
        InstantMs(0),
    )
    .unwrap();

    let expected_measured = engine.last_metrics().measured_nodes;
    assert!(expected_measured > 0);

    let mut band_a = [0u16; 120 * 8];
    let mut band_b = [0u16; 120 * 8];
    let mut dma = DmaCoordinator::new(&mut band_a, &mut band_b);
    let mut sink = DeferredDmaSink::new();

    // First DMA poll starts frame and leaves engine locked (Pending).
    let st0 = engine.poll_dma(&mut dma, &mut sink).unwrap();
    assert_eq!(st0, PresentStatus::Pending);
    assert!(engine.is_dma_busy());
    assert_eq!(engine.last_metrics().measured_nodes, expected_measured);

    // Every mutating entry MUST refuse or defer while DMA is active — even with dma_busy = false!
    assert_eq!(
        engine.try_dispatch(RawInput::Activate, InstantMs(10), false),
        Err(TransactionError::Busy(RawInput::Activate))
    );
    assert_eq!(
        engine.dispatch(RawInput::Activate, InstantMs(10), false),
        Err(DispatchError::Busy(RawInput::Activate))
    );
    assert_eq!(
        engine.try_message(FaultMsg::SetMode(FaultMode::Normal), InstantMs(10), false),
        Err(TransactionError::Busy(FaultMsg::SetMode(FaultMode::Normal)))
    );
    assert_eq!(
        engine.message(FaultMsg::SetMode(FaultMode::Normal), InstantMs(10), false),
        Err(DispatchError::Busy(FaultMsg::SetMode(FaultMode::Normal)))
    );
    assert_eq!(
        engine.commit_view(InstantMs(10)),
        Err(TransactionError::Busy(()))
    );
    assert_eq!(engine.reemit_commands(), Err(TransactionError::Busy(())));
    assert_eq!(
        engine.try_set_focus_ring_visible(true),
        Err(TransactionError::Busy(()))
    );
    assert!(!engine.focus().ring_visible);
    let profile_before = engine.input_profile();
    assert_eq!(
        engine.try_set_input_profile(InputProfile::ENCODER, InstantMs(10)),
        Err(TransactionError::Busy(()))
    );
    assert_eq!(engine.input_profile(), profile_before);
    assert!(matches!(
        engine.try_model_mut(),
        Err(TransactionError::Busy(()))
    ));
    assert!(matches!(
        engine.try_with_model(|m| m.counter += 1),
        Err(TransactionError::Busy(()))
    ));
    assert_eq!(engine.model().counter, 0);

    let mut sync_target = VecTarget::new(120, 80);
    let mut scratch = [0u16; 120 * 8];
    assert_eq!(
        engine.present_sync(&mut sync_target, &mut scratch),
        Err(PresentError::DmaBusy)
    );

    // Foreign DmaCoordinator is rejected while locked.
    let mut foreign_a = [0u16; 120 * 8];
    let mut foreign_b = [0u16; 120 * 8];
    let mut foreign_dma = DmaCoordinator::new(&mut foreign_a, &mut foreign_b);
    assert_eq!(
        engine.poll_dma(&mut foreign_dma, &mut sink),
        Err(PresentError::DmaBusy)
    );

    // try_advance with dma_busy=false still records clock & timer_pending_after_dma without committing!
    assert_eq!(engine.try_advance(InstantMs(25), false), Ok(false));
    assert_eq!(
        engine.next_wakeup(InstantMs(25), false),
        NextWakeup::OnEvent
    );

    // Multiple Pending polls must NOT double-count measured_nodes.
    sink.ready_to_finish = true;
    let st1 = engine.poll_dma(&mut dma, &mut sink).unwrap();
    assert_eq!(st1, PresentStatus::Pending);
    assert_eq!(engine.last_metrics().measured_nodes, expected_measured);

    // Drive DMA frame to completion.
    while engine.poll_dma(&mut dma, &mut sink).unwrap() != PresentStatus::Presented {
        sink.ready_to_finish = true;
    }
    assert!(!engine.is_dma_busy());
    assert_eq!(engine.last_metrics().measured_nodes, expected_measured);
    assert_eq!(engine.next_wakeup(InstantMs(25), false), NextWakeup::Now);

    // Backwards time relative to time recorded during DMA fails!
    assert_eq!(
        engine.try_advance(InstantMs(24), false),
        Err(TransactionError::WentBackwards)
    );

    // Deferred advance runs once, after which Idle poll sees measured_nodes == 0.
    assert_eq!(engine.try_advance(InstantMs(30), false), Ok(false));
    assert_eq!(
        engine.next_wakeup(InstantMs(30), false),
        NextWakeup::OnEvent
    );
    assert_eq!(
        engine.poll_dma(&mut dma, &mut sink).unwrap(),
        PresentStatus::Idle
    );
    assert_eq!(engine.last_metrics().measured_nodes, 0);

    // Now mutations & try_with_model work again; Rejection unlocks cleanly.
    engine.try_with_model(|m| m.counter += 7).unwrap();
    assert_eq!(engine.model().counter, 7);
    engine.try_set_focus_ring_visible(true).unwrap();
    assert!(engine.focus().ring_visible);

    sink.reject_next = true;
    assert_eq!(
        engine.poll_dma(&mut dma, &mut sink),
        Err(PresentError::Target("bus err"))
    );
    assert!(!engine.is_dma_busy());
    assert!(engine.damage().is_full_screen());
}

struct RepeatModel {
    page: u8,
    count: i32,
    slider: i16,
    btn_enabled: bool,
    modal_open: bool,
    fail_page: bool,
    page_mem: [(Option<Key>, i32); 2],
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum RepeatMsg {
    Inc,
    SetSlider(i16),
    SwitchPage(u8),
    OpenModal,
}

struct RepeatApp;

impl App for RepeatApp {
    type Model = RepeatModel;
    type Msg = RepeatMsg;

    fn page_id(model: &Self::Model) -> u8 {
        model.page
    }

    fn is_tab_key(key: Key) -> bool {
        key == Key(200)
    }

    fn page_restore(model: &Self::Model, page: u8) -> PageRestore {
        let (fk, sy) = model.page_mem[(page as usize).min(1)];
        PageRestore {
            scroll_key: Some(Key(2)),
            scroll_y: sy,
            focus_key: fk,
        }
    }

    fn on_page_committed(
        model: &mut Self::Model,
        old_page: u8,
        saved_focus: Option<Key>,
        _saved_scroll_key: Option<Key>,
        saved_scroll_y: i32,
    ) {
        model.page_mem[(old_page as usize).min(1)] = (saved_focus, saved_scroll_y);
    }

    fn update(model: &mut Self::Model, msg: Self::Msg, _now: InstantMs) -> Change {
        match msg {
            RepeatMsg::Inc => {
                model.count += 1;
                Change::View
            }
            RepeatMsg::SetSlider(v) => {
                model.slider = v.clamp(0, 100);
                Change::View
            }
            RepeatMsg::SwitchPage(p) => {
                model.page = p;
                Change::View
            }
            RepeatMsg::OpenModal => {
                model.modal_open = true;
                Change::View
            }
        }
    }

    fn view(model: &Self::Model) -> impl Scene {
        let mut root_p = NodeProps::new();
        root_p.width = Length::Fill(1);
        root_p.height = Length::Fill(1);
        layout(Key(1), root_p, move |ui| {
            ui.stack(
                Key(90),
                NodeProps {
                    width: Length::Fill(1),
                    height: Length::Fill(1),
                    ..NodeProps::new()
                },
                |ui| {
                    if model.page == 1 && model.fail_page {
                        ui.label(Key(1), NodeProps::new())?; // duplicate key triggers rollback
                    }
                    ui.column(
                        Key(91),
                        NodeProps {
                            width: Length::Fill(1),
                            height: Length::Fill(1),
                            ..NodeProps::new()
                        },
                        |ui| {
                            let mut tab = NodeProps::new();
                            tab.width = Length::Px(80);
                            tab.height = Length::Px(20);
                            tab.focusable = true;
                            tab.text = TextRef::Static("Tab");
                            ui.button(Key(200), tab)?;

                            ui.scroll_y(
                                Key(2),
                                NodeProps {
                                    width: Length::Fill(1),
                                    height: Length::Px(80),
                                    ..NodeProps::new()
                                },
                                |ui| {
                                    // Repeatable button at top of scroll (y=20..50)
                                    let mut rp = NodeProps::new();
                                    rp.width = Length::Px(100);
                                    rp.height = Length::Px(30);
                                    rp.focusable = true;
                                    rp.enabled = model.btn_enabled;
                                    rp.repeatable = true;
                                    rp.text = TextRef::Static("+");
                                    ui.button(Key(10), rp)?;

                                    // Non-repeatable button (y=50..80)
                                    let mut nrp = NodeProps::new();
                                    nrp.width = Length::Px(100);
                                    nrp.height = Length::Px(30);
                                    nrp.focusable = true;
                                    nrp.repeatable = false;
                                    nrp.text = TextRef::Static("Once");
                                    ui.button(Key(11), nrp)?;

                                    // Slider (y=80..104)
                                    let mut sl = NodeProps::new();
                                    sl.width = Length::Px(100);
                                    sl.height = Length::Px(24);
                                    sl.min = 0;
                                    sl.max = 100;
                                    sl.step = 5;
                                    sl.value = model.slider;
                                    sl.focusable = true;
                                    ui.slider(Key(12), sl)?;

                                    // Tall spacer so ScrollY overflows
                                    ui.label(
                                        Key(13),
                                        NodeProps {
                                            width: Length::Px(100),
                                            height: Length::Px(60),
                                            ..NodeProps::new()
                                        },
                                    )
                                },
                            )
                        },
                    )?;

                    if model.modal_open {
                        ui.modal(
                            Key(300),
                            NodeProps {
                                width: Length::Fill(1),
                                height: Length::Fill(1),
                                overlay_alpha: 8,
                                ..NodeProps::new()
                            },
                            |ui| {
                                ui.button(
                                    Key(301),
                                    NodeProps {
                                        width: Length::Px(60),
                                        height: Length::Px(24),
                                        focusable: true,
                                        text: TextRef::Static("OK"),
                                        ..NodeProps::new()
                                    },
                                )
                            },
                        )?;
                    }
                    Ok(())
                },
            )
        })
    }

    fn on_action(_model: &Self::Model, event: UiAction) -> Option<Self::Msg> {
        match (event.key, event.kind) {
            (Key(10) | Key(11), ActionKind::Activate) => Some(RepeatMsg::Inc),
            (Key(12), ActionKind::SetValue(v)) => Some(RepeatMsg::SetSlider(v)),
            (Key(200), ActionKind::Activate) => Some(RepeatMsg::SwitchPage(1)),
            _ => None,
        }
    }
}

#[test]
fn profile_switch_publishes_focus_pixels_and_releases_an_attached_pointer() {
    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<RepeatApp>::new_in_place_with_profile(
        &mut storage,
        RepeatModel {
            page: 0,
            count: 0,
            slider: 50,
            btn_enabled: true,
            modal_open: false,
            fail_page: false,
            page_mem: [(None, 0); 2],
        },
        FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).unwrap()),
        Rect::new(0, 0, 120, 120),
        InstantMs(0),
        InputProfile::TOUCH_ONLY,
    )
    .unwrap();
    let mut display = VecTarget::new(120, 120);
    let mut band = [0; 120 * 8];
    engine.present_sync(&mut display, &mut band).unwrap();
    let without_ring = display.fb.clone();
    engine.set_input_profile(InputProfile::ENCODER);
    engine.present_sync(&mut display, &mut band).unwrap();
    assert!(engine.focus().ring_visible);
    assert_ne!(display.fb, without_ring);
    let incremental = display.fb.clone();
    engine.commit_view(InstantMs(0)).unwrap();
    engine.invalidate_screen().unwrap();
    engine.present_sync(&mut display, &mut band).unwrap();
    assert_eq!(display.fb, incremental);
    engine.set_input_profile(InputProfile::TOUCH_ONLY);
    engine.present_sync(&mut display, &mut band).unwrap();
    assert_eq!(display.fb, without_ring);

    let pos = Point::new(40, 30);
    let down = RawInput::PointerDown {
        id: PointerId(1),
        pos,
    };
    let up = RawInput::PointerUp {
        id: PointerId(1),
        pos,
    };
    engine.handle_input(down, InstantMs(1)).unwrap();
    assert!(engine.repeat().is_active());
    engine
        .try_set_input_profile(InputProfile::ENCODER, InstantMs(500))
        .unwrap();
    assert!(!engine.repeat().is_active());
    assert!(engine.pointer().active_id().is_none());
    assert!(!engine.active_tree().node_by_key(Key(10)).unwrap().pressed);
    engine.tick(InstantMs(500)).unwrap();
    assert!(!engine.handle_input(up, InstantMs(501)).unwrap());
    assert_eq!(engine.model().count, 0);
    engine.set_input_profile(InputProfile::HYBRID);
    engine.handle_input(down, InstantMs(502)).unwrap();
    engine.handle_input(up, InstantMs(503)).unwrap();
    assert_eq!(engine.model().count, 1);
}

#[test]
fn disabled_key_input_and_stale_keyup_leave_pointer_holds_intact() {
    struct HoldApp;
    impl App for HoldApp {
        type Model = Vec<ActionKind>;
        type Msg = ActionKind;
        fn view(_: &Self::Model) -> impl Scene {
            layout(Key(1), NodeProps::new(), |ui| {
                ui.button(
                    Key(2),
                    NodeProps::new()
                        .size(Length::Px(70), Length::Px(40))
                        .input(InputSpec::HOLD_CONFIRM),
                )
            })
        }
        fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
            Some(action.kind)
        }
        fn update(model: &mut Self::Model, kind: ActionKind, _: InstantMs) -> Change {
            model.push(kind);
            Change::Unchanged
        }
    }

    let mut storage = Storage::new();
    let mut engine = Engine::<HoldApp>::new_in_place_with_profile(
        &mut storage,
        Vec::new(),
        FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).unwrap()),
        Rect::new(0, 0, 100, 80),
        InstantMs(0),
        InputProfile::TOUCH_ONLY,
    )
    .unwrap();
    let id = PointerId(0);
    let pos = Point::new(20, 20);
    let down = RawInput::PointerDown { id, pos };
    let up = RawInput::PointerUp { id, pos };
    let key_down = RawInput::KeyDown(HoldKey::Activate);
    let key_up = RawInput::KeyUp(HoldKey::Activate);
    engine.handle_input(down, InstantMs(10)).unwrap();
    for raw in [
        key_down,
        RawInput::Nav(NavDir::Next),
        key_up,
        RawInput::Adjust(1),
    ] {
        assert!(!engine.handle_input(raw, InstantMs(20)).unwrap());
        assert!(engine.repeat().is_active());
    }
    engine.tick(InstantMs(1500)).unwrap();
    engine.handle_input(up, InstantMs(1501)).unwrap();
    assert_eq!(engine.model(), &[ActionKind::LongPress]);

    engine
        .try_set_input_profile(InputProfile::HYBRID, InstantMs(1510))
        .unwrap();
    engine.handle_input(key_down, InstantMs(1520)).unwrap();
    engine
        .handle_input(RawInput::KeyCancel(HoldKey::Activate), InstantMs(1530))
        .unwrap();
    engine.handle_input(down, InstantMs(1540)).unwrap();
    engine.handle_input(key_up, InstantMs(1545)).unwrap();
    assert!(!engine.handle_input(key_down, InstantMs(1548)).unwrap());
    engine.handle_input(key_up, InstantMs(1550)).unwrap();
    assert_eq!(engine.model(), &[ActionKind::LongPress]);
    assert!(engine.active_tree().node_by_key(Key(2)).unwrap().pressed);
    engine.handle_input(up, InstantMs(1560)).unwrap();
    assert_eq!(
        engine.model(),
        &[ActionKind::LongPress, ActionKind::Activate]
    );

    // A finger taking over an active key press owns both the paint and the release.
    engine.handle_input(key_down, InstantMs(1600)).unwrap();
    engine.handle_input(down, InstantMs(1610)).unwrap();
    assert!(engine.active_tree().node_by_key(Key(2)).unwrap().pressed);
    engine.handle_input(key_up, InstantMs(1620)).unwrap();
    engine.tick(InstantMs(3000)).unwrap();
    engine.handle_input(up, InstantMs(3010)).unwrap();
    assert_eq!(
        engine.model(),
        &[
            ActionKind::LongPress,
            ActionKind::Activate,
            ActionKind::LongPress
        ]
    );
}

#[test]
fn long_press_repeat_timing_bounding_and_cancellation() {
    let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    let screen = Rect::new(0, 0, 120, 120);
    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<RepeatApp>::new_in_place(
        &mut storage,
        RepeatModel {
            page: 0,
            count: 0,
            slider: 50,
            btn_enabled: true,
            modal_open: false,
            fail_page: false,
            page_mem: [(None, 0); 2],
        },
        font,
        screen,
        InstantMs(0),
    )
    .unwrap();
    let mut scr = VecTarget::new(120, 120);
    let mut scratch = [0u16; 120 * 8];
    engine.present_sync(&mut scr, &mut scratch).unwrap();

    // 1. PointerDown on repeatable button Key(10) at y=30
    engine
        .try_dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(40, 30),
            },
            InstantMs(0),
            false,
        )
        .unwrap();
    engine.present_sync(&mut scr, &mut scratch).unwrap();
    assert!(engine.repeat().is_active());
    assert_eq!(
        engine.next_wakeup(InstantMs(0), false),
        NextWakeup::At(InstantMs(REPEAT_DELAY_MS))
    );

    // At 399 ms: NOT fired yet
    assert!(!engine.try_advance(InstantMs(399), false).unwrap());
    assert_eq!(engine.model().count, 0);

    // At 400 ms: first repeat fires -> 1, next wakeup at 480 ms
    assert!(engine.try_advance(InstantMs(400), false).unwrap());
    engine.present_sync(&mut scr, &mut scratch).unwrap();
    assert_eq!(engine.model().count, 1);
    assert_eq!(
        engine.next_wakeup(InstantMs(400), false),
        NextWakeup::At(InstantMs(480))
    );

    // At 480 ms: second repeat fires -> 2
    assert!(engine.try_advance(InstantMs(480), false).unwrap());
    assert_eq!(engine.model().count, 2);

    // Releasing after repeat fired must cancel repeat WITHOUT firing an extra duplicate click!
    engine
        .try_dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(40, 30),
            },
            InstantMs(490),
            false,
        )
        .unwrap();
    assert!(!engine.repeat().is_active());
    assert_eq!(engine.model().count, 2);

    // 2. KeyDown(Activate) on repeatable button + huge time jump bounded by MAX_REPEAT_STEPS_PER_ADVANCE (8)
    engine
        .try_dispatch(RawInput::KeyDown(HoldKey::Activate), InstantMs(1000), false)
        .unwrap();
    assert_eq!(engine.model().count, 3);
    assert!(engine.try_advance(InstantMs(10_000), false).unwrap());
    assert_eq!(
        engine.model().count,
        3 + (MAX_REPEAT_STEPS_PER_ADVANCE as i32)
    );
    engine
        .try_dispatch(RawInput::KeyUp(HoldKey::Activate), InstantMs(10_010), false)
        .unwrap();
    assert!(!engine.repeat().is_active());

    // 3. Cancellation by drag past DRAG_THRESHOLD_PX
    engine
        .try_dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(40, 30),
            },
            InstantMs(10_100),
            false,
        )
        .unwrap();
    assert!(engine.repeat().is_active());
    engine
        .try_dispatch(
            RawInput::PointerMove {
                id: PointerId(1),
                pos: Point::new(40, 15),
            },
            InstantMs(10_110),
            false,
        )
        .unwrap();
    assert!(!engine.repeat().is_active());
    engine
        .try_dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(40, 15),
            },
            InstantMs(10_120),
            false,
        )
        .unwrap();
    // Scroll back to 0 so button stays visible for remaining subtests
    let before_count = engine.model().count;
    engine
        .try_dispatch(RawInput::Nav(NavDir::Next), InstantMs(10_130), false)
        .unwrap();

    // 4. Non-repeatable button Key(11): MUST NOT arm repeat!
    assert_eq!(engine.focus().focused_key(), Some(Key(11)));
    engine
        .try_dispatch(
            RawInput::KeyDown(HoldKey::Activate),
            InstantMs(10_200),
            false,
        )
        .unwrap();
    assert!(!engine.repeat().is_active());
    assert!(!engine.try_advance(InstantMs(11_000), false).unwrap());
    assert_eq!(engine.model().count, before_count + 1);
    engine
        .try_dispatch(RawInput::KeyUp(HoldKey::Activate), InstantMs(11_010), false)
        .unwrap();

    // 5. Slider editing repeat + cancel on Back & PointerCancel & Modal open & Target disabled
    engine
        .try_dispatch(RawInput::Nav(NavDir::Next), InstantMs(11_100), false)
        .unwrap();
    assert_eq!(engine.focus().focused_key(), Some(Key(12)));
    engine
        .try_dispatch(RawInput::Activate, InstantMs(11_110), false)
        .unwrap();
    assert!(engine.focus().editing);
    engine
        .try_dispatch(
            RawInput::KeyDown(HoldKey::AdjustNext),
            InstantMs(11_200),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().slider, 55);
    assert!(engine.repeat().is_active());
    engine.try_advance(InstantMs(11_600), false).unwrap();
    assert_eq!(engine.model().slider, 60);
    engine
        .try_dispatch(RawInput::Back, InstantMs(11_620), false)
        .unwrap();
    assert!(!engine.focus().editing);
    assert!(!engine.repeat().is_active());

    // Target disabled while held cancels repeat cleanly
    engine
        .try_dispatch(RawInput::Nav(NavDir::Next), InstantMs(11_700), false)
        .unwrap(); // Tab 200
    engine
        .try_dispatch(RawInput::Nav(NavDir::Next), InstantMs(11_710), false)
        .unwrap(); // Button 10
    assert_eq!(engine.focus().focused_key(), Some(Key(10)));
    engine
        .try_dispatch(
            RawInput::KeyDown(HoldKey::Activate),
            InstantMs(11_800),
            false,
        )
        .unwrap();
    assert!(engine.repeat().is_active());
    engine.try_with_model(|m| m.btn_enabled = false).unwrap();
    engine.commit_view(InstantMs(11_850)).unwrap();
    assert!(!engine.repeat().is_active());

    // Re-enable button, hold, then open Modal -> cancels repeat
    engine.try_with_model(|m| m.btn_enabled = true).unwrap();
    engine.commit_view(InstantMs(11_900)).unwrap();
    engine
        .try_dispatch(
            RawInput::PointerCancel { id: PointerId(1) },
            InstantMs(11_910),
            false,
        )
        .unwrap();
    engine
        .try_dispatch(RawInput::Nav(NavDir::Next), InstantMs(11_930), false)
        .unwrap();
    assert_eq!(engine.focus().focused_key(), Some(Key(10)));
    engine
        .try_dispatch(
            RawInput::KeyDown(HoldKey::Activate),
            InstantMs(12_000),
            false,
        )
        .unwrap();
    assert!(engine.repeat().is_active());
    engine
        .try_message(RepeatMsg::OpenModal, InstantMs(12_050), false)
        .unwrap();
    assert!(!engine.repeat().is_active());
}

#[test]
fn nested_focus_notifies_each_viewport_and_restores_the_declared_key() {
    #[derive(Default)]
    struct Model {
        page: u8,
        outer: i32,
        inner: i32,
        notifications: usize,
        fail_paint: bool,
        saved: PageRestore,
    }
    #[derive(Debug)]
    enum Msg {
        Scroll(Key, i32),
        Switch(u8),
    }
    struct Pages;
    impl App for Pages {
        type Model = Model;
        type Msg = Msg;
        fn page_id(m: &Model) -> u8 {
            m.page
        }
        fn update(m: &mut Model, msg: Msg, _: InstantMs) -> Change {
            if matches!(msg, Msg::Scroll(_, _)) {
                m.notifications += 1;
            }
            match msg {
                Msg::Scroll(Key(2), y) => m.outer = y,
                Msg::Scroll(Key(4), x) => m.inner = x,
                Msg::Scroll(_, _) => unreachable!(),
                Msg::Switch(page) => m.page = page,
            }
            Change::View
        }
        fn view(m: &Model) -> impl Scene {
            layout(Key(1), NodeProps::new(), move |ui| {
                if m.page == 1 {
                    return ui.label(Key(9), NodeProps::new());
                }
                ui.scroll_y(
                    Key(2),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Fill(1)),
                    |outer| {
                        outer.custom(
                            Key(3),
                            NodeProps::new().size(Length::Fill(1), Length::Px(40)),
                        )?;
                        outer.scroll_x(
                            Key(4),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(40)),
                            |inner| {
                                for k in 5..8 {
                                    inner.button(
                                        Key(k),
                                        NodeProps::new()
                                            .width(Length::Px(80))
                                            .height(Length::Px(34))
                                            .focusable(true),
                                    )?;
                                }
                                Ok(())
                            },
                        )
                    },
                )
            })
        }
        fn paint_model(
            m: &Model,
            _: Key,
            _: &StoredProps,
            _: &mut WidgetCanvas<'_>,
        ) -> Result<(), BuildError> {
            if m.fail_paint {
                Err(BuildError::InvalidRange)
            } else {
                Ok(())
            }
        }
        fn on_action(_: &Model, _: UiAction) -> Option<Msg> {
            None
        }
        fn on_scroll(_: &Model, key: Key, offset: i32) -> Option<Msg> {
            Some(Msg::Scroll(key, offset))
        }
        fn page_restore(m: &Model, page: u8) -> PageRestore {
            if page == 0 {
                PageRestore {
                    scroll_key: Some(Key(4)),
                    ..m.saved
                }
            } else {
                PageRestore::default()
            }
        }
        fn on_page_committed(
            m: &mut Model,
            old: u8,
            focus: Option<Key>,
            scroll: Option<Key>,
            offset: i32,
        ) {
            if old == 0 {
                m.saved = PageRestore {
                    focus_key: focus,
                    scroll_key: scroll,
                    scroll_y: offset,
                };
            }
        }
    }
    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<Pages>::new_in_place(
        &mut storage,
        Model::default(),
        Lf4Font::from_bytes(SETTINGS_LF4).unwrap(),
        Rect::new(0, 0, 120, 60),
        InstantMs(0),
    )
    .unwrap();
    let offsets = |e: &Engine<'_, '_, Pages>| {
        let tree = e.active_tree();
        (
            tree.node_by_key(Key(2)).unwrap().scroll_y,
            tree.node_by_key(Key(4)).unwrap().scroll_y,
        )
    };
    let initial = offsets(&engine);
    let version = engine.scene_version();
    engine.try_with_model(|m| m.fail_paint = true).unwrap();
    assert_eq!(
        engine.try_dispatch(RawInput::Nav(NavDir::Next), InstantMs(1), false),
        Err(TransactionError::Build(BuildError::InvalidRange))
    );
    assert_eq!(offsets(&engine), initial);
    assert_eq!(engine.scene_version(), version);
    assert_eq!(engine.model().notifications, 2);
    assert!(engine.commit_view(InstantMs(1)).is_err());
    engine.try_with_model(|m| m.fail_paint = false).unwrap();
    engine.commit_view(InstantMs(1)).unwrap();
    assert_eq!(engine.model().notifications, 2);
    let y = engine.active_tree().node_by_key(Key(2)).unwrap().scroll_y;
    let x = engine.active_tree().node_by_key(Key(4)).unwrap().scroll_y;
    assert!(x > 0 && y > 0);
    assert_eq!((engine.model().outer, engine.model().inner), (y, x));
    engine
        .try_message(Msg::Switch(1), InstantMs(2), false)
        .unwrap();
    assert_eq!(
        engine.model().saved,
        PageRestore {
            focus_key: Some(Key(6)),
            scroll_key: Some(Key(4)),
            scroll_y: x
        }
    );
    engine
        .try_message(Msg::Switch(0), InstantMs(3), false)
        .unwrap();
    assert_eq!(
        engine.active_tree().node_by_key(Key(4)).unwrap().scroll_y,
        x
    );
    assert_eq!(engine.focus().focused_key(), Some(Key(6)));

    // Horizontal and vertical drags start in the same nested viewport.
    // Only the winner may move after release, including after a page is remounted.
    let id = PointerId(1);
    let offsets = |e: &Engine<'_, '_, Pages>| {
        let tree = e.active_tree();
        (
            tree.node_by_key(Key(2)).unwrap().scroll_y,
            tree.node_by_key(Key(4)).unwrap().scroll_y,
        )
    };
    let gesture = |engine: &mut Engine<'_, '_, Pages>, time, horizontal: bool| {
        let r = engine
            .active_tree()
            .node_by_key(Key(4))
            .unwrap()
            .visible_rect;
        let start = Point::new(r.x + 60, r.y + 3);
        let end = if horizontal {
            Point::new(start.x - 16, start.y)
        } else {
            Point::new(start.x, start.y + 8)
        };
        engine
            .handle_input(RawInput::PointerDown { id, pos: start }, InstantMs(time))
            .unwrap();
        engine
            .handle_input(RawInput::PointerMove { id, pos: end }, InstantMs(time + 16))
            .unwrap();
        engine
            .handle_input(RawInput::PointerUp { id, pos: end }, InstantMs(time + 20))
            .unwrap();
    };
    gesture(&mut engine, 20, true);
    let horizontal = offsets(&engine);
    engine.tick(InstantMs(56)).unwrap();
    assert_eq!(offsets(&engine).0, horizontal.0);
    assert!(offsets(&engine).1 > horizontal.1);
    // Reveal the bottom of the outer viewport before dragging back toward the top.
    engine
        .handle_input(RawInput::Nav(NavDir::Next), InstantMs(60))
        .unwrap();
    gesture(&mut engine, 80, false);
    let vertical = offsets(&engine);
    engine.tick(InstantMs(116)).unwrap();
    assert!(offsets(&engine).0 < vertical.0);
    assert_eq!(offsets(&engine).1, vertical.1);
    engine.send(Msg::Switch(1), InstantMs(120)).unwrap();
    engine.tick(InstantMs(280)).unwrap();
    engine.send(Msg::Switch(0), InstantMs(300)).unwrap();
    let restored = offsets(&engine);
    engine.tick(InstantMs(400)).unwrap();
    assert_eq!(offsets(&engine), restored);
}

#[test]
fn failed_page_switch_preserves_old_page_memory_focus_and_repeat() {
    let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    let screen = Rect::new(0, 0, 120, 120);
    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<RepeatApp>::new_in_place(
        &mut storage,
        RepeatModel {
            page: 0,
            count: 0,
            slider: 50,
            btn_enabled: true,
            modal_open: false,
            fail_page: true,
            page_mem: [(None, 0); 2],
        },
        font,
        screen,
        InstantMs(0),
    )
    .unwrap();
    let mut scr = VecTarget::new(120, 120);
    let mut scratch = [0u16; 120 * 8];
    engine.present_sync(&mut scr, &mut scratch).unwrap();

    // Move to slider Key(12) and capture baseline right before failed page switch
    engine
        .try_dispatch(RawInput::Nav(NavDir::Next), InstantMs(10), false)
        .unwrap();
    engine
        .try_dispatch(RawInput::Nav(NavDir::Next), InstantMs(20), false)
        .unwrap();
    assert_eq!(engine.focus().focused_key(), Some(Key(12)));
    engine.present_sync(&mut scr, &mut scratch).unwrap();
    let baseline = scr.fb.clone();

    // Failed page switch returns BuildError::DuplicateKey and preserves page_mem & active frame!
    let err = engine
        .try_message(RepeatMsg::SwitchPage(1), InstantMs(30), false)
        .unwrap_err();
    assert_eq!(err, TransactionError::Build(BuildError::DuplicateKey));
    assert_eq!(engine.model().page_mem[0], (None, 0));
    assert_eq!(engine.focus().focused_key(), Some(Key(12)));

    let mut check_scr = VecTarget::new(120, 120);
    let mut check_dmg = DamageSet::new();
    check_dmg.mark_full_screen(screen);
    liuli::render::present_sync(
        &mut check_scr,
        &mut scratch,
        screen,
        8,
        engine.active_commands(),
        &mut check_dmg,
        engine.active_tree(),
        engine.fonts(),
    )
    .unwrap();
    assert_eq!(check_scr.fb, baseline);
}

struct BrokenScene<'a>(&'a FaultModel);
impl Scene for BrokenScene<'_> {
    fn build(self, out: &mut ViewBuilder<'_>) -> Result<(), BuildError> {
        let model = self.0;
        let mut root_p = NodeProps::new();
        root_p.bg = Some(Rgb565::new(2, 4, 2));
        root_p.width = Length::Px(120);
        root_p.height = Length::Px(80);
        out.begin(Key(1), NodeKind::Root, root_p)?;

        match model.mode {
            FaultMode::Normal => {
                let mut col_p = NodeProps::new();
                col_p.width = Length::Fill(1);
                col_p.height = Length::Fill(1);
                out.begin(Key(2), NodeKind::Column, col_p)?;

                let mut bp = NodeProps::new();
                bp.width = Length::Px(80);
                bp.height = Length::Px(30);
                bp.bg = Some(Rgb565::new(8, 20, 12));
                bp.fg = Rgb565::new(31, 63, 31);
                bp.focusable = true;
                bp.text = out.text_fmt(format_args!("OK {}", model.counter))?;
                out.leaf(Key(10), NodeKind::Button, bp)?;

                out.end()?;
                out.end()?;
                Ok(())
            }
            FaultMode::DuplicateKey => {
                out.leaf(Key(10), NodeKind::Label, NodeProps::new())?;
                out.leaf(Key(10), NodeKind::Label, NodeProps::new())?;
                out.end()
            }
            FaultMode::UnmatchedEnd => {
                out.leaf(Key(10), NodeKind::Label, NodeProps::new())?;
                // Missing out.end() for Root
                Ok(())
            }
            FaultMode::DepthOverflow => {
                for i in 0..MAX_DEPTH {
                    out.begin(Key(100 + i as u32), NodeKind::Column, NodeProps::new())?;
                }
                Ok(())
            }
            FaultMode::TextOverflow => {
                let mut p = NodeProps::new();
                let s = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
                let iters = (liuli::core::capacity::MAX_TEXT_BYTES / 128) + 2;
                for i in 0..iters {
                    p.text = out.text_fmt(format_args!("{s}{s}{i}"))?;
                }
                out.leaf(Key(10), NodeKind::Label, p)?;
                out.end()
            }
            FaultMode::NodeOverflow => {
                for i in 0..MAX_NODES {
                    out.leaf(Key(200 + i as u32), NodeKind::Label, NodeProps::new())?;
                }
                out.end()
            }
            FaultMode::KindChangedToLabel => {
                let mut lp = NodeProps::new();
                lp.width = Length::Px(80);
                lp.height = Length::Px(30);
                lp.text = TextRef::Static("Label");
                out.leaf(Key(10), NodeKind::Label, lp)?;
                out.end()
            }
        }
    }
}
