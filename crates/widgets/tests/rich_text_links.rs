use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_widgets::{
    RichTextLinkPress, RichTextOptions, TextSpan, Theme, measure_rich_text, paint_rich_text,
    rich_text, rich_text_with_input,
};

const FONT: &[u8] = include_bytes!("assets/settings.lf4");
const WIDGET: Key = Key(2);
const OPTS: RichTextOptions = RichTextOptions::DEFAULT;

fn fonts() -> FontSet<'static> {
    FontSet::single(Lf4Font::from_bytes(FONT).unwrap())
}

#[derive(Clone, Copy, Debug)]
enum Container {
    Direct,
    Scroll,
    Pan,
}

struct Model {
    container: Container,
    phases: Vec<(Key, PointerPhase)>,
    actions: Vec<ActionKind>,
    spans: &'static [TextSpan<'static>],
    input: Option<InputSpec>,
    press: RichTextLinkPress,
    revision: u32,
    last_link: Option<u16>,
}

#[derive(Debug)]
enum Msg {
    Pointer(Key, PointerEvent),
    Action(ActionKind),
    Container(Container),
    Role(InputSpec),
    Reflow(&'static [TextSpan<'static>]),
}
struct Consumer;
impl App for Consumer {
    type Model = Model;
    type ViewState = ();
    type Msg = Msg;
    fn view(model: &Model) -> impl Scene {
        layout(
            Key(1),
            Props::new().bg(Theme::LIGHT.background),
            move |ui| {
                let content = |ui: &mut Children<'_, '_>| {
                    if let Some(role) = model.input {
                        rich_text_with_input(ui, WIDGET, Length::Fill(1), 64, role, Theme::LIGHT)?;
                    } else {
                        rich_text(ui, WIDGET, Length::Fill(1), 64, Theme::LIGHT)?;
                    }
                    ui.set_custom_rev(WIDGET, model.revision)
                };
                let fill = NodeProps::new().size(Length::Fill(1), Length::Fill(1));
                match model.container {
                    Container::Direct => content(ui),
                    Container::Pan => ui.container(
                        Key(3),
                        NodeKind::Column,
                        fill.input(InputSpec::PAN_X),
                        content,
                    ),
                    Container::Scroll => {
                        ui.scroll_y(Key(3), fill.padding(EdgeInsets::all(4)), |ui| {
                            content(ui)?;
                            ui.custom(Key(4), NodeProps::new().height(Length::Px(150)))
                        })
                    }
                }
            },
        )
    }
    fn paint_model(
        m: &Model,
        key: Key,
        props: &StoredProps,
        c: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if key == WIDGET {
            paint_rich_text(m.spans, props, c)?;
        }
        Ok(())
    }
    fn on_pointer(_: &Model, key: Key, ev: PointerEvent) -> Option<Msg> {
        Some(Msg::Pointer(key, ev))
    }
    fn on_action(_: &Model, action: UiAction) -> Option<Msg> {
        (action.key == WIDGET).then_some(Msg::Action(action.kind))
    }
    fn update(m: &mut Model, msg: Msg, _: InstantMs) -> Change {
        match msg {
            Msg::Pointer(key, ev) => {
                m.phases.push((key, ev.phase));
                if key != WIDGET {
                    return Change::Unchanged;
                }
                if let Some(link) =
                    m.press
                        .on_pointer(Some(&fonts()), m.spans, Theme::LIGHT.font(), OPTS, ev)
                {
                    m.last_link = Some(link);
                }
            }
            Msg::Action(action) => m.actions.push(action),
            Msg::Role(role) => {
                m.input = Some(role);
                return Change::View;
            }
            Msg::Container(container) => {
                m.container = container;
                return Change::View;
            }
            Msg::Reflow(spans) => {
                m.spans = spans;
                m.revision += 1;
                return Change::View;
            }
        }
        Change::Unchanged
    }
}

fn session<'a>(
    store: &'a mut Storage,
    spans: &'static [TextSpan<'static>],
    input: Option<InputSpec>,
    width: u32,
) -> AppSession<'a, 'static, Consumer> {
    let model = Model {
        spans,
        input,
        press: RichTextLinkPress::default(),
        revision: 1,
        last_link: None,
        container: Container::Direct,
        phases: Vec::new(),
        actions: Vec::new(),
    };
    AppSession::new(
        store,
        model,
        fonts(),
        Size::new(width, 64),
        InstantMs(0),
        false,
    )
    .unwrap()
}

fn tap(app: &mut AppSession<'_, '_, Consumer>, pos: Point, now: u64) {
    let id = PointerId(1);
    app.step(
        InstantMs(now),
        Some(RawInput::PointerDown { id, pos }),
        true,
    )
    .unwrap();
    app.step(
        InstantMs(now + 1),
        Some(RawInput::PointerUp { id, pos }),
        true,
    )
    .unwrap();
}

#[test]
fn rich_text_uses_the_declared_input_role() {
    const LINK: &[TextSpan<'static>] = &[TextSpan::new("Link").with_link(7)];
    let mut store = Storage::new();
    for role in [
        None,
        Some(InputSpec::PAN_X),
        Some(InputSpec::TAP),
        Some(InputSpec::TRIGGER),
        Some(InputSpec::TAP.with_focusable(true)),
    ] {
        let mut app = session(&mut store, LINK, role, 130);
        let tree = app.engine().active_tree();
        let props = &tree.node_by_key(WIDGET).unwrap().props;
        let pos = Point::new(3, 4);
        assert_eq!(props.focusable(), role.is_some_and(|r| r.focusable));
        assert_eq!(
            liuli::core::focus::hit_test_interactive(tree, pos).is_some(),
            role.is_some()
        );
        if props.focusable() {
            app.step(InstantMs(8), Some(RawInput::Activate), true)
                .unwrap();
            assert_eq!(app.engine().model().actions, [ActionKind::Activate]);
        }
        if role != Some(InputSpec::TRIGGER) {
            tap(&mut app, pos, 10);
            assert_eq!(app.engine().model().last_link, role.map(|_| 7));
        }
    }
}

#[test]
fn word_wrap_and_logical_newlines_match_painted_and_tappable_links() {
    const WORD: &[TextSpan<'static>] =
        &[TextSpan::new("AAAA "), TextSpan::new("BBBB").with_link(5)];
    const MID_WORD: &[TextSpan<'static>] = &[
        TextSpan::new("AAAA B"),
        TextSpan::new("B"),
        TextSpan::new("BB").with_link(5),
    ];
    const EXPLICIT: &[TextSpan<'static>] =
        &[TextSpan::new("AAAA \n"), TextSpan::new("BBBB").with_link(5)];
    const EXPLICIT_MID: &[TextSpan<'static>] =
        &[TextSpan::new("AAAA \nBB"), TextSpan::new("BB").with_link(5)];
    const CR: &[TextSpan<'static>] =
        &[TextSpan::new("AAAA \r"), TextSpan::new("BBBB").with_link(5)];
    const CRLF: &[TextSpan<'static>] = &[
        TextSpan::new("AAAA \r"),
        TextSpan::new(""),
        TextSpan::new("\nBBBB").with_link(5),
    ];
    let mut store = Storage::new();
    let m = |s| {
        measure_rich_text(
            Some(&fonts()),
            &[TextSpan::new(s)],
            Theme::LIGHT.font(),
            200,
            OPTS,
        )
    };
    let width = m("AAAA BB").width;
    let second_y = (m("A").height + u32::from(OPTS.line_gap) + 2) as i32;
    for (spans, reference, link_x) in [
        (WORD, EXPLICIT, 2),
        (MID_WORD, EXPLICIT_MID, m("BB").width as i32 + 2),
        (CR, EXPLICIT, 2),
        (CRLF, EXPLICIT, 2),
    ] {
        let expected = session(&mut store, reference, Some(InputSpec::TAP), width)
            .screen()
            .words()
            .to_vec();
        let mut app = session(&mut store, spans, Some(InputSpec::TAP), width);
        assert_eq!(app.screen().words(), expected);
        tap(&mut app, Point::new(width as i32 - 4, 4), 10);
        assert_eq!(app.engine().model().last_link, None);
        tap(&mut app, Point::new(link_x, second_y), 20);
        assert_eq!(app.engine().model().last_link, Some(5));
    }
}

#[test]
fn splitting_a_span_preserves_word_breaks_around_spaces_and_punctuation() {
    let f = fonts();
    for text in [
        " AA CCCCDDDD E",
        "C/D-E FG HI",
        "甲(乙丙丁)戊己",
        "A  B   C",
    ] {
        for width in [19, 24, 47, 68, 80] {
            let measure = |spans: &[TextSpan<'_>]| {
                measure_rich_text(Some(&f), spans, FontId::Body16, width, OPTS)
            };
            let expected = measure(&[TextSpan::new(text)]);
            for (cut, _) in text.char_indices().skip(1) {
                assert_eq!(
                    measure(&[TextSpan::new(&text[..cut]), TextSpan::new(&text[cut..])]),
                    expected,
                    "width {width}, cut {cut}, text {text:?}"
                );
            }
        }
    }
}

#[test]
fn link_press_follows_the_input_profile_and_current_layout() {
    const LINKS: &[TextSpan<'static>] = &[
        TextSpan::new("A").with_link(5),
        TextSpan::new("BBBBBB").with_link(7),
    ];
    const REPLACEMENT: &[TextSpan<'static>] =
        &[TextSpan::new("AAA "), TextSpan::new("next").with_link(11)];
    let mut store = Storage::new();
    let mut app = session(&mut store, LINKS, Some(InputSpec::TAP), 120);
    app.engine_mut()
        .set_input_profile(InputProfile::HYBRID.with_drag_threshold_px(5));
    let boundary =
        measure_rich_text(Some(&fonts()), &LINKS[..1], Theme::LIGHT.font(), 120, OPTS).width as i32;
    let left = Point::new(boundary - 1, 4);
    let right = Point::new(boundary, 4);
    let in_link = Point::new(boundary + 10, 4);
    let id = PointerId(1);
    let down = |pos| RawInput::PointerDown { id, pos };
    let moved = |pos| RawInput::PointerMove { id, pos };
    let up = |pos| RawInput::PointerUp { id, pos };
    let threshold = Point::new(in_link.x + 5, 4);
    let mut now = 0;
    let mut input = |app: &mut AppSession<'_, '_, Consumer>, raw| {
        now += 1;
        app.step(InstantMs(now), Some(raw), true).unwrap();
    };
    for path in [
        &[down(left), up(right)][..],
        &[down(left), moved(right), up(left)],
        &[down(in_link), up(threshold)],
        &[down(in_link), moved(threshold), up(in_link)],
        &[down(in_link), RawInput::PointerCancel { id }, up(in_link)],
        &[down(in_link), RawInput::CancelAll, up(in_link)],
    ] {
        for &event in path {
            input(&mut app, event);
        }
        assert_eq!(app.engine().model().last_link, None);
    }
    input(&mut app, down(in_link));
    input(&mut app, up(Point::new(in_link.x + 4, 4)));
    assert_eq!(app.engine().model().last_link, Some(7));
    input(&mut app, RawInput::PointerDown { id, pos: in_link });
    app.message(InstantMs(100), Msg::Reflow(REPLACEMENT), true)
        .unwrap();
    app.step(
        InstantMs(101),
        Some(RawInput::PointerUp { id, pos: in_link }),
        true,
    )
    .unwrap();
    assert_eq!(app.engine().model().last_link, Some(7));
    let new_link = measure_rich_text(
        Some(&fonts()),
        &REPLACEMENT[..1],
        Theme::LIGHT.font(),
        120,
        OPTS,
    )
    .width as i32
        + 2;
    tap(&mut app, Point::new(new_link, 4), 110);
    assert_eq!(app.engine().model().last_link, Some(11));
}

#[test]
fn tap_cancels_when_a_scroll_pan_swipe_or_hold_takes_control() {
    use PointerPhase::{Cancel, Down, Up};
    const LINK: &[TextSpan<'static>] = &[TextSpan::new("Document").with_link(15)];
    let mut store = Storage::new();
    let id = PointerId(3);
    let origin = Point::new(12, 10);
    for (parent, role, action) in [
        (Container::Scroll, InputSpec::TAP, None),
        (Container::Pan, InputSpec::TAP, None),
        (
            Container::Scroll,
            InputSpec::SWIPE_ITEM.with_pointer_capture(PointerCaptureMode::Tap),
            Some(ActionKind::SwipeRight),
        ),
        (
            Container::Scroll,
            InputSpec::HOLD_CONFIRM.with_pointer_capture(PointerCaptureMode::Tap),
            Some(ActionKind::LongPress),
        ),
    ] {
        let mut app = session(&mut store, LINK, Some(role), 140);
        app.message(InstantMs(1), Msg::Container(parent), true)
            .unwrap();
        app.step(
            InstantMs(10),
            Some(RawInput::PointerDown { id, pos: origin }),
            true,
        )
        .unwrap();
        let dest = if matches!(parent, Container::Scroll) && action.is_none() {
            Point::new(12, -20)
        } else {
            Point::new(50, 10)
        };
        if action == Some(ActionKind::LongPress) {
            app.step(InstantMs(1500), None, true).unwrap();
        } else {
            app.step(
                InstantMs(20),
                Some(RawInput::PointerMove { id, pos: dest }),
                true,
            )
            .unwrap();
        }
        app.step(
            InstantMs(1600),
            Some(RawInput::PointerUp { id, pos: dest }),
            true,
        )
        .unwrap();
        let model = app.engine().model();
        assert_eq!(model.last_link, None);
        assert_eq!(model.actions.as_slice(), action.as_slice());
        if matches!(parent, Container::Pan) {
            assert_eq!(
                model.phases,
                [
                    (WIDGET, Down),
                    (WIDGET, Cancel),
                    (Key(3), Down),
                    (Key(3), Up)
                ]
            );
        } else {
            assert_eq!(model.phases, [(WIDGET, Down), (WIDGET, Cancel)]);
            if action.is_none() {
                assert!(
                    app.engine()
                        .active_tree()
                        .node_by_key(Key(3))
                        .unwrap()
                        .scroll_y
                        > 0
                );
            }
        }
    }
}

#[test]
fn crossing_the_link_edge_below_threshold_still_allows_the_parent_to_scroll() {
    const LINK: &[TextSpan<'static>] = &[TextSpan::new("Document").with_link(15)];
    let mut store = Storage::new();
    let mut app = session(&mut store, LINK, Some(InputSpec::TAP), 140);
    app.message(InstantMs(1), Msg::Container(Container::Scroll), true)
        .unwrap();
    let id = PointerId(1);
    for (i, event) in [
        RawInput::PointerDown {
            id,
            pos: Point::new(5, 14),
        },
        RawInput::PointerMove {
            id,
            pos: Point::new(3, 14),
        },
        RawInput::PointerMove {
            id,
            pos: Point::new(3, 2),
        },
        RawInput::PointerUp {
            id,
            pos: Point::new(3, 2),
        },
    ]
    .into_iter()
    .enumerate()
    {
        app.step(InstantMs(i as u64 + 2), Some(event), true)
            .unwrap();
    }
    assert!(
        app.engine()
            .active_tree()
            .node_by_key(Key(3))
            .unwrap()
            .scroll_y
            > 0
    );
    assert_eq!(app.engine().model().last_link, None);
}

#[test]
fn changing_pointer_roles_ends_the_contact_before_it_can_activate_the_new_role() {
    use PointerPhase::{Cancel, Down};
    const LINK: &[TextSpan<'static>] = &[TextSpan::new("Document").with_link(15)];
    let mut store = Storage::new();
    for (before, after, phases) in [
        (InputSpec::TRIGGER, InputSpec::TAP, &[][..]),
        (
            InputSpec::TAP,
            InputSpec::TRIGGER,
            &[(WIDGET, Down), (WIDGET, Cancel)],
        ),
    ] {
        let mut app = session(&mut store, LINK, Some(before), 140);
        app.message(InstantMs(1), Msg::Container(Container::Scroll), true)
            .unwrap();
        let id = PointerId(1);
        let pos = Point::new(9, 9);
        app.step(InstantMs(2), Some(RawInput::PointerDown { id, pos }), true)
            .unwrap();
        app.message(InstantMs(3), Msg::Role(after), true).unwrap();
        app.step(InstantMs(4), Some(RawInput::PointerUp { id, pos }), true)
            .unwrap();
        assert_eq!(app.engine().model().phases, phases);
        assert!(app.engine().model().actions.is_empty());
        tap(&mut app, pos, 10);
        if after == InputSpec::TAP {
            assert_eq!(app.engine().model().last_link, Some(15));
        } else {
            assert_eq!(app.engine().model().actions, [ActionKind::Activate]);
        }
    }
}

#[test]
fn rich_text_interaction_hits_cached_painted_links_without_rebuilding_spans() {
    use liuli_widgets::RichTextInteraction;
    struct CachedModel {
        interaction: RichTextInteraction,
        opened: Option<u16>,
    }
    #[derive(Debug)]
    enum CachedMsg {
        Pointer(PointerEvent),
    }
    struct CachedConsumer;
    impl App for CachedConsumer {
        type Model = CachedModel;
        type ViewState = ();
        type Msg = CachedMsg;
        fn view(_: &CachedModel) -> impl Scene {
            layout(Key(1), Props::new().bg(Theme::LIGHT.background), |ui| {
                rich_text_with_input(
                    ui,
                    WIDGET,
                    Length::Fill(1),
                    64,
                    InputSpec::TAP,
                    Theme::LIGHT,
                )
            })
        }
        fn paint_model(
            m: &CachedModel,
            key: Key,
            props: &StoredProps,
            c: &mut WidgetCanvas<'_>,
        ) -> Result<(), BuildError> {
            if key == WIDGET {
                let spans = [
                    TextSpan::new("Prefix "),
                    TextSpan::new("First").with_link(11),
                    TextSpan::new(" middle "),
                    TextSpan::new("Second").with_link(22),
                ];
                m.interaction.paint(&spans, props, c)?;
            }
            Ok(())
        }
        fn on_pointer(_: &CachedModel, key: Key, ev: PointerEvent) -> Option<CachedMsg> {
            (key == WIDGET).then_some(CachedMsg::Pointer(ev))
        }
        fn on_action(_: &CachedModel, _: UiAction) -> Option<CachedMsg> {
            None
        }
        fn update(m: &mut CachedModel, msg: CachedMsg, _: InstantMs) -> Change {
            match msg {
                CachedMsg::Pointer(ev) => {
                    if let Some(id) = m.interaction.on_pointer(ev) {
                        m.opened = Some(id);
                    }
                    Change::Unchanged
                }
            }
        }
    }

    let mut store = Storage::new();
    let mut app: AppSession<'_, '_, CachedConsumer> = AppSession::new(
        &mut store,
        CachedModel {
            interaction: RichTextInteraction::new(),
            opened: None,
        },
        fonts(),
        Size::new(160, 64),
        InstantMs(0),
        true,
    )
    .unwrap();
    let links = app.engine().model().interaction.links();
    let rect_11 = links.rect(PartId(11)).expect("link 11 rect cached");
    let rect_22 = links.rect(PartId(22)).expect("link 22 rect cached");
    assert_eq!(app.engine().model().interaction.link_count(), 2);

    let id = PointerId(1);
    let p22 = Point::new(rect_22.x + 2, rect_22.y + 2);
    app.step(
        InstantMs(1),
        Some(RawInput::PointerDown { id, pos: p22 }),
        true,
    )
    .unwrap();
    app.step(
        InstantMs(2),
        Some(RawInput::PointerUp { id, pos: p22 }),
        true,
    )
    .unwrap();
    assert_eq!(app.engine().model().opened, Some(22));

    let p11 = Point::new(rect_11.x + 2, rect_11.y + 2);
    app.step(
        InstantMs(3),
        Some(RawInput::PointerDown { id, pos: p11 }),
        true,
    )
    .unwrap();
    app.step(
        InstantMs(4),
        Some(RawInput::PointerUp { id, pos: p11 }),
        true,
    )
    .unwrap();
    assert_eq!(app.engine().model().opened, Some(11));

    // Also verify WidgetParts reflects cached link rectangles.
    let resolved = PartMap::<8>::resolve(
        &app.engine().model().interaction,
        app.engine().model().interaction.cached_size(),
        false,
    );
    assert_eq!(resolved.rect(PartId(11)), Some(rect_11));
    assert_eq!(resolved.rect(PartId(22)), Some(rect_22));
}
