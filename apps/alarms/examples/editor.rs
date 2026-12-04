use liuli::{
    enhanced::{
        ShapingFont,
        field::{FieldStyle, TextField},
    },
    prelude::*,
};
use liuli_sim::{
    preview::{PreviewServer, replay_trace},
    session::AppSession,
};
use std::marker::PhantomData;

const FIELD: Key = Key(2);
struct Editing<'a>(PhantomData<&'a ()>);
const CONTENT: Source<u16> = Source::new(0);
const FIELD_IMAGE: Output = output!(
    widget(NodeKind::Custom),
    [rev = CONTENT],
    LeafUpdate::new().revision(u32::from(rev))
);

impl<'a> App for Editing<'a> {
    type Model = TextField<'a>;
    type ViewState = ();
    type Msg = ();
    const OUTPUT_VIEW: Option<OutputView<Self::Model, ()>> = Some(OutputView::model(
        |field, source| {
            (source.index() == CONTENT.index()).then(|| SourceValue::scalar(field.revision_ref()))
        },
        |_, values, out| {
            out.root(Key(1), Props::new(), |ui| {
                ui.output(
                    FIELD,
                    NodeProps {
                        width: Length::Px(240),
                        height: Length::Px(48),
                        focusable: true,
                        clickable: true,
                        ..NodeProps::new()
                    },
                    values,
                    &FIELD_IMAGE,
                )
            })
        },
    ));
    fn paint_model(
        field: &Self::Model,
        _key: Key,
        _props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        field.paint(canvas)
    }
    fn on_action(_: &Self::Model, _: UiAction) -> Option<()> {
        None
    }
    fn accepts_text(_: &Self::Model, key: Key) -> bool {
        key == FIELD
    }
    fn update_text(
        field: &mut Self::Model,
        _: Key,
        input: TextInput<'_>,
        _: InstantMs,
    ) -> Option<Change> {
        Some(match field.apply(input) {
            Ok(()) => Change::Sources(CONTENT.mask()),
            Err(e) => {
                eprintln!("editor: {e:?}");
                Change::Unchanged
            }
        })
    }
    fn update(_: &mut Self::Model, _: (), _: InstantMs) -> Change {
        Change::Unchanged
    }
}

fn main() -> Result<(), String> {
    let mut cli = std::env::args().skip(1);
    let mut headless = false;
    let mut replay = None;
    let mut sources = Vec::new();
    while let Some(arg) = cli.next() {
        match arg.as_str() {
            "--headless" => headless = true,
            "--replay" => replay = Some(cli.next().ok_or("--replay needs a trace file")?),
            _ => sources.push(std::fs::read(&arg).map_err(|e| format!("{arg}: {e}"))?),
        }
    }
    let mut faces = vec![
        ShapingFont::from_bytes(include_bytes!("../assets/example.ttf"), 0)
            .ok_or("invalid product font")?,
    ];
    for source in &sources {
        faces.push(ShapingFont::from_bytes(source, 0).ok_or("invalid fallback font")?);
    }
    let field = TextField::new(
        "告警 A".into(),
        faces,
        FieldStyle {
            width: 240,
            height: 48,
            px: 24,
            foreground: Rgb565::new(31, 63, 31),
        },
        256,
    )
    .map_err(|e| format!("{e:?}"))?;
    #[cfg(feature = "scene-planner")]
    if std::env::var_os("LIULI_PRINT_CAPACITY").is_some() {
        let d = liuli::scene::capacity_full_for::<Editing>(&field, Size::new(240, 48))
            .map_err(|e| format!("{e:?}"))?;
        println!("{}", d.report());
        return Ok(());
    }
    run_editor(field, replay, headless)
}

#[inline(never)]
fn run_editor(field: TextField<'_>, replay: Option<String>, headless: bool) -> Result<(), String> {
    let font =
        Lf4Font::from_bytes(include_bytes!("../assets/body.lf4")).map_err(|e| format!("{e:?}"))?;
    let mut storage = Storage::new();
    let mut app = AppSession::<Editing>::new(
        &mut storage,
        field,
        FontSet::single(font),
        Size::new(240, 48),
        InstantMs(0),
        true,
    )?;
    if let Some(path) = replay {
        return replay_trace(
            &mut app,
            &std::fs::read_to_string(path).map_err(|e| e.to_string())?,
        );
    }
    if headless {
        let before = app.screen().words().to_vec();
        app.text(InstantMs(1), TextInput::Compose("سل"), true)?;
        assert_ne!(before, app.screen().words());
        app.text(InstantMs(2), TextInput::Cancel, true)?;
        assert_eq!(before, app.screen().words());
        replay_trace(
            &mut app,
            "liuli-trace 1\n3 text compose e0a495e0a4bf\n4 text commit e0a495e0a4bf\n5 text backspace \n",
        )?;
        assert_eq!(app.engine().model().editor().text(), "告警 A");
        assert_eq!(before, app.screen().words());
        return Ok(());
    }
    let server = PreviewServer::bind(7878)?;
    println!("http://{}", server.addr());
    server.serve_app(&mut app)
}

#[cfg(test)]
mod tests {
    use super::*;
    use liuli_sim::trace::compare_rebuilt_trace;

    #[test]
    fn changing_preedit_reuses_the_field_and_matches_a_fresh_paint() {
        let mount = |storage| {
            let field = TextField::new(
                "告警 A".into(),
                vec![ShapingFont::from_bytes(include_bytes!("../assets/example.ttf"), 0).unwrap()],
                FieldStyle {
                    width: 240,
                    height: 48,
                    px: 24,
                    foreground: Rgb565::new(31, 63, 31),
                },
                256,
            )
            .unwrap();
            let font = Lf4Font::from_bytes(include_bytes!("../assets/body.lf4")).unwrap();
            AppSession::<Editing>::new(
                storage,
                field,
                FontSet::single(font),
                Size::new(240, 48),
                InstantMs(0),
                true,
            )
            .unwrap()
        };
        let mut storage = Box::new(Storage::new());
        let mut reference_storage = Box::new(Storage::new());
        let mut live = mount(&mut storage);
        let mut reference = mount(&mut reference_storage);
        let before = live.screen().words().to_owned();
        let trace = "liuli-trace 1
1 text compose 41
2 text compose 42
3 text commit 42
4 text backspace
";
        let reused = compare_rebuilt_trace(&mut live, &mut reference, trace).unwrap();
        assert!(reused[1], "stable edit rebuilt its page: {reused:?}");
        assert_eq!(live.engine().model().editor().text(), "告警 A");
        assert_eq!(before, live.screen().words());

        compare_rebuilt_trace(
            &mut live,
            &mut reference,
            "liuli-trace 1\n5 text compose 43\n",
        )
        .unwrap();
        let revision = live.engine().model().revision();
        let glyph_cache_hits = live.engine().model().cache_hits();
        let image = core::ptr::from_ref(live.engine().model().image());
        compare_rebuilt_trace(
            &mut live,
            &mut reference,
            "liuli-trace 1\n6 text compose 43\n",
        )
        .unwrap();
        assert_eq!(live.engine().model().revision(), revision);
        assert_eq!(live.engine().model().cache_hits(), glyph_cache_hits);
        assert!(core::ptr::eq(image, live.engine().model().image()));

        let field = live.engine_mut().try_model_mut().unwrap();
        field.tick_blink(InstantMs(1000));
        field.tick_blink(InstantMs(1530));
        assert!(!field.cursor_visible());
        let revision = field.revision();
        field.apply(TextInput::Compose("C")).unwrap();
        assert!(field.cursor_visible());
        assert_ne!(field.revision(), revision);
        assert_eq!(field.cache_hits(), glyph_cache_hits);
    }
}
