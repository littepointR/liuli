use liuli::prelude::*;

const EDITOR: Key = Key(5);
const CLOSE: Key = Key(7);
struct Note {
    keyboard: bool,
    blurs: u8,
    accepts_edits: bool,
    commits: u8,
}
struct Notes;
#[derive(Clone, Copy, Debug)]
enum Event {
    Open,
    Lock,
    Reset,
}
impl App for Notes {
    type Model = Note;
    type ViewState = ();
    type Msg = Event;
    fn text_target_for_focus(_: &Note, focused: Key) -> Key {
        if focused == CLOSE { EDITOR } else { focused }
    }
    fn update_text(m: &mut Note, key: Key, event: TextInput<'_>, _: InstantMs) -> Option<Change> {
        assert_eq!(key, EDITOR);
        if matches!(event, TextInput::Commit(_)) {
            m.commits += 1;
        }
        Some(Change::Unchanged)
    }
    fn accepts_text(_: &Note, key: Key) -> bool {
        key == EDITOR
    }
    fn on_action(_: &Note, a: UiAction) -> Option<Event> {
        (a.key == EDITOR && a.kind == ActionKind::Activate).then_some(Event::Open)
    }
    fn update(m: &mut Note, event: Event, _: InstantMs) -> Change {
        match event {
            Event::Open => m.keyboard = true,
            Event::Lock => m.accepts_edits = false,
            Event::Reset => {
                m.keyboard = false;
                m.accepts_edits = true;
            }
        }
        Change::View
    }
    fn on_focus_lost(
        m: &mut Note,
        _: u8,
        old: Key,
        _: Option<Key>,
        _: InstantMs,
    ) -> Option<Change> {
        if old != EDITOR {
            return None;
        }
        m.blurs += 1;
        Some(Change::Unchanged)
    }
    fn view(m: &Note) -> impl Scene {
        let fill = NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Fill(1));
        layout(
            Key(1),
            Props::new().size(Length::Fill(1), Length::Fill(1)),
            move |root| {
                root.column(
                    Key(2),
                    Props::new().size(Length::Fill(1), Length::Fill(1)),
                    |page| {
                        page.scroll_y(
                            Key(3),
                            fill.scroll_policy(ScrollPolicy::DIRECT),
                            |scroll| {
                                scroll.column(Key(4), Props::new().width(Length::Fill(1)), |list| {
                                    list.label(Key(8), Props::new().height(Length::Px(45)))?;
                                    list.button(
                                        EDITOR,
                                        Props::new()
                                            .width(Length::Fill(1))
                                            .height(Length::Px(20))
                                            .enabled(m.accepts_edits)
                                            .focusable(true)
                                            .clickable(true),
                                    )?;
                                    list.label(Key(9), Props::new().height(Length::Px(140)))
                                })
                            },
                        )?;
                        if m.keyboard {
                            page.button(
                                CLOSE,
                                Props::new()
                                    .width(Length::Fill(1))
                                    .height(Length::Px(48))
                                    .focusable(true)
                                    .clickable(true),
                            )?;
                        }
                        Ok(())
                    },
                )
            },
        )
    }
}

#[test]
fn viewport_shrink_reveals_editor_once_and_focus_exit_is_delivered_once() {
    let mut storage = Storage::new();
    let f = FontSet::single(liuli::text::misc_fixed::medium_6x10());
    let mut e = Engine::<Notes>::new_in_place_with_profile(
        &mut storage,
        Note {
            keyboard: false,
            blurs: 0,
            accepts_edits: true,
            commits: 0,
        },
        f,
        Rect::new(0, 0, 120, 80),
        InstantMs(0),
        InputProfile::DESKTOP,
    )
    .unwrap();
    assert_eq!(e.focus().focused_key(), Some(EDITOR));
    let owner = e.text_owner().unwrap();
    assert_eq!(
        e.active_tree().node_by_key(EDITOR).unwrap().layout_rect.y,
        45
    );
    e.dispatch(RawInput::Activate, InstantMs(10), false)
        .unwrap();
    let tree = e.active_tree();
    let field = tree.node_by_key(EDITOR).unwrap();
    assert_eq!(
        field.layout_rect.intersect(field.clip_rect),
        field.layout_rect
    );
    assert!(
        field.layout_rect.bottom64() <= i64::from(tree.node_by_key(CLOSE).unwrap().layout_rect.y)
    );
    e.dispatch(
        RawInput::PointerWheel {
            pos: Point::new(10, 10),
            delta: Point::new(0, 50),
        },
        InstantMs(20),
        false,
    )
    .unwrap();
    assert!(
        e.active_tree()
            .node_by_key(EDITOR)
            .unwrap()
            .visible_rect
            .is_empty()
    );
    e.dispatch(RawInput::Nav(NavDir::Next), InstantMs(30), false)
        .unwrap();
    assert_eq!(e.focus().focused_key(), Some(CLOSE));
    assert_eq!(e.model().blurs, 1);
    assert_eq!(e.text_owner(), Some(owner));
    assert!(e.try_text(TextInput::Commit("你"), InstantMs(32)).unwrap());
    assert_eq!(e.model().commits, 1);
    e.send(Event::Lock, InstantMs(35)).unwrap();
    assert_eq!(e.focus().focused_key(), Some(CLOSE));
    assert_eq!(
        e.text_target(),
        None,
        "a proxy cannot address a disabled field"
    );
    assert!(!e.try_text(TextInput::Commit("x"), InstantMs(37)).unwrap());
    assert_eq!(e.model().commits, 1);
    e.send(Event::Reset, InstantMs(40)).unwrap();
    assert_eq!(e.focus().focused_key(), Some(EDITOR));
    assert_eq!(e.model().blurs, 1);
}
