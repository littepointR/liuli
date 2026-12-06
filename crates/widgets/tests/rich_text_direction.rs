use liuli::core::paint::PaintCmd;
use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_widgets::{
    RichText, RichTextLinkPress, RichTextOptions, TextSpan, Theme, paint_rich_text_with,
};

const LINK: Key = Key(2);
const SPANS: &[TextSpan<'static>] = &[TextSpan::new("Link").with_link(7)];
const WIDTH: u32 = 140;

fn fonts() -> FontSet<'static> {
    FontSet::single(Lf4Font::from_bytes(include_bytes!("assets/settings.lf4")).unwrap())
}

struct Consumer {
    host: LayoutDir,
    options: RichTextOptions,
    press: RichTextLinkPress,
    activated: Vec<u16>,
}

impl App for Consumer {
    type Model = Self;
    type ViewState = ();
    type Msg = PointerEvent;

    fn view(m: &Self) -> impl Scene {
        layout(Key(1), Props::new().dir(m.host), |ui| {
            RichText::new(Length::Fill(1))
                .height(32)
                .input(InputSpec::TAP)
                .show(ui, LINK, Theme::LIGHT)
        })
    }

    fn paint_model(
        m: &Self,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if key == LINK {
            paint_rich_text_with(SPANS, m.options, props, canvas)?;
        }
        Ok(())
    }

    fn on_pointer(_: &Self, key: Key, event: PointerEvent) -> Option<PointerEvent> {
        (key == LINK).then_some(event)
    }

    fn on_action(_: &Self, _: UiAction) -> Option<PointerEvent> {
        None
    }

    fn update(m: &mut Self, event: PointerEvent, _: InstantMs) -> Change {
        if let Some(link) =
            m.press
                .on_pointer(Some(&fonts()), SPANS, Theme::LIGHT.font(), m.options, event)
        {
            m.activated.push(link);
        }
        Change::Unchanged
    }
}

#[test]
fn painted_link_and_blank_space_follow_explicit_and_inherited_direction() {
    let mut storage = Storage::new();
    for host in [LayoutDir::Ltr, LayoutDir::Rtl] {
        for explicit in [false, true] {
            for align in [TextAlign::Start, TextAlign::Center, TextAlign::End] {
                let consumer = Consumer {
                    host,
                    options: RichTextOptions::DEFAULT
                        .with_rtl(explicit)
                        .with_align(align),
                    press: RichTextLinkPress::default(),
                    activated: Vec::new(),
                };
                let mut app = AppSession::<Consumer>::new(
                    &mut storage,
                    consumer,
                    fonts(),
                    Size::new(WIDTH, 32),
                    InstantMs(0),
                    false,
                )
                .unwrap();
                let (start, end) = app
                    .engine()
                    .active_commands()
                    .as_slice()
                    .iter()
                    .find_map(|cmd| match *cmd {
                        PaintCmd::Line { p0, p1, clip, .. }
                            if clip.contains_point(p0) && clip.contains_point(p1) =>
                        {
                            Some((p0, p1))
                        }
                        _ => None,
                    })
                    .expect("visible link underline");
                let painted = Point::new((start.x + end.x) / 2, start.y);
                match (align, explicit || host == LayoutDir::Rtl) {
                    (TextAlign::Start, false) | (TextAlign::End, true) => assert_eq!(start.x, 0),
                    (TextAlign::End, false) | (TextAlign::Start, true) => {
                        assert_eq!(end.x, WIDTH as i32 - 1)
                    }
                    (TextAlign::Center, _) => assert!((painted.x - WIDTH as i32 / 2).abs() <= 1),
                }
                let blank = Point::new(if start.x > 0 { 0 } else { WIDTH as i32 - 1 }, start.y);
                assert!(blank.x < start.x || blank.x > end.x);

                let id = PointerId(1);
                let mut now = 0;
                for (pos, expected) in [(blank, &[][..]), (painted, &[7][..])] {
                    for raw in [
                        RawInput::PointerDown { id, pos },
                        RawInput::PointerUp { id, pos },
                    ] {
                        now += 1;
                        app.step(InstantMs(now), Some(raw), true).unwrap();
                    }
                    assert_eq!(
                        app.engine().model().activated,
                        expected,
                        "{host:?}, explicit RTL={explicit}, {align:?}, tap={pos:?}"
                    );
                }
            }
        }
    }
}
