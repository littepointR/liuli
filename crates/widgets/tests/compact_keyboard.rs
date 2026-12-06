use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_widgets::{
    AsciiImeDict, ImeController, InputMode, SoftKeyboard, Theme, paint_soft_keyboard,
    soft_keyboard_min_height,
};

const KEYS: Key = Key(4);
struct Terminal;
struct TerminalModel {
    input: ImeController<24>,
    height: u16,
    fonts: FontSet<'static>,
}
enum Event {
    Touch(PointerEvent),
    Action(ActionKind),
}
impl App for Terminal {
    type Model = TerminalModel;
    type ViewState = ();
    type Msg = Event;
    fn on_pointer(_: &TerminalModel, key: Key, ev: PointerEvent) -> Option<Event> {
        (key == KEYS).then_some(Event::Touch(ev))
    }
    fn on_action(_: &TerminalModel, action: UiAction) -> Option<Event> {
        (action.key == KEYS).then_some(Event::Action(action.kind))
    }
    fn update(m: &mut TerminalModel, ev: Event, _: InstantMs) -> Change {
        let changed = match ev {
            Event::Touch(ev) => m.input.on_keyboard_pointer(&AsciiImeDict, ev).0,
            Event::Action(a) => m.input.on_keyboard_action(&AsciiImeDict, a).0,
        };
        if changed {
            Change::View
        } else {
            Change::Unchanged
        }
    }
    fn view(m: &TerminalModel) -> impl Scene {
        layout(Key(1), Props::new(), move |root| {
            root.column(
                Key(2),
                Props::new().size(Length::Fill(1), Length::Fill(1)),
                |c| {
                    let text = c.text_dyn(m.input.editor.text())?;
                    c.label(
                        Key(3),
                        Props::new()
                            .size(Length::Fill(1), Length::Fill(1))
                            .text(text),
                    )?;
                    SoftKeyboard::new(&m.input.ime, m.height)
                        .fonts(&m.fonts)
                        .show(c, KEYS, Theme::LIGHT)
                },
            )
        })
    }
    fn paint_model(
        m: &TerminalModel,
        key: Key,
        p: &StoredProps,
        c: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if key == KEYS {
            paint_soft_keyboard(&m.input.ime, &AsciiImeDict, p, c)?;
        }
        Ok(())
    }
}

type Session<'a> = AppSession<'a, 'static, Terminal>;
fn cap(s: &Session<'_>, label: &str) -> Option<Rect> {
    let ime = &s.engine().model().input.ime;
    ime.key_rect(&AsciiImeDict, ime.layout_size(), label)
}
fn local_tap(s: &mut Session<'_>, label: &str, now: &mut InstantMs) {
    let k = s
        .engine()
        .active_tree()
        .node_by_key(KEYS)
        .unwrap()
        .layout_rect;
    let r = cap(s, label).unwrap();
    assert_eq!(r.intersect(Rect::new(0, 0, k.w, k.h)), r);
    let pos = Point::new(k.x + r.x + (r.w / 2) as i32, k.y + r.y + (r.h / 2) as i32);
    for raw in [
        RawInput::PointerDown {
            id: PointerId(0),
            pos,
        },
        RawInput::PointerUp {
            id: PointerId(0),
            pos,
        },
    ] {
        now.0 += 16;
        s.step(*now, Some(raw), true).unwrap();
    }
}

#[test]
fn terminal_preserves_typed_line_and_all_five_rows_on_a_128_by_64_display() {
    let fonts =
        FontSet::single(Lf4Font::from_bytes(include_bytes!("assets/settings.lf4")).unwrap());
    let small = FontSet::single(liuli::text::misc_fixed::medium_6x10());
    assert!(soft_keyboard_min_height(&fonts) > soft_keyboard_min_height(&small));
    let mut storage = Box::new(Storage::new());
    let mut now = InstantMs(0);
    let mut s = AppSession::<Terminal>::with_profile(
        &mut storage,
        TerminalModel {
            input: ImeController::new(InputMode::EnLower),
            height: 32,
            fonts,
        },
        fonts,
        Size::new(128, 64),
        now,
        InputProfile::HYBRID,
        true,
    )
    .unwrap();
    let tree = s.engine().active_tree();
    let field = tree.node_by_key(Key(3)).unwrap();
    assert_eq!(field.layout_rect.h, 32);
    assert_eq!(field.visible_rect.h, 32);
    // Traverse from the mode row through each letter row and the final Space key.
    for label in ["En", "q", "a", "z", "Space"] {
        for _ in 0..50 {
            if cap(&s, label).is_some() {
                break;
            }
            local_tap(&mut s, ">", &mut now);
        }
        let button = cap(&s, label).expect("key reachable on a compact keyboard");
        assert!(button.h >= fonts.body16().line_height());
        local_tap(&mut s, label, &mut now);
    }
    assert_eq!(s.engine().model().input.editor.text(), "qaz ");
    // Previous is also reachable by touch. The encoder can focus and activate
    // the next-page control even without coordinates.
    local_tap(&mut s, "<", &mut now);
    assert!(cap(&s, "Space").is_none());
    now.0 += 16;
    s.engine_mut()
        .try_set_input_profile(InputProfile::ENCODER, now)
        .unwrap();
    if !s.engine().focus().editing {
        now.0 += 16;
        s.step(now, Some(RawInput::Activate), true).unwrap();
    }
    now.0 += 16;
    s.step(now, Some(RawInput::Adjust(1)), true).unwrap();
    now.0 += 16;
    s.step(now, Some(RawInput::Activate), true).unwrap();
    assert!(cap(&s, "Space").is_some());
}
