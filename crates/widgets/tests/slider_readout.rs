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
    type ViewState = ();
    type Msg = i16;
    fn view(m: &Model) -> impl Scene {
        layout(
            Key(1),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .dir(if m.rtl {
                    LayoutDir::Rtl
                } else {
                    LayoutDir::Ltr
                }),
            move |tree| {
                let label = tree.text_fmt(format_args!("{} dB", m.value))?;
                let mut ui = ThemedUi::new(tree, Theme::DARK);
                slider_readout(&mut ui, GAIN, -20..=20, 2, (m.value, label), &face())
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

#[cfg(feature = "output-routing")]
mod bound_readout {
    use super::*;
    use liuli_widgets::bind;

    output_sources! {
        struct Inputs for Model { Gain: i16 => value, Rtl: bool => rtl }
    }
    struct BoundAmplifier;
    impl App for BoundAmplifier {
        type Model = Model;
        type ViewState = bool;
        type Msg = i16;
        const OUTPUT_VIEW: Option<OutputView<Model, bool>> = Some(OutputView::tracked(
            layout_inputs!([rtl = Inputs::Rtl.source()], rtl),
            Inputs::read,
            |rtl, values, out| {
                out.root(
                    Key(1),
                    Props::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .dir(if *rtl { LayoutDir::Rtl } else { LayoutDir::Ltr }),
                    |tree| {
                        let mut ui = ThemedUi::new(tree, Theme::DARK);
                        slider_readout(
                            &mut ui,
                            GAIN,
                            -20..=20,
                            2,
                            bind!(values, Inputs::Gain, "{} dB"),
                            &face(),
                        )
                    },
                )
            },
        ));
        fn on_action(m: &Model, a: UiAction) -> Option<i16> {
            Amplifier::on_action(m, a)
        }
        fn update(m: &mut Model, v: i16, _: InstantMs) -> Change {
            Inputs::Gain.set(m, v)
        }
    }
    #[test]
    fn formatted_label_accepts_its_own_field_type_without_a_slider() {
        struct LanguageFlag;
        impl App for LanguageFlag {
            type Model = Model;
            type Msg = bool;
            type ViewState = ();
            const OUTPUT_VIEW: Option<OutputView<Model, ()>> = Some(OutputView::tracked(
                layout_inputs!([], ()),
                Inputs::read,
                |_, values, out| {
                    out.root(
                        Key(1),
                        Props::new().size(Length::Fill(1), Length::Fill(1)),
                        |ui| {
                            ui.label(
                                Key(2),
                                Props::new().text(bind!(values, Inputs::Rtl, "RTL {}")),
                            )
                        },
                    )
                },
            ));
            fn on_action(_: &Model, _: UiAction) -> Option<bool> {
                None
            }
            fn update(m: &mut Model, rhs: bool, _: InstantMs) -> Change {
                Inputs::Rtl.set(m, rhs)
            }
        }
        let mut storage = Box::new(Storage::new());
        let mut s = AppSession::<LanguageFlag>::new(
            &mut storage,
            Model {
                value: 19,
                rtl: true,
            },
            face(),
            Size::new(128, 64),
            InstantMs(0),
            true,
        )
        .unwrap();
        assert_eq!(s.node_text(Key(2)), Some("RTL true"));
        s.engine_mut()
            .try_message(false, InstantMs(1), false)
            .unwrap();
        assert_eq!(s.node_text(Key(2)), Some("RTL false"));
    }

    #[test]
    fn one_field_declaration_matches_immediate_value_and_pixels_at_mount_and_each_gesture() {
        for (width, rtl, initial) in [(52, false, -12), (166, true, -12), (52, true, 36)] {
            let size = Size::new(width, 96);
            let mut a = Box::new(Storage::new());
            let mut b = Box::new(Storage::new());
            let mut full = AppSession::<Amplifier>::new(
                &mut a,
                Model {
                    value: initial,
                    rtl,
                },
                face(),
                size,
                InstantMs(0),
                true,
            )
            .unwrap();
            let mut live = AppSession::<BoundAmplifier>::new(
                &mut b,
                Model {
                    value: initial,
                    rtl,
                },
                face(),
                size,
                InstantMs(0),
                true,
            )
            .unwrap();
            let thumb = caps(&full).0;
            let y = thumb.y + (thumb.h / 2) as i32;
            let id = PointerId(4);
            let center = thumb.x + (thumb.w / 2) as i32;
            let events = [
                None,
                Some(RawInput::PointerDown {
                    id,
                    pos: Point::new(center, y),
                }),
                Some(RawInput::PointerMove {
                    id,
                    pos: Point::new(width as i32 / 2, y),
                }),
                Some(RawInput::PointerMove {
                    id,
                    pos: Point::new(-100, y),
                }),
                Some(RawInput::PointerUp {
                    id,
                    pos: Point::new(width as i32 + 100, y),
                }),
                Some(RawInput::Activate),
                Some(RawInput::Adjust(-1)),
            ];
            for (i, event) in events.into_iter().enumerate() {
                let now = InstantMs(16 * i as u64);
                full.step(now, event, true).unwrap();
                live.step(now, event, true).unwrap();
                assert_eq!(full.engine().model().value, live.engine().model().value);
                assert_eq!(live.node_text(GAIN), full.node_text(GAIN));
                if i == 0 {
                    assert_eq!(live.node_text(GAIN), Some(format!("{initial} dB").as_str()));
                    assert_eq!(
                        live.engine()
                            .active_tree()
                            .node_by_key(GAIN)
                            .unwrap()
                            .props
                            .value,
                        initial.clamp(-20, 20)
                    );
                }
                assert_eq!(
                    live.engine().active_commands().as_slice(),
                    full.engine().active_commands().as_slice()
                );
                assert_eq!(
                    live.screen().diff_first_mismatch(full.screen()),
                    None,
                    "width {width}, frame {i}"
                );
            }
            for (i, value) in [12, 36, -36].into_iter().enumerate() {
                let now = InstantMs(200 + i as u64);
                full.engine_mut().try_message(value, now, false).unwrap();
                live.engine_mut().try_message(value, now, false).unwrap();
                full.step(now, None, true).unwrap();
                live.step(now, None, true).unwrap();
                assert_eq!(
                    live.engine()
                        .active_tree()
                        .node_by_key(GAIN)
                        .unwrap()
                        .props
                        .value,
                    value.clamp(-20, 20)
                );
                assert_eq!(live.node_text(GAIN), full.node_text(GAIN));
                assert_eq!(live.screen().diff_first_mismatch(full.screen()), None);
            }
        }
    }
}
