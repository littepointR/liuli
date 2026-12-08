//! Typed construction inputs for native containers and controls.
//!
//! ```
//! use liuli_core::{
//!     capacity::BuildError,
//!     node::ScenePools,
//!     props::Props,
//!     view::{Children, DraftTree, Key, ViewBuilder},
//! };
//! fn controls(ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
//!     ui.label(Key(2), Props::new().text("Gain"))?;
//!     ui.slider(Key(3), Props::new().range(5, 10, 1))?;
//!     ui.slider(Key(4), Props::new().range(-10, -5, 1))?;
//!     ui.slider(Key(5), Props::new().value(50).range(0, 100, 1))
//! }
//! # let mut draft = DraftTree::new();
//! # let mut pools = ScenePools::new();
//! # let mut view = ViewBuilder::new(&mut draft, &mut pools);
//! # view.root(Key(1), Props::new(), controls).unwrap();
//! # view.finish().unwrap();
//! # assert_eq!(draft.nodes[2].props.value, 5);
//! # assert_eq!(draft.nodes[3].props.value, -5);
//! # assert_eq!(draft.nodes[4].props.value, 50);
//! ```
//!
//! ```compile_fail,E0308
//! use liuli_core::view::{Children, Key, NodeProps};
//! fn bad(ui: &mut Children<'_, '_>) {
//!     let _ = ui.label(Key(1), NodeProps::new().range(0, 100, 1));
//! }
//! ```
//!
//! ```compile_fail
//! use liuli_core::props::{Label, Props};
//! let _ = Props::<Label>::new().range(0, 100, 1);
//! ```
//!
//! ```compile_fail
//! use liuli_core::props::{Button, Props};
//! let _ = Props::<Button>::new().range(0, 100, 1);
//! ```
//!
//! ```compile_fail
//! use liuli_core::props::{Column, Props};
//! let _ = Props::<Column>::new().text("Run");
//! ```
//!
//! ```compile_fail
//! use liuli_core::props::{Props, Root};
//! let _ = Props::<Root>::new().value(5);
//! ```
//!
//! ```compile_fail
//! use liuli_core::{fixed_page, view::{Justify, Key}};
//! fixed_page! { page BAD { justify: Justify::Center; } }
//! ```
mod appearance;
#[doc(hidden)]
pub use appearance::Appearance;
pub use appearance::{ButtonVariant, LabelVariant, PageControl, PageTheme};

use core::marker::PhantomData;

#[cfg(feature = "output-routing")]
use crate::output::{Output, OutputValues, Palette};
use crate::{
    capacity::BuildError,
    geometry::Rgb565,
    view::{
        Align, Children, EdgeInsets, FontId, Justify, Key, Length, NodeKind, NodeProps, TextAlign,
        TextRef,
    },
};

#[derive(Copy, Clone)]
pub struct Root;
#[derive(Copy, Clone)]
pub struct Column;
#[derive(Copy, Clone)]
pub struct Button;
#[derive(Copy, Clone)]
pub struct Label;
#[derive(Copy, Clone)]
pub struct Slider;

/// Typed native leaf control descriptor used by [`Props`].
pub trait Control {
    const KIND: NodeKind;
    type Value: Copy;
    fn set(props: &mut NodeProps, value: Self::Value);
}
impl Control for Label {
    const KIND: NodeKind = NodeKind::Label;
    type Value = TextRef;
    fn set(props: &mut NodeProps, text: TextRef) {
        props.text = text;
    }
}
impl Control for Button {
    const KIND: NodeKind = NodeKind::Button;
    type Value = TextRef;
    fn set(props: &mut NodeProps, text: TextRef) {
        props.text = text;
    }
}
/// Marker trait for native controls whose primary value is [`TextRef`].
pub trait TextControl: Control<Value = TextRef> {}
impl TextControl for Label {}
impl TextControl for Button {}

/// Marker trait for native controls that participate in focus and input routing.
pub trait FocusControl: Control {}
impl FocusControl for Button {}
impl FocusControl for Slider {}

/// Marker trait for native container nodes ([`Root`], [`Column`]).
pub trait Container: Widget {}
impl Container for Root {}
impl Container for Column {}

impl Control for Slider {
    const KIND: NodeKind = NodeKind::Slider;
    type Value = i16;
    fn set(props: &mut NodeProps, value: i16) {
        // Range validation belongs to the builder, where errors retain the node key.
        props.value = ranged_value(value, props.min, props.max);
    }
}

/// Node kind used to select native construction defaults.
pub trait Widget {
    const NODE_KIND: NodeKind;
}
impl<W: Control> Widget for W {
    const NODE_KIND: NodeKind = W::KIND;
}
impl Widget for Root {
    const NODE_KIND: NodeKind = NodeKind::Root;
}
impl Widget for Column {
    const NODE_KIND: NodeKind = NodeKind::Column;
}

const fn ranged_value(value: i16, min: i16, max: i16) -> i16 {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

/// Construction properties of a native container or control. The value
/// and palette arguments live only for construction. A retained node never
/// stores this builder or a borrowed model reader.
#[derive(Clone, Copy)]
pub struct Props<W, V = (), C = ()> {
    base: NodeProps,
    pub(crate) appearance: Appearance,
    body: V,
    colors: C,
    marker: PhantomData<fn() -> W>,
}
impl<W: Widget> Default for Props<W> {
    fn default() -> Self {
        Self::new()
    }
}
impl<W: Widget> Props<W> {
    #[cfg_attr(feature = "inspector", track_caller)]
    pub const fn new() -> Self {
        Self {
            appearance: Appearance::EMPTY,
            base: if matches!(W::NODE_KIND, NodeKind::Button) {
                NodeProps::new().input(crate::input::InputSpec::TRIGGER)
            } else {
                NodeProps::new()
            },
            body: (),
            colors: (),
            marker: PhantomData,
        }
    }
}

/// Hand an unbound construction preset to engine-level widget code.
impl<W: Widget> From<Props<W>> for NodeProps {
    fn from(props: Props<W>) -> Self {
        props.base
    }
}

impl<W: Widget, V, C> Props<W, V, C> {
    /// Supply theme defaults for an unstyled control. Explicit properties,
    /// bindings and a preset already selected by the caller take precedence.
    #[inline]
    pub fn with_theme(mut self, theme: &(impl PageTheme + ?Sized)) -> Self {
        self.appearance.apply(W::NODE_KIND, &mut self.base, theme);
        self
    }
}

impl<W, V: Copy, C: Copy> Props<W, V, C> {
    pub const fn with_parts(mut self, style: crate::part_style::Parts<W>) -> Self {
        self.base = self.base.with_parts(style.resolved());
        self
    }
    pub const fn visible(mut self, visible: bool) -> Self {
        self.base = self.base.visible(visible);
        self
    }
    pub const fn smooth_corners(mut self, smooth: bool) -> Self {
        self.appearance.fields |= Appearance::SMOOTH;
        self.base = self.base.smooth_corners(smooth);
        self
    }
    pub const fn padding(mut self, value: EdgeInsets) -> Self {
        self.appearance.fields |= Appearance::PADDING;
        self.base = self.base.padding(value);
        self
    }
    pub const fn width(mut self, width: Length) -> Self {
        self.appearance.fields |= Appearance::WIDTH;
        self.base = self.base.width(width);
        self
    }
    pub const fn height(mut self, height: Length) -> Self {
        self.appearance.fields |= Appearance::HEIGHT;
        self.base = self.base.height(height);
        self
    }
    pub const fn border(mut self, color: Rgb565, width: u8) -> Self {
        self.appearance.fields |= Appearance::BORDER;
        self.base = self.base.border(color, width);
        self
    }
    pub const fn radius(mut self, radius: u8) -> Self {
        self.appearance.fields |= Appearance::RADIUS;
        self.base = self.base.radius(radius);
        self
    }
    pub const fn size(mut self, width: Length, height: Length) -> Self {
        self.appearance.fields |= Appearance::WIDTH | Appearance::HEIGHT;
        self.base = self.base.size(width, height);
        self
    }
    pub const fn bg(mut self, color: Rgb565) -> Self {
        self.appearance.fields |= Appearance::BG;
        self.base = self.base.bg(color);
        self
    }
}

impl<W: Control, V: Copy, C: Copy> Props<W, V, C> {
    pub const fn stack_align(mut self, align: crate::view::StackAlign) -> Self {
        self.base = self.base.stack_align(align);
        self
    }

    #[cfg(not(feature = "output-routing"))]
    pub const fn fg(mut self, color: Rgb565) -> Self {
        self.appearance.fields |= Appearance::FG;
        self.base = self.base.fg(color);
        self
    }
    pub const fn accent(mut self, color: Rgb565) -> Self {
        self.appearance.fields |= Appearance::ACCENT;
        self.base = self.base.accent(color);
        self
    }
}

#[doc(hidden)]
#[cfg(feature = "output-routing")]
#[derive(Clone, Copy)]
pub struct Foreground<F>(F);
#[doc(hidden)]
#[cfg(feature = "output-routing")]
#[derive(Clone, Copy)]
pub struct Colors<C>(C);

#[cfg(feature = "output-routing")]
impl<W: Control, V: Copy> Props<W, V> {
    pub const fn fg<F: Copy>(self, color: F) -> Props<W, V, Foreground<F>> {
        Props {
            base: self.base,
            body: self.body,
            colors: Foreground(color),
            appearance: self.appearance,
            marker: PhantomData,
        }
    }
    /// Own foreground, background and accent together.
    pub const fn palette<P: Copy>(self, palette: P) -> Props<W, V, Colors<P>> {
        Props {
            base: self.base,
            body: self.body,
            colors: Colors(palette),
            appearance: self.appearance,
            marker: PhantomData,
        }
    }
}

impl Props<Root> {
    pub const fn theme_id(mut self, id: u16) -> Self {
        self.base.theme_id = id;
        self
    }
}
impl<W: Container> Props<W> {
    pub const fn clip_children(mut self, clip: bool) -> Self {
        self.base = self.base.clip_children(clip);
        self
    }
    pub const fn dir(mut self, dir: crate::view::LayoutDir) -> Self {
        self.base = self.base.dir(dir);
        self
    }
    pub const fn monochrome(mut self, monochrome: bool) -> Self {
        self.appearance.fields |= Appearance::MONO;
        self.base = self.base.monochrome(monochrome);
        self
    }
    pub(crate) const fn container_props(self) -> NodeProps {
        self.base
    }
}
impl<W: Widget, V: Copy, C: Copy> Props<W, V, C> {
    pub const fn align_cross(mut self, align: Align) -> Self {
        self.appearance.fields |= Appearance::LABEL_ALIGN;
        self.base = self.base.align_cross(align);
        self
    }
}

impl<V: Copy, C: Copy> Props<Label, V, C> {
    pub const fn variant(mut self, variant: LabelVariant) -> Self {
        if self.appearance.label_variant as u8 != variant as u8 {
            self.appearance.fields &= !Appearance::RESOLVED;
        }
        self.appearance.label_variant = variant;
        self
    }
}
impl<V: Copy, C: Copy> Props<Button, V, C> {
    pub const fn variant(mut self, variant: ButtonVariant) -> Self {
        if self.appearance.variant as u8 != variant as u8 {
            self.appearance.fields &= !Appearance::RESOLVED;
        }
        self.appearance.variant = variant;
        self
    }
    pub const fn checked(mut self, checked: bool) -> Self {
        self.base = self.base.checked(checked);
        self
    }
}
impl Props<Column> {
    pub const fn gap(mut self, value: u16) -> Self {
        self.base = self.base.gap(value);
        self
    }
    pub const fn justify(mut self, justify: Justify) -> Self {
        self.base = self.base.justify(justify);
        self
    }
}

impl<W: TextControl, V: Copy, C: Copy> Props<W, V, C> {
    pub const fn text<T: Copy>(self, text: T) -> Props<W, T, C> {
        Props {
            base: self.base,
            body: text,
            appearance: self.appearance,
            colors: self.colors,
            marker: PhantomData,
        }
    }
    pub const fn ellipsis(mut self, mode: crate::view::EllipsisMode) -> Self {
        self.appearance.fields |= Appearance::ELLIPSIS;
        self.base = self.base.ellipsis(mode);
        self
    }
    pub const fn wrap(mut self, mode: crate::view::WrapMode) -> Self {
        self.appearance.fields |= Appearance::WRAP;
        self.base = self.base.wrap(mode);
        self
    }
    pub const fn icon(mut self, icon: crate::view::IconKind) -> Self {
        self.base = self.base.icon(icon);
        self
    }
    pub const fn fit_font(mut self, enabled: bool) -> Self {
        self.base = self.base.fit_font(enabled);
        self
    }
    pub const fn max_lines(mut self, n: u8) -> Self {
        self.appearance.fields |= Appearance::MAX_LINES;
        self.base = self.base.max_lines(n);
        self
    }
    pub const fn font(mut self, font: FontId) -> Self {
        self.appearance.fields |= Appearance::FONT;
        self.base = self.base.font(font);
        self
    }
    pub const fn text_align(mut self, align: TextAlign) -> Self {
        self.base = self.base.text_align(align);
        self
    }
}
impl<V: Copy, C: Copy> Props<Slider, V, C> {
    #[cfg(feature = "output-routing")]
    #[doc(hidden)]
    pub fn checked_range(self) -> Result<Self, BuildError> {
        if self.base.min > self.base.max || self.base.step <= 0 {
            Err(BuildError::InvalidRange)
        } else {
            Ok(self)
        }
    }
    pub const fn value<T: Copy>(self, value: T) -> Props<Slider, T, C> {
        Props {
            base: self.base,
            body: value,
            appearance: self.appearance,
            colors: self.colors,
            marker: PhantomData,
        }
    }
    /// Without an explicit value, the slider starts at zero clamped to its final range.
    pub const fn range(mut self, min: i16, max: i16, step: i16) -> Self {
        self.base = self.base.range(min, max, step);
        self.base.value = ranged_value(0, min, max);
        self
    }
}
impl<W: FocusControl, V: Copy, C: Copy> Props<W, V, C> {
    pub const fn enabled(mut self, enabled: bool) -> Self {
        if self.base.enabled != enabled {
            self.appearance.fields &= !Appearance::RESOLVED;
        }
        self.base = self.base.enabled(enabled);
        self
    }
    pub const fn input(mut self, spec: crate::input::InputSpec) -> Self {
        self.base = self.base.input(spec);
        self
    }
    pub const fn clickable(mut self, clickable: bool) -> Self {
        self.base = self.base.clickable(clickable);
        self
    }
    pub const fn focusable(mut self, focusable: bool) -> Self {
        self.base = self.base.focusable(focusable);
        self
    }
    pub const fn focus_ring(mut self, color: Rgb565, ring: crate::view::FocusRingStyle) -> Self {
        self.appearance.fields |= Appearance::FOCUS;
        self.base.focus_color = color;
        self.base.focus_ring = ring;
        self
    }
}

/// Mount the typed properties accepted by a native control.
pub trait LeafProps<W> {
    fn mount(self, ui: &mut Children<'_, '_>, key: Key) -> Result<(), BuildError>;
}
#[cfg(feature = "output-routing")]
pub type BindingInput<'a> = (OutputValues<'a>, &'static Output);

/// Bind an existing output descriptor, including a color palette, when mounting a control.
#[cfg(feature = "output-routing")]
#[derive(Copy, Clone)]
pub struct NamedBinding<'a>(BindingInput<'a>);
#[cfg(feature = "output-routing")]
impl<'a> NamedBinding<'a> {
    pub fn new(values: OutputValues<'a>, program: &'static Output) -> Self {
        Self((values, program))
    }
}
#[cfg(feature = "output-routing")]
impl<'a, T> PropertyInput<'a, T> for NamedBinding<'a> {
    fn input(self) -> Input<'a, T> {
        Input::Bound(self.0)
    }
}

/// A constant or borrowed property accepted by a control builder.
#[cfg(feature = "output-routing")]
pub enum Input<'a, T> {
    Default,
    Constant(T),
    Bound(BindingInput<'a>),
}
/// Converts a literal value or bound output into an [`Input`] for a control builder.
#[cfg(feature = "output-routing")]
pub trait PropertyInput<'a, T> {
    fn input(self) -> Input<'a, T>;
}
#[cfg(feature = "output-routing")]
impl<'a, T> PropertyInput<'a, T> for () {
    fn input(self) -> Input<'a, T> {
        Input::Default
    }
}
#[cfg(feature = "output-routing")]
macro_rules! constant_input {
    ($t:ty) => {
        impl<'a> PropertyInput<'a, $t> for $t {
            fn input(self) -> Input<'a, $t> {
                Input::Constant(self)
            }
        }
    };
}
#[cfg(feature = "output-routing")]
constant_input!(i16);
#[cfg(feature = "output-routing")]
constant_input!(TextRef);
#[cfg(feature = "output-routing")]
impl<'a> PropertyInput<'a, TextRef> for &'static str {
    fn input(self) -> Input<'a, TextRef> {
        Input::Constant(TextRef::Static(self))
    }
}
#[cfg(feature = "output-routing")]
constant_input!(Palette);

#[cfg(feature = "output-routing")]
const fn apply_palette(mut props: NodeProps, colors: Palette) -> NodeProps {
    props.fg = colors.foreground;
    props.bg = colors.background;
    props.accent = colors.accent;
    props
}

#[cfg(feature = "output-routing")]
pub trait ForegroundInput<'a> {
    fn foreground(self, kind: NodeKind) -> Input<'a, Rgb565>;
}
#[cfg(feature = "output-routing")]
impl<'a> ForegroundInput<'a> for Rgb565 {
    fn foreground(self, _: NodeKind) -> Input<'a, Rgb565> {
        Input::Constant(self)
    }
}
#[cfg(feature = "output-routing")]
impl<'a> ForegroundInput<'a> for NamedBinding<'a> {
    fn foreground(self, _: NodeKind) -> Input<'a, Rgb565> {
        Input::Bound(self.0)
    }
}

#[cfg(feature = "output-routing")]
trait ColorInput<'a> {
    fn apply(
        self,
        kind: NodeKind,
        props: &mut NodeProps,
    ) -> Result<Option<BindingInput<'a>>, BuildError>;
}
#[cfg(feature = "output-routing")]
impl<'a> ColorInput<'a> for () {
    fn apply(self, _: NodeKind, _: &mut NodeProps) -> Result<Option<BindingInput<'a>>, BuildError> {
        Ok(None)
    }
}
#[cfg(feature = "output-routing")]
impl<'a, V: ForegroundInput<'a>> ColorInput<'a> for Foreground<V> {
    fn apply(
        self,
        kind: NodeKind,
        props: &mut NodeProps,
    ) -> Result<Option<BindingInput<'a>>, BuildError> {
        match self.0.foreground(kind) {
            Input::Bound((_, p)) if !p.uses_foreground() => return Err(BuildError::InvalidKind),
            Input::Bound(binding) => return Ok(Some(binding)),
            Input::Constant(color) => props.fg = color,
            Input::Default => {}
        }
        Ok(None)
    }
}
#[cfg(feature = "output-routing")]
impl<'a, C: PropertyInput<'a, Palette>> ColorInput<'a> for Colors<C> {
    fn apply(
        self,
        _: NodeKind,
        props: &mut NodeProps,
    ) -> Result<Option<BindingInput<'a>>, BuildError> {
        match self.0.input() {
            Input::Bound((_, p)) if p.uses_foreground() => return Err(BuildError::InvalidKind),
            Input::Bound(binding) => return Ok(Some(binding)),
            Input::Constant(palette) => *props = apply_palette(*props, palette),
            Input::Default => {}
        }
        Ok(None)
    }
}

/// Static color field adapters select the painter's node kind without storing a reader.
#[cfg(feature = "output-routing")]
#[derive(Copy, Clone)]
pub struct ForegroundPrograms {
    pub label: &'static Output,
    pub button: &'static Output,
    pub slider: &'static Output,
}
#[cfg(feature = "output-routing")]
impl ForegroundPrograms {
    pub const fn for_kind(self, kind: NodeKind) -> &'static Output {
        match kind {
            NodeKind::Label => self.label,
            NodeKind::Button => self.button,
            NodeKind::Slider => self.slider,
            _ => panic!("unsupported foreground control"),
        }
    }
}

#[cfg(feature = "output-routing")]
impl<'a, W: Control, V: PropertyInput<'a, W::Value>, C: ColorInput<'a>> LeafProps<W>
    for Props<W, V, C>
{
    #[inline]
    fn mount(self, ui: &mut Children<'_, '_>, key: Key) -> Result<(), BuildError> {
        let mut props = self.base;
        let body = match self.body.input() {
            Input::Constant(value) => {
                W::set(&mut props, value);
                None
            }
            Input::Default => None,
            Input::Bound((values, program)) => Some((values, program.for_control(W::KIND))),
        };
        let colors = self
            .colors
            .apply(W::KIND, &mut props)
            .map_err(|error| ui.property_error(key, error))?;
        ui.typed_leaf(key, W::KIND, props, body, colors)
    }
}
#[cfg(not(feature = "output-routing"))]
impl<W: Control> LeafProps<W> for Props<W> {
    fn mount(self, ui: &mut Children<'_, '_>, key: Key) -> Result<(), BuildError> {
        ui.leaf(key, W::KIND, self.base)
    }
}

#[cfg(not(feature = "output-routing"))]
macro_rules! constant_leaf {
    ($control:ty, $value:ty) => {
        impl LeafProps<$control> for Props<$control, $value> {
            fn mount(self, ui: &mut Children<'_, '_>, key: Key) -> Result<(), BuildError> {
                let mut props = self.base;
                <$control>::set(&mut props, self.body.into());
                ui.leaf(key, <$control>::KIND, props)
            }
        }
    };
}
#[cfg(not(feature = "output-routing"))]
constant_leaf!(Label, TextRef);
#[cfg(not(feature = "output-routing"))]
constant_leaf!(Label, &'static str);
#[cfg(not(feature = "output-routing"))]
constant_leaf!(Slider, i16);
#[cfg(not(feature = "output-routing"))]
constant_leaf!(Button, TextRef);
#[cfg(not(feature = "output-routing"))]
constant_leaf!(Button, &'static str);

/// A const-checked native leaf description shared by the page plan and its mounts.
///
/// A named output supplied to a static control must target that control and property.
/// ```compile_fail,E0080
/// use liuli_core::{
///     output::{Output, Source},
///     props::{FixedLeaf, Label, Props},
/// };
/// const SLIDER: Output = Output::slider(Source::new(0));
/// const INVALID: FixedLeaf = Props::<Label>::new().text(&SLIDER).fixed();
/// ```
#[cfg(feature = "output-routing")]
#[derive(Clone, Copy)]
pub struct FixedLeaf {
    kind: NodeKind,
    pub(crate) appearance: Appearance,
    props: NodeProps,
    programs: [Option<&'static Output>; 2],
}
#[cfg(feature = "output-routing")]
impl FixedLeaf {
    pub const fn kind(&self) -> NodeKind {
        self.kind
    }
    pub const fn props(&self) -> NodeProps {
        self.props
    }
    /// Body/value first, palette second. Either position may be empty.
    pub const fn programs(&self) -> [Option<&'static Output>; 2] {
        self.programs
    }

    const fn body(mut self, output: &'static Output) -> Self {
        let output = output.for_control(self.kind);
        assert!(
            valid_program(self.kind, false, output),
            "wrong output for control body"
        );
        self.programs[0] = Some(output);
        self
    }
    const fn palette(mut self, output: &'static Output) -> Self {
        assert!(
            valid_program(self.kind, true, output),
            "wrong output for control palette"
        );
        self.programs[1] = Some(output);
        self
    }
}
#[cfg(feature = "output-routing")]
pub(crate) const fn valid_program(kind: NodeKind, palette: bool, output: &Output) -> bool {
    kind as u8 == output.kind() as u8 && output.uses_palette() == palette && !output.uses_behavior()
}

// Const trait methods are unavailable on stable Rust. Resolve the small,
// closed set of static input shapes without storing a tag on every property.
#[cfg(feature = "output-routing")]
macro_rules! static_body {
    ($control:ty, $value:ty, |$leaf:ident, $v:ident| $body:expr) => {
        impl<C: Copy> Props<$control, $value, C> {
            const fn fixed_body(self) -> FixedLeaf {
                if matches!(<$control>::KIND, NodeKind::Slider) {
                    assert!(
                        self.base.min <= self.base.max && self.base.step > 0,
                        "invalid fixed numeric range"
                    );
                }
                let $leaf = FixedLeaf {
                    kind: <$control>::KIND,
                    appearance: self.appearance,
                    props: self.base,
                    programs: [None, None],
                };
                let $v = self.body;
                $body
            }
        }
        impl Props<$control, $value> {
            pub const fn fixed(self) -> FixedLeaf {
                self.fixed_body()
            }
        }
        impl Props<$control, $value, Foreground<Rgb565>> {
            pub const fn fixed(self) -> FixedLeaf {
                let mut leaf = self.fixed_body();
                leaf.props.fg = self.colors.0;
                leaf.appearance.fields |= Appearance::FG;
                leaf
            }
        }
        impl Props<$control, $value, Foreground<&'static Output>> {
            pub const fn fixed(self) -> FixedLeaf {
                let program = self.colors.0;
                assert!(program.uses_foreground(), "expected a foreground output");
                self.fixed_body().palette(program)
            }
        }
        impl Props<$control, $value, Foreground<ForegroundPrograms>> {
            pub const fn fixed(self) -> FixedLeaf {
                let program = self.colors.0.for_kind(<$control>::KIND);
                assert!(program.uses_foreground(), "expected a foreground output");
                self.fixed_body().palette(program)
            }
        }
        impl Props<$control, $value, Colors<&'static Output>> {
            pub const fn fixed(self) -> FixedLeaf {
                let program = self.colors.0;
                assert!(!program.uses_foreground(), "expected a complete palette");
                self.fixed_body().palette(program)
            }
        }
        impl Props<$control, $value, Colors<Palette>> {
            pub const fn fixed(self) -> FixedLeaf {
                let mut leaf = self.fixed_body();
                leaf.props = apply_palette(leaf.props, self.colors.0);
                leaf.appearance.fields |= Appearance::FG | Appearance::BG | Appearance::ACCENT;
                leaf
            }
        }
    };
}
#[cfg(feature = "output-routing")]
static_body!(Label, (), |leaf, _v| leaf);
#[cfg(feature = "output-routing")]
static_body!(Slider, (), |leaf, _v| leaf);
#[cfg(feature = "output-routing")]
static_body!(Label, &'static Output, |leaf, program| leaf.body(program));
#[cfg(feature = "output-routing")]
static_body!(Slider, &'static Output, |leaf, program| leaf.body(program));
#[cfg(feature = "output-routing")]
static_body!(Label, TextRef, |leaf, text| {
    let mut leaf = leaf;
    leaf.props.text = text;
    leaf
});
#[cfg(feature = "output-routing")]
static_body!(Label, &'static str, |leaf, text| {
    let mut leaf = leaf;
    leaf.props.text = TextRef::Static(text);
    leaf
});
#[cfg(feature = "output-routing")]
static_body!(Button, (), |leaf, _v| leaf);
#[cfg(feature = "output-routing")]
static_body!(Button, &'static Output, |leaf, program| leaf.body(program));
#[cfg(feature = "output-routing")]
static_body!(Button, TextRef, |leaf, text| {
    let mut leaf = leaf;
    leaf.props.text = text;
    leaf
});
#[cfg(feature = "output-routing")]
static_body!(Button, &'static str, |leaf, text| {
    let mut leaf = leaf;
    leaf.props.text = TextRef::Static(text);
    leaf
});
#[cfg(feature = "output-routing")]
static_body!(Slider, i16, |leaf, value| {
    let mut leaf = leaf;
    leaf.props.value = ranged_value(value, leaf.props.min, leaf.props.max);
    leaf
});
