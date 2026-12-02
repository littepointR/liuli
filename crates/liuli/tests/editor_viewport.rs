use liuli::prelude::*;

const EDITOR: Key = Key(5);
const CLOSE: Key = Key(7);
struct Note {
    keyboard: bool,
    blurs: u8,
}
struct Notes;
#[derive(Clone, Copy, Debug)]
enum Event {
    Open,
    Reset,
}
impl App for Notes {
    type Model = Note;
    type Msg = Event;
    fn accepts_text(_: &Note, key: Key) -> bool {
        key == EDITOR
    }
    fn on_action(_: &Note, a: UiAction) -> Option<Event> {
        (a.key == EDITOR && a.kind == ActionKind::Activate).then_some(Event::Open)
    }
    fn update(m: &mut Note, event: Event, _: InstantMs) -> Change {
        m.keyboard = matches!(event, Event::Open);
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
        layout(Key(1), fill, move |root| {
            root.column(Key(2), fill, |page| {
                page.scroll_y(Key(3), fill.scroll_policy(ScrollPolicy::DIRECT), |scroll| {
                    scroll.column(Key(4), NodeProps::new().width(Length::Fill(1)), |list| {
                        list.label(Key(8), NodeProps::new().height(Length::Px(45)))?;
                        list.button(
                            EDITOR,
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(20))
                                .focusable(true)
                                .clickable(true),
                        )?;
                        list.label(Key(9), NodeProps::new().height(Length::Px(140)))
                    })
                })?;
                if m.keyboard {
                    page.button(
                        CLOSE,
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Px(48))
                            .focusable(true)
                            .clickable(true),
                    )?;
                }
                Ok(())
            })
        })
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
        },
        f,
        Rect::new(0, 0, 120, 80),
        InstantMs(0),
        InputProfile::DESKTOP,
    )
    .unwrap();
    assert_eq!(e.focus().focused_key(), Some(EDITOR));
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
    e.send(Event::Reset, InstantMs(40)).unwrap();
    assert_eq!(e.focus().focused_key(), Some(EDITOR));
    assert_eq!(e.model().blurs, 1);
}
