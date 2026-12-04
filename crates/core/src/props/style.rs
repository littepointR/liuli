//! Mutable appearance of a fixed-page declaration during a full mount.
use super::{Button, Container, Control, TextControl};
#[cfg(feature = "output-routing")]
use super::{Column, Label, Root, Slider};
use crate::geometry::Rgb565;
use crate::view::{EdgeInsets, FontId, Length, NodeProps};
use core::marker::PhantomData;

#[cfg(feature = "output-routing")]
use crate::view::NodeKind;

/// A style callback can change the appearance supported by the current widget.
/// The key still distinguishes multiple widgets of the same kind. Content, numeric
/// bounds and input behavior are set by the declaration.
///
/// ```compile_fail
/// use liuli_core::props::{Slider, Style};
/// fn style(slider: &mut Style<'_, Slider>) {
///     slider.range(0, 10, 1);
/// }
/// ```
#[cfg(feature = "output-routing")]
#[non_exhaustive]
pub enum PageStyle<'a> {
    Root(Style<'a, Root>),
    Column(Style<'a, Column>),
    Button(Style<'a, Button>),
    Label(Style<'a, Label>),
    Slider(Style<'a, Slider>),
    /// Low-level nodes can change their surface colors and size during a mount.
    Other(NodeKind, Style<'a, NodeKind>),
}

#[cfg(feature = "output-routing")]
impl<'a> PageStyle<'a> {
    pub(crate) fn new(kind: NodeKind, props: &'a mut NodeProps) -> Self {
        match kind {
            NodeKind::Root => Self::Root(Style::new(props)),
            NodeKind::Column => Self::Column(Style::new(props)),
            NodeKind::Button => Self::Button(Style::new(props)),
            NodeKind::Label => Self::Label(Style::new(props)),
            NodeKind::Slider => Self::Slider(Style::new(props)),
            kind => Self::Other(kind, Style::new(props)),
        }
    }
}

/// A borrowed style change. The declaration keeps ownership of content and bindings.
pub struct Style<'a, W> {
    props: &'a mut NodeProps,
    marker: PhantomData<W>,
}
impl<'a, W> Style<'a, W> {
    pub(super) fn new(props: &'a mut NodeProps) -> Self {
        Self {
            props,
            marker: PhantomData,
        }
    }
    pub fn size(&mut self, width: Length, height: Length) {
        self.props.width = width;
        self.props.height = height;
    }
    pub fn bg(&mut self, color: Rgb565) {
        self.props.bg = Some(color);
    }
}
impl<W: Container> Style<'_, W> {
    pub fn padding(&mut self, padding: EdgeInsets) {
        self.props.padding = padding;
    }
}
impl<W: Control> Style<'_, W> {
    pub fn fg(&mut self, color: Rgb565) {
        self.props.fg = color;
    }
    pub fn accent(&mut self, color: Rgb565) {
        self.props.accent = color;
    }
}
#[cfg(feature = "output-routing")]
impl Style<'_, NodeKind> {
    pub fn fg(&mut self, color: Rgb565) {
        self.props.fg = color;
    }
    pub fn accent(&mut self, color: Rgb565) {
        self.props.accent = color;
    }
}
impl<W: TextControl> Style<'_, W> {
    pub fn font(&mut self, font: FontId) {
        self.props.font = font;
    }
}
impl Style<'_, Button> {
    pub fn enabled(&self) -> bool {
        self.props.enabled
    }
}

impl<W: Control> Style<'_, W> {
    /// Copy appearance properties from a low-level theme preset into this typed control [`Style`].
    /// Content, input policy, bindings and layout position belong to the declaration.
    #[inline]
    pub fn apply_appearance(&mut self, preset: &NodeProps) {
        preset.apply_appearance(self);
    }
}

impl NodeProps {
    /// Copy appearance properties from a low-level theme preset into a typed control [`Style`].
    /// Content, input policy, bindings and layout position belong to the declaration.
    #[inline]
    pub fn apply_appearance<W: Control>(&self, target: &mut Style<'_, W>) {
        macro_rules! copy_fields {
            ($($field:ident),+ $(,)?) => { $(target.props.$field = self.$field;)+ };
        }
        copy_fields!(
            width,
            height,
            padding,
            fg,
            bg,
            accent,
            focus_color,
            focus_ring,
            overlay_color,
            border_color,
            border_width,
            radius,
            smooth_corners,
            press_feedback,
            font,
            wrap,
            text_gamma,
            subpixel,
            letter_spacing,
            line_spacing,
            monochrome,
            parts,
            style_source,
            motion_state,
            motion_ms,
            motion_curve,
            state_motion_mask,
            anim_easing,
        );
    }
}
