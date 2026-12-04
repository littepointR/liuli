//! Independent third-party consumer regression test exercising ONLY documented
//! public APIs from `liuli` (no `liuli-widgets` dependency or `#[doc(hidden)]` items).
use core::convert::Infallible;
use core::marker::PhantomData;
use liuli::core::output::{LabelFormatter, OutputInputs};
use liuli::core::props::{
    Button, Control, ForegroundPrograms, Input, Label, LeafProps, PropertyInput, Slider,
};
use liuli::prelude::*;
use liuli::render::DisplaySink;
use std::cell::Cell;

thread_local! {
    static FIXED_MOUNTS: Cell<usize> = const { Cell::new(0) };
    static DYNAMIC_BUILDS: Cell<usize> = const { Cell::new(0) };
}

struct ThirdPartyBinding<'a, P> {
    values: OutputValues<'a>,
    _program: PhantomData<fn() -> P>,
}

impl<P> Copy for ThirdPartyBinding<'_, P> {}
impl<P> Clone for ThirdPartyBinding<'_, P> {
    fn clone(&self) -> Self {
        *self
    }
}

trait ThirdPartyProgram<T> {
    const OUTPUT: Output;
}

impl<'a, T, P: ThirdPartyProgram<T>> PropertyInput<'a, T> for ThirdPartyBinding<'a, P> {
    fn input(self) -> Input<'a, T> {
        Input::Bound((self.values, &P::OUTPUT))
    }
}

struct ScalarValue<const ADDR: u16, T>(PhantomData<fn() -> T>);
impl<const ADDR: u16> ThirdPartyProgram<i16> for ScalarValue<ADDR, i16> {
    const OUTPUT: Output = Output::slider(Source::from_address(ADDR));
}

struct FormattedValue<const ADDR: u16, F>(PhantomData<fn() -> F>);
impl<const ADDR: u16, F: LabelFormatter> ThirdPartyProgram<TextRef> for FormattedValue<ADDR, F> {
    const OUTPUT: Output = Output::formatted_binding::<F, ADDR>();
}

fn scalar_binding<const ADDR: u16>(
    values: OutputValues<'_>,
    _: Source<i16>,
) -> ThirdPartyBinding<'_, ScalarValue<ADDR, i16>> {
    ThirdPartyBinding {
        values,
        _program: PhantomData,
    }
}

fn formatted_binding<const ADDR: u16, F: LabelFormatter>(
    values: OutputValues<'_>,
) -> ThirdPartyBinding<'_, FormattedValue<ADDR, F>> {
    ThirdPartyBinding {
        values,
        _program: PhantomData,
    }
}

const fn foreground_programs<const ADDR: u16>(_: Source<Rgb565>) -> ForegroundPrograms {
    ForegroundPrograms {
        label: &const { Output::foreground::<Label>(Source::from_address(ADDR)) },
        button: &const { Output::foreground::<Button>(Source::from_address(ADDR)) },
        slider: &const { Output::foreground::<Slider>(Source::from_address(ADDR)) },
    }
}

/// Third-party binding macro built exclusively from public `liuli` APIs.
macro_rules! third_party_bind {
    ($values:expr, $field:expr, $fmt:literal) => {{
        struct Fmt;
        impl LabelFormatter for Fmt {
            fn format(
                inputs: OutputInputs<'_>,
                write: &mut dyn FnMut(::core::fmt::Arguments<'_>) -> Result<(), BuildError>,
            ) -> Result<(), BuildError> {
                let val = inputs.get(($field).source())?;
                write(::core::format_args!($fmt, val))
            }
        }
        formatted_binding::<{ ($field).source().address() }, Fmt>($values)
    }};
    (@fixed $field:expr, $fmt:literal) => {{
        struct Fmt;
        impl LabelFormatter for Fmt {
            fn format(
                inputs: OutputInputs<'_>,
                write: &mut dyn FnMut(::core::fmt::Arguments<'_>) -> Result<(), BuildError>,
            ) -> Result<(), BuildError> {
                let val = inputs.get(($field).source())?;
                write(::core::format_args!($fmt, val))
            }
        }
        &const { Output::formatted_binding::<Fmt, { ($field).source().address() }>() }
    }};
    (@fg $field:expr) => {{ foreground_programs::<{ ($field).source().address() }>(($field).source()) }};
    ($values:expr, $field:expr) => {{ scalar_binding::<{ ($field).source().address() }>($values, ($field).source()) }};
}

/// Third-party control helper delegating to `LeafProps<W>` and `Control`.
fn third_party_control<W: Control>(
    ui: &mut Children<'_, '_>,
    key: Key,
    props: impl LeafProps<W>,
) -> Result<(), BuildError> {
    props.mount(ui, key)
}

#[derive(Clone, Copy, Debug)]
struct Model {
    level: i16,
    active: bool,
    accent: Rgb565,
}

output_sources! {
    struct Inputs for Model {
        Level: i16 => level,
        Active: bool => active,
        Accent: Rgb565 => accent,
    }
}

const KEY_ROOT: Key = Key(1);
const KEY_COL: Key = Key(2);
const KEY_LABEL: Key = Key(10);
const KEY_BUTTON: Key = Key(11);
const KEY_SLIDER: Key = Key(12);
const KEY_CUSTOM_BADGE: Key = Key(13);

const CUSTOM_BADGE_OUT: Output = Output::new(
    NodeKind::Label,
    Inputs::Active.source().mask() | Inputs::Level.source().mask(),
    |_, inputs, key, out| {
        let on = inputs.get(Inputs::Active.source())?;
        let level = inputs.get(Inputs::Level.source())?;
        out.widget(
            key,
            NodeKind::Label,
            LeafUpdate::new()
                .checked(on)
                .text(format_args!("L{:02}", level)),
        )
    },
)
.as_widget();

const FIXED_BUTTON_TEXT: &Output = third_party_bind!(@fixed Inputs::Level, "Go {:02}");
const FIXED_LABEL_TEXT: &Output = third_party_bind!(@fixed Inputs::Level, "Val {:02}");
const FIXED_SLIDER_VAL: Output = Output::slider(Inputs::Level.source());

const BUTTON_PRESET: NodeProps = NodeProps::new()
    .size(Length::Px(90), Length::Px(24))
    .bg(Rgb565::new(4, 8, 16))
    .fg(Rgb565::new(31, 63, 31))
    .accent(Rgb565::new(0, 48, 31))
    .border(Rgb565::new(16, 32, 31), 1)
    .radius(4);

const LABEL_PRESET: NodeProps = NodeProps::new()
    .size(Length::Px(90), Length::Px(18))
    .bg(Rgb565::new(2, 4, 8))
    .fg(Rgb565::new(31, 63, 31));

const SLIDER_PRESET: NodeProps = NodeProps::new()
    .size(Length::Px(90), Length::Px(16))
    .bg(Rgb565::new(3, 6, 10))
    .accent(Rgb565::new(0, 63, 15));

fixed_page! {
    static FIXED_PAGE = [
        PageNode::root(KEY_ROOT, Props::new().size(Length::Fill(1), Length::Fill(1))),
        PageNode::child(
            KEY_COL,
            KEY_ROOT,
            NodeKind::Column,
            NodeProps::new().size(Length::Fill(1), Length::Fill(1)).padding(EdgeInsets::all(4)).gap(4),
        ),
        PageNode::leaf(
            KEY_BUTTON,
            KEY_COL,
            Props::<Button>::new()
                .text(FIXED_BUTTON_TEXT.for_control(NodeKind::Button))
                .fg(third_party_bind!(@fg Inputs::Accent))
                .fixed(),
        ),
        PageNode::leaf(
            KEY_LABEL,
            KEY_COL,
            Props::<Label>::new()
                .text(FIXED_LABEL_TEXT)
                .fixed(),
        ),
        PageNode::leaf(
            KEY_SLIDER,
            KEY_COL,
            Props::<Slider>::new()
                .range(0, 99, 1)
                .value(&FIXED_SLIDER_VAL)
                .fixed(),
        ),
    ];
}

struct FixedConsumerApp;
impl App for FixedConsumerApp {
    type Model = Model;
    type ViewState = ();
    type Msg = Model;

    const OUTPUT_VIEW: Option<OutputView<Model, ()>> = Some(OutputView::fixed(
        layout_inputs!([], ()),
        Inputs::read,
        &FIXED_PAGE,
        |_, key, target| {
            FIXED_MOUNTS.set(FIXED_MOUNTS.get() + 1);
            match (key, target) {
                (KEY_BUTTON, PageStyle::Button(mut style)) => {
                    BUTTON_PRESET.apply_appearance(&mut style);
                }
                (KEY_LABEL, PageStyle::Label(mut style)) => {
                    style.apply_appearance(&LABEL_PRESET);
                }
                (KEY_SLIDER, PageStyle::Slider(mut style)) => {
                    SLIDER_PRESET.apply_appearance(&mut style);
                }
                _ => {}
            }
        },
    ));

    fn on_action(_: &Model, _: UiAction) -> Option<Model> {
        None
    }

    fn update(model: &mut Model, next: Model, _: InstantMs) -> Change {
        let mut changed = 0;
        if model.level != next.level {
            changed |= Inputs::Level.source().mask();
        }
        if model.active != next.active {
            changed |= Inputs::Active.source().mask();
        }
        if model.accent != next.accent {
            changed |= Inputs::Accent.source().mask();
        }
        *model = next;
        if changed == 0 {
            Change::Unchanged
        } else {
            Change::Sources(changed)
        }
    }
}

struct DynamicConsumerApp;
impl App for DynamicConsumerApp {
    type Model = Model;
    type ViewState = ();
    type Msg = Model;

    const OUTPUT_VIEW: Option<OutputView<Model, ()>> = Some(OutputView::tracked(
        layout_inputs!([], ()),
        Inputs::read,
        |_, values, out| {
            DYNAMIC_BUILDS.set(DYNAMIC_BUILDS.get() + 1);
            out.root(
                KEY_ROOT,
                Props::new().size(Length::Fill(1), Length::Fill(1)),
                |ui| {
                    ui.column(
                        KEY_COL,
                        Props::new()
                            .size(Length::Fill(1), Length::Fill(1))
                            .padding(EdgeInsets::all(4))
                            .gap(4),
                        |col| {
                            let mut preset = Props::<Button>::new();
                            BUTTON_PRESET.apply_appearance(&mut preset.style());
                            let base: NodeProps = preset.into();
                            third_party_control(
                                col,
                                KEY_BUTTON,
                                Props::<Button>::new()
                                    .size(base.width, base.height)
                                    .bg(base.bg.unwrap())
                                    .fg(base.fg)
                                    .accent(base.accent)
                                    .border(base.border_color.unwrap(), base.border_width)
                                    .radius(base.radius)
                                    .text(third_party_bind!(values, Inputs::Level, "Go {:02}")),
                            )?;
                            third_party_control(
                                col,
                                KEY_LABEL,
                                Props::<Label>::new()
                                    .size(Length::Px(90), Length::Px(18))
                                    .bg(Rgb565::new(2, 4, 8))
                                    .fg(Rgb565::new(31, 63, 31))
                                    .text(third_party_bind!(values, Inputs::Level, "Val {:02}")),
                            )?;
                            third_party_control(
                                col,
                                KEY_SLIDER,
                                Props::<Slider>::new()
                                    .size(Length::Px(90), Length::Px(16))
                                    .bg(Rgb565::new(3, 6, 10))
                                    .accent(Rgb565::new(0, 63, 15))
                                    .range(0, 99, 1)
                                    .value(third_party_bind!(values, Inputs::Level)),
                            )?;
                            col.output(
                                KEY_CUSTOM_BADGE,
                                NodeProps::new()
                                    .size(Length::Px(90), Length::Px(18))
                                    .bg(Rgb565::new(1, 2, 4))
                                    .fg(Rgb565::new(31, 63, 0)),
                                values,
                                &CUSTOM_BADGE_OUT,
                            )
                        },
                    )
                },
            )
        },
    ));

    fn on_action(_: &Model, _: UiAction) -> Option<Model> {
        None
    }

    fn update(model: &mut Model, next: Model, _: InstantMs) -> Change {
        FixedConsumerApp::update(model, next, InstantMs(0))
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

fn assert_incremental_matches_full_rebuild<A>(
    initial: Model,
    updated: Model,
    counter: &'static std::thread::LocalKey<Cell<usize>>,
) where
    A: App<Model = Model, Msg = Model>,
{
    let fonts = liuli::text::misc_fixed::MEDIUM_6X10;
    let viewport = Rect::new(0, 0, 128, 128);
    let mut scratch = [0u16; 128 * 32];

    let mut inc_storage = Box::new(Storage::new());
    let mut inc =
        Engine::<A>::new_in_place(&mut inc_storage, initial, fonts, viewport, InstantMs(0))
            .unwrap();
    let mut inc_fb = Framebuffer::new(128, 128);
    inc.present(&mut inc_fb, &mut scratch).unwrap();
    let builds_before = counter.get();
    inc.try_message(updated, InstantMs(10), false).unwrap();
    assert_eq!(
        counter.get(),
        builds_before,
        "expected incremental update without full rebuild"
    );
    inc.present(&mut inc_fb, &mut scratch).unwrap();

    let mut full_storage = Box::new(Storage::new());
    let mut full =
        Engine::<A>::new_in_place(&mut full_storage, updated, fonts, viewport, InstantMs(10))
            .unwrap();
    let mut full_fb = Framebuffer::new(128, 128);
    full.present(&mut full_fb, &mut scratch).unwrap();

    assert_eq!(
        inc_fb.pixels, full_fb.pixels,
        "incremental pixels must match full rebuild"
    );
}

#[test]
fn third_party_bindings_and_themed_appearance_match_full_rebuild() {
    let initial = Model {
        level: 12,
        active: false,
        accent: Rgb565::new(0, 63, 31),
    };
    let updated = Model {
        level: 47,
        active: true,
        accent: Rgb565::new(31, 0, 0),
    };
    assert_incremental_matches_full_rebuild::<FixedConsumerApp>(initial, updated, &FIXED_MOUNTS);
    assert_incremental_matches_full_rebuild::<DynamicConsumerApp>(
        initial,
        updated,
        &DYNAMIC_BUILDS,
    );
}
