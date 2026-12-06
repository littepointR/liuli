#![cfg(feature = "widget-behaviors")]
use core::convert::Infallible;
use core::fmt::Arguments;
use liuli::core::node::ScenePools;
use liuli::core::view::{DraftTree, ViewBuilder};
use liuli::prelude::*;
use liuli::render::DisplaySink;
use std::cell::Cell;

thread_local! {
    static BUILDS: Cell<usize> = const { Cell::new(0) };
}

#[derive(Clone, Copy, Debug)]
struct Model {
    level: i16,
    active: bool,
}

output_sources! {
    struct Inputs for Model {
        Level: i16 => level,
        Active: bool => active,
    }
}

const KEY_ROOT: Key = Key(1);
const KEY_CUSTOM_VALUE: Key = Key(10);
const KEY_CUSTOM_WIDGET: Key = Key(11);

fn paint_custom_bar(
    props: &StoredProps,
    _state: PaintState,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<PaintOverride, BuildError> {
    let bounds = canvas.body_silhouette().bounds;
    let bg = props.bg().unwrap_or(Rgb565::new(2, 4, 6));
    canvas.fill(bounds, bg)?;
    let fill_w = (u32::from(bounds.w) * (props.value.clamp(0, 100) as u32)) / 100;
    if fill_w > 0 {
        let color = if props.checked() {
            props.accent
        } else {
            props.fg
        };
        canvas.fill(Rect::new(bounds.x, bounds.y, fill_w, bounds.h), color)?;
    }
    Ok(PaintOverride::Handled)
}

static CUSTOM_BEHAVIOR: WidgetBehavior = WidgetBehavior {
    measure: None,
    layout: None,
    paint: Some(paint_custom_bar),
    on_pointer: None,
};

static CUSTOM_GEOMETRY: WidgetGeometry = WidgetGeometry::SURFACE.with_behavior(&CUSTOM_BEHAVIOR);

const CUSTOM_VALUE_OUT: Output = output!(
    value(NodeKind::Custom),
    [level = Inputs::Level.source()],
    level
);

const CUSTOM_WIDGET_OUT: Output = output!(
    widget(NodeKind::Custom),
    [
        level = Inputs::Level.source(),
        active = Inputs::Active.source()
    ],
    LeafUpdate::new().value(level).checked(active)
);

struct CustomBehaviorApp;
impl App for CustomBehaviorApp {
    type Model = Model;
    type ViewState = ();
    type Msg = Model;

    const OUTPUT_VIEW: Option<OutputView<Model, ()>> = Some(OutputView::tracked(
        layout_inputs!([], ()),
        Inputs::read,
        |_, values, out| {
            BUILDS.set(BUILDS.get() + 1);
            out.root(
                KEY_ROOT,
                Props::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .bg(Rgb565::new(0, 0, 0)),
                |ui| {
                    ui.column(
                        Key(2),
                        Props::new()
                            .size(Length::Fill(1), Length::Fill(1))
                            .padding(EdgeInsets::all(4))
                            .gap(4),
                        |col| {
                            #[cfg(feature = "interactive-overlays")]
                            {
                                const BADGE: Key = Key(12);
                                static BADGE_PAINT: PartPainter =
                                    PartPainter(|part, props, canvas| {
                                        if part.role == WidgetPart::Main {
                                            canvas.fill(part.bounds, props.fg)?;
                                            return Ok(PaintOverride::Handled);
                                        }
                                        Ok(PaintOverride::Default)
                                    });
                                col.button(
                                    BADGE,
                                    Props::new().size(Length::Px(16), Length::Px(8)),
                                )?;
                                col.style_parts(BADGE, Button::parts().paint_with(&BADGE_PAINT))?;
                            }
                            col.output(
                                KEY_CUSTOM_VALUE,
                                NodeProps::new()
                                    .size(Length::Px(100), Length::Px(20))
                                    .bg(Rgb565::new(4, 8, 12))
                                    .fg(Rgb565::new(0, 63, 0))
                                    .accent(Rgb565::new(31, 63, 0))
                                    .range(0, 100, 1)
                                    .geometry(&CUSTOM_GEOMETRY),
                                values,
                                &CUSTOM_VALUE_OUT,
                            )?;
                            col.output(
                                KEY_CUSTOM_WIDGET,
                                NodeProps::new()
                                    .size(Length::Px(100), Length::Px(20))
                                    .bg(Rgb565::new(4, 8, 12))
                                    .fg(Rgb565::new(0, 32, 31))
                                    .accent(Rgb565::new(31, 0, 31))
                                    .range(0, 100, 1)
                                    .geometry(&CUSTOM_GEOMETRY),
                                values,
                                &CUSTOM_WIDGET_OUT,
                            )
                        },
                    )
                },
            )
        },
    ));

    fn custom_view_sources(_: &Model, key: Key) -> u32 {
        // Only the two custom nodes are known to the app. Adding a themed
        // sibling must not make an unrelated value output rebuild this scene.
        match key {
            KEY_CUSTOM_VALUE | KEY_CUSTOM_WIDGET => 0,
            _ => u32::MAX,
        }
    }

    fn on_action(_: &Model, _: UiAction) -> Option<Model> {
        None
    }

    fn update(m: &mut Model, next: Model, _: InstantMs) -> Change {
        let mut mask = 0;
        if m.level != next.level {
            mask |= Inputs::Level.source().mask();
        }
        if m.active != next.active {
            mask |= Inputs::Active.source().mask();
        }
        *m = next;
        if mask == 0 {
            Change::Unchanged
        } else {
            Change::Sources(mask)
        }
    }
}

struct Framebuffer {
    w: usize,
    pixels: Vec<u16>,
}

impl Framebuffer {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            pixels: vec![0; w * h],
        }
    }
}

impl DisplaySink for Framebuffer {
    type Error = Infallible;

    fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), Self::Error> {
        let rw = rect.w as usize;
        let rh = rect.h as usize;
        for row in 0..rh {
            let dst_y = rect.y as usize + row;
            let dst_start = dst_y * self.w + rect.x as usize;
            let src_start = row * rw;
            self.pixels[dst_start..dst_start + rw]
                .copy_from_slice(&pixels[src_start..src_start + rw]);
        }
        Ok(())
    }
}

#[test]
fn output_routed_custom_widget_with_behavior_paint_updates_incrementally_without_rebuild() {
    let initial = Model {
        level: 25,
        active: false,
    };
    let updated = Model {
        level: 80,
        active: true,
    };
    let fonts = liuli::text::misc_fixed::MEDIUM_6X10;
    let viewport = Rect::new(0, 0, 128, 96);
    let mut scratch = [0u16; 128 * 32];

    let mut inc_storage = Box::new(Storage::new());
    let mut inc = Engine::<CustomBehaviorApp>::new_in_place(
        &mut inc_storage,
        initial,
        fonts,
        viewport,
        InstantMs(0),
    )
    .unwrap();
    let mut inc_fb = Framebuffer::new(128, 96);
    inc.present(&mut inc_fb, &mut scratch).unwrap();

    let builds_before = BUILDS.get();
    inc.try_message(updated, InstantMs(10), false).unwrap();
    assert_eq!(
        BUILDS.get(),
        builds_before,
        "output-routed NodeKind::Custom with WidgetBehavior::paint must patch incrementally without tree rebuild"
    );
    assert_eq!(
        inc.active_tree()
            .node_by_key(KEY_CUSTOM_VALUE)
            .unwrap()
            .props
            .value,
        80
    );
    let widget_node = inc.active_tree().node_by_key(KEY_CUSTOM_WIDGET).unwrap();
    assert_eq!(widget_node.props.value, 80);
    assert!(widget_node.props.checked());

    inc.present(&mut inc_fb, &mut scratch).unwrap();

    let mut full_storage = Box::new(Storage::new());
    let mut full = Engine::<CustomBehaviorApp>::new_in_place(
        &mut full_storage,
        updated,
        fonts,
        viewport,
        InstantMs(10),
    )
    .unwrap();
    let mut full_fb = Framebuffer::new(128, 96);
    full.present(&mut full_fb, &mut scratch).unwrap();

    assert_eq!(
        inc_fb.pixels, full_fb.pixels,
        "incremental custom behavior paint must match full rebuild pixels"
    );
}

#[derive(Default)]
struct MinimalProps {
    last_value: Option<(Key, NodeKind, i16)>,
    last_checked: Option<(Key, NodeKind, bool)>,
    last_text: Option<(Key, String)>,
}

impl Properties for MinimalProps {
    fn text(&mut self, key: Key, value: Arguments<'_>) -> Result<(), BuildError> {
        self.last_text = Some((key, format!("{value}")));
        Ok(())
    }

    fn value(&mut self, key: Key, kind: NodeKind, value: i16) -> Result<(), BuildError> {
        self.last_value = Some((key, kind, value));
        Ok(())
    }

    fn checked(&mut self, key: Key, kind: NodeKind, value: bool) -> Result<(), BuildError> {
        self.last_checked = Some((key, kind, value));
        Ok(())
    }
}

#[test]
fn properties_defaults_and_text_for_work_across_kinds() {
    let mut props = MinimalProps::default();
    props.slider(Key(1), 42).unwrap();
    assert_eq!(props.last_value, Some((Key(1), NodeKind::Slider, 42)));

    props.progress(Key(2), 77).unwrap();
    assert_eq!(props.last_value, Some((Key(2), NodeKind::ProgressBar, 77)));

    props.toggle(Key(3), true).unwrap();
    assert_eq!(props.last_checked, Some((Key(3), NodeKind::Toggle, true)));

    props
        .text_for(Key(4), NodeKind::Label, format_args!("ok"))
        .unwrap();
    assert_eq!(props.last_text, Some((Key(4), String::from("ok"))));

    let mut draft = DraftTree::new();
    let mut pools = ScenePools::new();
    let mut builder = ViewBuilder::new(&mut draft, &mut pools);
    builder
        .root(Key(1), Props::new(), |ui| {
            ui.label(Key(10), Props::new())?;
            ui.button(Key(11), Props::new())?;
            ui.tab_bar(
                Key(12),
                liuli::core::view::TabLayout::Scroll,
                NodeProps::new(),
                |bar| bar.leaf(Key(13), NodeKind::Tab, NodeProps::new()),
            )?;
            ui.slider(Key(14), Props::new().range(0, 10, 1))
        })
        .unwrap();

    builder
        .text_for(Key(10), NodeKind::Label, format_args!("lbl"))
        .unwrap();
    builder
        .text_for(Key(11), NodeKind::Button, format_args!("btn"))
        .unwrap();
    builder
        .text_for(Key(13), NodeKind::Tab, format_args!("tab"))
        .unwrap();
    assert!(matches!(
        builder.text_for(Key(14), NodeKind::Slider, format_args!("bad")),
        Err(BuildError::InvalidKind)
    ));
    assert!(matches!(
        builder.text_for(Key(11), NodeKind::Label, format_args!("mismatch")),
        Err(BuildError::InvalidKind)
    ));

    for leaf in [
        NodeKind::Label,
        NodeKind::Button,
        NodeKind::Toggle,
        NodeKind::Slider,
        NodeKind::ProgressBar,
        NodeKind::Custom,
    ] {
        assert!(leaf.supports_incremental_paint());
    }
    for non_leaf in [
        NodeKind::Root,
        NodeKind::Row,
        NodeKind::Column,
        NodeKind::Stack,
        NodeKind::ScrollY,
        NodeKind::ScrollX,
        NodeKind::Modal,
        NodeKind::Wrap,
        NodeKind::CustomContainer,
        NodeKind::Grid,
        NodeKind::TabBar,
        NodeKind::Tab,
        NodeKind::TabPanel,
        NodeKind::Sparkline,
    ] {
        assert!(!non_leaf.supports_incremental_paint());
    }
}

#[test]
fn custom_widget_receives_incremental_samples_without_rebuilding_tree() {
    use core::sync::atomic::{AtomicUsize, Ordering};
    use liuli::prelude::*;

    struct SampleModel {
        ring: SampleRing<8>,
    }

    output_sources! {
        struct SampleInputs for SampleModel {
            Ring: [SampleRing<8>] => ring,
        }
    }

    fn paint_custom_scope(
        props: &StoredProps,
        _state: PaintState,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<PaintOverride, BuildError> {
        let bounds = canvas.body_silhouette().bounds;
        canvas.fill(bounds, props.bg().unwrap_or(Rgb565::new(0, 0, 0)))?;
        let samples = canvas.sparkline_samples(props.series);
        canvas.polyline(bounds, samples, 0, 100, props.accent)?;
        Ok(PaintOverride::Handled)
    }

    static SCOPE_BEHAVIOR: WidgetBehavior = WidgetBehavior::EMPTY.with_paint(paint_custom_scope);
    static SCOPE_GEOMETRY: WidgetGeometry = WidgetGeometry::SURFACE.with_behavior(&SCOPE_BEHAVIOR);
    static SAMPLE_BUILDS: AtomicUsize = AtomicUsize::new(0);

    const CUSTOM_SAMPLES_MACRO: Output = output!(
        samples(NodeKind::Custom),
        [ref ring = SampleInputs::Ring.source()],
        |dst: &mut [i16]| ring.copy_ordered(dst)
    );
    const CUSTOM_SAMPLES_FN: Output =
        Output::samples_for(NodeKind::Custom, SampleInputs::Ring.source());
    const _: () = assert!(matches!(CUSTOM_SAMPLES_FN.kind(), NodeKind::Custom));

    struct SampleApp;
    impl App for SampleApp {
        type Model = SampleModel;
        type ViewState = ();
        type Msg = &'static [i16];

        const OUTPUT_VIEW: Option<OutputView<SampleModel, ()>> = Some(OutputView::tracked(
            layout_inputs!([], ()),
            SampleInputs::read,
            |_, values, out| {
                SAMPLE_BUILDS.fetch_add(1, Ordering::Relaxed);
                out.root(
                    Key(1),
                    Props::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .bg(Rgb565::new(0, 0, 0)),
                    |ui| {
                        ui.output(
                            Key(2),
                            NodeProps::new()
                                .size(Length::Px(40), Length::Px(20))
                                .bg(Rgb565::new(0, 0, 0))
                                .accent(Rgb565::new(0, 63, 0))
                                .geometry(&SCOPE_GEOMETRY),
                            values,
                            &CUSTOM_SAMPLES_MACRO,
                        )
                    },
                )
            },
        ));

        fn custom_view_sources(_: &SampleModel, _: Key) -> u32 {
            0
        }

        fn on_action(_: &SampleModel, _: UiAction) -> Option<Self::Msg> {
            None
        }

        fn update(m: &mut SampleModel, samples: &'static [i16], _: InstantMs) -> Change {
            for &s in samples {
                m.ring.push(s);
            }
            Change::Sources(SampleInputs::Ring.source().mask())
        }
    }

    let mut initial = SampleRing::<8>::new();
    for s in [0i16, 0, 0, 0] {
        initial.push(s);
    }
    let fonts = liuli::text::misc_fixed::MEDIUM_6X10;
    let mut storage = Box::new(Storage::new());
    let mut engine = Engine::<SampleApp>::new_in_place(
        &mut storage,
        SampleModel { ring: initial },
        fonts,
        Rect::new(0, 0, 40, 20),
        InstantMs(0),
    )
    .unwrap();
    assert_eq!(SAMPLE_BUILDS.load(Ordering::Relaxed), 1);
    let series = engine
        .active_tree()
        .node_by_key(Key(2))
        .unwrap()
        .props
        .series;
    assert_eq!(
        engine.active_tree().sparkline_samples(series),
        &[0, 0, 0, 0]
    );

    let mut fb = Framebuffer::new(40, 20);
    let mut scratch = vec![0u16; 40 * 8];
    engine.present(&mut fb, &mut scratch).unwrap();
    let green = liuli::core::geometry::rgb565_to_u16(Rgb565::new(0, 63, 0));
    assert_eq!(fb.pixels[0], 0);
    assert_eq!(fb.pixels[19 * 40], green);

    // Incremental Change::Sources update must NOT rebuild the tree and must repaint the waveform.
    engine
        .try_message(&[100i16; 8] as &[i16], InstantMs(16), false)
        .unwrap();
    assert_eq!(SAMPLE_BUILDS.load(Ordering::Relaxed), 1);
    assert_eq!(engine.active_tree().sparkline_samples(series), &[100; 8]);
    engine.present(&mut fb, &mut scratch).unwrap();
    assert_eq!(fb.pixels[0], green);
    assert_eq!(fb.pixels[19 * 40], 0);
}
