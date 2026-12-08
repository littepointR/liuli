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

/// Typography requested from the current theme by a label.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LabelVariant {
    #[default]
    Paragraph,
    Title,
    Caption,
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
    /// Shared motion defaults, including the user's reduced-motion preference.
    fn transition_defaults(&self) -> Option<crate::view::TransitionDefaults> {
        None
    }
    fn defaults(&self, control: PageControl) -> Option<NodeProps>;
    fn label_defaults(&self, _variant: LabelVariant) -> Option<NodeProps> {
        self.defaults(PageControl::Label)
    }
    fn native_defaults(&self, _kind: NodeKind) -> Option<NodeProps> {
        None
    }
}

impl PageTheme for () {
    fn defaults(&self, _: PageControl) -> Option<NodeProps> {
        None
    }
}

// Only construction needs to distinguish an absent property from an explicit
// default such as padding(0). Fixed pages project this metadata from ROM.
#[derive(Clone, Copy)]
pub struct Appearance {
    pub(crate) fields: u32,
    pub(crate) variant: ButtonVariant,
    pub(crate) label_variant: LabelVariant,
}

impl Appearance {
    pub(crate) const EMPTY: Self = Self {
        fields: 0,
        variant: ButtonVariant::Surface,
        label_variant: LabelVariant::Paragraph,
    };
    pub(crate) const RESOLVED: u32 = 1 << 15;
    pub const LABEL_ALIGN: u32 = 1 << 31;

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
            _ => {
                if let Some(defaults) = theme.native_defaults(kind) {
                    self.inherit(props, &defaults);
                    self.fields |= Self::RESOLVED;
                }
                return;
            }
        };
        let defaults = if control == PageControl::Label {
            theme.label_defaults(self.label_variant)
        } else {
            theme.defaults(control)
        };
        if let Some(defaults) = defaults {
            if control == PageControl::Label && self.fields & Self::LABEL_ALIGN == 0 {
                props.align_cross = defaults.align_cross;
            }
            self.inherit(props, &defaults);
            self.fields |= Self::RESOLVED;
        }
    }
}

macro_rules! appearance_fields {
    ($($flag:ident = $bit:literal: $($field:ident),+;)*) => {
        impl Appearance {
            $(pub const $flag: u32 = 1 << $bit;)*

            fn inherit(self, props: &mut NodeProps, defaults: &NodeProps) {
                $(if self.fields & Self::$flag == 0 {
                    $(props.$field = defaults.$field;)+
                })*
                props.parts = defaults.parts.merge(props.parts);
                if self.fields & Self::SOURCE == 0 {
                    props.style_source = crate::style_source::StyleSource {
                        #[cfg(feature = "inspector")]
                        declaration: props.style_source.declaration.or(defaults.style_source.declaration),
                        ..defaults.style_source
                    };
                }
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
    BORDER_COLOR = 6: border_color;
    RADIUS = 7: radius;
    SMOOTH = 8: smooth_corners;
    FONT = 9: font;
    WRAP = 10: wrap;
    ELLIPSIS = 11: ellipsis;
    MAX_LINES = 12: max_lines;
    FOCUS_COLOR = 13: focus_color;
    MONO = 14: monochrome;
    GEOMETRY = 16: geometry;
    OVERLAY = 17: overlay_color;
    PRESS = 18: press_feedback;
    GAMMA = 19: text_gamma;
    SUBPIXEL = 20: subpixel;
    LINE = 21: line_spacing;
    LETTER = 22: letter_spacing;
    MOTION_STATE = 23: motion_state;
    MOTION_MS = 24: motion_ms;
    MOTION_CURVE = 25: motion_curve;
    MOTION_MASK = 26: state_motion_mask;
    EASING = 27: anim_easing;
    BORDER_WIDTH = 29: border_width;
    FOCUS_RING = 30: focus_ring;
}
impl Appearance {
    pub const SOURCE: u32 = 1 << 28;
    pub const BORDER: u32 = Self::BORDER_COLOR | Self::BORDER_WIDTH;
    pub const FOCUS: u32 = Self::FOCUS_COLOR | Self::FOCUS_RING;
}
