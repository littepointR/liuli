//! A literal or a model field supplied when a control declares its leaf.
use liuli::prelude::*;

/// The receiving widget chooses the leaf and its style. The value mounts
/// either ordinary properties or a retained binding on that same leaf.
pub trait WidgetValue<T> {
    #[doc(hidden)]
    fn mount(self, ui: &mut Children<'_, '_>, key: Key, props: NodeProps)
    -> Result<(), BuildError>;
}

impl WidgetValue<bool> for bool {
    fn mount(
        self,
        ui: &mut Children<'_, '_>,
        key: Key,
        mut props: NodeProps,
    ) -> Result<(), BuildError> {
        props.checked = self;
        ui.toggle(key, props)
    }
}

impl WidgetValue<i16> for i16 {
    fn mount(
        self,
        ui: &mut Children<'_, '_>,
        key: Key,
        mut props: NodeProps,
    ) -> Result<(), BuildError> {
        props.value = self.clamp(props.min, props.max);
        ui.leaf(key, NodeKind::Slider, props)
    }
}

impl WidgetValue<(i16, TextRef)> for (i16, TextRef) {
    fn mount(
        self,
        ui: &mut Children<'_, '_>,
        key: Key,
        mut props: NodeProps,
    ) -> Result<(), BuildError> {
        props.value = self.0.clamp(props.min, props.max);
        props.text = self.1;
        ui.leaf(key, NodeKind::Slider, props)
    }
}

#[cfg(feature = "output-routing")]
mod bound {
    use super::*;
    use core::marker::PhantomData;
    use liuli::core::props::{Button, Label, Slider};

    #[doc(hidden)]
    pub trait Program<T> {
        const OUTPUT: Output;
    }

    /// A binding borrowed for construction. Only the receiving widget's
    /// constant program is stored by the engine.
    pub struct Binding<'a, P>(OutputValues<'a>, PhantomData<fn() -> P>);

    impl<P> Copy for Binding<'_, P> {}
    impl<P> Clone for Binding<'_, P> {
        fn clone(&self) -> Self {
            *self
        }
    }

    impl<'a, T, P: Program<T>> liuli::core::props::PropertyInput<'a, T> for Binding<'a, P> {
        fn input(self) -> liuli::core::props::Input<'a, T> {
            liuli::core::props::Input::Bound((self.0, &P::OUTPUT))
        }
    }

    impl<'a, P> Binding<'a, P> {
        #[doc(hidden)]
        pub fn new(values: OutputValues<'a>) -> Self {
            Self(values, PhantomData)
        }
    }

    impl<T, P: Program<T>> WidgetValue<T> for Binding<'_, P> {
        fn mount(
            self,
            ui: &mut Children<'_, '_>,
            key: Key,
            props: NodeProps,
        ) -> Result<(), BuildError> {
            ui.output(key, props, self.0, P::OUTPUT.for_control(P::OUTPUT.kind()))
        }
    }

    #[doc(hidden)]
    pub struct Scalar<const ADDRESS: u16, T>(PhantomData<fn() -> T>);
    impl<const I: u16> Program<bool> for Scalar<I, bool> {
        const OUTPUT: Output = Output::toggle(Source::from_address(I));
    }
    impl<const I: u16> Program<i16> for Scalar<I, i16> {
        const OUTPUT: Output = Output::slider(Source::from_address(I));
    }
    #[doc(hidden)]
    pub trait StaticProgram {
        type Declaration: Copy;
        const DECLARATION: Self::Declaration;
    }
    impl<const I: u16> StaticProgram for Scalar<I, i16> {
        type Declaration = &'static Output;
        const DECLARATION: Self::Declaration = &Self::OUTPUT;
    }
    impl<const I: u16> StaticProgram for Scalar<I, Rgb565> {
        type Declaration = liuli::core::props::ForegroundPrograms;
        const DECLARATION: Self::Declaration = liuli::core::props::ForegroundPrograms {
            label: &Output::foreground::<Label>(Source::from_address(I)),
            button: &Output::foreground::<Button>(Source::from_address(I)),
            slider: &Output::foreground::<Slider>(Source::from_address(I)),
        };
    }
    impl<'a, const I: u16> liuli::core::props::ForegroundInput<'a> for Binding<'a, Scalar<I, Rgb565>> {
        fn foreground(self, kind: NodeKind) -> liuli::core::props::Input<'a, Rgb565> {
            let output = Scalar::<I, Rgb565>::DECLARATION.for_kind(kind);
            liuli::core::props::Input::Bound((self.0, output))
        }
    }
    #[doc(hidden)]
    pub const fn static_scalar<const I: u16, T>(
        _: Source<T>,
    ) -> <Scalar<I, T> as StaticProgram>::Declaration
    where
        Scalar<I, T>: StaticProgram,
    {
        Scalar::<I, T>::DECLARATION
    }

    #[doc(hidden)]
    pub fn scalar<const I: u16, T>(
        values: OutputValues<'_>,
        _: Source<T>,
    ) -> Binding<'_, Scalar<I, T>> {
        Binding::new(values)
    }
}

#[cfg(feature = "output-routing")]
pub use bound::*;

/// Bind a toggle or native slider to a typed field. Supply a Rust format string
/// for a label or a slider with a thumb reading. The receiving widget selects
/// its own update program, and each field is read once per evaluation.
#[cfg(feature = "output-routing")]
#[macro_export]
macro_rules! bind {
    ($values:expr => $program:expr $(,)?) => {
        $crate::value::output_types::NamedBinding::new($values, $program)
    };
    ($field:expr, $format:literal $(,)?) => {
        &const { $crate::bind!(@formatted $field, $format) }
    };
    (@formatted $field:expr, $format:literal) => {{
        use $crate::value::output_types::{BuildError, LabelFormatter, Output, OutputInputs};
        struct Formatted;
        impl LabelFormatter for Formatted {
            fn format(
                inputs: OutputInputs<'_>,
                write: &mut dyn FnMut(::core::fmt::Arguments<'_>) -> Result<(), BuildError>,
            ) -> Result<(), BuildError> {
                let value = inputs.get(($field).source())?;
                write(::core::format_args!($format, value))
            }
        }
        Output::formatted_binding::<Formatted, { ($field).source().address() }>()
    }};
    ($field:expr $(,)?) => {{ $crate::value::static_scalar::<{ ($field).source().address() }, _>(($field).source()) }};
    ($values:expr, $field:expr $(,)?) => {
        $crate::value::scalar::<{ ($field).source().address() }, _>($values, ($field).source())
    };
    ($values:expr, $field:expr, $format:literal $(,)?) => {{
        use $crate::value::output_types::{NodeKind, Output, TextRef, output};
        struct Formatted<T>(::core::marker::PhantomData<T>);
        impl<T> $crate::value::Program<TextRef> for Formatted<T> {
            const OUTPUT: Output = $crate::bind!(@formatted $field, $format);
        }
        impl $crate::value::Program<(i16, TextRef)> for Formatted<i16> {
            const OUTPUT: Output = output!(
                reading(NodeKind::Slider),
                [
                    value = $crate::value::output_types::Source::<i16>::from_address(
                        ($field).source().address()
                    )
                ],
                value,
                $format,
                value
            );
        }
        fn binding<T>(
            values: $crate::value::output_types::OutputValues<'_>,
            _: $crate::value::output_types::Source<T>,
        ) -> $crate::value::Binding<'_, Formatted<T>> {
            $crate::value::Binding::new(values)
        }
        binding($values, ($field).source())
    }};
}

#[doc(hidden)]
#[cfg(feature = "output-routing")]
pub mod output_types {
    pub use liuli::core::output::{LabelFormatter, OutputInputs};
    pub use liuli::core::props::NamedBinding;
    pub use liuli::prelude::{BuildError, NodeKind, Output, OutputValues, Source, TextRef, output};
}
