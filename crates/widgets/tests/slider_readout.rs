#![cfg(feature = "widget-behaviors")]
use liuli::{core::paint::PaintCmd, prelude::*};
use liuli_sim::session::AppSession;
use liuli_widgets::{Theme, ThemedUi, slider_readout};

const GAIN: Key = Key(2);
fn face() -> FontSet<'static> {
    FontSet::single(Lf4Font::from_bytes(include_bytes!("assets/settings.lf4")).unwrap())
}
struct Amplifier;
struct Model {
    value: i16,
    rtl: bool,
}
impl App for Amplifier {
    type Model = Model;
    type Msg = i16;
    fn view(m: &Model) -> impl Scene {
        layout(
            Key(1),
            NodeProps::new()
                .size(Length::Fill(1), Length::Fill(1))
                .dir(if m.rtl {
                    LayoutDir::Rtl
                } else {
                    LayoutDir::Ltr
                }),
            move |tree| {
                let label = tree.text_fmt(format_args!("{} dB", m.value))?;
                let mut ui = ThemedUi::new(tree, Theme::DARK);
                slider_readout(&mut ui, GAIN, -20..=20, 2, m.value, label, &face())
            },
        )
    }
    fn on_action(_: &Model, a: UiAction) -> Option<i16> {
        if let ActionKind::SetValue(v) = a.kind {
            Some(v)
        } else {
            None
        }
    }
    fn update(m: &mut Model, v: i16, _: InstantMs) -> Change {
        m.value = v;
        Change::View
    }
}
type Session<'a> = AppSession<'a, 'static, Amplifier>;
fn caps(s: &Session<'_>) -> (Rect, Option<Rect>) {
    let style = Theme::DARK.slider(0).parts;
    let knob_color = style.knob_color().unwrap_or(Theme::DARK.slider(0).fg);
    let cmds = s.engine().active_commands().as_slice();
    let knob = cmds
        .iter()
        .find_map(|p| match *p {
            PaintCmd::FillRoundedRect {
                rect,
                color,
                border_color: Some(_),
                ..
            } if color == knob_color => Some(rect),
            _ => None,
        })
        .expect("native thumb");
    let bubble = cmds.iter().find_map(|p| match *p {
        PaintCmd::FillRoundedRect {
            rect,
            color,
            border_color: None,
            ..
        } if color == Theme::DARK.accent && rect.bottom64() <= i64::from(knob.y) => Some(rect),
        _ => None,
    });
    (knob, bubble)
}
fn assert_attached(s: &Session<'_>) {
    let bounds = s
        .engine()
        .active_tree()
        .node_by_key(GAIN)
        .unwrap()
        .layout_rect;
    let (thumb, bubble) = caps(s);
    let r = bubble.expect("reading visible while adjusting");
    let center = thumb.x + (thumb.w / 2) as i32;
    assert_eq!(
        r.x,
        (center - (r.w / 2) as i32).clamp(bounds.x, bounds.right64() as i32 - r.w as i32)
    );
    assert!(r.bottom64() <= i64::from(thumb.y));
    assert_eq!(r.intersect(bounds), r);
    let reading = s.node_text(GAIN).unwrap();
    assert!(s.engine().active_commands().as_slice().iter().any(|cmd| matches!(cmd,PaintCmd::InlineText{bytes,len,clip,..} if &bytes[..usize::from(*len)]==reading.as_bytes() && r.intersects(*clip))));
}
#[test]
fn amplifier_thumb_and_reading_follow_touch_in_both_directions_and_keyboard_edits() {
    for (width, rtl) in [(128, false), (231, true)] {
        let mut storage = Box::new(Storage::new());
        let mut s = AppSession::<Amplifier>::new(
            &mut storage,
            Model { value: 0, rtl },
            face(),
            Size::new(width, 96),
            InstantMs(0),
            true,
        )
        .unwrap();
        let thumb = caps(&s).0;
        let y = thumb.y + (thumb.h / 2) as i32;
        let id = PointerId(0);
        let mut now = 0;
        let mut send = |s: &mut Session<'_>, ev| {
            now += 24;
            s.step(InstantMs(now), Some(ev), true).unwrap();
        };
        send(
            &mut s,
            RawInput::PointerDown {
                id,
                pos: Point::new(width as i32 / 2, y),
            },
        );
        assert_attached(&s);
        for x in [-100, width as i32 + 100, width as i32 / 3] {
            send(
                &mut s,
                RawInput::PointerMove {
                    id,
                    pos: Point::new(x, y),
                },
            );
            assert_attached(&s);
            if x < 0 {
                assert_eq!(s.engine().model().value, if rtl { 20 } else { -20 });
            }
        }
        send(&mut s, RawInput::PointerCancel { id });
        assert!(caps(&s).1.is_none());
        send(&mut s, RawInput::Activate);
        send(&mut s, RawInput::Adjust(1));
        assert_attached(&s);
    }
}
