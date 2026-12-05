//! Reproduce three inspection problems using only the public SDK.
use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_widgets::Theme;

struct Fixture;

#[derive(Debug)]
enum Message {
    Redraw,
    Overflow,
}

#[derive(Default)]
struct Model {
    revision: u16,
    extra_rows: u32,
}

#[liuli::page_widget(component, name = DiagnosticRows)]
fn diagnostic_rows(count: u32) -> impl liuli::component::Component {
    liuli::component::Bounded::<8>::rows(Key(100), 0..count, |i| {
        liuli::component::leaf(Key(100 + i), NodeKind::Label, NodeProps::new)
    })
}

page! { page DIAGNOSTICS(Key(1)) {
    theme_id: model.revision;
    Stack(Key(2)) {
        width: Fill; height: Fill;
        Button(Key(11)) { props: Theme::DARK.control(); }
        // The transparent overlay deliberately claims hits meant for button 11.
        Label(Key(12)) { props: NodeProps::new(); width: Fill; height: Fill; clickable: true; }
    }
    DiagnosticRows { count: model.extra_rows; }
}}

impl App for Fixture {
    type Model = Model;
    DIAGNOSTICS!();
    type Msg = Message;

    fn update(model: &mut Model, msg: Message, _: InstantMs) -> Change {
        match msg {
            // This fixture deliberately invalidates the root without changing its pixels.
            Message::Redraw => model.revision += 1,
            // The inspector must report the bounded list failing to construct its new rows.
            Message::Overflow => model.extra_rows = 64,
        }
        Change::View
    }

    fn page_id(_: &Model) -> u8 {
        7
    }
}

fn main() -> Result<(), String> {
    #[cfg(feature = "scene-planner")]
    if std::env::var_os("LIULI_PRINT_CAPACITY").is_some() {
        let d = liuli::scene::capacity_full_for::<Fixture>(&Model::default(), Size::new(96, 48))
            .map_err(|e| format!("{e:?}"))?;
        println!("{}", d.report());
        return Ok(());
    }
    run_diagnostics()
}

#[inline(never)]
fn run_diagnostics() -> Result<(), String> {
    let font = Lf4Font::from_bytes(include_bytes!("../assets/body.lf4"))
        .map_err(|err| format!("{err:?}"))?;
    let mut storage = Storage::new();
    let mut app = AppSession::<Fixture>::new(
        &mut storage,
        Model::default(),
        FontSet::single(font),
        Size::new(96, 48),
        InstantMs(0),
        true,
    )?;
    let tree = app.engine().active_tree();
    let pos = Point::new(8, 8);
    let scope = liuli::core::focus::active_scope_root(tree).unwrap();
    let hit = liuli::core::focus::hit_test_in_scope(tree, scope, pos).unwrap();
    assert_eq!(tree.nodes[hit as usize].key, Key(12));
    println!(
        "point={pos:?} intended=11 actual=12 clip={:?}",
        tree.nodes[hit as usize].clip_rect
    );

    app.message(InstantMs(1), Message::Redraw, true)?;
    let id = app.snapshot().frame_id;
    let report = app.frame_report(id).unwrap();
    assert!(report.contains("trigger=message Redraw") && report.contains("changed_pixels=0 "));
    assert!(app.engine().last_metrics().pixels_sent > 0);
    println!("{report}");

    let error = app
        .message(InstantMs(2), Message::Overflow, true)
        .unwrap_err();
    let (page, key, cause) = app.engine().build_failure().unwrap();
    assert_eq!(
        (page, key, cause),
        (7, Some(Key(100)), BuildError::ItemLimit)
    );
    assert_eq!(app.snapshot().frame_id, id);
    println!("{error}");
    app.recover(InstantMs(3), |model| model.extra_rows = 1)?;
    assert!(app.engine().active_tree().node_by_key(Key(100)).is_some());
    Ok(())
}
