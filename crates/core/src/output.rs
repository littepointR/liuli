//! An output declares its source fields, leaf kind and evaluation together. Mounting,
//! capacity planning and incremental commits use the same declaration.
use crate::{
    capacity::BuildError,
    scene::{Properties, Scene},
    view::{Change, Key, NodeKind, ViewBuilder},
};
use core::{any::Any, marker::PhantomData};

/// A typed address in the application's source table. The erased address is used
/// only by the reader; the consuming declaration retains the field's Rust type.
pub struct Source<T = i16>(u8, u8, PhantomData<fn() -> T>);
impl<T> Copy for Source<T> {}
impl<T> Clone for Source<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> PartialEq for Source<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0 && self.1 == other.1
    }
}
impl<T> Eq for Source<T> {}
impl<T> Source<T> {
    pub const fn new(index: u8) -> Self {
        assert!(index < 32);
        Self(index, 0, PhantomData)
    }
    /// Full identity for compile-time widget descriptors with const parameters.
    pub const fn address(self) -> u16 {
        ((self.1 as u16) << 8) | self.0 as u16
    }
    pub const fn from_address(address: u16) -> Self {
        let index = address as u8;
        assert!(index < 32 && address >> 8 < 255);
        Self(index, (address >> 8) as u8, PhantomData)
    }
    #[doc(hidden)]
    pub const fn page(self) -> u8 {
        self.1
    }
    pub const fn index(self) -> usize {
        self.0 as usize
    }
    pub const fn mask(self) -> u32 {
        1 << self.0
    }
    fn erased(self) -> Source {
        Source(self.0, self.1, PhantomData)
    }
}

/// An exact, compact representation for skipping changes that cancel in a frame.
/// An implementation must assign different keys to values that can render differently.
pub trait ScalarKey {
    fn key(&self) -> u64;
}
macro_rules! scalar_keys {
    ($($ty:ty),+) => {$(impl ScalarKey for $ty {fn key(&self)->u64 { *self as u64 }})+};
}
scalar_keys!(
    bool, u8, u16, u32, u64, usize, i8, i16, i32, i64, isize, char
);

impl ScalarKey for crate::geometry::Rgb565 {
    fn key(&self) -> u64 {
        u64::from(crate::geometry::rgb565_to_u16(*self))
    }
}

impl ScalarKey for Option<u16> {
    fn key(&self) -> u64 {
        self.map_or(0, |v| u64::from(v) + 1)
    }
}

#[derive(Clone, Copy)]
pub struct SourceValue<'a> {
    value: &'a dyn Any,
    key: Option<u64>,
}
impl<'a> SourceValue<'a> {
    pub fn scalar<T: Any + ScalarKey>(value: &'a T) -> Self {
        Self::keyed(value, value.key())
    }
    /// Borrow a value with an exact key for the projection used by its subscribers.
    /// Equal keys must produce identical output. A resource revision must distinguish
    /// every visual change between the last committed frame and the next one.
    pub fn keyed<T: Any, K: ScalarKey>(value: &'a T, key: K) -> Self {
        Self {
            value,
            key: Some(key.key()),
        }
    }
    /// Opaque values are borrowed from the current model. A change reevaluates
    /// only their subscribers; the output journal compares the resulting values.
    pub fn borrowed<T: Any>(value: &'a T) -> Self {
        Self { value, key: None }
    }
    #[doc(hidden)]
    pub fn key(self) -> Option<u64> {
        self.key
    }
}

/// Colors supplied by a leaf's output. Full construction and local paint use the same painter.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Palette {
    pub foreground: crate::geometry::Rgb565,
    pub background: Option<crate::geometry::Rgb565>,
    pub accent: crate::geometry::Rgb565,
}
pub struct Field<M, T> {
    source: Source<T>,
    edit: fn(&mut M) -> (&mut T, u32),
}
#[doc(hidden)]
pub use liuli_page_macros::{
    dynamic_declaration, field_impls, interaction_declaration, page_declaration, page_widget,
    widget_call,
};

#[doc(hidden)]
pub trait IntoOptionalText {
    fn into_optional_text(self) -> Option<crate::view::TextRef>;
}

impl IntoOptionalText for crate::view::TextRef {
    #[inline]
    fn into_optional_text(self) -> Option<crate::view::TextRef> {
        Some(self)
    }
}

impl IntoOptionalText for &'static str {
    #[inline]
    fn into_optional_text(self) -> Option<crate::view::TextRef> {
        Some(crate::view::TextRef::Static(self))
    }
}

impl IntoOptionalText for Option<crate::view::TextRef> {
    #[inline]
    fn into_optional_text(self) -> Option<crate::view::TextRef> {
        self
    }
}

impl IntoOptionalText for Option<&'static str> {
    #[inline]
    fn into_optional_text(self) -> Option<crate::view::TextRef> {
        self.map(crate::view::TextRef::Static)
    }
}

impl<M, T> Field<M, T> {
    #[doc(hidden)]
    pub const fn new(index: u8, edit: fn(&mut M) -> (&mut T, u32)) -> Self {
        Self {
            source: Source::new(index),
            edit,
        }
    }
    #[doc(hidden)]
    pub const fn for_page(mut self, page: u8) -> Self {
        self.source.1 = page;
        self
    }
    pub const fn source(&self) -> Source<T> {
        self.source
    }
    /// Apply a stateful control action once; its return value reports a visual change.
    pub fn edit(&self, model: &mut M, change: impl FnOnce(&mut T) -> bool) -> crate::view::Change {
        let (field, writes) = (self.edit)(model);
        if change(field) && writes != 0 {
            crate::view::Change::Sources(writes)
        } else {
            crate::view::Change::Unchanged
        }
    }
    pub fn set(&self, m: &mut M, value: T) -> crate::view::Change
    where
        T: PartialEq,
    {
        let (field, writes) = (self.edit)(m);
        if *field == value {
            return crate::view::Change::Unchanged;
        }
        *field = value;
        if writes == 0 {
            crate::view::Change::Unchanged
        } else {
            crate::view::Change::Sources(writes)
        }
    }
}

/// Compare two model member names during macro constant evaluation.
#[doc(hidden)]
pub const fn same_member(left: &str, right: &str) -> bool {
    const fn name(s: &str) -> &[u8] {
        match s.as_bytes() {
            [b'r', b'#', rest @ ..] => rest,
            bytes => bytes,
        }
    }
    let (a, b) = (name(left), name(right));
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Declare the type and storage of each field once. Bracketed types are arbitrary
/// application data. Plain types have an exact ScalarKey, including user-defined enums.
/// A projection such as `Editor: [Editor] => editor @ Editor::revision` skips unchanged
/// resources when an event affects several fields. Only read the projection covered by its key.
/// A setter or edit publishes every projection of the same member in this declaration.
#[macro_export]
macro_rules! output_sources {
    ($vis:vis struct $name:ident for $model:ty { @start $base:expr; $($fields:tt)+ }) => {
        $crate::output_sources!(@parse $vis, $name, $model, $base, 0u8, (|_: &$model| true); []; $($fields)+ ,);
    };
    ($vis:vis struct $name:ident for $model:ty { $($fields:tt)+ }) => {
        $crate::output_sources!(@parse $vis, $name, $model, 0u8, 0u8, (|_: &$model| true); []; $($fields)+ ,);
    };
    (@parse $vis:vis, $name:ident, $model:ty, $base:expr, $page:expr, $active:expr; [$($parsed:tt)*]; $(,)?) => {
        $crate::output_sources!(@declare $vis, $name, $model, $base, $page, $active; $($parsed)*);
    };
    (@parse $vis:vis, $name:ident, $model:ty, $base:expr, $page:expr, $active:expr; [$($parsed:tt)*];
        $v:ident : [$ty:ty] => $field:ident $(@ $key:expr)?, $($rest:tt)*) => {
        $crate::output_sources!(@parse $vis, $name, $model, $base, $page, $active;
            [$($parsed)* $v: [$ty] => $field $(@ $key)?,]; $($rest)*);
    };
    (@parse $vis:vis, $name:ident, $model:ty, $base:expr, $page:expr, $active:expr; [$($parsed:tt)*];
        $v:ident : $ty:ty => $field:ident $(@ $key:expr)?, $($rest:tt)*) => {
        $crate::output_sources!(@parse $vis, $name, $model, $base, $page, $active;
            [$($parsed)* $v: ($ty) => $field $(@ $key)?,]; $($rest)*);
    };
    (@declare $vis:vis, $name:ident, $model:ty, $base:expr, $page:expr, $active:expr; $($variant:ident : $ty:tt => $field:ident $(@ $key:expr)?),+ $(,)?) => {
        $vis struct $name;
        $crate::output::field_impls! {
            [$crate] $vis struct $name for $model; $($field $variant ($crate::output_sources!(@ty $ty));)+
        }
        #[allow(non_upper_case_globals, dead_code)]
        impl $name {
            $vis const PAGE: u8 = { assert!($page < u8::MAX); $page };
            #[doc(hidden)]
            $vis const MEMBERS: &'static [&'static str] = &[$(stringify!($field)),+];
            $vis const LEN: u8 = 0 $(+ { let _ = stringify!($variant); 1 })+;
            /// First free source index for a containing model or a composed view.
            $vis const END: u8 = $base + Self::LEN;
            /// Mark a multi-field edit. The engine checks the mounted projections in this group.
            $vis const MASK: u32 = 0 $(| Self::$variant.source().mask())+;

            $crate::output_sources!(@fields $vis, $model, $base, $page, $active, [$base; $($field),+]; $($variant: $ty => $field,)+);

            $vis fn read(model: &$model, source: $crate::output::Source)
                -> Option<$crate::output::SourceValue<'_>>
            {
                $(if source.index() == Self::$variant.source().index() {
                    return Some($crate::output_sources!(@value &model.$field, $ty $(, $key)?));
                })+
                None
            }
        }
    };
    (@fields $vis:vis, $model:ty, $n:expr, $page:expr, $active:expr, $members:tt;) => {};
    (@fields $vis:vis, $model:ty, $n:expr, $page:expr, $active:expr, [$base:expr; $($member:ident),+];
        $v:ident: $ty:tt => $field:ident, $($rest:tt)*) => {
        $vis const $v: $crate::output::Field<$model, $crate::output_sources!(@ty $ty)> = {
            // Resolve aliases from identifiers at expansion time. The setter needs a
            // constant mask, with no list of members or field offsets in the application.
            $crate::output::Field::new($n, |m| {
                let active = ($active)(&*m);
                let writes = const {
                let members = [$($crate::output::same_member(stringify!($field), stringify!($member))),+];
                let mut mask = 0u32;
                let mut i = 0;
                while i < members.len() {
                    if members[i] { mask |= 1u32 << ($base as usize + i); }
                    i += 1;
                }
                mask
                };
                (&mut m.$field, if active { writes } else { 0 })
            }).for_page($page)
        };
        $crate::output_sources!(@fields $vis, $model, $n + 1u8, $page, $active, [$base; $($member),+]; $($rest)*);
    };
    (@ty ($ty:ty)) => {$ty};
    (@ty [$ty:ty]) => {$ty};
    (@ty $ty:ty) => {$ty};
    (@value $v:expr, $ty:tt, $key:expr) => {{
        let project: fn(&$crate::output_sources!(@ty $ty)) -> _ = $key;
        let value = $v;
        $crate::output::SourceValue::keyed(value, project(value))
    }};
    (@value $v:expr, [$ty:ty])=>{$crate::output::SourceValue::borrowed($v)};
    (@value $v:expr, $ty:ty)=>{$crate::output::SourceValue::scalar($v)};
}

// Projections of a single member may share a setter within a group. Separate
// groups have separate setters, so they may never own the same model member.
#[doc(hidden)]
pub const fn distinct_page_members(
    groups: &[&[&str]],
    shared_count: usize,
    discriminator: &str,
) -> bool {
    let mut group = 0;
    while group < groups.len() {
        let mut field = 0;
        while field < groups[group].len() {
            let name = groups[group][field];
            if group >= shared_count && same_member(name, discriminator) {
                return false;
            }
            let mut previous = 0;
            while previous < group {
                let mut n = 0;
                while n < groups[previous].len() {
                    if same_member(name, groups[previous][n]) {
                        return false;
                    }
                    n += 1;
                }
                previous += 1;
            }
            field += 1;
        }
        group += 1;
    }
    true
}

#[doc(hidden)]
pub const fn page_start(shared: &[(u8, u32)], reserved: u8) -> u8 {
    let mut end = 0;
    let mut assigned = 0u32;
    let mut i = 0;
    while i < shared.len() {
        let (next, mask) = shared[i];
        assert!(
            assigned & mask == 0,
            "shared output groups need disjoint slots"
        );
        assigned |= mask;
        if next > end {
            end = next;
        }
        i += 1;
    }
    end + reserved
}

/// Implemented by `output_pages!`. A model has one registry so two
/// independent declarations cannot accidentally assign the same page and slot.
pub trait PageSources {
    type Structure: Clone + PartialEq;
    const LAYOUT: LayoutInputs<Self::Structure>;
    fn active_page(&self) -> u8;
}

/// Declare mutually exclusive pages with a shared range of route slots. Fields
/// visible on multiple pages belong in an `output_sources!` group listed by
/// `@shared Group;`. List additional groups separated by commas. The page
/// reader includes those groups. Page slots start after all shared fields and
/// any explicit `@reserve N;` slots for manually read sources. A hidden setter still
/// updates its model. Re-entering its page remounts from that model.
/// An optional `@layout Type = layout_inputs!(...);` tracks shared state
/// which changes structure while staying on the same page. Keep layout
/// inputs valid on every page. Page callbacks must report remaining
/// untracked structure changes with `Change::View`.
///
/// A second registry for the same model would let two declarations name
/// the same slot on the same page.
/// ```compile_fail,E0119
/// use liuli_core::output_pages;
/// struct Model { first: bool, left: i16, right: i16 }
/// output_pages! { struct A for Model { match |m| m.first {
///     true => First { Value: i16 => left },
/// } } }
/// output_pages! { struct B for Model { match |m| m.first {
///     true => Second { Value: i16 => right },
/// } } }
/// ```
/// A hidden page cannot own a second projection of a member used by a shared
/// output. Its setter would otherwise leave the mounted shared view stale.
/// ```compile_fail,E0080
/// use liuli_core::{output_pages, output_sources};
/// struct Model { first: bool, reading: i16, other: i16 }
/// output_sources! { struct Shared for Model { Reading: i16 => reading } }
/// output_pages! { struct Pages for Model { @shared Shared; match |m| m.first {
///     true => Left { Value: i16 => other },
///     false => Right { Value: i16 => reading },
/// } } }
/// ```
#[macro_export]
macro_rules! output_pages {
    ($vis:vis struct $pages:ident for $model:ty {
        $(@shared $($shared:path),+;)? $(@reserve $reserve:expr;)?
        $(@layout $structure:ty = $layout:expr;)? match |$m:ident| $root:ident.$field:ident $(.$rest_field:ident)* {
            $($pattern:pat => $group:ident { $($members:tt)+ }),+ $(,)?
        }
    }) => {
        const _: () = assert!($crate::output::distinct_page_members(
            &[$($(<$shared>::MEMBERS,)+)? $($group::MEMBERS),+],
            (&[$($(stringify!($shared),)+)?] as &[&str]).len(), stringify!($field)),
            "page selector and fields shared across pages belong in shared outputs");
        const _: () = assert!($($group::END <= 32)&&+, "page outputs exceed 32 source slots");
        $vis struct $pages;
        impl $crate::output::PageSources for $model {
            type Structure = $crate::output_pages!(@type $($structure)?);
            const LAYOUT: $crate::output::LayoutInputs<Self::Structure> =
                $crate::output_pages!(@layout $($layout)?);
            fn active_page(&self) -> u8 { $pages::active(self) }
        }
        impl $pages {
            const START: u8 = $crate::output::page_start(
                &[$($( (<$shared>::END, <$shared>::MASK) ),+)?], 0u8 $(+ $reserve)?);
            #[allow(unreachable_patterns)]
            $vis fn active($m: &$model) -> u8 {
                match $root.$field $(.$rest_field)* { $($pattern => $group::PAGE,)+ _ => 0 }
            }
            #[allow(unreachable_patterns)]
            $vis fn read($m: &$model, source: $crate::output::Source) -> Option<$crate::output::SourceValue<'_>> {
                $($(if let Some(value) = <$shared>::read($m, source) { return Some(value); })+)?
                let page = if source.page() == 0 { Self::active($m) } else { source.page() };
                match page { $($group::PAGE => $group::read($m, source),)+ _ => None }
            }
        }
        $crate::output_pages!(@groups $vis, $model, $pages, $pages::START, 1u8; $($group { $($members)+ })+);
    };
    (@type) => { () };
    (@type $t:ty) => { $t };
    (@layout) => { $crate::output::LayoutInputs::new(0, |_| Ok(())) };
    (@layout $plan:expr) => { $plan };
    (@groups $vis:vis, $model:ty, $pages:ident, $base:expr, $page:expr;) => {};
    (@groups $vis:vis, $model:ty, $pages:ident, $base:expr, $page:expr;
        $group:ident { $($members:tt)+ } $($rest:tt)*) => {
        $crate::output_sources!(@parse $vis, $group, $model, $base, $page,
            (|m:&$model| $pages::active(m) == $page); []; $($members)+ ,);
        $crate::output_pages!(@groups $vis, $model, $pages, $base, $page+1u8; $($rest)*);
    };
}

#[derive(Clone, Copy)]
pub struct OutputValues<'a>(&'a dyn Fn(Source) -> Option<SourceValue<'a>>, u8);
impl<'a> OutputValues<'a> {
    #[doc(hidden)]
    pub fn page_inputs(self) -> OutputInputs<'a> {
        OutputInputs(self, 0)
    }
    #[doc(hidden)]
    pub fn in_page(read: &'a dyn Fn(Source) -> Option<SourceValue<'a>>, page: u8) -> Self {
        Self(read, page)
    }
    pub fn new(read: &'a dyn Fn(Source) -> Option<SourceValue<'a>>) -> Self {
        Self(read, 0)
    }
}
/// Borrowed source reader scoped to a single output evaluation.
#[derive(Clone, Copy)]
pub struct OutputInputs<'a>(OutputValues<'a>, u8);
impl<'a> OutputInputs<'a> {
    pub fn borrow<T: Any>(self, mut source: Source<T>) -> Result<&'a T, BuildError> {
        if source.1 == 0 {
            source.1 = self.1;
        }
        if source.1 != 0 && self.0.1 != u8::MAX && source.1 != self.0.1 {
            return Err(BuildError::InvalidRange);
        }
        (self.0.0)(source.erased())
            .and_then(|v| v.value.downcast_ref::<T>())
            .ok_or(BuildError::InvalidRange)
    }
    pub fn get<T: Any + Clone>(self, source: Source<T>) -> Result<T, BuildError> {
        self.borrow(source).cloned()
    }
}

/// Scene properties supplied together by one leaf declaration. Formatting borrows
/// the model only while that declaration is being evaluated.
#[derive(Clone, Copy, Default)]
pub struct LeafUpdate<'a> {
    #[doc(hidden)]
    pub fields: LeafFields,
    #[doc(hidden)]
    pub text: Option<core::fmt::Arguments<'a>>,
}

#[doc(hidden)]
#[derive(Clone, Copy, Default)]
pub struct LeafFields {
    pub palette: Option<Palette>,
    pub overlay: Option<crate::geometry::Rgb565>,
    pub series: Option<u8>,
    pub value: Option<i16>,
    pub range: Option<(i16, i16)>,
    pub checked: Option<bool>,
    pub segment: Option<Option<u8>>,
    pub revision: Option<u32>,
}

impl<'a> LeafUpdate<'a> {
    /// The fields supplied by this evaluation, including explicit clears such as segment(None).
    #[doc(hidden)]
    #[cfg(liuli_output_widget)]
    pub fn field_mask(&self) -> u16 {
        let f = &self.fields;
        u16::from(f.palette.is_some())
            | (u16::from(f.overlay.is_some()) << 1)
            | (u16::from(f.series.is_some()) << 2)
            | (u16::from(f.value.is_some()) << 3)
            | (u16::from(f.range.is_some()) << 4)
            | (u16::from(f.checked.is_some()) << 5)
            | (u16::from(f.segment.is_some()) << 6)
            | (u16::from(f.revision.is_some()) << 7)
            | (u16::from(self.text.is_some()) << 8)
    }

    pub fn new() -> Self {
        Self::default()
    }
    pub fn palette(mut self, colors: Palette) -> Self {
        self.fields.palette = Some(colors);
        self
    }
    pub fn overlay(mut self, color: crate::geometry::Rgb565) -> Self {
        self.fields.overlay = Some(color);
        self
    }
    pub fn series(mut self, series: u8) -> Self {
        self.fields.series = Some(series);
        self
    }
    pub fn value(mut self, v: i16) -> Self {
        self.fields.value = Some(v);
        self
    }
    pub fn range(mut self, min: i16, max: i16) -> Self {
        self.fields.range = Some((min, max));
        self
    }
    pub fn checked(mut self, v: bool) -> Self {
        self.fields.checked = Some(v);
        self
    }
    pub fn segment(mut self, index: Option<u8>) -> Self {
        self.fields.segment = Some(index);
        self
    }
    pub fn revision(mut self, rev: u32) -> Self {
        self.fields.revision = Some(rev);
        self
    }
    pub fn text(mut self, args: core::fmt::Arguments<'a>) -> Self {
        self.text = Some(args);
        self
    }
}
impl LeafFields {
    pub(crate) fn bounds_for_update(
        self,
        kind: NodeKind,
        bounds: impl FnOnce() -> crate::view::NumericRange,
    ) -> crate::view::NumericRange {
        if self.range.is_some() || (kind == NodeKind::Slider && self.value.is_some()) {
            bounds()
        } else {
            crate::view::NumericRange::DEFAULT
        }
    }

    #[doc(hidden)]
    pub fn apply(
        self,
        kind: NodeKind,
        props: &mut crate::view::StoredProps,
    ) -> Result<(), BuildError> {
        self.apply_with_range(kind, props, props.numeric_range())
    }
    #[doc(hidden)]
    pub(crate) fn apply_with_range<const N: usize>(
        self,
        kind: NodeKind,
        props: &mut crate::view::PackedProps<N>,
        mut bounds: crate::view::NumericRange,
    ) -> Result<(), BuildError> {
        if self.series.is_some()
            && (props.editable()
                || !matches!(kind, NodeKind::Custom | NodeKind::Button | NodeKind::Label))
        {
            return Err(BuildError::InvalidKind);
        }
        if self.segment.is_some() && !props.editable() {
            return Err(BuildError::InvalidKind);
        }
        if let Some((min, max)) = self.range {
            if min > max || (cfg!(liuli_fixed_ranges) && (min != bounds.min || max != bounds.max)) {
                return Err(BuildError::InvalidRange);
            }
            bounds.min = min;
            bounds.max = max;
            #[cfg(not(liuli_fixed_ranges))]
            {
                props.min = min;
                props.max = max;
            }
        } else if self.value.is_some() && kind == NodeKind::Slider && bounds.min > bounds.max {
            return Err(BuildError::InvalidRange);
        }
        if let Some(palette) = self.palette {
            props.set_palette(palette);
        }
        if let Some(color) = self.overlay {
            props.overlay_color = color;
        }
        if let Some(series) = self.series {
            props.series = series;
        }
        if let Some(value) = self.value {
            props.value = if kind == NodeKind::Slider {
                value.clamp(bounds.min, bounds.max)
            } else {
                value
            };
        }
        if let Some(on) = self.checked {
            props.set_checked(on);
        }
        if let Some(segment) = self.segment {
            props.set_active_segment(segment);
        }
        Ok(())
    }
}

/// Formats a label with a restricted text sink. Its implementation can borrow
/// model fields but cannot write a range through the sink.
pub trait LabelFormatter {
    fn format(
        inputs: OutputInputs<'_>,
        write: &mut dyn FnMut(core::fmt::Arguments<'_>) -> Result<(), BuildError>,
    ) -> Result<(), BuildError>;
}

type Emitter = fn(u32, OutputInputs<'_>, Key, &mut dyn Properties) -> Result<(), BuildError>;
/// The operations available to emitters whose range is fixed at compile time.
/// The underlying sink stays private because a composite widget update can change bounds.
pub struct FixedRangeOutput<'a>(&'a mut dyn Properties);

macro_rules! fixed_range_operations {
    ($(fn $name:ident($($arg:ident: $ty:ty),*);)*) => {
        impl FixedRangeOutput<'_> {
            $(
                #[inline]
                pub fn $name(&mut self, key: Key, $($arg: $ty),*) -> Result<(), BuildError> {
                    self.0.$name(key, $($arg),*)
                }
            )*
        }
    };
}
fixed_range_operations! {
    fn text(value: core::fmt::Arguments<'_>);
    fn text_for(kind: NodeKind, value: core::fmt::Arguments<'_>);
    fn samples(copy: &dyn Fn(&mut [i16]) -> usize);
    fn samples_for(kind: NodeKind, copy: &dyn Fn(&mut [i16]) -> usize);
    fn slider(value: i16);
    fn progress(value: i16);
    fn toggle(checked: bool);
    fn value(kind: NodeKind, value: i16);
    fn checked(kind: NodeKind, checked: bool);
    fn palette(kind: NodeKind, palette: Palette);
    fn foreground(kind: NodeKind, color: crate::geometry::Rgb565);
}

type FixedEmitter = fn(u32, OutputInputs<'_>, Key, FixedRangeOutput<'_>) -> Result<(), BuildError>;

#[derive(Clone, Copy)]
enum Role {
    Widget,
    Property,
    Palette,
    Foreground,
    Behavior,
}

pub struct Output(Program);

#[derive(Clone, Copy)]
struct LeafMetadata {
    kind: NodeKind,
    role: Role,
    single_page: u8,
}

#[derive(Clone, Copy)]
enum Emission {
    Raw(LeafMetadata, Emitter),
    FixedRange(LeafMetadata, FixedEmitter),
    TextTargets(LeafMetadata, &'static [&'static Output; 2]),
}

#[derive(Clone, Copy)]
struct LeafProgram {
    sources: u32,
    emission: Emission,
}

impl LeafProgram {
    const fn style(&self) -> &LeafMetadata {
        match &self.emission {
            Emission::Raw(style, _)
            | Emission::FixedRange(style, _)
            | Emission::TextTargets(style, _) => style,
        }
    }
}
// Keep ordinary descriptors compact even in an application which also uses selectors.
enum Program {
    Leaf(LeafProgram),
    #[cfg(liuli_output_selectors)]
    Selected {
        leaf: &'static LeafProgram,
        source: u16,
        affected: fn(Key, u64, u64) -> bool,
    },
}
impl Output {
    /// Declare a custom-emitter [`Output`] for `kind` driven by the source bitmask `sources`.
    pub const fn new(kind: NodeKind, sources: u32, emit: Emitter) -> Self {
        let style = LeafMetadata {
            kind,
            role: Role::Property,
            single_page: 0,
        };
        Self(Program::Leaf(LeafProgram {
            sources,
            emission: Emission::Raw(style, emit),
        }))
    }
    /// Declare a range-preserving [`Output`] for `kind` driven by the source bitmask `sources`.
    /// The callback has no operation that changes a retained range.
    ///
    /// ```compile_fail,E0599
    /// use liuli_core::{output::{LeafUpdate, Output}, view::NodeKind};
    /// let _ = Output::fixed_range(NodeKind::Slider, 1, |_, _, key, mut out| {
    ///     out.widget(key, NodeKind::Slider, LeafUpdate::new().range(1, 5))
    /// });
    /// ```
    pub const fn fixed_range(kind: NodeKind, sources: u32, emit: FixedEmitter) -> Self {
        Self::fixed_range_in_page(kind, sources, 0, emit)
    }
    const fn fixed_range_in_page(
        kind: NodeKind,
        sources: u32,
        single_page: u8,
        emit: FixedEmitter,
    ) -> Self {
        let style = LeafMetadata {
            kind,
            role: Role::Property,
            single_page,
        };
        Self(Program::Leaf(LeafProgram {
            sources,
            emission: Emission::FixedRange(style, emit),
        }))
    }
    const fn single<T>(source: Source<T>, kind: NodeKind, emit: FixedEmitter) -> Self {
        Self::fixed_range_in_page(kind, source.mask(), source.1, emit)
    }
    /// A formatted label whose sink can only write text.
    pub const fn formatted_label<T, F: LabelFormatter>(source: Source<T>) -> Self {
        Self::single(source, NodeKind::Label, |_, inputs, key, mut out| {
            F::format(inputs, &mut |args| out.text(key, args))
        })
    }
    /// A bare formatted output keeps label semantics. Typed properties resolve
    /// and retain just the appropriate emitter when the page is declared or built.
    pub const fn formatted_binding<F: LabelFormatter, const ADDRESS: u16>() -> Self {
        let targets = &const {
            [
                &const { Self::formatted_label::<(), F>(Source::from_address(ADDRESS)) },
                &const {
                    Self::single(
                        Source::<()>::from_address(ADDRESS),
                        NodeKind::Button,
                        |_, inputs, key, mut out| {
                            F::format(inputs, &mut |args| {
                                out.text_for(key, NodeKind::Button, args)
                            })
                        },
                    )
                },
            ]
        };
        let label = targets[0].leaf();
        Self(Program::Leaf(LeafProgram {
            sources: label.sources,
            emission: Emission::TextTargets(*label.style(), targets),
        }))
    }
    /// Resolve a multi-target output (such as a formatted binding) to the emitter for `kind`.
    pub const fn for_control(&'static self, kind: NodeKind) -> &'static Self {
        if let Program::Leaf(LeafProgram {
            emission: Emission::TextTargets(_, outputs),
            ..
        }) = &self.0
        {
            return if matches!(kind, NodeKind::Button) {
                outputs[1]
            } else {
                outputs[0]
            };
        }
        self
    }
    /// True only for an emitter constructed with a range-preserving operation.
    pub const fn preserves_fixed_range(&self) -> bool {
        matches!(
            self.leaf().emission,
            Emission::FixedRange(..) | Emission::TextTargets(..)
        )
    }
    /// A retained sample series. Painting references the existing resource slot.
    pub const fn samples<const N: usize>(source: Source<crate::view::SampleRing<N>>) -> Self {
        Self::samples_for(NodeKind::Sparkline, source)
    }
    /// A retained sample series routed to `kind` (`NodeKind::Sparkline` or `NodeKind::Custom`).
    pub const fn samples_for<const N: usize>(
        kind: NodeKind,
        source: Source<crate::view::SampleRing<N>>,
    ) -> Self {
        fn emit<const N: usize, const CUSTOM: bool>(
            mask: u32,
            inputs: OutputInputs<'_>,
            key: Key,
            mut out: FixedRangeOutput<'_>,
        ) -> Result<(), BuildError> {
            let kind = if CUSTOM {
                NodeKind::Custom
            } else {
                NodeKind::Sparkline
            };
            let samples = inputs.borrow(Source::<crate::view::SampleRing<N>>::new(
                mask.trailing_zeros() as u8,
            ))?;
            out.samples_for(key, kind, &|slot| samples.copy_ordered(slot))
        }
        match kind {
            NodeKind::Sparkline => Self::single(source, kind, emit::<N, false>),
            NodeKind::Custom => Self::single(source, kind, emit::<N, true>),
            _ => panic!("samples_for requires NodeKind::Sparkline or NodeKind::Custom"),
        }
    }
    pub const fn slider(source: Source<i16>) -> Self {
        Self::single(source, NodeKind::Slider, |mask, inputs, key, mut out| {
            out.slider(key, inputs.get(Source::new(mask.trailing_zeros() as u8))?)
        })
    }
    pub const fn foreground<W: crate::props::Control>(
        source: Source<crate::geometry::Rgb565>,
    ) -> Self {
        Self::single(source, W::KIND, |mask, inputs, key, mut out| {
            out.foreground(
                key,
                W::KIND,
                inputs.get(Source::new(mask.trailing_zeros() as u8))?,
            )
        })
        .with_role(Role::Foreground)
    }
    pub const fn progress(source: Source<i16>) -> Self {
        Self::single(
            source,
            NodeKind::ProgressBar,
            |mask, inputs, key, mut out| {
                out.progress(key, inputs.get(Source::new(mask.trailing_zeros() as u8))?)
            },
        )
    }
    pub const fn toggle(source: Source<bool>) -> Self {
        Self::single(source, NodeKind::Toggle, |mask, inputs, key, mut out| {
            out.toggle(key, inputs.get(Source::new(mask.trailing_zeros() as u8))?)
        })
    }
    const fn leaf(&self) -> &LeafProgram {
        match &self.0 {
            Program::Leaf(leaf) => leaf,
            #[cfg(liuli_output_selectors)]
            Program::Selected { leaf, .. } => leaf,
        }
    }
    const fn with_role(self, role: Role) -> Self {
        let mut leaf = *self.leaf();
        match &mut leaf.emission {
            Emission::Raw(style, _)
            | Emission::FixedRange(style, _)
            | Emission::TextTargets(style, _) => style.role = role,
        }
        Self(Program::Leaf(leaf))
    }
    #[doc(hidden)]
    pub const fn as_palette(self) -> Self {
        self.with_role(Role::Palette)
    }
    #[doc(hidden)]
    pub const fn as_foreground(self) -> Self {
        self.with_role(Role::Foreground)
    }
    #[doc(hidden)]
    pub const fn as_behavior(self) -> Self {
        self.with_role(Role::Behavior)
    }
    /// Mark this output as a full widget update emitter via [`Properties::widget`].
    pub const fn as_widget(self) -> Self {
        self.with_role(Role::Widget)
    }

    /// For a repeated control, skip this leaf when the sole changed input is
    /// `source` and its last published and new exact keys affect neither state
    /// of this leaf. Other input changes and interaction feedback still repaint.
    /// Returning false must imply identical output for this key.
    pub const fn when_key_changes<T>(
        &'static self,
        source: Source<T>,
        affected: fn(Key, u64, u64) -> bool,
    ) -> Self {
        assert!(self.sources() & source.mask() != 0);
        #[cfg(liuli_output_selectors)]
        {
            assert!(matches!(self.0, Program::Leaf(_)));
            Self(Program::Selected {
                leaf: self.leaf(),
                source: source.address(),
                affected,
            })
        }
        #[cfg(not(liuli_output_selectors))]
        {
            let _ = affected;
            Self(Program::Leaf(*self.leaf()))
        }
    }
    #[doc(hidden)]
    pub const fn has_selector(&self) -> bool {
        #[cfg(liuli_output_selectors)]
        {
            matches!(self.0, Program::Selected { .. })
        }
        #[cfg(not(liuli_output_selectors))]
        {
            false
        }
    }
    #[doc(hidden)]
    #[cfg(liuli_output_selectors)]
    pub fn affected_by(
        &self,
        key: Key,
        page: u8,
        changed: u32,
        keys: impl FnOnce(usize) -> Option<(u64, u64)>,
    ) -> bool {
        let Program::Selected {
            source, affected, ..
        } = self.0
        else {
            return true;
        };
        let source = Source::<()>::from_address(source);
        if source.page() != 0 && page != source.page() || changed & self.sources() != source.mask()
        {
            return true;
        }
        keys(source.index()).is_none_or(|(old, new)| affected(key, old, new))
    }
    /// Text and sample data update through their retained resource slots.
    /// Their binding indices can hold a transient animated leaf's command span.
    #[doc(hidden)]
    pub const fn repaint_uses_no_span(&self) -> bool {
        matches!(self.leaf().style().role, Role::Property)
            && matches!(
                self.leaf().style().kind,
                NodeKind::Label | NodeKind::Sparkline | NodeKind::Custom
            )
    }

    pub const fn uses_widget(&self) -> bool {
        matches!(self.leaf().style().role, Role::Widget)
    }
    pub const fn uses_behavior(&self) -> bool {
        matches!(self.leaf().style().role, Role::Behavior | Role::Widget)
    }
    pub const fn uses_palette(&self) -> bool {
        matches!(self.leaf().style().role, Role::Palette | Role::Foreground)
    }
    pub const fn uses_foreground(&self) -> bool {
        matches!(self.leaf().style().role, Role::Foreground)
    }
    pub const fn sources(&self) -> u32 {
        self.leaf().sources
    }
    pub const fn kind(&self) -> NodeKind {
        self.leaf().style().kind
    }
    #[doc(hidden)]
    pub fn emit(
        &self,
        values: OutputValues<'_>,
        key: Key,
        out: &mut dyn Properties,
    ) -> Result<(), BuildError> {
        let leaf = self.leaf();
        let inputs = OutputInputs(values, leaf.style().single_page);
        match leaf.emission {
            Emission::Raw(_, emit) => emit(leaf.sources, inputs, key, out),
            Emission::FixedRange(_, emit) => emit(leaf.sources, inputs, key, FixedRangeOutput(out)),
            Emission::TextTargets(_, targets) => {
                let Emission::FixedRange(_, format_label) = targets[0].leaf().emission else {
                    unreachable!();
                };
                format_label(leaf.sources, inputs, key, FixedRangeOutput(out))
            }
        }
    }
}

/// Bind a derived value. All named fields participate in routing; the expression
/// runs once even if several dependencies changed. Use `ref name` for borrowed data.
#[macro_export]
macro_rules! output {
    (widget($kind:expr), [$($inputs:tt)*], $update:expr) => {
        $crate::output!(@bind widget, $kind, __inputs, [], [], [$($inputs)*,], [$update]).as_widget()
    };
    (text($kind:expr), [$($inputs:tt)*], $($fmt:tt)+) => {
        $crate::output!(@bind node_text, $kind, __inputs, [], [], [$($inputs)*,], [$($fmt)+])
    };
    (@emit node_text,$kind:expr,$out:ident,$key:ident,$($args:tt)+) => { $out.text_for($key,$kind,format_args!($($args)+)) };
    (samples($kind:expr), [$($inputs:tt)*], $($expr:tt)+) => {
        $crate::output!(@bind samples_for, $kind, __inputs, [], [], [$($inputs)*,], [$($expr)+])
    };
    (@emit samples_for,$kind:expr,$out:ident,$key:ident,$copy:expr) => { $out.samples_for($key, $kind, &$copy) };
    (reading($kind:expr), [$($inputs:tt)*], $v:expr, $($fmt:tt)+) => {
        $crate::output!(widget($kind), [$($inputs)*], $crate::output::LeafUpdate::new().value($v).text(format_args!($($fmt)+)))
    };
    (value($kind:expr), [$($inputs:tt)*], $expr:expr) => {
        $crate::output!(@bind value, $kind, __inputs, [], [], [$($inputs)*,], [$expr]).as_behavior()
    };
    (checked($kind:expr), [$($inputs:tt)*], $expr:expr) => {
        $crate::output!(@bind checked, $kind, __inputs, [], [], [$($inputs)*,], [$expr]).as_behavior()
    };
    (palette($kind:expr), [$($inputs:tt)*], $expr:expr) => {
        $crate::output!(@bind palette,$kind,__inputs,[],[],[$($inputs)*,],[$expr]).as_palette()
    };
    (foreground($kind:expr), [$($inputs:tt)*], $expr:expr) => {
        $crate::output!(@bind foreground,$kind,__inputs,[],[],[$($inputs)*,],[$expr]).as_foreground()
    };
    ($op:ident, [$($inputs:tt)*], $($expr:tt)+) => {
        $crate::output!(@bind $op, $crate::output!(@kind $op), __inputs, [], [], [$($inputs)*,], [$($expr)+])
    };
    (@bind layout, $kind:expr, $reader:ident, [$($src:expr,)*], [$($reads:tt)*], [layout $n:ident=$s:expr, $($rest:tt)*], $expr:tt) => {
        $crate::output!(@bind layout, $kind, $reader, [$($src,)* $s,], [$($reads)* let $n = ($s).evaluate($reader)?;], [$($rest)*], $expr)
    };
    (@bind $op:ident, $kind:expr, $reader:ident, [$($src:expr,)*], [$($reads:tt)*], [ref $n:ident=$s:expr, $($rest:tt)*], $expr:tt) => {
        $crate::output!(@bind $op, $kind, $reader, [$($src,)* $s,], [$($reads)* let $n = ($reader.borrow($s)?);], [$($rest)*], $expr)
    };
    (@bind $op:ident, $kind:expr, $reader:ident, [$($src:expr,)*], [$($reads:tt)*], [$n:ident=$s:expr, $($rest:tt)*], $expr:tt) => {
        $crate::output!(@bind $op, $kind, $reader, [$($src,)* $s,], [$($reads)* let $n = ($reader.get($s)?);], [$($rest)*], $expr)
    };
    (@bind layout, $kind:expr, $reader:ident, [$($src:expr,)*], [$($reads:tt)*], [$(,)?], [$value:expr]) => {
        $crate::output::LayoutInputs::new(0 $(| ($src).mask())*, |$reader| {
            $($reads)*
            Ok($value)
        })
    };
    (@bind widget, $kind:expr, $reader:ident, [$($src:expr,)*], [$($reads:tt)*], [$(,)?], [$value:expr]) => {
        $crate::output::Output::new($kind, 0 $(| ($src).mask())*, |_,$reader,key,out| {
            $($reads)*
            out.widget(key, $kind, $value)
        })
    };
    (@bind $op:ident, $kind:expr, $reader:ident, [$($src:expr,)*], [$($reads:tt)*], [$(,)?], [$($expr:tt)+]) => {
        $crate::output::Output::fixed_range($kind, 0 $(| ($src).mask())*, |_,$reader,key,mut out| {
            $($reads)*
            $crate::output!(@emit $op,$kind, out,key, $($expr)+)
        })
    };
    (@kind samples)=>{$crate::view::NodeKind::Sparkline};
    (@kind text)=>{$crate::view::NodeKind::Label};
    (@kind slider)=>{$crate::view::NodeKind::Slider};
    (@kind progress)=>{$crate::view::NodeKind::ProgressBar};
    (@kind toggle)=>{$crate::view::NodeKind::Toggle};
    (@emit samples,$kind:expr,$out:ident,$key:ident,$copy:expr)=>{$out.samples($key, &$copy)};
    (@emit text,$kind:expr,$out:ident,$key:ident,$($args:tt)+)=>{$out.text($key,format_args!($($args)+))};
    (@emit value, $kind:expr, $out:ident, $key:ident, $value:expr) => { $out.value($key, $kind, $value) };
    (@emit checked, $kind:expr, $out:ident, $key:ident, $value:expr) => { $out.checked($key, $kind, $value) };
    (@emit palette,$kind:expr,$out:ident,$key:ident,$value:expr)=>{$out.palette($key,$kind,$value)};
    (@emit foreground,$kind:expr,$out:ident,$key:ident,$value:expr)=>{$out.foreground($key,$kind,$value)};
    (@emit $op:ident,$kind:expr,$out:ident,$key:ident,$value:expr)=>{$out.$op($key,$value)};
}
#[macro_export]
macro_rules! text_output {
    ($($body:tt)*) => {$crate::output!(text,$($body)*)};
}
/// Define the complete inputs to a page's structure. The expression can only
/// borrow model fields through the sources listed here.
#[macro_export]
macro_rules! layout_inputs {
    ([$($inputs:tt)*], $value:expr) => {
        $crate::output!(@bind layout, (), __inputs, [], [], [$($inputs)*,], [$value])
    };
}

pub struct LayoutInputs<S> {
    mask: u32,
    evaluate: fn(OutputInputs<'_>) -> Result<S, BuildError>,
}
impl<S> LayoutInputs<S> {
    pub const fn mask(&self) -> u32 {
        self.mask
    }
    #[doc(hidden)]
    pub fn evaluate(&self, inputs: OutputInputs<'_>) -> Result<S, BuildError> {
        (self.evaluate)(inputs)
    }
    #[doc(hidden)]
    pub const fn new(mask: u32, evaluate: fn(OutputInputs<'_>) -> Result<S, BuildError>) -> Self {
        Self { mask, evaluate }
    }
}

enum LayoutState<M, S> {
    Model(fn(&M) -> S),
    Inputs(LayoutInputs<S>),
}

type Reader<M> = for<'a> fn(&'a M, Source) -> Option<SourceValue<'a>>;
type Build<S> = fn(&S, OutputValues<'_>, &mut ViewBuilder<'_>) -> Result<(), BuildError>;

/// Theme dependencies and mount code compiled in the scope of the page declaration.
#[doc(hidden)]
pub struct PageMount<S> {
    pub scope: u8,
    pub selection: LayoutInputs<S>,
    /// A theme constructed from model data has no comparable preset identity.
    pub computed: bool,
    pub build: Build<S>,
}

enum Layout<M, S> {
    Projected(Build<S>),
    Fixed {
        page: &'static dyn crate::view::MountFixedPage,
        theme: fn(&S) -> &dyn crate::props::PageTheme,
    },
    DeclaredFixed {
        page: &'static dyn crate::view::MountFixedPage,
        scope: u8,
        computed: bool,
        build: Build<S>,
    },
    Model(Build<M>),
    Dynamic {
        scope: u8,
        structural: u32,
        build: Build<M>,
    },
    Pages {
        active: fn(&M) -> u8,
        mounted: fn(&S) -> u8,
        build: Build<M>,
    },
}

pub struct OutputView<M, S> {
    state: LayoutState<M, S>,
    pub read: Reader<M>,
    layout: Layout<M, S>,
}
impl<M, S> OutputView<M, S> {
    /// Select a theme once per full mount. Explicit properties and bound
    /// outputs take precedence. Select `&()` for native, unthemed defaults.
    pub const fn fixed<const N: usize, const B: usize, const W: usize, const R: usize>(
        inputs: LayoutInputs<S>,
        read: Reader<M>,
        page: &'static crate::view::FixedPage<N, B, W, R>,
        theme: fn(&S) -> &dyn crate::props::PageTheme,
    ) -> Self {
        Self {
            state: LayoutState::Inputs(inputs),
            read,
            layout: Layout::Fixed { page, theme },
        }
    }

    #[doc(hidden)]
    pub const fn declared_fixed<const N: usize, const B: usize, const W: usize, const R: usize>(
        read: Reader<M>,
        page: &'static crate::view::FixedPage<N, B, W, R>,
        mount: PageMount<S>,
    ) -> Self {
        Self {
            state: LayoutState::Inputs(mount.selection),
            read,
            layout: Layout::DeclaredFixed {
                page,
                scope: mount.scope,
                computed: mount.computed,
                build: mount.build,
            },
        }
    }

    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    pub(crate) fn is_fixed(&self) -> bool {
        matches!(
            self.layout,
            Layout::Fixed { .. } | Layout::DeclaredFixed { .. }
        )
    }

    /// A projection with arbitrary access to the model is checked on each update.
    pub const fn new(state: fn(&M) -> S, read: Reader<M>, layout: Build<S>) -> Self {
        Self {
            state: LayoutState::Model(state),
            read,
            layout: Layout::Projected(layout),
        }
    }

    /// A typed field update skips the projection when its sources are disjoint.
    pub const fn tracked(inputs: LayoutInputs<S>, read: Reader<M>, layout: Build<S>) -> Self {
        Self {
            state: LayoutState::Inputs(inputs),
            read,
            layout: Layout::Projected(layout),
        }
    }

    #[doc(hidden)]
    pub fn active_scope(&self, model: &M) -> u8 {
        match self.layout {
            Layout::Pages { active, .. } => active(model),
            Layout::DeclaredFixed { scope, .. } => scope,
            Layout::Dynamic { scope, .. } => scope,
            _ => 0,
        }
    }
    fn state(&self, model: &M) -> Result<S, BuildError> {
        match &self.state {
            LayoutState::Model(project) => Ok(project(model)),
            LayoutState::Inputs(inputs) => {
                let read = |source| (self.read)(model, source);
                (inputs.evaluate)(OutputInputs(
                    OutputValues::in_page(&read, self.active_scope(model)),
                    0,
                ))
            }
        }
    }

    // The engine calls this with the App's constant plan. Keep the disjoint-mask
    // fast path specialized even in size-optimized firmware builds.
    #[doc(hidden)]
    #[inline(always)]
    pub fn preserves_layout(&self, previous: &S, model: &M, change: Change) -> bool
    where
        S: PartialEq,
    {
        if let Layout::Dynamic { structural, .. } = self.layout {
            return matches!(change, Change::Sources(mask) if mask & structural == 0);
        }
        if matches!(self.layout, Layout::Model(_)) {
            return matches!(change, Change::Sources(_));
        }
        if let Layout::Pages {
            active, mounted, ..
        } = self.layout
            && active(model) != mounted(previous)
        {
            return false;
        }
        if let (LayoutState::Inputs(inputs), Change::Sources(mask)) = (&self.state, change)
            && inputs.mask & mask == 0
        {
            return true;
        }
        !matches!(self.layout, Layout::DeclaredFixed { computed: true, .. })
            && self.state(model).is_ok_and(|next| &next == previous)
    }
}
impl<M: PageSources> OutputView<M, (u8, M::Structure)> {
    /// Remount on navigation or a change to the registered structural
    /// projection. Unregistered structural edits must return `Change::View`.
    pub const fn pages(read: Reader<M>, build: Build<M>) -> Self {
        Self {
            state: LayoutState::Inputs(LayoutInputs::new(M::LAYOUT.mask(), |inputs| {
                Ok((inputs.0.1, M::LAYOUT.evaluate(inputs)?))
            })),
            read,
            layout: Layout::Pages {
                active: M::active_page,
                mounted: |state| state.0,
                build,
            },
        }
    }
}
impl<M> OutputView<M, ()> {
    /// A generated dynamic page. Its mount-time readers invalidate structure;
    /// all other sources can be routed directly to the mounted outputs.
    #[doc(hidden)]
    pub const fn dynamic_page(
        scope: u8,
        structural: u32,
        read: Reader<M>,
        build: Build<M>,
    ) -> Self {
        Self {
            state: LayoutState::Model(|_| ()),
            read,
            layout: Layout::Dynamic {
                scope,
                structural,
                build,
            },
        }
    }
    /// Build from a borrowed model without retaining a second copy of application state.
    /// Return a field change only when all structural and unbound readers are unaffected.
    /// Return `Change::View` for navigation, unknown dependencies or structural edits.
    pub const fn model(read: Reader<M>, build: Build<M>) -> Self {
        Self {
            state: LayoutState::Model(|_| ()),
            read,
            layout: Layout::Model(build),
        }
    }
}

struct Declared<'a, A: ?Sized, M, S> {
    app: PhantomData<fn() -> *const A>,
    model: &'a M,
    state: Result<S, BuildError>,
    plan: Option<OutputView<M, S>>,
}
pub(crate) fn declared_view<A: crate::view::App + ?Sized>(
    model: &A::Model,
) -> impl Scene<A::ViewState> {
    let plan = A::OUTPUT_VIEW;
    Declared {
        app: PhantomData::<fn() -> *const A>,
        model,
        state: plan
            .as_ref()
            .ok_or(BuildError::NoRoot)
            .and_then(|p| p.state(model)),
        plan,
    }
}
impl<A: ?Sized, M, S> Scene<S> for Declared<'_, A, M, S> {
    fn output_owner(&self) -> Option<core::any::TypeId> {
        Some(crate::scene::app_owner::<A>())
    }
    fn layout_state(&self) -> Option<&S> {
        // Computed themes have neither a comparable preset nor a change mask
        // in the non-routed fallback.
        #[cfg(not(liuli_output_routes))]
        if self.plan.as_ref().is_some_and(|p| {
            matches!(
                p.layout,
                Layout::DeclaredFixed { computed: true, .. }
                    | Layout::Dynamic {
                        structural: 1..,
                        ..
                    }
            )
        }) {
            return None;
        }
        self.state.as_ref().ok()
    }
    fn template(&self) -> usize {
        self.plan.as_ref().map_or(0, |p| match p.layout {
            Layout::Projected(f) => f as usize,
            Layout::Fixed { page, .. } | Layout::DeclaredFixed { page, .. } => {
                page as *const _ as *const () as usize
            }
            Layout::Model(f)
            | Layout::Pages { build: f, .. }
            | Layout::Dynamic { build: f, .. } => f as usize,
        })
    }
    fn build(self, out: &mut ViewBuilder<'_>) -> Result<(), BuildError> {
        let plan = self.plan.ok_or(BuildError::NoRoot)?;
        let state = self.state?;
        let read = |s| (plan.read)(self.model, s);
        // The planner deliberately mounts alternatives which differ from the
        // active model page. Qualified reads resolve the chosen alternative.
        let page = if matches!(plan.layout, Layout::Pages { .. }) && out.planning() {
            u8::MAX
        } else {
            plan.active_scope(self.model)
        };
        let values = OutputValues::in_page(&read, page);
        match plan.layout {
            Layout::Projected(build) => build(&state, values, out),
            Layout::Fixed { page, theme } => page.mount(values, out, theme(&state)),
            Layout::DeclaredFixed { build, .. } => build(&state, values, out),
            Layout::Model(build) | Layout::Pages { build, .. } | Layout::Dynamic { build, .. } => {
                build(self.model, values, out)
            }
        }
    }
}

/// Dispatch a batch in declaration order. Fixed pages provide subscriber rows
/// from Flash. Dynamic pages provide the rows of their currently mounted leaves.
/// Interaction changes can also select outputs independently of model fields.
#[doc(hidden)]
pub fn visit_subscribers<'a>(
    bindings: usize,
    changed: u32,
    interaction: &[u32],
    subscribers: impl Fn(usize) -> Option<&'a [u32]>,
    mut visit: impl FnMut(usize) -> Result<(), BuildError>,
) -> Result<(), BuildError> {
    for word in 0..bindings.div_ceil(32) {
        let mut selected = interaction.get(word).copied().unwrap_or(0);
        for field in bits(changed) {
            let row = subscribers(field).ok_or(BuildError::InvalidKind)?;
            selected |= row[word];
        }
        for bit in bits(selected) {
            visit(word * 32 + bit)?;
        }
    }
    Ok(())
}

/// Visit the enabled source or subscriber slots in declaration order.
#[doc(hidden)]
pub fn bits(mut mask: u32) -> impl Iterator<Item = usize> {
    core::iter::from_fn(move || {
        if mask == 0 {
            return None;
        }
        let index = mask.trailing_zeros();
        mask &= mask - 1;
        Some(index as usize)
    })
}
