use liuli::prelude::*;
use liuli_sim::{preview::PreviewServer, session::AppSession};
use liuli_widgets::{
    DialogKeys, DialogSpec, Theme, dialog, number_editor, paint_meter, selector, tabs, toast,
};
struct Catalog;
struct State {
    tab: Key,
    choice: Key,
    value: i16,
    confirm: bool,
    saved: bool,
}
output_sources! {
    struct Fields for State {
        Value: i16 => value,
    }
}
const METER_VALUE: Output = output!(
    widget(NodeKind::Custom),
    [v = Fields::Value.source()],
    LeafUpdate::new().value(v)
);

impl App for Catalog {
    type Model = State;
    type ViewState = ();
    type Msg = UiAction;
    const OUTPUT_VIEW: Option<OutputView<State, ()>> =
        Some(OutputView::model(Fields::read, |m, values, out| {
            let t = Theme::DARK;
            out.root(Key(1), Props::new().bg(t.background), move |root| {
                root.column(
                    Key(2),
                    Props::new().width(Length::Fill(1)).gap(t.spacing()),
                    |ui| {
                        tabs(
                            ui,
                            Key(3),
                            &[
                                (Key(4), TextRef::Static("Controls")),
                                (Key(5), TextRef::Static("Meter")),
                            ],
                            m.tab,
                            t,
                        )?;
                        if ui.variant(m.tab == Key(4), &[true, false]) {
                            selector(
                                ui,
                                Key(6),
                                &[
                                    (Key(7), TextRef::Static("Quiet")),
                                    (Key(8), TextRef::Static("Audible")),
                                ],
                                m.choice,
                                t,
                            )?;
                            number_editor(
                                ui,
                                Key(9),
                                0..=100,
                                liuli_widgets::bind!(values, Fields::Value),
                                5,
                                t,
                            )?;
                            ui.leaf(
                                Key(10),
                                NodeKind::Button,
                                NodeProps {
                                    text: TextRef::Static("Save"),
                                    ..t.control()
                                },
                            )?;
                            if ui.optional(m.saved) {
                                toast(ui, Key(11), TextRef::Static("Saved"), t)?;
                            }
                        } else {
                            ui.output(
                                Key(12),
                                NodeProps {
                                    height: Length::Px(16),
                                    bg: Some(t.surface),
                                    accent: t.accent,
                                    width: Length::Fill(1),
                                    ..NodeProps::new()
                                },
                                values,
                                &METER_VALUE,
                            )?;
                        }
                        Ok(())
                    },
                )?;
                if root.optional(m.confirm) {
                    dialog(
                        root,
                        DialogKeys::new([Key(20), Key(21), Key(22), Key(23)]),
                        DialogSpec::confirm("Confirm", "Cancel"),
                        t,
                    )?;
                }
                Ok(())
            })
        }));
    fn custom_view_sources(_model: &Self::Model, _: Key) -> u32 {
        // The meter painter reads its retained value and static styles.
        0
    }
    fn paint_custom(_: Key, p: &StoredProps, c: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
        paint_meter(p, c)
    }
    fn on_action(_: &State, a: UiAction) -> Option<UiAction> {
        Some(a)
    }
    fn update(m: &mut State, msg: UiAction, _: InstantMs) -> Change {
        match (msg.key.0, msg.kind) {
            (_, ActionKind::Dismiss) | (23, ActionKind::Activate) => m.confirm = false,
            (4 | 5, ActionKind::Activate) if m.tab != msg.key => m.tab = msg.key,
            (7 | 8, ActionKind::Activate) if m.choice != msg.key || m.saved => {
                m.choice = msg.key;
                m.saved = false;
            }
            (9, ActionKind::SetValue(v)) => {
                let change = Fields::Value.set(m, v);
                if !core::mem::take(&mut m.saved) {
                    return change;
                }
            }
            (10, ActionKind::Activate) => m.confirm = true,
            (22, ActionKind::Activate) => {
                m.confirm = false;
                m.saved = true;
            }
            _ => return Change::Unchanged,
        }
        Change::View
    }
}
fn main() -> Result<(), String> {
    let model = State {
        tab: Key(4),
        choice: Key(7),
        value: 60,
        confirm: false,
        saved: false,
    };
    #[cfg(feature = "scene-planner")]
    if std::env::var_os("LIULI_PRINT_CAPACITY").is_some() {
        let d = liuli::scene::capacity_full_for::<Catalog>(&model, Size::new(240, 536))
            .map_err(|e| format!("{e:?}"))?;
        println!("{}", d.report());
        return Ok(());
    }
    run_catalog(model)
}

// The capacity probe uses maximum build limits and never needs runtime storage.
#[inline(never)]
fn run_catalog(model: State) -> Result<(), String> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("usage: catalog font.lf4 [--headless]")?;
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let font = Lf4Font::from_bytes(&bytes).map_err(|e| format!("{e:?}"))?;
    let mut store = Storage::new();
    let mut app = AppSession::<Catalog>::new(
        &mut store,
        model,
        FontSet::single(font),
        Size::new(240, 536),
        InstantMs(0),
        true,
    )?;
    if std::env::args_os().any(|arg| arg == "--headless") {
        return Ok(());
    }
    let server = PreviewServer::bind(7878)?;
    println!("http://{}", server.addr());
    server.serve_app(&mut app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_the_numeric_control_reuses_the_page_and_matches_full_pixels() {
        let mut storage = Box::new(Storage::new());
        let mut full_storage = Box::new(Storage::new());
        let mount = |s| {
            AppSession::<Catalog>::new(
                s,
                State {
                    tab: Key(4),
                    choice: Key(7),
                    value: 60,
                    confirm: false,
                    saved: false,
                },
                FontSet::single(liuli::text::misc_fixed::MEDIUM_6X10),
                Size::new(240, 536),
                InstantMs(0),
                true,
            )
            .unwrap()
        };
        let mut live = mount(&mut storage);
        let mut full = mount(&mut full_storage);
        let rect = live
            .engine()
            .active_tree()
            .node_by_key(Key(9))
            .unwrap()
            .layout_rect;
        let touch = |pct| {
            Point::new(
                rect.x + rect.w as i32 * pct / 100,
                rect.y + rect.h as i32 / 2,
            )
        };
        let id = PointerId(1);
        let mut trace = liuli_sim::trace::Trace::new();
        for (i, event) in [
            RawInput::PointerDown { id, pos: touch(60) },
            RawInput::PointerMove { id, pos: touch(70) },
            RawInput::PointerMove { id, pos: touch(80) },
            RawInput::PointerUp { id, pos: touch(80) },
        ]
        .into_iter()
        .enumerate()
        {
            trace.record_raw(InstantMs((i + 1) as u64 * 16), event);
        }
        let reuse =
            liuli_sim::trace::compare_rebuilt_trace(&mut live, &mut full, trace.as_str()).unwrap();
        assert!(live.engine().model().value > 70);
        assert_eq!(&reuse[1..3], &[true, true]);

        let mut trace = liuli_sim::trace::Trace::new();
        let pos = live.visible_center(Key(5)).unwrap();
        trace.record_raw(InstantMs(80), RawInput::PointerDown { id, pos });
        trace.record_raw(InstantMs(96), RawInput::PointerUp { id, pos });
        let reuse =
            liuli_sim::trace::compare_rebuilt_trace(&mut live, &mut full, trace.as_str()).unwrap();
        assert!(
            reuse.contains(&false),
            "navigation must replace the active control subtree"
        );
        assert!(live.engine().active_tree().node_by_key(Key(9)).is_none());
        assert_eq!(
            live.engine()
                .active_tree()
                .node_by_key(Key(12))
                .unwrap()
                .props
                .value,
            live.engine().model().value
        );
    }
}
