use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_widgets::{
    RichTextOptions, TextSpan, Theme, hit_test_rich_text, measure_rich_text, paint_rich_text,
    rich_text, rich_text_with_input,
};

const FONT: &[u8] = include_bytes!("assets/settings.lf4");
const WIDGET: Key = Key(2);
const OPTS: RichTextOptions = RichTextOptions::DEFAULT;

fn fonts() -> FontSet<'static> {
    FontSet::single(Lf4Font::from_bytes(FONT).unwrap())
}

struct Model {
    spans: &'static [TextSpan<'static>],
    input: Option<InputSpec>,
    last_link: Option<u16>,
    activations: u8,
}

struct Consumer;
impl App for Consumer {
    type Model = Model;
    type Msg = Option<u16>;
    fn view(model: &Model) -> impl Scene {
        layout(
            Key(1),
            NodeProps::new().bg(Theme::LIGHT.background),
            move |ui| {
                if let Some(input) = model.input {
                    rich_text_with_input(ui, WIDGET, Length::Fill(1), 64, input, Theme::LIGHT)
                } else {
                    rich_text(ui, WIDGET, Length::Fill(1), 64, Theme::LIGHT)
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
    fn on_pointer(m: &Model, key: Key, ev: PointerEvent) -> Option<Self::Msg> {
        if key != WIDGET || ev.phase != PointerPhase::Up {
            return None;
        }
        hit_test_rich_text(
            Some(&fonts()),
            m.spans,
            Theme::LIGHT.font(),
            ev.size,
            OPTS.with_rtl(ev.rtl),
            ev.local,
        )
        .map(Some)
    }
    fn on_action(_: &Model, action: UiAction) -> Option<Self::Msg> {
        (action.key == WIDGET && action.kind == ActionKind::Activate).then_some(None)
    }
    fn update(m: &mut Model, msg: Self::Msg, _: InstantMs) -> Change {
        if msg.is_none() {
            m.activations += 1;
        } else {
            m.last_link = msg;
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
        last_link: None,
        activations: 0,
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
    for role in [None, Some(InputSpec::PAN_X), Some(InputSpec::TRIGGER)] {
        let mut app = session(&mut store, LINK, role, 130);
        let tree = app.engine().active_tree();
        let props = &tree.node_by_key(WIDGET).unwrap().props;
        let pos = Point::new(3, 4);
        assert_eq!(props.focusable(), role == Some(InputSpec::TRIGGER));
        assert_eq!(
            liuli::core::focus::hit_test_interactive(tree, pos).is_some(),
            role.is_some()
        );
        if role == Some(InputSpec::TRIGGER) {
            app.step(InstantMs(8), Some(RawInput::Activate), true)
                .unwrap();
            assert_eq!(app.engine().model().activations, 1);
        } else {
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
        let expected = session(&mut store, reference, Some(InputSpec::PAN_X), width)
            .screen()
            .words()
            .to_vec();
        let mut app = session(&mut store, spans, Some(InputSpec::PAN_X), width);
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
