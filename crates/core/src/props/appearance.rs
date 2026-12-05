use crate::view::{NodeKind, NodeProps};

/// The button's intent. The active theme supplies its appearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    #[default]
    Surface,
    Primary,
    Secondary,
    Outline,
    Ghost,
    Danger,
}

impl ButtonVariant {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Surface => "surface",
            Self::Primary => "primary",
            Self::Secondary => "secondary",
            Self::Outline => "outline",
            Self::Ghost => "ghost",
            Self::Danger => "danger",
        }
    }
}

/// A typed control requesting defaults from the current page theme.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PageControl {
    Root,
    Column,
    Button {
        variant: ButtonVariant,
        enabled: bool,
    },
    Label,
    Slider,
}

/// Supplies appearance defaults only. The declaration owns content, input and bindings.
pub trait PageTheme {
    fn defaults(&self, control: PageControl) -> Option<NodeProps>;
}

impl PageTheme for () {
    fn defaults(&self, _: PageControl) -> Option<NodeProps> {
        None
    }
}

// Only construction needs to distinguish an absent property from an explicit
// default such as padding(0). Fixed pages project this metadata from ROM.
#[derive(Clone, Copy)]
pub(crate) struct Appearance {
    pub(crate) fields: u16,
    pub(crate) variant: ButtonVariant,
}

impl Appearance {
    pub(crate) const EMPTY: Self = Self {
        fields: 0,
        variant: ButtonVariant::Surface,
    };
    pub(crate) const RESOLVED: u16 = 1 << 15;

    #[inline]
    pub(crate) fn apply(
        &mut self,
        kind: NodeKind,
        props: &mut NodeProps,
        theme: &(impl PageTheme + ?Sized),
    ) {
        if self.fields & Self::RESOLVED != 0 {
            return;
        }
        let control = match kind {
            NodeKind::Root => PageControl::Root,
            NodeKind::Column => PageControl::Column,
            NodeKind::Button => PageControl::Button {
                variant: self.variant,
                enabled: props.enabled,
            },
            NodeKind::Label => PageControl::Label,
            NodeKind::Slider => PageControl::Slider,
            _ => return,
        };
        if let Some(defaults) = theme.defaults(control) {
            self.inherit(props, &defaults);
            self.fields |= Self::RESOLVED;
        }
    }
}

macro_rules! appearance_fields {
    ($($flag:ident = $bit:literal: $($field:ident),+;)*) => {
        impl Appearance {
            $(pub(crate) const $flag: u16 = 1 << $bit;)*

            fn inherit(self, props: &mut NodeProps, defaults: &NodeProps) {
                $(if self.fields & Self::$flag == 0 {
                    $(props.$field = defaults.$field;)+
                })*
                props.parts = defaults.parts.merge(props.parts);
                props.geometry = defaults.geometry;
                props.style_source = crate::style_source::StyleSource {
                    #[cfg(feature = "inspector")]
                    declaration: props.style_source.declaration.or(defaults.style_source.declaration),
                    ..defaults.style_source
                };
                props.overlay_color = defaults.overlay_color;
                props.press_feedback = defaults.press_feedback;
                props.text_gamma = defaults.text_gamma;
                props.subpixel = defaults.subpixel;
                props.line_spacing = defaults.line_spacing;
                props.letter_spacing = defaults.letter_spacing;
                props.motion_state = defaults.motion_state;
                props.motion_ms = defaults.motion_ms;
                props.motion_curve = defaults.motion_curve;
                props.state_motion_mask = defaults.state_motion_mask;
                props.anim_easing = defaults.anim_easing;
            }
        }
    };
}

appearance_fields! {
    WIDTH = 0: width;
    HEIGHT = 1: height;
    PADDING = 2: padding;
    BG = 3: bg;
    FG = 4: fg;
    ACCENT = 5: accent;
    BORDER = 6: border_color, border_width;
    RADIUS = 7: radius;
    SMOOTH = 8: smooth_corners;
    FONT = 9: font;
    WRAP = 10: wrap;
    ELLIPSIS = 11: ellipsis;
    MAX_LINES = 12: max_lines;
    FOCUS = 13: focus_color, focus_ring;
    MONO = 14: monochrome;
}
