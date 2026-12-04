use liuli::prelude::*;
use liuli_sim::{preview::PreviewServer, session::AppSession};
use liuli_widgets::{
    DEFAULT_PINYIN_DICT, FixedTextEditor, ImeEvent, ImeState, InputMode, Theme,
    ime::text_box_props, paint_soft_keyboard, paint_text_box, soft_keyboard,
    soft_keyboard_on_pointer, text_box_on_pointer,
};
use std::path::{Path, PathBuf};

const BODY_LF4: &[u8] = include_bytes!("../fonts/ime/ime_body16.lf4");
const SMALL12_LF4: &[u8] = include_bytes!("../fonts/ime/ime_small12.lf4");
const IME_CHARSET: &str = include_str!("../fonts/ime/ime_charset.txt");

const KEY_INPUT: Key = Key(10);
const KEY_KEYBOARD: Key = Key(20);

enum ImeMsg {
    KeyboardPointer(PointerEvent),
    TextBoxPointer(PointerEvent),
}

struct DemoModel {
    editor: FixedTextEditor<128>,
    ime: ImeState,
    font: Lf4Font<'static>,
    small: Lf4Font<'static>,
    done_count: u16,
    last_done: String,
    theme: Theme,
    #[cfg(test)]
    paints: [core::cell::Cell<u32>; 2],
}

output_sources! {
    struct Fields for DemoModel {
        Editor: [FixedTextEditor<128>] => editor @ FixedTextEditor::revision,
        Keyboard: [ImeState] => ime @ ImeState::revision,
        Mode: [ImeState] => ime @ |ime| ime.mode() as u8,
        Done: u16 => done_count,
    }
}
const PLACEHOLDER: &str = "Type text...";
const EDITOR: Output = output!(widget(NodeKind::Custom), [ref edit = Fields::Editor.source()],
    LeafUpdate::new().revision(edit.revision()).text(format_args!("{}", edit.display_or(PLACEHOLDER))));
const KEYBOARD: Output = output!(widget(NodeKind::Custom), [ref keys = Fields::Keyboard.source()],
    LeafUpdate::new().revision(keys.revision()));
const STATUS: Output = text_output!([ref keys = Fields::Mode.source(), done = Fields::Done.source()],
    "IME [{}]  OK:{done}", keys.mode().label());

struct ImeDemoApp;

impl App for ImeDemoApp {
    type Model = DemoModel;
    type ViewState = ();
    type Msg = ImeMsg;

    fn update(model: &mut Self::Model, msg: Self::Msg, _now: InstantMs) -> Change {
        match msg {
            ImeMsg::KeyboardPointer(ev) => {
                let ime_ev = soft_keyboard_on_pointer(&mut model.ime, &DEFAULT_PINYIN_DICT, ev);
                let done = matches!(ime_ev, ImeEvent::Done);
                model.editor.apply_ime(ime_ev);
                if done {
                    model.ime.clear_composing();
                    model.done_count += 1;
                    model.last_done = model.editor.text().to_string();
                }
                Change::Sources(Fields::MASK)
            }
            ImeMsg::TextBoxPointer(ev) => {
                let font = model.font;
                Fields::Editor.edit(model, |editor| text_box_on_pointer(editor, ev, Some(&font)))
            }
        }
    }

    const OUTPUT_VIEW: Option<OutputView<DemoModel, ()>> =
        Some(OutputView::model(Fields::read, |model, values, out| {
            let t = model.theme;
            out.root(
                Key(1),
                Props::new()
                    .width(Length::Fill(1))
                    .height(Length::Fill(1))
                    .padding(EdgeInsets::all(6))
                    .bg(t.background),
                move |root| {
                    root.column(
                        Key(2),
                        Props::new()
                            .width(Length::Fill(1))
                            .height(Length::Fill(1))
                            .gap(6),
                        |col| {
                            col.output(
                                Key(3),
                                NodeProps {
                                    fg: t.text_muted,
                                    font: FontId::Small12,
                                    width: Length::Fill(1),
                                    height: Length::Px(16),
                                    ..NodeProps::new()
                                },
                                values,
                                &STATUS,
                            )?;
                            col.output(KEY_INPUT, text_box_props(&t), values, &EDITOR)?;
                            col.label(
                                Key(4),
                                Props::new().width(Length::Fill(1)).height(Length::Fill(1)),
                            )?;
                            soft_keyboard(col, KEY_KEYBOARD, &model.ime, 146, t)?;
                            col.bind_output(KEY_KEYBOARD, values, &KEYBOARD)
                        },
                    )
                },
            )
        }));

    fn custom_view_sources(_model: &Self::Model, _: Key) -> u32 {
        // Each editor/keyboard binding includes every mutable input to its painter.
        0
    }

    fn accepts_text(_model: &Self::Model, key: Key) -> bool {
        key == KEY_INPUT
    }

    fn update_text(
        model: &mut Self::Model,
        _: Key,
        input: TextInput<'_>,
        _: InstantMs,
    ) -> Option<Change> {
        Some(Fields::Editor.edit(model, |editor| editor.apply(input)))
    }

    fn on_pointer(_model: &Self::Model, key: Key, ev: PointerEvent) -> Option<Self::Msg> {
        match key {
            KEY_INPUT => Some(ImeMsg::TextBoxPointer(ev)),
            KEY_KEYBOARD => Some(ImeMsg::KeyboardPointer(ev)),
            _ => None,
        }
    }

    fn paint_model(
        model: &Self::Model,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        #[cfg(test)]
        if let Some(index) = [KEY_INPUT, KEY_KEYBOARD].iter().position(|k| *k == key) {
            model.paints[index].set(model.paints[index].get() + 1);
        }
        match key {
            KEY_INPUT => paint_text_box(&model.editor, props, canvas.state, canvas),
            KEY_KEYBOARD => paint_soft_keyboard(&model.ime, &DEFAULT_PINYIN_DICT, props, canvas),
            _ => Ok(()),
        }
    }

    fn on_action(_model: &Self::Model, _event: UiAction) -> Option<Self::Msg> {
        None
    }
}

fn tap_key(
    session: &mut AppSession<'_, '_, ImeDemoApp>,
    clock: &mut u64,
    label: &str,
) -> Result<(), String> {
    let kb = session
        .engine()
        .active_tree()
        .node_by_key(KEY_KEYBOARD)
        .ok_or("missing soft keyboard node")?
        .layout_rect;
    let kr = session
        .engine()
        .model()
        .ime
        .key_rect(&DEFAULT_PINYIN_DICT, kb.size(), label)
        .ok_or_else(|| {
            format!(
                "missing keycap '{label}' in mode {:?}",
                session.engine().model().ime.mode()
            )
        })?;
    let pos = Point::new(kb.x + kr.x + kr.w as i32 / 2, kb.y + kr.y + kr.h as i32 / 2);
    let id = PointerId(1);
    *clock += 16;
    session.step(
        InstantMs(*clock),
        Some(RawInput::PointerDown { id, pos }),
        true,
    )?;
    *clock += 16;
    session.step(
        InstantMs(*clock),
        Some(RawInput::PointerUp { id, pos }),
        true,
    )?;
    Ok(())
}

fn save_shot(
    session: &AppSession<'_, '_, ImeDemoApp>,
    dir: Option<&Path>,
    name: &str,
) -> Result<(), String> {
    if let Some(d) = dir {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        std::fs::write(d.join(name), session.screen().to_png()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn run_headless(
    session: &mut AppSession<'_, '_, ImeDemoApp>,
    shots: Option<&Path>,
) -> Result<(), String> {
    {
        let m = session.engine().model();
        for ch in IME_CHARSET.chars() {
            if matches!(ch, '\r' | '\n') {
                continue;
            }
            assert!(
                m.font.lookup_exact(ch).is_some(),
                "ime_body16.lf4 missing glyph U+{:04X} ('{ch}')",
                ch as u32
            );
            assert!(
                m.small.lookup_exact(ch).is_some(),
                "ime_small12.lf4 missing glyph U+{:04X} ('{ch}')",
                ch as u32
            );
        }
    }

    let mut clock = 0u64;
    for ch in ["n", "i"] {
        tap_key(session, &mut clock, ch)?;
    }
    assert_eq!(session.engine().model().editor.preedit(), "ni");
    assert!(
        session
            .engine()
            .model()
            .ime
            .key_rect(&DEFAULT_PINYIN_DICT, Size::new(320, 146), "你")
            .is_some()
    );
    save_shot(session, shots, "01-pinyin.png")?;

    for ch in ["h", "a", "o"] {
        tap_key(session, &mut clock, ch)?;
    }
    assert_eq!(session.engine().model().editor.preedit(), "nihao");
    tap_key(session, &mut clock, "你好")?;
    assert_eq!(session.engine().model().editor.text(), "你好");
    assert_eq!(session.engine().model().editor.preedit(), "");

    for ch in ["w", "o", "s", "h", "i"] {
        tap_key(session, &mut clock, ch)?;
    }
    assert_eq!(session.engine().model().editor.preedit(), "woshi");
    tap_key(session, &mut clock, "我")?;
    assert_eq!(session.engine().model().editor.text(), "你好我");
    assert_eq!(session.engine().model().editor.preedit(), "shi");
    save_shot(session, shots, "02-continuous.png")?;

    tap_key(session, &mut clock, "是")?;
    assert_eq!(session.engine().model().editor.text(), "你好我是");

    for ch in ["s", "h", "e"] {
        tap_key(session, &mut clock, ch)?;
    }
    tap_key(session, &mut clock, "设备")?;
    assert_eq!(session.engine().model().editor.text(), "你好我是设备");

    tap_key(session, &mut clock, "T9")?;
    for k in ["9 WXYZ", "3 DEF", "6 MNO"] {
        tap_key(session, &mut clock, k)?;
    }
    assert_eq!(session.engine().model().editor.preedit(), "936");
    save_shot(session, shots, "03-t9.png")?;

    tap_key(session, &mut clock, "温度")?;
    assert_eq!(session.engine().model().editor.text(), "你好我是设备温度");

    tap_key(session, &mut clock, "123")?;
    tap_key(session, &mut clock, "2")?;
    tap_key(session, &mut clock, "5")?;

    tap_key(session, &mut clock, "Pin")?;
    tap_key(session, &mut clock, "En")?;
    tap_key(session, &mut clock, "Cap")?;
    tap_key(session, &mut clock, "C")?;
    tap_key(session, &mut clock, "OK")?;
    assert_eq!(
        session.engine().model().editor.text(),
        "你好我是设备温度25C"
    );
    assert_eq!(session.engine().model().last_done, "你好我是设备温度25C");
    save_shot(session, shots, "04-committed.png")?;
    Ok(())
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut headless = false;
    let mut shots: Option<PathBuf> = None;
    let mut port = 7878u16;
    let mut size = Size::new(320, 240);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--headless" => headless = true,
            "--screenshots" => {
                shots = Some(PathBuf::from(
                    args.next().ok_or("missing --screenshots dir")?,
                ));
            }
            "--size" => {
                size = match args.next().as_deref() {
                    Some("320x240") => Size::new(320, 240),
                    Some("240x536") => Size::new(240, 536),
                    Some("800x480") => Size::new(800, 480),
                    _ => return Err("expected --size 320x240|240x536|800x480".into()),
                };
            }
            "--port" => {
                port = args
                    .next()
                    .ok_or("missing --port")?
                    .parse()
                    .map_err(|_| "invalid port")?;
            }
            other => return Err(format!("unknown arg: {other}")),
        }
    }

    let body = Lf4Font::from_bytes(BODY_LF4).map_err(|e| format!("{e:?}"))?;
    let small = Lf4Font::from_bytes(SMALL12_LF4).map_err(|e| format!("{e:?}"))?;
    let model = DemoModel {
        editor: FixedTextEditor::new(),
        ime: ImeState::new(InputMode::ZhPinyin),
        font: body,
        small,
        done_count: 0,
        last_done: String::new(),
        theme: Theme::DARK,
        #[cfg(test)]
        paints: Default::default(),
    };
    #[cfg(feature = "scene-planner")]
    if std::env::var_os("LIULI_PRINT_CAPACITY").is_some() {
        let d = liuli::scene::capacity_full_for::<ImeDemoApp>(&model, size)
            .map_err(|e| format!("{e:?}"))?;
        println!("{}", d.report());
        return Ok(());
    }
    run_demo(model, size, port, headless, shots.as_deref())
}

#[inline(never)]
fn run_demo(
    model: DemoModel,
    size: Size,
    port: u16,
    headless: bool,
    shots: Option<&Path>,
) -> Result<(), String> {
    let fonts = FontSet::new(model.font, model.small);
    let mut storage = Storage::new();
    let mut session =
        AppSession::<ImeDemoApp>::new(&mut storage, model, fonts, size, InstantMs(0), true)?;

    if headless || shots.is_some() {
        return run_headless(&mut session, shots);
    }

    let server = PreviewServer::bind(port)?;
    println!("IME Demo http://{}", server.addr());
    server.serve_app(&mut session)
}

#[cfg(test)]
mod tests {
    use super::*;
    use liuli_sim::trace::compare_rebuilt_trace;

    fn mount(store: &mut Storage) -> AppSession<'_, 'static, ImeDemoApp> {
        let font = Lf4Font::from_bytes(BODY_LF4).unwrap();
        let small = Lf4Font::from_bytes(SMALL12_LF4).unwrap();
        let model = DemoModel {
            editor: FixedTextEditor::new(),
            ime: ImeState::new(InputMode::ZhPinyin),
            font,
            small,
            done_count: 0,
            last_done: String::new(),
            theme: Theme::DARK,
            paints: Default::default(),
        };
        AppSession::<ImeDemoApp>::new(
            store,
            model,
            FontSet::new(font, small),
            Size::new(320, 240),
            InstantMs(0),
            true,
        )
        .unwrap()
    }

    #[test]
    fn replacing_a_preedit_preserves_pixels_without_repainting_the_keyboard() {
        let mut store = Box::new(Storage::new());
        let mut full_store = Box::new(Storage::new());
        let mut live = mount(&mut store);
        let mut full = mount(&mut full_store);
        compare_rebuilt_trace(
            &mut live,
            &mut full,
            "liuli-trace 1
1 text compose 61
",
        )
        .unwrap();
        for calls in &live.engine().model().paints {
            calls.set(0);
        }
        let before = live.screen().words().to_owned();
        let reuse = compare_rebuilt_trace(
            &mut live,
            &mut full,
            "liuli-trace 1
2 text compose 62
",
        )
        .unwrap();
        assert_eq!(live.node_text(KEY_INPUT), Some("b"));
        assert_ne!(before, live.screen().words());
        assert_eq!(reuse, [true]);
        let [input, keyboard] = &live.engine().model().paints;
        assert!(input.get() > 0);
        assert_eq!(keyboard.get(), 0);
    }

    #[test]
    fn sixty_recorded_pointer_events_match_the_full_editor_and_keyboard() {
        let mut store = Box::new(Storage::new());
        let mut full_store = Box::new(Storage::new());
        let mut live = mount(&mut store);
        let mut full = mount(&mut full_store);
        let trace = include_str!("assets/ime-workflow.trace");
        let results = compare_rebuilt_trace(&mut live, &mut full, trace).unwrap();
        assert_eq!(results.len(), 60);
        // After the first focus change, pressing and releasing the next letter keeps
        // both keyboard geometry and command count stable.
        assert_eq!(&results[2..4], &[true, true]);
        assert_eq!(live.engine().model().last_done, "你好我是设备温度25C");
        println!(
            "IME pointer replay: {} samples, {} retained-tree swaps",
            results.len(),
            results.iter().filter(|reuse| !**reuse).count()
        );
    }
}
