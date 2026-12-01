use core::borrow::Borrow;
use liuli::prelude::*;
use liuli::text::misc_fixed::{bold_8x13, medium_6x10};
use liuli_sim::session::AppSession;
use liuli_widgets::{
    Control, DialogKeys, DialogOutcome, DialogSpec, DropdownState, InputDispatch, MultiLineState,
    OverlaySlot, PaintDispatch, TabActivation, TabLayout, TabPage, Tabs, TabsPolicy, Theme,
    ToastController, dropdown,
};

fn test_fonts() -> FontSet<'static> {
    FontSet::new(bold_8x13(), medium_6x10())
}

// ============================================================================
// 1. TabsPolicy: OnConfirm, wrap=false, CYCLIC_PANEL, DIRECTIONAL_PANEL
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TabId {
    One,
    Two,
    Three,
}

#[derive(Clone, Copy)]
struct TabsPolicyModel {
    tab: TabId,
    policy: TabsPolicy,
}

fn tab_panel_controls(
    _m: &TabsPolicyModel,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    ui.column(
        Key(20),
        NodeProps::new()
            .size(Length::Fill(1), Length::Fill(1))
            .gap(4),
        |c| {
            c.button(
                Key(21),
                NodeProps {
                    text: TextRef::Static("First"),
                    ..theme.primary_button()
                },
            )?;
            c.button(
                Key(22),
                NodeProps {
                    text: TextRef::Static("Second"),
                    ..theme.secondary_button()
                },
            )
        },
    )
}

fn tab_pages() -> [TabPage<TabId, TabsPolicyModel>; 3] {
    [
        TabPage::new(
            TabId::One,
            Key(11),
            TextRef::Static("A"),
            tab_panel_controls,
        ),
        TabPage::new(
            TabId::Two,
            Key(12),
            TextRef::Static("B"),
            tab_panel_controls,
        ),
        TabPage::new(
            TabId::Three,
            Key(13),
            TextRef::Static("C"),
            tab_panel_controls,
        ),
    ]
}

struct TabsPolicyApp;
impl App for TabsPolicyApp {
    type Model = TabsPolicyModel;
    type Msg = TabId;

    fn on_action(m: &Self::Model, action: UiAction) -> Option<Self::Msg> {
        let pages = tab_pages();
        Tabs::new(&pages, m.tab).ok()?.selection(action)
    }

    fn update(m: &mut Self::Model, msg: Self::Msg, _now: InstantMs) -> Change {
        if m.tab != msg {
            m.tab = msg;
            Change::View
        } else {
            Change::Unchanged
        }
    }

    fn view(m: &Self::Model) -> impl Scene {
        let t = Theme::DARK;
        layout(
            Key(1),
            NodeProps::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(t.background)
                .padding(EdgeInsets::all(4)),
            move |root| {
                root.column(
                    Key(2),
                    NodeProps::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .gap(4),
                    |col| {
                        let pages = tab_pages();
                        let tabs = Tabs::new(&pages, m.tab)?.with_policy(m.policy);
                        tabs.header(col, Key(10), TabLayout::Columns(3), t)?;
                        tabs.panel(
                            col,
                            Key(15),
                            NodeProps::new().size(Length::Fill(1), Length::Fill(1)),
                            m,
                            t,
                        )
                    },
                )
            },
        )
    }
}

#[test]
fn tabs_policy_controls_on_confirm_no_wrap_and_panel_traps() {
    // 1. OnConfirm + wrap=false: arrows move focus without switching page until Activate, and clamp at ends.
    let mut storage = Storage::new();
    let mut session = AppSession::<TabsPolicyApp>::new(
        &mut storage,
        TabsPolicyModel {
            tab: TabId::One,
            policy: TabsPolicy::CYCLIC_PANEL
                .with_activation(TabActivation::OnConfirm)
                .with_wrap(false),
        },
        test_fonts(),
        Size::new(240, 160),
        InstantMs(0),
        true,
    )
    .unwrap();

    assert_eq!(session.engine().focus().focused_key(), Some(Key(11)));
    // Left at first tab clamps because wrap=false.
    session
        .step(InstantMs(16), Some(RawInput::Nav(NavDir::Left)), false)
        .unwrap();
    assert_eq!(session.engine().focus().focused_key(), Some(Key(11)));
    assert_eq!(session.engine().model().tab, TabId::One);

    // Right moves focus to Tab Two without switching panel yet (OnConfirm).
    session
        .step(InstantMs(32), Some(RawInput::Nav(NavDir::Right)), false)
        .unwrap();
    assert_eq!(session.engine().focus().focused_key(), Some(Key(12)));
    assert_eq!(session.engine().model().tab, TabId::One);

    // Activate switches page to TabId::Two.
    session
        .step(InstantMs(48), Some(RawInput::Activate), false)
        .unwrap();
    assert_eq!(session.engine().model().tab, TabId::Two);

    // Right to Tab Three, then Right clamps at Tab Three.
    session
        .step(InstantMs(64), Some(RawInput::Nav(NavDir::Right)), false)
        .unwrap();
    session
        .step(InstantMs(80), Some(RawInput::Nav(NavDir::Right)), false)
        .unwrap();
    assert_eq!(session.engine().focus().focused_key(), Some(Key(13)));
    // Activate Tab Three so focus moves along and can enter panel.
    session
        .step(InstantMs(96), Some(RawInput::Activate), false)
        .unwrap();

    // Down enters the cyclic panel and cycles strictly within [Key(21), Key(22)] without jumping back to tabs.
    session
        .step(InstantMs(112), Some(RawInput::Nav(NavDir::Down)), false)
        .unwrap();
    assert_eq!(session.engine().focus().focused_key(), Some(Key(21)));
    session
        .step(InstantMs(128), Some(RawInput::Nav(NavDir::Next)), false)
        .unwrap();
    assert_eq!(session.engine().focus().focused_key(), Some(Key(22)));
    session
        .step(InstantMs(144), Some(RawInput::Nav(NavDir::Next)), false)
        .unwrap();
    assert_eq!(session.engine().focus().focused_key(), Some(Key(21)));

    // 2. DIRECTIONAL_PANEL allows Up from panel top control back to active tab bar while Next/Prev stay inside.
    let mut storage2 = Storage::new();
    let mut dir_session = AppSession::<TabsPolicyApp>::new(
        &mut storage2,
        TabsPolicyModel {
            tab: TabId::One,
            policy: TabsPolicy::DIRECTIONAL_PANEL,
        },
        test_fonts(),
        Size::new(240, 160),
        InstantMs(0),
        true,
    )
    .unwrap();
    dir_session
        .step(InstantMs(16), Some(RawInput::Nav(NavDir::Down)), false)
        .unwrap();
    assert_eq!(dir_session.engine().focus().focused_key(), Some(Key(21)));
    dir_session
        .step(InstantMs(32), Some(RawInput::Nav(NavDir::Next)), false)
        .unwrap();
    assert_eq!(dir_session.engine().focus().focused_key(), Some(Key(22)));
    dir_session
        .step(InstantMs(48), Some(RawInput::Nav(NavDir::Next)), false)
        .unwrap();
    assert_eq!(dir_session.engine().focus().focused_key(), Some(Key(21)));
    // Directional Up escapes back to the tab strip!
    dir_session
        .step(InstantMs(64), Some(RawInput::Nav(NavDir::Up)), false)
        .unwrap();
    assert_eq!(dir_session.engine().focus().focused_key(), Some(Key(11)));
}

// ============================================================================
// 2. Menu + MenuController (no on_layout_committed needed, focus syncs selected)
// ============================================================================

#[cfg(feature = "menu")]
#[test]
fn menu_controller_syncs_selected_without_layout_committed_and_pushes_pops() {
    use liuli::component::Component;
    use liuli_widgets::{Menu, MenuController, MenuItem, MenuOutcome};

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Act {
        Ping(u8),
    }

    struct MenuAppModel {
        ctrl: MenuController<3>,
        last_action: Option<u8>,
    }

    fn with_menu<R>(f: impl FnOnce(Menu<'_, Act, 8, 48, 16>) -> R) -> R {
        static SUB: [MenuItem<'static, Act>; 2] = [
            MenuItem::action(10, "Sub A", Act::Ping(1)),
            MenuItem::action(11, "Sub B", Act::Ping(2)),
        ];
        static ROOT: [MenuItem<'static, Act>; 5] = [
            MenuItem::branch(1, "Folder", &SUB),
            MenuItem::action(2, "Two", Act::Ping(20)),
            MenuItem::action(3, "Three", Act::Ping(30)),
            MenuItem::action(4, "Four", Act::Ping(40)),
            MenuItem::action(5, "Five", Act::Ping(50)),
        ];
        f(Menu::new(Key(100), &ROOT, "Back"))
    }

    #[derive(Debug)]
    enum MenuMsg {
        Action(UiAction),
        Scroll(Key, i32),
    }

    struct MenuApp;
    impl App for MenuApp {
        type Model = MenuAppModel;
        type Msg = MenuMsg;

        const ADAPTIVE_LAYOUT: bool = true;

        // Deliberately omit layout_committed to prove MenuState no longer deadlocks without it.
        fn resolve_layout(m: &mut Self::Model, layout: &mut LayoutContext<'_>) -> bool {
            with_menu(|menu| m.ctrl.resolve_layout(&menu, Theme::MONO_DARK, layout))
        }

        fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
            Some(MenuMsg::Action(action))
        }

        fn on_scroll(_: &Self::Model, key: Key, offset: i32) -> Option<Self::Msg> {
            Some(MenuMsg::Scroll(key, offset))
        }

        fn local_back(m: &Self::Model, focused: Option<Key>) -> Option<Self::Msg> {
            with_menu(|menu| m.ctrl.local_back(&menu, focused).map(MenuMsg::Action))
        }

        fn update(m: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
            match msg {
                MenuMsg::Scroll(k, y) => with_menu(|menu| m.ctrl.on_scroll(&menu, k, y)),
                MenuMsg::Action(act) => {
                    match with_menu(|menu| m.ctrl.on_action(&menu, act, Theme::MONO_DARK, now)) {
                        MenuOutcome::Action(Act::Ping(v)) => {
                            m.last_action = Some(v);
                            Change::View
                        }
                        MenuOutcome::Navigated => Change::View,
                        MenuOutcome::Ignored | MenuOutcome::DepthLimit => Change::Unchanged,
                    }
                }
            }
        }

        fn view(m: &Self::Model) -> impl Scene {
            let t = Theme::MONO_DARK;
            layout(
                Key(1),
                NodeProps::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .bg(t.background),
                move |root| with_menu(|menu| m.ctrl.view(menu, t).render(root)),
            )
        }
    }

    let mut storage = Storage::new();
    let mut session = AppSession::<MenuApp>::new(
        &mut storage,
        MenuAppModel {
            ctrl: MenuController::new(),
            last_action: None,
        },
        test_fonts(),
        Size::new(128, 64),
        InstantMs(0),
        true,
    )
    .unwrap();

    // Navigate down past viewport height (item 1 -> 2 -> 3 -> 4), triggering scroll + resolve_layout
    // and syncing selected() without ever calling App::layout_committed.
    for _ in 0..3 {
        session
            .step(InstantMs(16), Some(RawInput::Nav(NavDir::Down)), false)
            .unwrap();
    }
    assert_eq!(session.engine().model().ctrl.selected(), Some(4));

    // Move back up to item 1 ("Folder") and enter branch.
    for s in 0..3 {
        session
            .step(
                InstantMs(32 + s * 16),
                Some(RawInput::Nav(NavDir::Up)),
                false,
            )
            .unwrap();
    }
    assert_eq!(session.engine().model().ctrl.selected(), Some(1));
    session
        .step(InstantMs(80), Some(RawInput::Activate), false)
        .unwrap();
    assert_eq!(session.engine().model().ctrl.depth(), 1);

    // Move to Sub B (omitting layout_committed must NOT re-pin focus back to Sub A!) and activate it.
    session
        .step(InstantMs(96), Some(RawInput::Nav(NavDir::Down)), false)
        .unwrap();
    session
        .step(InstantMs(112), Some(RawInput::Activate), false)
        .unwrap();
    assert_eq!(session.engine().model().ctrl.selected(), Some(11));
    assert_eq!(session.engine().model().last_action, Some(2));

    // Back key pops back to depth 0.
    session
        .step(InstantMs(128), Some(RawInput::Back), false)
        .unwrap();
    assert_eq!(session.engine().model().ctrl.depth(), 0);
}

// ============================================================================
// 3. Fenwick HeightCache<128> O(log N) equivalence
// ============================================================================

#[cfg(feature = "mono-design-system")]
#[test]
fn fenwick_height_cache_matches_brute_force_reference() {
    use core::num::NonZeroU16;
    use liuli_widgets::HeightCache;

    let mut cache = HeightCache::<128>::new(NonZeroU16::new(24).unwrap());
    let mut reference = [24u16; 150];

    let verify_all = |cache: &HeightCache<128>, reference: &[u16; 150]| {
        let mut prefix = 0u32;
        for (i, &h) in reference.iter().enumerate() {
            assert_eq!(cache.offset_of(i), prefix, "offset_of({i}) mismatch");
            prefix += u32::from(h);
            assert_eq!(
                cache.total_height(i + 1),
                prefix,
                "total_height({}) mismatch",
                i + 1
            );
        }
        for y in 0..=(prefix + 20) {
            let mut expected = (
                reference.len() - 1,
                prefix - u32::from(reference[reference.len() - 1]),
            );
            let mut acc = 0u32;
            for (idx, &h) in reference.iter().enumerate() {
                if y < acc + u32::from(h) {
                    expected = (idx, acc);
                    break;
                }
                acc += u32::from(h);
            }
            assert_eq!(
                cache.index_at_offset(y, reference.len()),
                expected,
                "index_at_offset({y}) mismatch"
            );
        }
    };

    verify_all(&cache, &reference);

    let updates = [
        (0, 42),
        (1, 16),
        (63, 75),
        (64, 18),
        (127, 90),
        (31, 55),
        (0, 12),
        (127, 24),
        (5, 33),
        (100, 48),
    ];
    for &(idx, h) in &updates {
        cache.set_height(idx, h);
        reference[idx] = h;
    }
    verify_all(&cache, &reference);

    cache.reset();
    reference.fill(24);
    verify_all(&cache, &reference);
}

// ============================================================================
// 4. Unified Dialog, OverlaySlot, ToastController & 15-Option Scrollable Dropdown on 128x64
// ============================================================================

#[test]
fn dialog_overlay_slot_toast_and_15_option_dropdown_on_128x64() {
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum ModalId {
        ConfirmDestructive,
        AlertOnly,
    }

    const OPTS_15: [&str; 15] = [
        "Opt 00", "Opt 01", "Opt 02", "Opt 03", "Opt 04", "Opt 05", "Opt 06", "Opt 07", "Opt 08",
        "Opt 09", "Opt 10", "Opt 11", "Opt 12", "Opt 13", "Opt 14",
    ];

    struct OvModel {
        slots: OverlaySlot<ModalId>,
        toast: ToastController<TextRef>,
        dropdown: DropdownState,
        outcome: Option<DialogOutcome>,
    }

    #[derive(Debug)]
    enum OvMsg {
        OpenA,
        ReplaceB,
        Action(UiAction),
        ShowToast,
    }

    const DLG_KEYS: DialogKeys = DialogKeys::from_base(Key(200));

    struct OvApp;
    impl App for OvApp {
        type Model = OvModel;
        type Msg = OvMsg;

        fn animations(m: &mut Self::Model, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
            bind(DLG_KEYS.panel, &mut m.slots);
            bind(Key(300), &mut m.toast);
        }

        fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
            Some(OvMsg::Action(action))
        }

        fn update(m: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
            match msg {
                OvMsg::OpenA => {
                    m.slots.open(ModalId::ConfirmDestructive, now);
                    Change::View
                }
                OvMsg::ReplaceB => {
                    m.slots.open(ModalId::AlertOnly, now);
                    Change::View
                }
                OvMsg::ShowToast => {
                    m.toast.show(TextRef::Static("Saved"), 120, now);
                    Change::View
                }
                OvMsg::Action(act) => {
                    if let Some(out) = DLG_KEYS.resolve(act) {
                        m.outcome = Some(out);
                        m.slots.close(now);
                        return Change::View;
                    }
                    let (ch, _) = m
                        .dropdown
                        .on_action(act, Key(400), Key(401), 410, OPTS_15.len());
                    ch
                }
            }
        }

        fn view(m: &Self::Model) -> impl Scene {
            let t = Theme::MONO_DARK;
            layout(
                Key(1),
                NodeProps::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .bg(t.background)
                    .padding(EdgeInsets::all(2)),
                move |root| {
                    root.column(
                        Key(2),
                        NodeProps::new()
                            .size(Length::Fill(1), Length::Fill(1))
                            .gap(4),
                        |c| {
                            dropdown(
                                c,
                                [Key(400), Key(401), Key(402)],
                                410,
                                &OPTS_15,
                                m.dropdown,
                                t,
                            )
                        },
                    )?;
                    if let Some(txt) = m.toast.current() {
                        liuli_widgets::toast(root, Key(300), txt, t)?;
                        m.toast.presence().apply_toast(root, Key(300))?;
                    }
                    if let Some(modal) = m.slots.rendered() {
                        let spec = match modal {
                            ModalId::ConfirmDestructive => DialogSpec::confirm("Erase", "Keep")
                                .with_title("Reset")
                                .with_body("All logs")
                                .destructive(true),
                            ModalId::AlertOnly => DialogSpec::alert("OK").with_title("Done"),
                        };
                        liuli_widgets::dialog_with_presence(
                            root,
                            DLG_KEYS,
                            spec,
                            m.slots.presence(),
                            t,
                        )?;
                    }
                    Ok(())
                },
            )
        }
    }

    let mut storage = Storage::new();
    let mut session = AppSession::<OvApp>::new(
        &mut storage,
        OvModel {
            slots: OverlaySlot::new(),
            toast: ToastController::new(),
            dropdown: DropdownState::new(0),
            outcome: None,
        },
        test_fonts(),
        Size::new(128, 64),
        InstantMs(0),
        true,
    )
    .unwrap();

    // A. Open ConfirmDestructive, verify clamping inside 128x64 and title/body presence.
    session.message(InstantMs(10), OvMsg::OpenA, true).unwrap();
    for s in 1..=15 {
        session.step(InstantMs(10 + s * 16), None, true).unwrap();
    }
    assert_eq!(
        session.engine().model().slots.rendered(),
        Some(ModalId::ConfirmDestructive)
    );
    let panel_r = session
        .engine()
        .active_tree()
        .node_by_key(DLG_KEYS.panel)
        .unwrap()
        .layout_rect;
    assert!(
        panel_r.w <= 128 && panel_r.x >= 0 && panel_r.right64() <= 128,
        "got {panel_r:?}"
    );
    assert!(
        session
            .engine()
            .active_tree()
            .node_by_key(DLG_KEYS.title)
            .is_some()
    );
    assert!(
        session
            .engine()
            .active_tree()
            .node_by_key(DLG_KEYS.body)
            .is_some()
    );

    // B. Replace modal while first is open -> queues AlertOnly cleanly without NestedModal, transitions after exit.
    session
        .message(InstantMs(260), OvMsg::ReplaceB, true)
        .unwrap();
    assert_eq!(
        session.engine().model().slots.rendered(),
        Some(ModalId::ConfirmDestructive)
    );
    for s in 1..=25 {
        session.step(InstantMs(260 + s * 16), None, true).unwrap();
    }
    assert_eq!(
        session.engine().model().slots.rendered(),
        Some(ModalId::AlertOnly)
    );
    assert!(
        session
            .engine()
            .active_tree()
            .node_by_key(DLG_KEYS.cancel)
            .is_none()
    );

    // Dismiss dialog via Confirm button key.
    session
        .step(InstantMs(700), Some(RawInput::Activate), true)
        .unwrap();
    assert_eq!(
        session.engine().model().outcome,
        Some(DialogOutcome::Confirm)
    );
    for s in 1..=20 {
        session.step(InstantMs(700 + s * 16), None, true).unwrap();
    }
    assert_eq!(session.engine().model().slots.rendered(), None);

    // C. ToastController auto-dismisses after deadline + exit animation.
    session
        .message(InstantMs(1050), OvMsg::ShowToast, true)
        .unwrap();
    assert!(session.engine().model().toast.is_open());
    for s in 1..=25 {
        session.step(InstantMs(1050 + s * 16), None, true).unwrap();
    }
    assert_eq!(session.engine().model().toast.current(), None);

    // D. Open 15-option dropdown on 128x64: panel clamps inside viewport and mounts ScrollY.
    assert_eq!(session.engine().focus().focused_key(), Some(Key(400)));
    session
        .step(InstantMs(1500), Some(RawInput::Activate), true)
        .unwrap();
    assert!(session.engine().model().dropdown.open);
    let list_node = session
        .engine()
        .active_tree()
        .node_by_key(Key(402))
        .unwrap();
    assert!(
        matches!(list_node.kind, NodeKind::ScrollY),
        "15-option dropdown on 128x64 must mount ScrollY, got {:?}",
        list_node.kind
    );
    assert!(list_node.layout_rect.bottom64() <= 64 && list_node.layout_rect.h < 64);

    // Navigate via Down to option 13 (item key 410 + 13 = 423) and activate it.
    for s in 0..16 {
        if session.engine().focus().focused_key() == Some(Key(423)) {
            break;
        }
        session
            .step(
                InstantMs(1520 + s * 16),
                Some(RawInput::Nav(NavDir::Down)),
                true,
            )
            .unwrap();
    }
    assert_eq!(session.engine().focus().focused_key(), Some(Key(423)));
    session
        .step(InstantMs(1800), Some(RawInput::Activate), true)
        .unwrap();
    assert!(!session.engine().model().dropdown.open);
    assert_eq!(session.engine().model().dropdown.selected, 13);

    // E. Re-open dropdown via touch tap, drag/wheel scroll down to reveal option #14, and tap option #14.
    let trig_r = session
        .engine()
        .active_tree()
        .node_by_key(Key(400))
        .unwrap()
        .layout_rect;
    let trig_pt = Point::new(
        trig_r.x + (trig_r.w as i32) / 2,
        trig_r.y + (trig_r.h as i32) / 2,
    );
    session
        .step(
            InstantMs(1900),
            Some(RawInput::PointerDown {
                id: PointerId(1),
                pos: trig_pt,
            }),
            true,
        )
        .unwrap();
    session
        .step(
            InstantMs(1920),
            Some(RawInput::PointerUp {
                id: PointerId(1),
                pos: trig_pt,
            }),
            true,
        )
        .unwrap();
    assert!(session.engine().model().dropdown.open);

    let list_r = session
        .engine()
        .active_tree()
        .node_by_key(Key(402))
        .unwrap()
        .layout_rect;
    let drag_x = list_r.x + (list_r.w as i32) / 2;
    let start_y = list_r.bottom64() as i32 - 4;
    session
        .step(
            InstantMs(1950),
            Some(RawInput::PointerDown {
                id: PointerId(2),
                pos: Point::new(drag_x, start_y),
            }),
            true,
        )
        .unwrap();
    for k in 1..=8 {
        session
            .step(
                InstantMs(1950 + k * 16),
                Some(RawInput::PointerMove {
                    id: PointerId(2),
                    pos: Point::new(drag_x, start_y - k as i32 * 24),
                }),
                true,
            )
            .unwrap();
    }
    session
        .step(
            InstantMs(2100),
            Some(RawInput::PointerUp {
                id: PointerId(2),
                pos: Point::new(drag_x, start_y - 8 * 24),
            }),
            true,
        )
        .unwrap();

    // Ensure bottom is reached and option #14 is in viewport, then tap option #14.
    session
        .step(
            InstantMs(2140),
            Some(RawInput::PointerWheel {
                pos: Point::new(drag_x, list_r.y + (list_r.h as i32) / 2),
                delta: Point::new(0, 300),
            }),
            true,
        )
        .unwrap();
    let opt14_r = session
        .engine()
        .active_tree()
        .node_by_key(Key(424))
        .unwrap()
        .layout_rect;
    let opt14_pt = Point::new(
        opt14_r.x + (opt14_r.w as i32) / 2,
        opt14_r.y + (opt14_r.h as i32) / 2,
    );
    assert!(
        opt14_pt.y >= list_r.y && opt14_pt.y < list_r.bottom64() as i32,
        "option #14 should be scrolled into dropdown viewport: list={list_r:?} opt14={opt14_r:?}"
    );
    session
        .step(
            InstantMs(2160),
            Some(RawInput::PointerDown {
                id: PointerId(3),
                pos: opt14_pt,
            }),
            true,
        )
        .unwrap();
    session
        .step(
            InstantMs(2180),
            Some(RawInput::PointerUp {
                id: PointerId(3),
                pos: opt14_pt,
            }),
            true,
        )
        .unwrap();
    assert!(!session.engine().model().dropdown.open);
    assert_eq!(session.engine().model().dropdown.selected, 14);
}

// ============================================================================
// 5. WidgetControl + Control<MultiLineState<128>> Text Dispatch
// ============================================================================

#[test]
fn control_wrapper_dispatches_text_input_to_multiline() {
    struct EditorModel {
        editor: Control<MultiLineState<128>>,
    }

    #[derive(Debug)]
    enum EditorMsg {
        Action(UiAction),
        Pointer(Key, PointerEvent),
        Text(Key, &'static str),
    }

    struct EditorApp;
    impl App for EditorApp {
        type Model = EditorModel;
        type Msg = EditorMsg;

        fn accepts_text(m: &Self::Model, key: Key) -> bool {
            m.editor.accepts_text(key)
        }

        fn update_text(
            m: &mut Self::Model,
            key: Key,
            input: TextInput<'_>,
            _now: InstantMs,
        ) -> Option<Change> {
            let ch = InputDispatch::text(key, input)
                .control(&mut m.editor)
                .finish();
            Some(ch)
        }

        fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
            Some(EditorMsg::Action(action))
        }

        fn on_pointer(_: &Self::Model, key: Key, ev: PointerEvent) -> Option<Self::Msg> {
            Some(EditorMsg::Pointer(key, ev))
        }

        fn update(m: &mut Self::Model, msg: Self::Msg, _now: InstantMs) -> Change {
            match msg {
                EditorMsg::Action(act) => {
                    InputDispatch::action(act).control(&mut m.editor).finish()
                }
                EditorMsg::Pointer(k, ev) => InputDispatch::pointer(k, ev)
                    .control(&mut m.editor)
                    .finish(),
                EditorMsg::Text(k, s) => InputDispatch::text(k, TextInput::Commit(s))
                    .control(&mut m.editor)
                    .finish(),
            }
        }

        fn view(m: &Self::Model) -> impl Scene {
            let t = Theme::DARK;
            layout(
                Key(1),
                NodeProps::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .bg(t.background)
                    .padding(EdgeInsets::all(4)),
                move |root| {
                    m.editor
                        .mount_sized(root, Length::Fill(1), Some(Length::Px(48)), t)
                },
            )
        }

        fn paint_model(
            m: &Self::Model,
            key: Key,
            props: &StoredProps,
            canvas: &mut WidgetCanvas<'_>,
        ) -> Result<(), BuildError> {
            let _ = PaintDispatch::new(key, props, canvas).control(&m.editor)?;
            Ok(())
        }
    }

    let mut storage = Storage::new();
    let mut session = AppSession::<EditorApp>::new(
        &mut storage,
        EditorModel {
            editor: Control::new(Key(10), MultiLineState::from_text("abc")),
        },
        test_fonts(),
        Size::new(160, 80),
        InstantMs(0),
        true,
    )
    .unwrap();

    assert!(EditorApp::accepts_text(session.engine().model(), Key(10)));
    assert!(!EditorApp::accepts_text(session.engine().model(), Key(999)));

    session
        .message(InstantMs(16), EditorMsg::Text(Key(10), "xyz"), true)
        .unwrap();
    assert_eq!(session.engine().model().editor.state.text(), "abcxyz");

    assert!(
        session
            .engine_mut()
            .try_text(TextInput::Commit("!"), InstantMs(32))
            .unwrap()
    );
    assert_eq!(session.engine().model().editor.state.text(), "abcxyz!");
    let _ = session.engine().model().editor.borrow();
}
