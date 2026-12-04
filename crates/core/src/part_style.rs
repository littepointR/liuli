use crate::capacity::{BuildError, MAX_NODES};
use crate::geometry::{Rect, Rgb565, Size};
use crate::view::Key;

/// Maximum distinct part styles per scene. Identical styles share one entry.
pub use crate::capacity::MAX_PART_STYLES;
const _: () = assert!(MAX_NODES < crate::capacity::RawSlot::MAX as usize);

/// Maximum per-node layout offsets / custom revisions per scene graph.
pub use crate::capacity::MAX_LAYOUT_EXTRAS;

/// Placement relative to an anchor widget's screen bounds for portal overlays.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum AnchorPlacement {
    #[default]
    BottomStart = 0,
    BottomEnd = 1,
    TopStart = 2,
    TopEnd = 3,
    RightStart = 4,
    LeftStart = 5,
    Center = 6,
}

impl AnchorPlacement {
    #[inline]
    pub const fn from_raw(raw: u8) -> Self {
        match raw & 0x07 {
            1 => Self::BottomEnd,
            2 => Self::TopStart,
            3 => Self::TopEnd,
            4 => Self::RightStart,
            5 => Self::LeftStart,
            6 => Self::Center,
            _ => Self::BottomStart,
        }
    }
}

/// Positioning contract for a portal overlay attached to an in-tree target widget.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct AnchorSpec {
    pub target: Key,
    pub placement: AnchorPlacement,
    pub gap: i8,
    pub flip: bool,
    pub clamp_to_screen: bool,
}

impl AnchorSpec {
    #[inline]
    pub const fn new(target: Key, placement: AnchorPlacement) -> Self {
        Self {
            target,
            placement,
            gap: 4,
            flip: true,
            clamp_to_screen: true,
        }
    }
}

const BINDING_BYTES: usize = match MAX_PART_STYLES {
    0 => 0,
    1..=15 => MAX_NODES.div_ceil(2),
    _ => MAX_NODES,
};
/// Logical sub-parts of built-in widgets that can be styled independently.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum WidgetPart {
    #[default]
    Main = 0,
    Track = 1,
    Indicator = 2,
    Knob = 3,
    Content = 4,
    FocusRing = 5,
    Icon = 6,
    Background = 7,
    Foreground = 8,
    Custom(u32),
}

/// The selection decoration occupies the control or follows its measured content.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub enum IndicatorSpan {
    #[default]
    Control,
    Content,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub enum IndicatorShape {
    #[default]
    Bottom,
    Top,
    Fill,
    /// Post-children pixel XOR inversion (`INVERT_ALPHA`), inverting underlying glyphs in place.
    Invert,
    Hidden,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub enum IndicatorMotion {
    #[default]
    Reveal,
    Fade,
    Slide,
    Instant,
}

/// Paint geometry only. Neither sizing nor hit testing uses the decoration.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct IndicatorLayout {
    pub shape: IndicatorShape,
    pub span: IndicatorSpan,
    pub thickness: u8,
    pub edge_offset: u8,
}

impl IndicatorLayout {
    pub const UNDERLINE: Self = Self {
        shape: IndicatorShape::Bottom,
        span: IndicatorSpan::Control,
        thickness: 3,
        edge_offset: 0,
    };

    /// Both rectangles use the same coordinate space. Insets reduce the horizontal span.
    pub fn bounds(self, control: Rect, content: Rect, inset: u8) -> Rect {
        let span = match self.span {
            IndicatorSpan::Control => control,
            IndicatorSpan::Content => content.intersect(control),
        };
        let area =
            Rect::new(span.x, control.y, span.w, control.h).inset(inset.into(), 0, inset.into(), 0);
        let offset = u32::from(self.edge_offset).min(area.h);
        let h = u32::from(self.thickness).min(area.h - offset);
        match self.shape {
            IndicatorShape::Top => Rect::new(area.x, area.y + offset as i32, area.w, h),
            IndicatorShape::Bottom => Rect::new(
                area.x,
                (area.bottom64() - i64::from(h + offset)) as i32,
                area.w,
                h,
            ),
            IndicatorShape::Fill | IndicatorShape::Invert => area.inset(0, offset, 0, offset),
            IndicatorShape::Hidden => Rect::ZERO,
        }
    }
}

/// Interactive visual state flags for state-aware styling.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(transparent)]
pub struct VisualState(pub u8);

impl VisualState {
    pub const NORMAL: Self = Self(0);
    pub const PRESSED: Self = Self(1 << 0);
    pub const FOCUSED: Self = Self(1 << 1);
    pub const EDITING: Self = Self(1 << 2);
    pub const CHECKED: Self = Self(1 << 3);
    pub const DISABLED: Self = Self(1 << 4);
    pub const HOVERED: Self = Self(1 << 5);

    #[inline]
    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }
}

/// Extensible measure/layout/paint/pointer behavior bundle attached via `WidgetGeometry::with_behavior` or `WidgetPartStyle::with_behavior`.
#[derive(Copy, Clone, Debug)]
pub struct WidgetBehavior {
    pub measure: Option<
        fn(
            &crate::view::StoredProps,
            PartMetrics,
            crate::view::FontId,
            Size,
            &dyn crate::layout::TextMeasurer,
        ) -> Size,
    >,
    pub layout: Option<fn(&crate::view::StoredProps, &[Size], Size, &mut [Rect]) -> Size>,
    pub paint: Option<
        fn(
            &crate::view::StoredProps,
            crate::paint::PaintState,
            &mut crate::paint::WidgetCanvas<'_>,
        ) -> Result<crate::paint::PaintOverride, BuildError>,
    >,
    pub on_pointer: Option<
        fn(
            &crate::view::StoredProps,
            crate::input::PointerEvent,
        ) -> Option<crate::input::ActionKind>,
    >,
}
impl WidgetBehavior {
    pub const EMPTY: Self = Self {
        measure: None,
        layout: None,
        paint: None,
        on_pointer: None,
    };

    #[inline]
    pub const fn with_measure(
        mut self,
        measure: fn(
            &crate::view::StoredProps,
            PartMetrics,
            crate::view::FontId,
            Size,
            &dyn crate::layout::TextMeasurer,
        ) -> Size,
    ) -> Self {
        self.measure = Some(measure);
        self
    }

    #[inline]
    pub const fn with_layout(
        mut self,
        layout: fn(&crate::view::StoredProps, &[Size], Size, &mut [Rect]) -> Size,
    ) -> Self {
        self.layout = Some(layout);
        self
    }

    #[inline]
    pub const fn with_paint(
        mut self,
        paint: fn(
            &crate::view::StoredProps,
            crate::paint::PaintState,
            &mut crate::paint::WidgetCanvas<'_>,
        ) -> Result<crate::paint::PaintOverride, BuildError>,
    ) -> Self {
        self.paint = Some(paint);
        self
    }

    #[inline]
    pub const fn with_on_pointer(
        mut self,
        on_pointer: fn(
            &crate::view::StoredProps,
            crate::input::PointerEvent,
        ) -> Option<crate::input::ActionKind>,
    ) -> Self {
        self.on_pointer = Some(on_pointer);
        self
    }
}
impl Default for WidgetBehavior {
    fn default() -> Self {
        Self::EMPTY
    }
}
impl PartialEq for WidgetBehavior {
    fn eq(&self, rhs: &Self) -> bool {
        self.measure.map(|f| f as usize) == rhs.measure.map(|f| f as usize)
            && self.layout.map(|f| f as usize) == rhs.layout.map(|f| f as usize)
            && self.paint.map(|f| f as usize) == rhs.paint.map(|f| f as usize)
            && self.on_pointer.map(|f| f as usize) == rhs.on_pointer.map(|f| f as usize)
    }
}
impl Eq for WidgetBehavior {}

#[inline]
pub fn effective_behavior<const N: usize>(
    props: &crate::view::PackedProps<N>,
    part: &WidgetPartStyle,
) -> Option<&'static WidgetBehavior> {
    #[cfg(feature = "part-painters")]
    if let Some(behavior) = part.behavior() {
        return Some(behavior);
    }
    #[cfg(not(feature = "part-painters"))]
    let _ = part;
    #[cfg(feature = "widget-behaviors")]
    {
        props.geometry.and_then(|g| g.behavior)
    }
    #[cfg(not(feature = "widget-behaviors"))]
    {
        let _ = props;
        None
    }
}

/// Icon placement inside `NodeKind::Button`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum IconPosition {
    #[default]
    Left = 0,
    Right = 1,
    Top = 2,
    Bottom = 3,
    Leading = 4,
    Trailing = 5,
}

impl IconPosition {
    #[inline]
    pub const fn resolve(self, rtl: bool) -> Self {
        match self {
            Self::Leading => {
                if rtl {
                    Self::Right
                } else {
                    Self::Left
                }
            }
            Self::Trailing => {
                if rtl {
                    Self::Left
                } else {
                    Self::Right
                }
            }
            other => other,
        }
    }
}

/// Resolved icon metrics shared by text controls during measurement and paint.
#[derive(Copy, Clone)]
pub(crate) struct ContentIcon {
    pub size: u32,
    pub gap: u32,
    pub position: IconPosition,
}

impl ContentIcon {
    #[inline]
    pub fn for_button_or_tab(
        node: crate::view::NodeKind,
        icon: crate::view::IconKind,
        part: &WidgetPartStyle,
        width: u32,
        rtl: bool,
    ) -> Option<Self> {
        if crate::capacity::BUTTON_OR_TAB_ICONS && crate::capacity::has_content_icon(node) {
            Self::resolve(icon, part, width, rtl)
        } else {
            None
        }
    }

    pub fn resolve(
        kind: crate::view::IconKind,
        part: &WidgetPartStyle,
        width: u32,
        rtl: bool,
    ) -> Option<Self> {
        if kind == crate::view::IconKind::None || !part.shows_icon_at_width(width) {
            return None;
        }
        Some(Self {
            size: part
                .icon_size()
                .map_or(crate::view::BUTTON_ICON_SIZE, u32::from),
            gap: part
                .icon_gap()
                .map_or(crate::view::BUTTON_ICON_GAP, u32::from),
            position: part
                .icon_pos()
                .unwrap_or(IconPosition::Leading)
                .resolve(rtl),
        })
    }

    pub fn horizontal(self) -> bool {
        matches!(self.position, IconPosition::Left | IconPosition::Right)
    }

    /// Constrain the glyph to the actual label, including tiny icon-only labels.
    pub fn fit(mut self, width: u32, height: u32) -> Self {
        self.size = self.size.min(width).min(height);
        self
    }

    pub fn split_label(self, inner: Rect, has_text: bool) -> (Rect, Rect) {
        let icon = self.fit(inner.w, inner.h);
        let size = icon.size;
        let dx = inner.w - size;
        let dy = inner.h - size;
        let space = size + icon.gap;
        let (x, y, text) = if !has_text {
            (dx / 2, dy / 2, Rect::ZERO)
        } else {
            match icon.position {
                IconPosition::Left => (0, dy / 2, inner.inset(space, 0, 0, 0)),
                IconPosition::Right => (dx, dy / 2, inner.inset(0, 0, space, 0)),
                IconPosition::Top => (dx / 2, 0, inner.inset(0, space, 0, 0)),
                IconPosition::Bottom => (dx / 2, dy, inner.inset(0, 0, 0, space)),
                IconPosition::Leading | IconPosition::Trailing => unreachable!(),
            }
        };
        (inner.inset(x, y, dx - x, dy - y), text)
    }
}

const HAS_TRACK_COLOR: u32 = 1 << 0;
const HAS_TRACK_BORDER_COLOR: u32 = 1 << 1;
const HAS_TRACK_BORDER_WIDTH: u32 = 1 << 2;
const HAS_TRACK_THICKNESS: u32 = 1 << 3;
const HAS_TRACK_RADIUS: u32 = 1 << 4;
const HAS_INDICATOR_COLOR: u32 = 1 << 5;
const HAS_INDICATOR_RADIUS: u32 = 1 << 6;
const HAS_INDICATOR_INSET: u32 = 1 << 7;
const HAS_KNOB_COLOR: u32 = 1 << 8;
const HAS_KNOB_BORDER_COLOR: u32 = 1 << 9;
const HAS_KNOB_BORDER_WIDTH: u32 = 1 << 10;
const HAS_KNOB_SIZE: u32 = 1 << 11;
const HAS_KNOB_RADIUS: u32 = 1 << 12;
const HAS_ICON_COLOR: u32 = 1 << 13;
const HAS_ICON_SIZE: u32 = 1 << 14;
const HAS_ICON_GAP: u32 = 1 << 15;
const HAS_ICON_POS: u32 = 1 << 16;
const HAS_PRESSED_BG: u32 = 1 << 17;
const HAS_PRESSED_FG: u32 = 1 << 18;
const HAS_FOCUSED_BORDER: u32 = 1 << 19;
const HAS_DISABLED_BG: u32 = 1 << 20;
const HAS_DISABLED_FG: u32 = 1 << 21;
const HAS_CHECKED_BG: u32 = 1 << 22;
const HAS_CHECKED_FG: u32 = 1 << 23;
const HAS_HIDE_SCROLLBAR: u32 = 1 << 24;
const HAS_SPARKLINE_WIDTH: u32 = 1 << 25;
const HAS_INDICATOR_LAYOUT: u32 = 1 << 26;
const HAS_INDICATOR_MOTION: u32 = 1 << 27;
#[cfg(feature = "surfaces")]
const HAS_CORNER_RADII: u32 = 1 << 29;
#[cfg(feature = "part-painters")]
const HAS_BEHAVIOR: u32 = 1 << 30;
#[cfg(feature = "interactions")]
const HAS_HOVERED_COLORS: u32 = 1 << 31;

/// Part dimensions available during intrinsic measurement. Paint-only properties
/// such as selection decorations cannot accidentally become layout dependencies.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct PartMetrics {
    pub icon_size: Option<u8>,
    pub icon_min_width: u8,
    pub icon_gap: Option<u8>,
    pub icon_position: Option<IconPosition>,
    pub knob_size: Option<(u8, u8)>,
    pub track_thickness: Option<u8>,
}

/// Custom icon renderer invoked for [`IconKind::Custom`](crate::view::IconKind::Custom) slots.
#[cfg(feature = "part-painters")]
#[derive(Copy, Clone, Debug)]
pub struct IconPainter(
    pub fn(Rect, Rgb565, &mut crate::paint::WidgetCanvas<'_>) -> Result<(), BuildError>,
);

#[cfg(feature = "part-painters")]
impl PartialEq for IconPainter {
    fn eq(&self, rhs: &Self) -> bool {
        (self.0 as usize) == (rhs.0 as usize)
    }
}

#[cfg(feature = "part-painters")]
impl Eq for IconPainter {}

/// Sparse per-part and per-state style overrides stored in static scene tables.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct WidgetPartStyle {
    pub present: u32,
    #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
    pub(crate) animation_tail: bool,
    #[cfg(feature = "part-painters")]
    painter: Option<&'static crate::paint::PartPainter>,
    #[cfg(feature = "part-painters")]
    icon_painter: Option<IconPainter>,
    #[cfg(feature = "part-painters")]
    behavior: Option<&'static WidgetBehavior>,
    pub track_color: Rgb565,
    pub track_border_color: Rgb565,
    pub indicator_color: Rgb565,
    pub knob_color: Rgb565,
    pub knob_border_color: Rgb565,
    pub icon_color: Rgb565,
    pub pressed_bg: Rgb565,
    pub pressed_fg: Rgb565,
    pub focused_border: Rgb565,
    pub disabled_bg: Rgb565,
    pub disabled_fg: Rgb565,
    pub checked_bg: Rgb565,
    pub checked_fg: Rgb565,
    #[cfg(feature = "interactions")]
    pub hovered_bg: Rgb565,
    #[cfg(feature = "interactions")]
    pub hovered_fg: Rgb565,
    #[cfg(feature = "interactions")]
    hovered_mask: u8,
    pub track_thickness: u8,
    pub track_radius: u8,
    pub track_border_width: u8,
    pub indicator_radius: u8,
    pub indicator_inset: u8,
    pub knob_width: u8,
    pub knob_height: u8,
    pub knob_radius: u8,
    pub knob_border_width: u8,
    pub icon_size: u8,
    icon_min_width: u8,
    pub icon_gap: u8,
    pub icon_pos: IconPosition,
    pub sparkline_width: u8,
    pub hide_scrollbar: bool,
    indicator_geometry: IndicatorLayout,
    pub indicator_transition: IndicatorMotion,
    #[cfg(feature = "surfaces")]
    corner_radii: [u8; 4],
    #[cfg(feature = "surfaces")]
    morph_flags: u8,
    #[cfg(feature = "surfaces")]
    pressed_radii: [u8; 4],
    #[cfg(feature = "surfaces")]
    checked_radii: [u8; 4],
}

impl Default for IndicatorLayout {
    fn default() -> Self {
        Self::UNDERLINE
    }
}

impl Default for WidgetPartStyle {
    fn default() -> Self {
        Self::ZERO
    }
}

#[cfg(all(
    not(feature = "part-painters"),
    not(feature = "surfaces"),
    not(feature = "interactions")
))]
const _: () = assert!(core::mem::size_of::<WidgetPartStyle>() <= 52);

impl WidgetPartStyle {
    pub const ZERO: Self = Self {
        present: 0,
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        animation_tail: false,
        #[cfg(feature = "part-painters")]
        painter: None,
        #[cfg(feature = "part-painters")]
        icon_painter: None,
        #[cfg(feature = "part-painters")]
        behavior: None,
        track_color: Rgb565::new(0, 0, 0),
        track_border_color: Rgb565::new(0, 0, 0),
        indicator_color: Rgb565::new(0, 0, 0),
        knob_color: Rgb565::new(0, 0, 0),
        knob_border_color: Rgb565::new(0, 0, 0),
        icon_color: Rgb565::new(0, 0, 0),
        pressed_bg: Rgb565::new(0, 0, 0),
        pressed_fg: Rgb565::new(0, 0, 0),
        focused_border: Rgb565::new(0, 0, 0),
        disabled_bg: Rgb565::new(0, 0, 0),
        disabled_fg: Rgb565::new(0, 0, 0),
        checked_bg: Rgb565::new(0, 0, 0),
        checked_fg: Rgb565::new(0, 0, 0),
        #[cfg(feature = "interactions")]
        hovered_bg: Rgb565::new(0, 0, 0),
        #[cfg(feature = "interactions")]
        hovered_fg: Rgb565::new(0, 0, 0),
        #[cfg(feature = "interactions")]
        hovered_mask: 0,
        track_thickness: 0,
        track_radius: 0,
        track_border_width: 0,
        indicator_radius: 0,
        indicator_inset: 0,
        knob_width: 0,
        knob_height: 0,
        knob_radius: 0,
        knob_border_width: 0,
        icon_size: 0,
        icon_min_width: 0,
        icon_gap: 0,
        icon_pos: IconPosition::Left,
        sparkline_width: 0,
        hide_scrollbar: false,
        indicator_geometry: IndicatorLayout {
            thickness: 0,
            ..IndicatorLayout::UNDERLINE
        },
        indicator_transition: IndicatorMotion::Reveal,
        #[cfg(feature = "surfaces")]
        corner_radii: [0; 4],
        #[cfg(feature = "surfaces")]
        morph_flags: 0,
        #[cfg(feature = "surfaces")]
        pressed_radii: [0; 4],
        #[cfg(feature = "surfaces")]
        checked_radii: [0; 4],
    };

    #[inline]
    pub const fn new() -> Self {
        Self::ZERO
    }

    #[cfg(feature = "surfaces")]
    #[inline]
    pub const fn with_corner_radii(mut self, radii: crate::composition::CornerRadii) -> Self {
        self.present |= HAS_CORNER_RADII;
        self.corner_radii = radii.to_array();
        self
    }

    #[inline]
    pub const fn corner_radii(&self) -> Option<crate::composition::CornerRadii> {
        #[cfg(feature = "surfaces")]
        if (self.present & HAS_CORNER_RADII) != 0 {
            return Some(crate::composition::CornerRadii::new(
                self.corner_radii[0],
                self.corner_radii[1],
                self.corner_radii[2],
                self.corner_radii[3],
            ));
        }
        None
    }

    #[cfg(feature = "surfaces")]
    #[inline]
    pub const fn with_pressed_radius(self, radius: u8) -> Self {
        self.with_pressed_radii(crate::composition::CornerRadii::uniform(radius))
    }

    #[cfg(feature = "surfaces")]
    #[inline]
    pub const fn with_pressed_radii(mut self, radii: crate::composition::CornerRadii) -> Self {
        self.morph_flags |= 1;
        self.pressed_radii = radii.to_array();
        self
    }

    #[cfg(feature = "surfaces")]
    #[inline]
    pub const fn with_checked_radius(self, radius: u8) -> Self {
        self.with_checked_radii(crate::composition::CornerRadii::uniform(radius))
    }

    #[cfg(feature = "surfaces")]
    #[inline]
    pub const fn with_checked_radii(mut self, radii: crate::composition::CornerRadii) -> Self {
        self.morph_flags |= 2;
        self.checked_radii = radii.to_array();
        self
    }

    #[inline]
    pub const fn pressed_radii(&self) -> Option<crate::composition::CornerRadii> {
        #[cfg(feature = "surfaces")]
        if (self.morph_flags & 1) != 0 {
            return Some(crate::composition::CornerRadii::new(
                self.pressed_radii[0],
                self.pressed_radii[1],
                self.pressed_radii[2],
                self.pressed_radii[3],
            ));
        }
        None
    }

    #[inline]
    pub const fn checked_radii(&self) -> Option<crate::composition::CornerRadii> {
        #[cfg(feature = "surfaces")]
        if (self.morph_flags & 2) != 0 {
            return Some(crate::composition::CornerRadii::new(
                self.checked_radii[0],
                self.checked_radii[1],
                self.checked_radii[2],
                self.checked_radii[3],
            ));
        }
        None
    }

    pub const fn with_indicator_layout(mut self, layout: IndicatorLayout) -> Self {
        self.present |= HAS_INDICATOR_LAYOUT;
        self.indicator_geometry = layout;
        self
    }

    pub const fn indicator_layout(&self) -> IndicatorLayout {
        if self.present & HAS_INDICATOR_LAYOUT != 0 {
            self.indicator_geometry
        } else {
            IndicatorLayout::UNDERLINE
        }
    }

    pub const fn with_indicator_motion(mut self, motion: IndicatorMotion) -> Self {
        self.present |= HAS_INDICATOR_MOTION;
        self.indicator_transition = motion;
        self
    }

    pub fn foreground(&self, state: VisualState, fallback: Rgb565) -> Rgb565 {
        self.state_color(
            state,
            self.disabled_fg(),
            self.pressed_fg(),
            self.hovered_fg(),
            self.checked_fg(),
        )
        .unwrap_or(fallback)
    }

    pub fn background(&self, state: VisualState) -> Option<Rgb565> {
        self.state_color(
            state,
            self.disabled_bg(),
            self.pressed_bg(),
            self.hovered_bg(),
            self.checked_bg(),
        )
    }

    fn state_color(
        &self,
        state: VisualState,
        disabled: Option<Rgb565>,
        pressed: Option<Rgb565>,
        hovered: Option<Rgb565>,
        checked: Option<Rgb565>,
    ) -> Option<Rgb565> {
        [
            (VisualState::DISABLED, disabled),
            (VisualState::PRESSED, pressed),
            (VisualState::HOVERED, hovered),
            (VisualState::CHECKED, checked),
        ]
        .into_iter()
        .find_map(|(flag, color)| color.filter(|_| state.contains(flag)))
    }

    #[cfg(feature = "interactions")]
    #[inline]
    pub const fn with_hovered_bg(mut self, color: Rgb565) -> Self {
        self.present |= HAS_HOVERED_COLORS;
        self.hovered_bg = color;
        self.hovered_mask |= 1;
        self
    }

    #[cfg(feature = "interactions")]
    #[inline]
    pub const fn with_hovered_fg(mut self, color: Rgb565) -> Self {
        self.present |= HAS_HOVERED_COLORS;
        self.hovered_fg = color;
        self.hovered_mask |= 2;
        self
    }

    #[inline]
    pub const fn hovered_bg(&self) -> Option<Rgb565> {
        #[cfg(feature = "interactions")]
        if (self.present & HAS_HOVERED_COLORS) != 0 && (self.hovered_mask & 1) != 0 {
            return Some(self.hovered_bg);
        }
        None
    }

    #[inline]
    pub const fn hovered_fg(&self) -> Option<Rgb565> {
        #[cfg(feature = "interactions")]
        if (self.present & HAS_HOVERED_COLORS) != 0 && (self.hovered_mask & 2) != 0 {
            return Some(self.hovered_fg);
        }
        None
    }

    #[inline]
    /// Install a static renderer shared by every instance using this style.
    #[cfg(feature = "part-painters")]
    pub const fn with_painter(
        mut self,
        painter: Option<&'static crate::paint::PartPainter>,
    ) -> Self {
        self.present |= 1 << 28;
        self.painter = painter;
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        {
            self.animation_tail = false;
        }
        self
    }
    /// Install a painter whose animation can append a final self-contained overlay.
    /// The host capacity planner uses this declaration to select the leaf-splice code.
    #[cfg(feature = "part-painters")]
    pub const fn with_animated_overlay_painter(
        self,
        painter: &'static crate::paint::PartPainter,
    ) -> Self {
        #[allow(unused_mut)]
        let mut style = self.with_painter(Some(painter));
        #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
        {
            style.animation_tail = true;
        }
        style
    }
    #[cfg(feature = "part-painters")]
    pub(crate) const fn painter(&self) -> Option<&'static crate::paint::PartPainter> {
        self.painter
    }

    /// Whether this style supplies a custom part painter.
    #[inline]
    pub const fn has_painter(&self) -> bool {
        #[cfg(feature = "part-painters")]
        {
            self.painter.is_some()
        }
        #[cfg(not(feature = "part-painters"))]
        {
            false
        }
    }

    #[cfg(feature = "part-painters")]
    #[inline]
    pub const fn with_icon_painter(mut self, icon_painter: IconPainter) -> Self {
        self.icon_painter = Some(icon_painter);
        self
    }

    #[cfg(feature = "part-painters")]
    #[inline]
    pub(crate) const fn icon_painter(&self) -> Option<IconPainter> {
        self.icon_painter
    }

    #[cfg(feature = "part-painters")]
    #[inline]
    pub const fn with_behavior(mut self, behavior: Option<&'static WidgetBehavior>) -> Self {
        self.present |= HAS_BEHAVIOR;
        self.behavior = behavior;
        self
    }

    #[cfg(feature = "part-painters")]
    #[inline]
    pub const fn behavior(&self) -> Option<&'static WidgetBehavior> {
        self.behavior
    }

    pub const fn is_empty(&self) -> bool {
        if self.icon_min_width != 0 {
            return false;
        }
        #[cfg(feature = "part-painters")]
        if self.icon_painter.is_some() {
            return false;
        }
        #[cfg(feature = "surfaces")]
        {
            self.present == 0 && self.morph_flags == 0
        }
        #[cfg(not(feature = "surfaces"))]
        {
            self.present == 0
        }
    }

    pub const fn metrics(&self) -> PartMetrics {
        PartMetrics {
            icon_size: self.icon_size(),
            icon_min_width: self.icon_min_width,
            icon_gap: self.icon_gap(),
            icon_position: self.icon_pos(),
            knob_size: self.knob_size(),
            track_thickness: self.track_thickness(),
        }
    }

    #[inline]
    pub const fn affects_button_measure(&self, other: &Self) -> bool {
        let m = HAS_ICON_SIZE | HAS_ICON_GAP | HAS_ICON_POS;
        if self.icon_min_width != other.icon_min_width || (self.present & m) != (other.present & m)
        {
            return true;
        }
        ((self.present & HAS_ICON_SIZE) != 0 && self.icon_size != other.icon_size)
            || ((self.present & HAS_ICON_GAP) != 0 && self.icon_gap != other.icon_gap)
            || ((self.present & HAS_ICON_POS) != 0
                && (self.icon_pos as u8) != (other.icon_pos as u8))
    }

    #[inline]
    pub const fn with_track_color(mut self, color: Rgb565) -> Self {
        self.present |= HAS_TRACK_COLOR;
        self.track_color = color;
        self
    }

    #[inline]
    pub const fn with_track_border(mut self, color: Rgb565, width: u8) -> Self {
        self.present |= HAS_TRACK_BORDER_COLOR | HAS_TRACK_BORDER_WIDTH;
        self.track_border_color = color;
        self.track_border_width = width;
        self
    }

    #[inline]
    pub const fn with_track_size(mut self, thickness: u8) -> Self {
        self.present |= HAS_TRACK_THICKNESS;
        self.track_thickness = thickness;
        self
    }

    #[inline]
    pub const fn with_track_radius(mut self, radius: u8) -> Self {
        self.present |= HAS_TRACK_RADIUS;
        self.track_radius = radius;
        self
    }

    #[inline]
    pub const fn with_indicator_color(mut self, color: Rgb565) -> Self {
        self.present |= HAS_INDICATOR_COLOR;
        self.indicator_color = color;
        self
    }

    #[inline]
    pub const fn with_indicator_radius(mut self, radius: u8) -> Self {
        self.present |= HAS_INDICATOR_RADIUS;
        self.indicator_radius = radius;
        self
    }

    #[inline]
    pub const fn with_indicator_inset(mut self, inset: u8) -> Self {
        self.present |= HAS_INDICATOR_INSET;
        self.indicator_inset = inset;
        self
    }

    #[inline]
    pub const fn with_knob_color(mut self, color: Rgb565) -> Self {
        self.present |= HAS_KNOB_COLOR;
        self.knob_color = color;
        self
    }

    #[inline]
    pub const fn with_knob_border(mut self, color: Rgb565, width: u8) -> Self {
        self.present |= HAS_KNOB_BORDER_COLOR | HAS_KNOB_BORDER_WIDTH;
        self.knob_border_color = color;
        self.knob_border_width = width;
        self
    }

    #[inline]
    pub const fn with_knob_size(mut self, width: u8, height: u8) -> Self {
        self.present |= HAS_KNOB_SIZE;
        self.knob_width = width;
        self.knob_height = height;
        self
    }

    /// Local track bounds and the stable area swept by the slider's thumb.
    pub fn slider_track_bounds(&self, size: Size) -> (Rect, Rect) {
        let (kw, kh) = self.slider_knob_size(size);
        let h = self.track_thickness().map_or_else(
            || size.height.min(6),
            |v| size.height.min(u32::from(v.max(1))),
        );
        let track = Rect::new(
            (kw / 2) as i32,
            ((size.height - h) / 2) as i32,
            size.width - kw,
            h,
        );
        let swept = Rect::new(0, ((size.height - kh) / 2) as i32, size.width, kh);
        (track, track.union(swept))
    }
    pub(crate) fn slider_knob_size(&self, size: Size) -> (u32, u32) {
        let (w, h) = self.knob_size().unwrap_or((12, 20));
        (
            size.width.min(u32::from(w.max(2))),
            size.height.min(u32::from(h.max(2))),
        )
    }

    #[inline]
    pub const fn with_knob_radius(mut self, radius: u8) -> Self {
        self.present |= HAS_KNOB_RADIUS;
        self.knob_radius = radius;
        self
    }

    #[inline]
    pub const fn with_icon_color(mut self, color: Rgb565) -> Self {
        self.present |= HAS_ICON_COLOR;
        self.icon_color = color;
        self
    }

    /// Show the button or tab icon from this allocated width in pixels.
    /// A minimum of one makes it visible at any nonempty width.
    pub const fn with_icon_min_width(mut self, pixels: u8) -> Self {
        self.icon_min_width = if pixels == 0 { 1 } else { pixels };
        self
    }

    pub(crate) const fn shows_icon_at_width(&self, width: u32) -> bool {
        width >= self.icon_min_width as u32
    }

    #[inline]
    pub const fn with_icon_size(mut self, size: u8) -> Self {
        self.present |= HAS_ICON_SIZE;
        self.icon_size = size;
        self
    }

    #[inline]
    pub const fn with_icon_gap(mut self, gap: u8) -> Self {
        self.present |= HAS_ICON_GAP;
        self.icon_gap = gap;
        self
    }

    #[inline]
    pub const fn with_icon_pos(mut self, pos: IconPosition) -> Self {
        self.present |= HAS_ICON_POS;
        self.icon_pos = pos;
        self
    }

    #[inline]
    pub const fn with_pressed_bg(mut self, color: Rgb565) -> Self {
        self.present |= HAS_PRESSED_BG;
        self.pressed_bg = color;
        self
    }

    #[inline]
    pub const fn with_pressed_fg(mut self, color: Rgb565) -> Self {
        self.present |= HAS_PRESSED_FG;
        self.pressed_fg = color;
        self
    }

    #[inline]
    pub const fn with_focused_border(mut self, color: Rgb565) -> Self {
        self.present |= HAS_FOCUSED_BORDER;
        self.focused_border = color;
        self
    }

    #[inline]
    pub const fn with_disabled_bg(mut self, color: Rgb565) -> Self {
        self.present |= HAS_DISABLED_BG;
        self.disabled_bg = color;
        self
    }

    #[inline]
    pub const fn with_disabled_fg(mut self, color: Rgb565) -> Self {
        self.present |= HAS_DISABLED_FG;
        self.disabled_fg = color;
        self
    }

    #[inline]
    pub const fn with_checked_bg(mut self, color: Rgb565) -> Self {
        self.present |= HAS_CHECKED_BG;
        self.checked_bg = color;
        self
    }

    #[inline]
    pub const fn with_checked_fg(mut self, color: Rgb565) -> Self {
        self.present |= HAS_CHECKED_FG;
        self.checked_fg = color;
        self
    }

    #[inline]
    pub const fn with_hide_scrollbar(mut self, hide: bool) -> Self {
        self.present |= HAS_HIDE_SCROLLBAR;
        self.hide_scrollbar = hide;
        self
    }

    #[inline]
    pub const fn with_sparkline_width(mut self, width: u8) -> Self {
        self.present |= HAS_SPARKLINE_WIDTH;
        self.sparkline_width = width;
        self
    }

    #[inline]
    pub const fn track_color(&self) -> Option<Rgb565> {
        if (self.present & HAS_TRACK_COLOR) != 0 {
            Some(self.track_color)
        } else {
            None
        }
    }

    #[inline]
    pub const fn track_border_color(&self) -> Option<Rgb565> {
        if (self.present & HAS_TRACK_BORDER_COLOR) != 0 {
            Some(self.track_border_color)
        } else {
            None
        }
    }

    #[inline]
    pub const fn track_border_width(&self) -> Option<u8> {
        if (self.present & HAS_TRACK_BORDER_WIDTH) != 0 {
            Some(self.track_border_width)
        } else {
            None
        }
    }

    #[inline]
    pub const fn track_thickness(&self) -> Option<u8> {
        if (self.present & HAS_TRACK_THICKNESS) != 0 {
            Some(self.track_thickness)
        } else {
            None
        }
    }

    #[inline]
    pub const fn track_radius(&self) -> Option<u8> {
        if (self.present & HAS_TRACK_RADIUS) != 0 {
            Some(self.track_radius)
        } else {
            None
        }
    }

    #[inline]
    pub const fn indicator_color(&self) -> Option<Rgb565> {
        if (self.present & HAS_INDICATOR_COLOR) != 0 {
            Some(self.indicator_color)
        } else {
            None
        }
    }

    #[inline]
    pub const fn indicator_radius(&self) -> Option<u8> {
        if (self.present & HAS_INDICATOR_RADIUS) != 0 {
            Some(self.indicator_radius)
        } else {
            None
        }
    }

    #[inline]
    pub const fn indicator_inset(&self) -> Option<u8> {
        if (self.present & HAS_INDICATOR_INSET) != 0 {
            Some(self.indicator_inset)
        } else {
            None
        }
    }

    #[inline]
    pub const fn knob_color(&self) -> Option<Rgb565> {
        if (self.present & HAS_KNOB_COLOR) != 0 {
            Some(self.knob_color)
        } else {
            None
        }
    }

    #[inline]
    pub const fn knob_border_color(&self) -> Option<Rgb565> {
        if (self.present & HAS_KNOB_BORDER_COLOR) != 0 {
            Some(self.knob_border_color)
        } else {
            None
        }
    }

    #[inline]
    pub const fn knob_border_width(&self) -> Option<u8> {
        if (self.present & HAS_KNOB_BORDER_WIDTH) != 0 {
            Some(self.knob_border_width)
        } else {
            None
        }
    }

    #[inline]
    pub const fn knob_size(&self) -> Option<(u8, u8)> {
        if (self.present & HAS_KNOB_SIZE) != 0 {
            Some((self.knob_width, self.knob_height))
        } else {
            None
        }
    }

    #[inline]
    pub const fn knob_radius(&self) -> Option<u8> {
        if (self.present & HAS_KNOB_RADIUS) != 0 {
            Some(self.knob_radius)
        } else {
            None
        }
    }

    #[inline]
    pub const fn icon_color(&self) -> Option<Rgb565> {
        if (self.present & HAS_ICON_COLOR) != 0 {
            Some(self.icon_color)
        } else {
            None
        }
    }

    #[inline]
    pub const fn icon_size(&self) -> Option<u8> {
        if (self.present & HAS_ICON_SIZE) != 0 {
            Some(self.icon_size)
        } else {
            None
        }
    }

    #[inline]
    pub const fn icon_gap(&self) -> Option<u8> {
        if (self.present & HAS_ICON_GAP) != 0 {
            Some(self.icon_gap)
        } else {
            None
        }
    }

    #[inline]
    pub const fn icon_pos(&self) -> Option<IconPosition> {
        if (self.present & HAS_ICON_POS) != 0 {
            Some(self.icon_pos)
        } else {
            None
        }
    }

    #[inline]
    pub const fn pressed_bg(&self) -> Option<Rgb565> {
        if (self.present & HAS_PRESSED_BG) != 0 {
            Some(self.pressed_bg)
        } else {
            None
        }
    }

    #[inline]
    pub const fn pressed_fg(&self) -> Option<Rgb565> {
        if (self.present & HAS_PRESSED_FG) != 0 {
            Some(self.pressed_fg)
        } else {
            None
        }
    }

    #[inline]
    pub const fn focused_border(&self) -> Option<Rgb565> {
        if (self.present & HAS_FOCUSED_BORDER) != 0 {
            Some(self.focused_border)
        } else {
            None
        }
    }

    #[inline]
    pub const fn disabled_bg(&self) -> Option<Rgb565> {
        if (self.present & HAS_DISABLED_BG) != 0 {
            Some(self.disabled_bg)
        } else {
            None
        }
    }

    #[inline]
    pub const fn disabled_fg(&self) -> Option<Rgb565> {
        if (self.present & HAS_DISABLED_FG) != 0 {
            Some(self.disabled_fg)
        } else {
            None
        }
    }

    #[inline]
    pub const fn checked_bg(&self) -> Option<Rgb565> {
        if (self.present & HAS_CHECKED_BG) != 0 {
            Some(self.checked_bg)
        } else {
            None
        }
    }

    #[inline]
    pub const fn checked_fg(&self) -> Option<Rgb565> {
        if (self.present & HAS_CHECKED_FG) != 0 {
            Some(self.checked_fg)
        } else {
            None
        }
    }

    #[inline]
    pub const fn scrollbar_hidden(&self) -> bool {
        (self.present & HAS_HIDE_SCROLLBAR) != 0 && self.hide_scrollbar
    }

    #[inline]
    pub const fn sparkline_width(&self) -> Option<u8> {
        if (self.present & HAS_SPARKLINE_WIDTH) != 0 {
            Some(self.sparkline_width)
        } else {
            None
        }
    }

    /// Merge `over` fields onto `self` without allocations.
    pub const fn merge(mut self, over: Self) -> Self {
        let p = over.present;
        #[cfg(feature = "surfaces")]
        let morph = over.morph_flags;
        #[cfg(not(feature = "surfaces"))]
        let morph = 0u8;
        if over.icon_min_width != 0 {
            self.icon_min_width = over.icon_min_width;
        }
        #[cfg(feature = "part-painters")]
        let has_icon_painter = over.icon_painter.is_some();
        #[cfg(not(feature = "part-painters"))]
        let has_icon_painter = false;
        if p == 0 && morph == 0 && !has_icon_painter {
            return self;
        }
        #[cfg(feature = "part-painters")]
        if let Some(ip) = over.icon_painter {
            self.icon_painter = Some(ip);
        }
        self.present |= p;
        #[cfg(feature = "surfaces")]
        if morph != 0 {
            if (morph & 1) != 0 {
                self.pressed_radii = over.pressed_radii;
            }
            if (morph & 2) != 0 {
                self.checked_radii = over.checked_radii;
            }
            self.morph_flags |= morph;
        }
        #[cfg(feature = "part-painters")]
        if p & (1 << 28) != 0 {
            self.painter = over.painter;
            #[cfg(all(feature = "scene-planner", not(target_os = "none")))]
            {
                self.animation_tail = over.animation_tail;
            }
        }
        #[cfg(feature = "part-painters")]
        if (p & HAS_BEHAVIOR) != 0 {
            self.behavior = over.behavior;
        }
        #[cfg(feature = "surfaces")]
        if (p & HAS_CORNER_RADII) != 0 {
            self.corner_radii = over.corner_radii;
        }
        #[cfg(feature = "interactions")]
        if (p & HAS_HOVERED_COLORS) != 0 {
            if (over.hovered_mask & 1) != 0 {
                self.hovered_bg = over.hovered_bg;
            }
            if (over.hovered_mask & 2) != 0 {
                self.hovered_fg = over.hovered_fg;
            }
            self.hovered_mask |= over.hovered_mask;
        }
        if p & HAS_INDICATOR_LAYOUT != 0 {
            self.indicator_geometry = over.indicator_geometry;
        }
        if p & HAS_INDICATOR_MOTION != 0 {
            self.indicator_transition = over.indicator_transition;
        }
        if (p & HAS_TRACK_COLOR) != 0 {
            self.track_color = over.track_color;
        }
        if (p & HAS_TRACK_BORDER_COLOR) != 0 {
            self.track_border_color = over.track_border_color;
        }
        if (p & HAS_TRACK_BORDER_WIDTH) != 0 {
            self.track_border_width = over.track_border_width;
        }
        if (p & HAS_TRACK_THICKNESS) != 0 {
            self.track_thickness = over.track_thickness;
        }
        if (p & HAS_TRACK_RADIUS) != 0 {
            self.track_radius = over.track_radius;
        }
        if (p & HAS_INDICATOR_COLOR) != 0 {
            self.indicator_color = over.indicator_color;
        }
        if (p & HAS_INDICATOR_RADIUS) != 0 {
            self.indicator_radius = over.indicator_radius;
        }
        if (p & HAS_INDICATOR_INSET) != 0 {
            self.indicator_inset = over.indicator_inset;
        }
        if (p & HAS_KNOB_COLOR) != 0 {
            self.knob_color = over.knob_color;
        }
        if (p & HAS_KNOB_BORDER_COLOR) != 0 {
            self.knob_border_color = over.knob_border_color;
        }
        if (p & HAS_KNOB_BORDER_WIDTH) != 0 {
            self.knob_border_width = over.knob_border_width;
        }
        if (p & HAS_KNOB_SIZE) != 0 {
            self.knob_width = over.knob_width;
            self.knob_height = over.knob_height;
        }
        if (p & HAS_KNOB_RADIUS) != 0 {
            self.knob_radius = over.knob_radius;
        }
        if (p & HAS_ICON_COLOR) != 0 {
            self.icon_color = over.icon_color;
        }
        if (p & HAS_ICON_SIZE) != 0 {
            self.icon_size = over.icon_size;
        }
        if (p & HAS_ICON_GAP) != 0 {
            self.icon_gap = over.icon_gap;
        }
        if (p & HAS_ICON_POS) != 0 {
            self.icon_pos = over.icon_pos;
        }
        if (p & HAS_PRESSED_BG) != 0 {
            self.pressed_bg = over.pressed_bg;
        }
        if (p & HAS_PRESSED_FG) != 0 {
            self.pressed_fg = over.pressed_fg;
        }
        if (p & HAS_FOCUSED_BORDER) != 0 {
            self.focused_border = over.focused_border;
        }
        if (p & HAS_DISABLED_BG) != 0 {
            self.disabled_bg = over.disabled_bg;
        }
        if (p & HAS_DISABLED_FG) != 0 {
            self.disabled_fg = over.disabled_fg;
        }
        if (p & HAS_CHECKED_BG) != 0 {
            self.checked_bg = over.checked_bg;
        }
        if (p & HAS_CHECKED_FG) != 0 {
            self.checked_fg = over.checked_fg;
        }
        if (p & HAS_HIDE_SCROLLBAR) != 0 {
            self.hide_scrollbar = over.hide_scrollbar;
        }
        if (p & HAS_SPARKLINE_WIDTH) != 0 {
            self.sparkline_width = over.sparkline_width;
        }
        self
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct PartStyles {
    bindings: [u8; BINDING_BYTES],
    styles: [WidgetPartStyle; MAX_PART_STYLES],
    references: [u8; MAX_PART_STYLES],
}

impl PartStyles {
    pub const EMPTY: Self = Self {
        bindings: [0; BINDING_BYTES],
        styles: [WidgetPartStyle::ZERO; MAX_PART_STYLES],
        references: [0; MAX_PART_STYLES],
    };

    #[inline]
    fn id(&self, node: usize) -> u8 {
        match MAX_PART_STYLES {
            0 => 0,
            1..=15 => (self.bindings[node / 2] >> ((node % 2) * 4)) & 15,
            _ => self.bindings[node],
        }
    }

    fn bind(&mut self, node: usize, id: u8) {
        if MAX_PART_STYLES == 0 {
            return;
        }
        if MAX_PART_STYLES > 15 {
            self.bindings[node] = id;
            return;
        }
        let shift = (node % 2) * 4;
        let packed = &mut self.bindings[node / 2];
        *packed = (*packed & !(15 << shift)) | (id << shift);
    }

    pub(crate) fn remap_bindings_in_place(&mut self, slots: &[crate::capacity::RawSlot]) {
        if MAX_PART_STYLES == 0 {
            return;
        }
        let draft_bindings = self.bindings;
        self.bindings.fill(0);
        for (i, &slot) in slots.iter().enumerate() {
            let id = match MAX_PART_STYLES {
                0 => 0,
                1..=15 => (draft_bindings[i / 2] >> ((i % 2) * 4)) & 15,
                _ => draft_bindings[i],
            };
            self.bind(usize::from(slot), id);
        }
    }

    pub fn used_count(&self) -> usize {
        self.references[..MAX_PART_STYLES]
            .iter()
            .filter(|&&r| r > 0)
            .count()
    }

    pub fn get(&self, node: usize) -> &WidgetPartStyle {
        self.id(node)
            .checked_sub(1)
            .map_or(&WidgetPartStyle::ZERO, |s| &self.styles[usize::from(s)])
    }

    pub(crate) fn merge(&mut self, node: usize, over: WidgetPartStyle) -> Result<(), BuildError> {
        if over.is_empty() {
            return Ok(());
        }
        let id = self.id(node);
        let old = id.checked_sub(1).map(usize::from);
        let merged = self.get(node).merge(over);
        let slot = (0..MAX_PART_STYLES)
            .find(|&s| self.references[s] > 0 && self.styles[s] == merged)
            .or_else(|| old.filter(|&s| self.references[s] == 1))
            .or_else(|| self.references.iter().position(|&n| n == 0))
            .ok_or(BuildError::PartStyles)?;
        if let Some(s) = old {
            self.references[s] -= 1;
        }
        self.styles[slot] = merged;
        self.references[slot] += 1;
        self.bind(node, slot as u8 + 1);
        Ok(())
    }
}

/// Aspect ratio `num / den` (`width / height`), applied when one axis uses `Length::Content`.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct AspectRatio {
    pub num: u16,
    pub den: u16,
}

impl AspectRatio {
    pub const ZERO: Self = Self { num: 0, den: 0 };

    #[inline]
    pub const fn new(width_ratio: u16, height_ratio: u16) -> Self {
        Self {
            num: width_ratio,
            den: height_ratio,
        }
    }

    #[inline]
    pub const fn is_active(self) -> bool {
        self.num > 0 && self.den > 0
    }
}

/// Translation as a fraction of the parent's content box and scaled resizing of the
/// child's arranged box, in thousandths. Siblings keep their original layout slots.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct LayoutMotion {
    pub x: i16,
    pub y: i16,
    /// Uniform change relative to normal size in thousandths. Zero keeps the assigned size.
    pub grow: i16,
    /// Additional horizontal scale delta in thousandths (active under `layout-plus`).
    pub grow_x: i16,
    /// Additional vertical scale delta in thousandths (active under `layout-plus`).
    pub grow_y: i16,
    /// Horizontal pivot offset from center (500) in thousandths (`-500` = left, `+500` = right).
    pub pivot_dx: i16,
    /// Vertical pivot offset from center (500) in thousandths (`-500` = top, `+500` = bottom).
    pub pivot_dy: i16,
}
impl LayoutMotion {
    pub const IDENTITY: Self = Self {
        x: 0,
        y: 0,
        grow: 0,
        grow_x: 0,
        grow_y: 0,
        pivot_dx: 0,
        pivot_dy: 0,
    };

    #[inline]
    pub const fn with_offset(mut self, x: i16, y: i16) -> Self {
        self.x = x;
        self.y = y;
        self
    }

    #[inline]
    pub const fn with_scale_xy(mut self, grow_x: i16, grow_y: i16) -> Self {
        self.grow_x = grow_x;
        self.grow_y = grow_y;
        self
    }

    /// Set scale pivot in thousandths (`0..=1000`; `500` is centered and `0` is top-left).
    #[inline]
    pub const fn with_pivot(mut self, px_permille: i16, py_permille: i16) -> Self {
        self.pivot_dx = px_permille.saturating_sub(500);
        self.pivot_dy = py_permille.saturating_sub(500);
        self
    }

    /// Compute `(LayoutMotion, offset_x, offset_y)` interpolating a node from `from` (at `0`)
    /// to `current` (at `1000`), anchored on top-left pivot `(0, 0)`.
    pub fn between_rects(
        current: Rect,
        from: Rect,
        _parent_content: Rect,
        progress_permille: i16,
    ) -> (Self, i16, i16) {
        let p = i64::from(progress_permille);
        let interp = |a: i64, b: i64| a + (b - a) * p / 1000;
        let cur_x = i64::from(current.x);
        let cur_y = i64::from(current.y);
        let cur_w = i64::from(current.w.max(1));
        let cur_h = i64::from(current.h.max(1));
        let ix = interp(i64::from(from.x), cur_x);
        let iy = interp(i64::from(from.y), cur_y);
        let iw = interp(i64::from(from.w), i64::from(current.w)).max(0);
        let ih = interp(i64::from(from.h), i64::from(current.h)).max(0);
        let gx = ((iw - i64::from(current.w)) * 1000 / cur_w)
            .clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16;
        let gy = ((ih - i64::from(current.h)) * 1000 / cur_h)
            .clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16;
        let dx = (ix - cur_x).clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16;
        let dy = (iy - cur_y).clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16;
        let motion = Self::IDENTITY.with_scale_xy(gx, gy).with_pivot(0, 0);
        (motion, dx, dy)
    }

    pub(crate) fn arrange(
        self,
        rect: crate::geometry::Rect,
        parent: crate::geometry::Rect,
    ) -> crate::geometry::Rect {
        if self == Self::IDENTITY {
            return rect;
        }
        #[cfg(feature = "layout-plus")]
        {
            let scale_x = (1000 + i64::from(self.grow) + i64::from(self.grow_x)).max(0);
            let scale_y = (1000 + i64::from(self.grow) + i64::from(self.grow_y)).max(0);
            let px = (500 + i64::from(self.pivot_dx)).clamp(0, 1000);
            let py = (500 + i64::from(self.pivot_dy)).clamp(0, 1000);
            let axis =
                |origin: i32, extent: u32, space: u32, offset: i16, scale: i64, pivot: i64| {
                    let length = (i64::from(extent) * scale / 1000).min(i64::from(u32::MAX));
                    let position = i64::from(origin)
                        + (i64::from(extent) - length) * pivot / 1000
                        + i64::from(space) * i64::from(offset) / 1000;
                    (
                        position.clamp(i32::MIN.into(), i32::MAX.into()) as i32,
                        length as u32,
                    )
                };
            let (x, w) = axis(rect.x, rect.w, parent.w, self.x, scale_x, px);
            let (y, h) = axis(rect.y, rect.h, parent.h, self.y, scale_y, py);
            crate::geometry::Rect::new(x, y, w, h)
        }
        #[cfg(not(feature = "layout-plus"))]
        {
            let scale = (1000 + i64::from(self.grow)).max(0);
            let axis = |origin, extent, space, offset| {
                let length = (i64::from(extent) * scale / 1000).min(i64::from(u32::MAX));
                let position = i64::from(origin)
                    + (i64::from(extent) - length) / 2
                    + i64::from(space) * i64::from(offset) / 1000;
                (
                    position.clamp(i32::MIN.into(), i32::MAX.into()) as i32,
                    length as u32,
                )
            };
            let (x, w) = axis(rect.x, rect.w, parent.w, self.x);
            let (y, h) = axis(rect.y, rect.h, parent.h, self.y);
            crate::geometry::Rect::new(x, y, w, h)
        }
    }
}
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct LayoutExtra {
    #[cfg(feature = "grid-tracks")]
    pub grid: Option<&'static crate::grid::GridTemplate>,
    #[cfg(feature = "responsive-grid")]
    pub grid_breakpoint: Option<&'static crate::grid::GridBreakpoint>,
    pub offset_x: i16,
    pub offset_y: i16,
    pub motion: LayoutMotion,
    pub custom_rev: u32,
    /// Minimum width constraint in px (`0` = unconstrained).
    pub min_w: u16,
    /// Maximum width constraint in px (`0` = unconstrained).
    pub max_w: u16,
    /// Minimum height constraint in px (`0` = unconstrained).
    pub min_h: u16,
    /// Maximum height constraint in px (`0` = unconstrained).
    pub max_h: u16,
    /// Outer margin around the node's layout box.
    pub margin: crate::view::EdgeInsets,
    #[cfg(feature = "overlays")]
    pub anchor: Option<AnchorSpec>,
    #[cfg(feature = "overlays")]
    pub z_index: i8,
    #[cfg(feature = "interactions")]
    pub hit_slop: u8,
    #[cfg(feature = "interactions")]
    pub paint_overflow: u8,
    #[cfg(feature = "interactions")]
    pub proximity_radius: u8,
    #[cfg(feature = "interactions")]
    pub edge_pan_edges: u8,
    #[cfg(feature = "interactions")]
    pub edge_pan_width: u8,
    #[cfg(feature = "layout-plus")]
    pub aspect: AspectRatio,
    #[cfg(feature = "layout-plus")]
    pub sticky: bool,
    /// Vertical flow-slot collapse in permille (`0` = full height + gap, `1000` = `0px` height + `0px` gap).
    #[cfg(feature = "layout-plus")]
    pub collapse_y: u16,
    #[cfg(feature = "widget-behaviors")]
    pub custom_targets: [i32; 3],
    #[cfg(feature = "widget-behaviors")]
    pub custom_ring: [u16; 3],
    #[cfg(feature = "widget-behaviors")]
    pub custom_mask: u8,
}

impl LayoutExtra {
    /// Centre a capped control in an allocated track. Its parent can compress it further.
    pub(crate) fn fit_slot(self, rect: Rect) -> Rect {
        let w = if self.max_w > 0 {
            rect.w.min(self.max_w.into())
        } else {
            rect.w
        };
        let h = if self.max_h > 0 {
            rect.h.min(self.max_h.into())
        } else {
            rect.h
        };
        Rect::new(
            rect.x + ((rect.w - w) / 2) as i32,
            rect.y + ((rect.h - h) / 2) as i32,
            w,
            h,
        )
    }

    pub const ZERO: Self = Self {
        #[cfg(feature = "grid-tracks")]
        grid: None,
        #[cfg(feature = "responsive-grid")]
        grid_breakpoint: None,
        offset_x: 0,
        offset_y: 0,
        motion: LayoutMotion::IDENTITY,
        custom_rev: 0,
        min_w: 0,
        max_w: 0,
        min_h: 0,
        max_h: 0,
        margin: crate::view::EdgeInsets::ZERO,
        #[cfg(feature = "overlays")]
        anchor: None,
        #[cfg(feature = "overlays")]
        z_index: 0,
        #[cfg(feature = "interactions")]
        hit_slop: 0,
        #[cfg(feature = "interactions")]
        paint_overflow: 0,
        #[cfg(feature = "interactions")]
        proximity_radius: 0,
        #[cfg(feature = "interactions")]
        edge_pan_edges: 0,
        #[cfg(feature = "interactions")]
        edge_pan_width: 0,
        #[cfg(feature = "layout-plus")]
        aspect: AspectRatio::ZERO,
        #[cfg(feature = "layout-plus")]
        sticky: false,
        #[cfg(feature = "layout-plus")]
        collapse_y: 0,
        #[cfg(feature = "widget-behaviors")]
        custom_targets: [0; 3],
        #[cfg(feature = "widget-behaviors")]
        custom_ring: [0; 3],
        #[cfg(feature = "widget-behaviors")]
        custom_mask: 0,
    };

    #[inline]
    pub const fn has_bounds(&self) -> bool {
        self.min_w != 0 || self.max_w != 0 || self.min_h != 0 || self.max_h != 0
    }

    #[inline]
    pub const fn is_zero(&self) -> bool {
        #[cfg(feature = "grid-tracks")]
        if self.grid.is_some() {
            return false;
        }
        #[cfg(feature = "overlays")]
        if self.anchor.is_some() || self.z_index != 0 {
            return false;
        }
        #[cfg(feature = "interactions")]
        if self.hit_slop != 0
            || self.paint_overflow != 0
            || self.proximity_radius != 0
            || self.edge_pan_edges != 0
            || self.edge_pan_width != 0
        {
            return false;
        }
        #[cfg(feature = "layout-plus")]
        if self.aspect.num != 0 || self.aspect.den != 0 || self.sticky || self.collapse_y != 0 {
            return false;
        }
        #[cfg(feature = "widget-behaviors")]
        if self.custom_mask != 0 {
            return false;
        }
        self.offset_x == 0
            && self.motion.x == 0
            && self.motion.y == 0
            && self.motion.grow == 0
            && self.motion.grow_x == 0
            && self.motion.grow_y == 0
            && self.motion.pivot_dx == 0
            && self.motion.pivot_dy == 0
            && self.offset_y == 0
            && self.custom_rev == 0
            && !self.has_bounds()
            && self.margin.top == 0
            && self.margin.right == 0
            && self.margin.bottom == 0
            && self.margin.left == 0
    }
}

// Give even an empty grid-reference array the same alignment as the 16-bit pool.
// A capacity plan that excludes Grid can then erase it without padding every item.
#[cfg(feature = "grid-tracks")]
#[repr(C, packed(2))]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
struct PackedGridRef<T: Copy>(Option<T>);

// Keep the 16-bit geometry records contiguous. Only the revision needs 32 bits;
// callers work on an aligned copy, including on targets that forbid unaligned loads.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
struct PackedLayoutExtra {
    #[cfg(feature = "grid-tracks")]
    grid: [PackedGridRef<&'static crate::grid::GridTemplate>; crate::grid::ENABLED],
    #[cfg(feature = "responsive-grid")]
    grid_breakpoint: [PackedGridRef<&'static crate::grid::GridBreakpoint>; crate::grid::ENABLED],
    offset: (i16, i16),
    motion_base: [i16; 3],
    #[cfg(feature = "layout-plus")]
    motion_ext: [i16; 4],
    revision: [u16; 2],
    widths: [u16; 2],
    heights: [u16; 2],
    margin: crate::view::EdgeInsets,
    #[cfg(feature = "overlays")]
    anchor_key: [u16; 2],
    #[cfg(feature = "overlays")]
    anchor_flags: u8,
    #[cfg(feature = "overlays")]
    anchor_gap: i8,
    #[cfg(feature = "overlays")]
    z_index: i8,
    #[cfg(feature = "interactions")]
    hit_slop: u8,
    #[cfg(feature = "interactions")]
    paint_overflow: u8,
    #[cfg(feature = "interactions")]
    proximity_radius: u8,
    #[cfg(feature = "interactions")]
    edge_pan_edges: u8,
    #[cfg(feature = "interactions")]
    edge_pan_width: u8,
    #[cfg(feature = "layout-plus")]
    aspect: [u16; 2],
    #[cfg(feature = "layout-plus")]
    sticky: u8,
    #[cfg(feature = "layout-plus")]
    collapse_y: u8,
    #[cfg(feature = "widget-behaviors")]
    custom_targets: [[u16; 2]; 3],
    #[cfg(feature = "widget-behaviors")]
    custom_ring: [u16; 3],
    #[cfg(feature = "widget-behaviors")]
    custom_mask: u8,
}
impl PackedLayoutExtra {
    const fn new(v: LayoutExtra) -> Self {
        #[cfg(feature = "overlays")]
        let (anchor_key, anchor_flags, anchor_gap) = match v.anchor {
            Some(spec) => (
                [spec.target.0 as u16, (spec.target.0 >> 16) as u16],
                0x80 | ((spec.placement as u8) & 0x07)
                    | ((spec.flip as u8) << 3)
                    | ((spec.clamp_to_screen as u8) << 4),
                spec.gap,
            ),
            None => ([0, 0], 0, 0),
        };
        #[cfg(feature = "widget-behaviors")]
        const fn pack_i32(x: i32) -> [u16; 2] {
            [x as u16, (x as u32 >> 16) as u16]
        }
        Self {
            #[cfg(feature = "grid-tracks")]
            grid: [PackedGridRef(v.grid); crate::grid::ENABLED],
            #[cfg(feature = "responsive-grid")]
            grid_breakpoint: [PackedGridRef(v.grid_breakpoint); crate::grid::ENABLED],
            offset: (v.offset_x, v.offset_y),
            motion_base: [v.motion.x, v.motion.y, v.motion.grow],
            #[cfg(feature = "layout-plus")]
            motion_ext: [
                v.motion.grow_x,
                v.motion.grow_y,
                v.motion.pivot_dx,
                v.motion.pivot_dy,
            ],
            revision: [v.custom_rev as u16, (v.custom_rev >> 16) as u16],
            widths: [v.min_w, v.max_w],
            heights: [v.min_h, v.max_h],
            margin: v.margin,
            #[cfg(feature = "overlays")]
            anchor_key,
            #[cfg(feature = "overlays")]
            anchor_flags,
            #[cfg(feature = "overlays")]
            anchor_gap,
            #[cfg(feature = "overlays")]
            z_index: v.z_index,
            #[cfg(feature = "interactions")]
            hit_slop: v.hit_slop,
            #[cfg(feature = "interactions")]
            paint_overflow: v.paint_overflow,
            #[cfg(feature = "interactions")]
            proximity_radius: v.proximity_radius,
            #[cfg(feature = "interactions")]
            edge_pan_edges: v.edge_pan_edges,
            #[cfg(feature = "interactions")]
            edge_pan_width: v.edge_pan_width,
            #[cfg(feature = "layout-plus")]
            aspect: [v.aspect.num, v.aspect.den],
            #[cfg(feature = "layout-plus")]
            sticky: if v.sticky { 1 } else { 0 },
            #[cfg(feature = "layout-plus")]
            collapse_y: if v.collapse_y >= 1000 {
                250
            } else {
                ((v.collapse_y + 2) / 4) as u8
            },
            #[cfg(feature = "widget-behaviors")]
            custom_targets: [
                pack_i32(v.custom_targets[0]),
                pack_i32(v.custom_targets[1]),
                pack_i32(v.custom_targets[2]),
            ],
            #[cfg(feature = "widget-behaviors")]
            custom_ring: v.custom_ring,
            #[cfg(feature = "widget-behaviors")]
            custom_mask: v.custom_mask,
        }
    }
    fn unpack(self) -> LayoutExtra {
        #[cfg(feature = "overlays")]
        let anchor = if (self.anchor_flags & 0x80) != 0 {
            Some(AnchorSpec {
                target: Key(u32::from(self.anchor_key[0]) | (u32::from(self.anchor_key[1]) << 16)),
                placement: AnchorPlacement::from_raw(self.anchor_flags & 0x07),
                gap: self.anchor_gap,
                flip: (self.anchor_flags & (1 << 3)) != 0,
                clamp_to_screen: (self.anchor_flags & (1 << 4)) != 0,
            })
        } else {
            None
        };
        #[cfg(feature = "layout-plus")]
        let (grow_x, grow_y, pivot_dx, pivot_dy) = (
            self.motion_ext[0],
            self.motion_ext[1],
            self.motion_ext[2],
            self.motion_ext[3],
        );
        #[cfg(not(feature = "layout-plus"))]
        let (grow_x, grow_y, pivot_dx, pivot_dy) = (0, 0, 0, 0);
        #[cfg(feature = "widget-behaviors")]
        let unpack_i32 = |pair: [u16; 2]| (u32::from(pair[0]) | (u32::from(pair[1]) << 16)) as i32;
        LayoutExtra {
            #[cfg(feature = "grid-tracks")]
            grid: self.grid.first().and_then(|r| r.0),
            #[cfg(feature = "responsive-grid")]
            grid_breakpoint: self.grid_breakpoint.first().and_then(|r| r.0),
            offset_x: self.offset.0,
            offset_y: self.offset.1,
            motion: LayoutMotion {
                x: self.motion_base[0],
                y: self.motion_base[1],
                grow: self.motion_base[2],
                grow_x,
                grow_y,
                pivot_dx,
                pivot_dy,
            },
            custom_rev: u32::from(self.revision[0]) | (u32::from(self.revision[1]) << 16),
            min_w: self.widths[0],
            max_w: self.widths[1],
            min_h: self.heights[0],
            max_h: self.heights[1],
            margin: self.margin,
            #[cfg(feature = "overlays")]
            anchor,
            #[cfg(feature = "overlays")]
            z_index: self.z_index,
            #[cfg(feature = "interactions")]
            hit_slop: self.hit_slop,
            #[cfg(feature = "interactions")]
            paint_overflow: self.paint_overflow,
            #[cfg(feature = "interactions")]
            proximity_radius: self.proximity_radius,
            #[cfg(feature = "interactions")]
            edge_pan_edges: self.edge_pan_edges,
            #[cfg(feature = "interactions")]
            edge_pan_width: self.edge_pan_width,
            #[cfg(feature = "layout-plus")]
            aspect: AspectRatio::new(self.aspect[0], self.aspect[1]),
            #[cfg(feature = "layout-plus")]
            sticky: self.sticky != 0,
            #[cfg(feature = "layout-plus")]
            collapse_y: u16::from(self.collapse_y.min(250)) * 4,
            #[cfg(feature = "widget-behaviors")]
            custom_targets: [
                unpack_i32(self.custom_targets[0]),
                unpack_i32(self.custom_targets[1]),
                unpack_i32(self.custom_targets[2]),
            ],
            #[cfg(feature = "widget-behaviors")]
            custom_ring: self.custom_ring,
            #[cfg(feature = "widget-behaviors")]
            custom_mask: self.custom_mask,
        }
    }
}
const EXTRAS_BINDING_BYTES: usize = match MAX_LAYOUT_EXTRAS {
    0 => 0,
    1..=15 => MAX_NODES.div_ceil(2),
    _ => MAX_NODES,
};

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct LayoutExtras {
    bindings: [u8; EXTRAS_BINDING_BYTES],
    items: [PackedLayoutExtra; MAX_LAYOUT_EXTRAS],
    len: [u8; (MAX_LAYOUT_EXTRAS != 0) as usize],
}

impl LayoutExtras {
    pub const EMPTY: Self = Self {
        bindings: [0; EXTRAS_BINDING_BYTES],
        items: [PackedLayoutExtra::new(LayoutExtra::ZERO); MAX_LAYOUT_EXTRAS],
        len: [0; (MAX_LAYOUT_EXTRAS != 0) as usize],
    };

    #[inline]
    pub fn len(&self) -> usize {
        usize::from(self.len.first().copied().unwrap_or(0))
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    fn id(&self, node: usize) -> u8 {
        match MAX_LAYOUT_EXTRAS {
            0 => 0,
            1..=15 => (self.bindings[node / 2] >> ((node % 2) * 4)) & 15,
            _ => self.bindings[node],
        }
    }

    #[inline]
    fn bind(&mut self, node: usize, id: u8) {
        if MAX_LAYOUT_EXTRAS == 0 {
            return;
        }
        if MAX_LAYOUT_EXTRAS > 15 {
            self.bindings[node] = id;
            return;
        }
        let shift = (node % 2) * 4;
        let packed = &mut self.bindings[node / 2];
        *packed = (*packed & !(15 << shift)) | (id << shift);
    }

    pub(crate) fn remap_bindings_in_place(&mut self, slots: &[crate::capacity::RawSlot]) {
        if MAX_LAYOUT_EXTRAS == 0 || self.is_empty() {
            return;
        }
        let draft_bindings = self.bindings;
        self.bindings.fill(0);
        for (i, &slot) in slots.iter().enumerate() {
            let id = match MAX_LAYOUT_EXTRAS {
                0 => 0,
                1..=15 => (draft_bindings[i / 2] >> ((i % 2) * 4)) & 15,
                _ => draft_bindings[i],
            };
            if id != 0 {
                self.bind(usize::from(slot), id);
            }
        }
    }

    #[inline]
    pub fn get(&self, node: usize) -> LayoutExtra {
        self.id(node)
            .checked_sub(1)
            .map_or(LayoutExtra::ZERO, |i| self.items[usize::from(i)].unpack())
    }

    fn upsert(&mut self, node: usize, f: impl FnOnce(&mut LayoutExtra)) -> Result<(), BuildError> {
        self.upsert_inner(node, false, f)
    }

    #[cfg(feature = "output-routing")]
    #[doc(hidden)]
    pub fn has_bound_revision(&self, node: usize) -> bool {
        self.id(node) != 0
    }
    #[cfg(feature = "output-routing")]
    #[doc(hidden)]
    pub fn set_bound_revision(&mut self, node: usize, revision: u32) -> Result<(), BuildError> {
        self.upsert_inner(node, true, |extra| extra.custom_rev = revision)
    }

    fn upsert_inner(
        &mut self,
        node: usize,
        reserve: bool,
        f: impl FnOnce(&mut LayoutExtra),
    ) -> Result<(), BuildError> {
        if let Some(idx) = self.id(node).checked_sub(1) {
            let i = usize::from(idx);
            let mut value = self.items[i].unpack();
            f(&mut value);
            self.items[i] = PackedLayoutExtra::new(value);
            return Ok(());
        }
        let mut next = LayoutExtra::ZERO;
        f(&mut next);
        if !reserve && next.is_zero() {
            return Ok(());
        }
        let used = self.len();
        let entry = self.items.get_mut(used).ok_or(BuildError::LayoutExtras)?;
        *entry = PackedLayoutExtra::new(next);
        self.bind(node, (used + 1) as u8);
        if let Some(n) = self.len.first_mut() {
            *n += 1;
        }
        Ok(())
    }

    #[cfg(feature = "grid-tracks")]
    pub(crate) fn set_grid(
        &mut self,
        node: usize,
        template: &'static crate::grid::GridTemplate,
    ) -> Result<(), BuildError> {
        self.upsert(node, |e| e.grid = Some(template))
    }

    #[cfg(feature = "grid-tracks")]
    pub(crate) fn grid(&self, node: usize) -> Option<&'static crate::grid::GridTemplate> {
        let i = self.id(node).checked_sub(1)?;
        self.items[usize::from(i)].grid.first().and_then(|r| r.0)
    }

    #[cfg(feature = "responsive-grid")]
    pub(crate) fn set_grid_breakpoint(
        &mut self,
        node: usize,
        breakpoint: &'static crate::grid::GridBreakpoint,
    ) -> Result<(), BuildError> {
        self.upsert(node, |e| e.grid_breakpoint = Some(breakpoint))
    }

    #[cfg(feature = "grid-tracks")]
    pub(crate) fn grid_at(
        &self,
        node: usize,
        width: u32,
    ) -> Option<&'static crate::grid::GridTemplate> {
        #[cfg(feature = "responsive-grid")]
        if let Some(i) = self.id(node).checked_sub(1)
            && let Some(b) = self.items[usize::from(i)]
                .grid_breakpoint
                .first()
                .and_then(|r| r.0)
            && width >= u32::from(b.min_width)
        {
            return Some(b.template);
        }
        let _ = width;
        self.grid(node)
    }

    pub fn set_offset(&mut self, node: usize, dx: i16, dy: i16) -> Result<(), BuildError> {
        self.upsert(node, |e| {
            e.offset_x = dx;
            e.offset_y = dy;
        })
    }

    pub fn set_motion(&mut self, node: usize, motion: LayoutMotion) -> Result<(), BuildError> {
        self.upsert(node, |e| e.motion = motion)
    }

    pub fn set_custom_rev(&mut self, node: usize, rev: u32) -> Result<(), BuildError> {
        self.upsert(node, |e| {
            e.custom_rev = rev;
        })
    }

    #[cfg(feature = "widget-behaviors")]
    pub fn set_custom_target(
        &mut self,
        node: usize,
        channel: u8,
        target: i32,
        modular_count: u16,
        immediate: bool,
    ) -> Result<(), BuildError> {
        let ch = usize::from(channel).min(2);
        self.upsert(node, |e| {
            e.custom_targets[ch] = target;
            e.custom_ring[ch] = modular_count;
            let bit = 1u8 << ch;
            let imm = 1u8 << (ch + 4);
            e.custom_mask |= bit;
            if immediate {
                e.custom_mask |= imm;
            } else {
                e.custom_mask &= !imm;
            }
        })
    }

    #[cfg(feature = "widget-behaviors")]
    #[inline]
    pub fn has_custom_targets(&self, node: usize) -> bool {
        self.id(node)
            .checked_sub(1)
            .is_some_and(|i| (self.items[usize::from(i)].custom_mask & 0x07) != 0)
    }

    #[cfg(feature = "widget-behaviors")]
    #[inline]
    pub fn custom_target(&self, node: usize, channel: u8) -> Option<i32> {
        if channel >= 3 {
            return None;
        }
        let idx = usize::from(self.id(node).checked_sub(1)?);
        let item = &self.items[idx];
        if (item.custom_mask & (1u8 << channel)) == 0 {
            return None;
        }
        let pair = item.custom_targets[usize::from(channel)];
        Some((u32::from(pair[0]) | (u32::from(pair[1]) << 16)) as i32)
    }

    #[cfg(feature = "widget-behaviors")]
    #[inline]
    pub(crate) fn resolve_custom_target(&mut self, node: usize, channel: u8, resolved: i32) {
        if channel >= 3 {
            return;
        }
        if let Some(idx) = self.id(node).checked_sub(1) {
            let u = resolved as u32;
            self.items[usize::from(idx)].custom_targets[usize::from(channel)] =
                [u as u16, (u >> 16) as u16];
        }
    }

    pub fn set_constraints(
        &mut self,
        node: usize,
        min_w: Option<u16>,
        max_w: Option<u16>,
        min_h: Option<u16>,
        max_h: Option<u16>,
    ) -> Result<(), BuildError> {
        if min_w.is_none() && max_w.is_none() && min_h.is_none() && max_h.is_none() {
            return Ok(());
        }
        self.upsert(node, |e| {
            if let Some(v) = min_w {
                e.min_w = v;
            }
            if let Some(v) = max_w {
                e.max_w = v;
            }
            if let Some(v) = min_h {
                e.min_h = v;
            }
            if let Some(v) = max_h {
                e.max_h = v;
            }
        })
    }

    pub fn set_margin(
        &mut self,
        node: usize,
        margin: crate::view::EdgeInsets,
    ) -> Result<(), BuildError> {
        self.upsert(node, |e| {
            e.margin = margin;
        })
    }

    #[cfg(feature = "overlays")]
    pub fn set_anchor(&mut self, node: usize, anchor: AnchorSpec) -> Result<(), BuildError> {
        self.upsert(node, |e| {
            e.anchor = Some(anchor);
        })
    }

    #[cfg(feature = "overlays")]
    pub fn set_z_index(&mut self, node: usize, z_index: i8) -> Result<(), BuildError> {
        self.upsert(node, |e| {
            e.z_index = z_index;
        })
    }

    #[cfg(feature = "overlays")]
    #[inline]
    pub fn z_index(&self, node: usize) -> i8 {
        self.id(node)
            .checked_sub(1)
            .map_or(0, |i| self.items[usize::from(i)].z_index)
    }

    #[cfg(feature = "interactions")]
    pub fn set_hit_slop(&mut self, node: usize, slop_px: u8) -> Result<(), BuildError> {
        self.upsert(node, |e| {
            e.hit_slop = slop_px;
        })
    }

    #[inline]
    pub fn hit_slop(&self, node: usize) -> u8 {
        #[cfg(feature = "interactions")]
        {
            self.id(node)
                .checked_sub(1)
                .map_or(0, |i| self.items[usize::from(i)].hit_slop)
        }
        #[cfg(not(feature = "interactions"))]
        {
            let _ = node;
            0
        }
    }

    #[cfg(feature = "interactions")]
    pub fn set_paint_overflow(&mut self, node: usize, overflow_px: u8) -> Result<(), BuildError> {
        self.upsert(node, |e| {
            e.paint_overflow = overflow_px;
        })
    }

    #[inline]
    pub fn paint_overflow(&self, node: usize) -> u8 {
        #[cfg(feature = "interactions")]
        {
            self.id(node)
                .checked_sub(1)
                .map_or(0, |i| self.items[usize::from(i)].paint_overflow)
        }
        #[cfg(not(feature = "interactions"))]
        {
            let _ = node;
            0
        }
    }

    #[cfg(feature = "interactions")]
    pub fn set_proximity_hover(&mut self, node: usize, radius_px: u8) -> Result<(), BuildError> {
        self.upsert(node, |e| {
            e.proximity_radius = radius_px;
        })
    }

    #[cfg(feature = "interactions")]
    #[inline]
    pub fn proximity_hover(&self, node: usize) -> u8 {
        self.id(node)
            .checked_sub(1)
            .map_or(0, |i| self.items[usize::from(i)].proximity_radius)
    }

    #[cfg(feature = "interactions")]
    pub fn set_edge_pan(
        &mut self,
        node: usize,
        edges: crate::input::EdgeMask,
        width_px: u8,
    ) -> Result<(), BuildError> {
        self.upsert(node, |e| {
            e.edge_pan_edges = edges.0;
            e.edge_pan_width = width_px;
        })
    }

    #[cfg(feature = "interactions")]
    #[inline]
    pub fn edge_pan(&self, node: usize) -> Option<(crate::input::EdgeMask, u8)> {
        let idx = self.id(node).checked_sub(1)?;
        let item = &self.items[usize::from(idx)];
        let mask = crate::input::EdgeMask(item.edge_pan_edges);
        if mask.is_empty() || item.edge_pan_width == 0 {
            None
        } else {
            Some((mask, item.edge_pan_width))
        }
    }

    #[cfg(feature = "layout-plus")]
    pub fn set_aspect_ratio(&mut self, node: usize, aspect: AspectRatio) -> Result<(), BuildError> {
        self.upsert(node, |e| {
            e.aspect = aspect;
        })
    }

    #[cfg(feature = "layout-plus")]
    #[inline]
    pub fn aspect_ratio(&self, node: usize) -> AspectRatio {
        self.id(node).checked_sub(1).map_or(AspectRatio::ZERO, |i| {
            let item = &self.items[usize::from(i)];
            AspectRatio::new(item.aspect[0], item.aspect[1])
        })
    }

    #[cfg(feature = "layout-plus")]
    pub fn set_sticky(&mut self, node: usize, sticky: bool) -> Result<(), BuildError> {
        self.upsert(node, |e| {
            e.sticky = sticky;
        })
    }

    #[cfg(feature = "layout-plus")]
    #[inline]
    pub fn is_sticky(&self, node: usize) -> bool {
        self.id(node)
            .checked_sub(1)
            .is_some_and(|i| self.items[usize::from(i)].sticky != 0)
    }

    #[cfg(feature = "layout-plus")]
    pub fn set_collapse_y(
        &mut self,
        node: usize,
        collapse_permille: u16,
    ) -> Result<(), BuildError> {
        let clamped = collapse_permille.min(1000);
        self.upsert(node, |e| {
            e.collapse_y = clamped;
        })
    }

    #[cfg(feature = "layout-plus")]
    #[inline]
    pub fn collapse_y(&self, node: usize) -> u16 {
        self.id(node).checked_sub(1).map_or(0, |i| {
            u16::from(self.items[usize::from(i)].collapse_y.min(250)) * 4
        })
    }
}
