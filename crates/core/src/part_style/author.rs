//! Construction interfaces. The control marker is erased before retention.
use super::*;
#[cfg(feature = "surfaces")]
use crate::fill::PartFill;
use crate::props::{Button, Column, Label, Root, Slider};
use core::marker::PhantomData;

// One declaration targets one role, so it can never have more than six states.
const AUTHOR_STATES: usize = if crate::capacity::MAX_PART_STATES < 6 {
    crate::capacity::MAX_PART_STATES
} else {
    6
};

/// A sparse change to one part. A missing property inherits; transparent is a fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartStyle {
    #[cfg(feature = "part-painters")]
    painter: Option<IconPainter>,
    color: Option<Rgb565>,
    #[cfg(feature = "surfaces")]
    paint: Option<&'static PartFill>,
    border: Option<(Rgb565, u8)>,
    radius: Option<u8>,
    size: Option<(u8, u8)>,
    thickness: Option<u8>,
    inset: Option<u8>,
    layout: Option<IndicatorLayout>,
    motion: Option<IndicatorMotion>,
    gap: Option<u8>,
    position: Option<IconPosition>,
    min_width: Option<u8>,
    hidden: Option<bool>,
    #[cfg(feature = "surfaces")]
    corners: Option<crate::composition::CornerRadii>,
    states: [StateRule; AUTHOR_STATES],
    state_count: u8,
}

macro_rules! attribute {
    ($name:ident, $ty:ty) => {
        pub const fn $name(mut self, value: $ty) -> Self {
            self.$name = Some(value);
            self
        }
    };
}

impl PartStyle {
    pub const fn new() -> Self {
        Self {
            #[cfg(feature = "part-painters")]
            painter: None,
            color: None,
            border: None,
            radius: None,
            size: None,
            thickness: None,
            inset: None,
            layout: None,
            motion: None,
            gap: None,
            position: None,
            min_width: None,
            hidden: None,
            #[cfg(feature = "surfaces")]
            paint: None,
            #[cfg(feature = "surfaces")]
            corners: None,
            states: [StateRule::EMPTY; AUTHOR_STATES],
            state_count: 0,
        }
    }

    pub const fn solid(mut self, color: Rgb565) -> Self {
        self.color = Some(color);
        #[cfg(feature = "surfaces")]
        {
            self.paint = None;
        }
        self
    }

    #[cfg(feature = "surfaces")]
    pub const fn fill(mut self, paint: &'static PartFill) -> Self {
        self.paint = Some(paint);
        self.color = None;
        self
    }

    pub const fn border(mut self, color: Rgb565, width: u8) -> Self {
        self.border = Some((color, width));
        self
    }

    pub const fn size(mut self, width: u8, height: u8) -> Self {
        self.size = Some((width, height));
        self
    }

    pub const fn diameter(self, diameter: u8) -> Self {
        self.size(diameter, diameter).radius(diameter.div_ceil(2))
    }

    attribute!(radius, u8);
    attribute!(thickness, u8);
    attribute!(inset, u8);
    attribute!(layout, IndicatorLayout);
    attribute!(motion, IndicatorMotion);
    attribute!(gap, u8);
    attribute!(position, IconPosition);
    attribute!(min_width, u8);
    #[cfg(feature = "part-painters")]
    attribute!(painter, IconPainter);
    attribute!(hidden, bool);
    #[cfg(feature = "surfaces")]
    attribute!(corners, crate::composition::CornerRadii);

    const fn paint_properties(&self) -> StatePaint {
        StatePaint {
            color: self.color,
            border: self.border,
            radius: self.radius,
            #[cfg(feature = "surfaces")]
            fill: self.paint,
            #[cfg(feature = "surfaces")]
            corners: self.corners,
        }
    }
    /// Attach a static paint override. Geometry stays stable across input states.
    pub const fn on(mut self, state: VisualState, change: Self) -> Self {
        assert!(state.0.is_power_of_two() && state.0 <= VisualState::HOVERED.0);
        assert!(
            change.state_count == 0
                && change.size.is_none()
                && change.thickness.is_none()
                && change.min_width.is_none()
                && change.position.is_none()
                && change.layout.is_none()
                && change.motion.is_none()
                && change.gap.is_none()
                && change.inset.is_none()
                && change.hidden.is_none(),
            "state styles change paint, not layout"
        );
        #[cfg(feature = "part-painters")]
        assert!(
            change.painter.is_none(),
            "state styles cannot replace the icon painter"
        );
        let key = StateRule::priority(state) << 4;
        StateRule::insert(
            &mut self.states,
            &mut self.state_count,
            StateRule::new(key, change.paint_properties()),
        );
        self
    }
}

impl Default for PartStyle {
    fn default() -> Self {
        Self::new()
    }
}

/// Compact native style classes used to select theme defaults.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PartClass {
    Button,
    Toggle,
    Slider,
    Gauge,
    ProgressBar,
    Scrollbar,
    Sparkline,
    Tab,
    TextField,
    Column,
    Root,
    Label,
    Row,
}
impl PartClass {
    pub const ALL: [Self; 13] = [
        Self::Button,
        Self::Toggle,
        Self::Slider,
        Self::Gauge,
        Self::ProgressBar,
        Self::Scrollbar,
        Self::Sparkline,
        Self::Tab,
        Self::TextField,
        Self::Column,
        Self::Root,
        Self::Label,
        Self::Row,
    ];
}

/// A read-only default tagged by the builder that validated its parts.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ClassDefault {
    class: PartClass,
    parts: ResolvedParts,
}
impl ClassDefault {
    pub const fn class(&self) -> PartClass {
        self.class
    }
    pub const fn parts(&self) -> &ResolvedParts {
        &self.parts
    }
}

impl<W: StyledControl> Parts<W> {
    /// A typed entry for a static theme default table.
    pub const fn declaration(self) -> ClassDefault {
        ClassDefault {
            class: W::CLASS,
            parts: self.raw,
        }
    }
}

pub trait StyledControl {
    const CLASS: PartClass;
}

/// Parts accepted by one control. There is no runtime control tag.
///
/// ```compile_fail
/// use liuli_core::part_style::{Gauge, PartStyle};
/// let _ = Gauge::parts().knob(PartStyle::new());
/// ```
#[derive(Copy, Clone, Debug)]
pub struct Parts<W> {
    raw: ResolvedParts,
    marker: PhantomData<fn() -> W>,
}
impl<W> Parts<W> {
    #[cfg(feature = "part-painters")]
    pub const fn paint_with(mut self, painter: &'static crate::paint::PartPainter) -> Self {
        self.raw = self.raw.with_painter(Some(painter));
        self
    }
    #[cfg(feature = "part-painters")]
    pub const fn animated_overlay(mut self, painter: &'static crate::paint::PartPainter) -> Self {
        self.raw = self.raw.with_animated_overlay_painter(painter);
        self
    }
    const fn overlay(mut self, style: ResolvedParts) -> Self {
        self.raw.merge_from(&style);
        self
    }
    pub const fn resolved(self) -> ResolvedParts {
        self.raw
    }
    pub const fn merge(mut self, other: Self) -> Self {
        self.raw.merge_from(&other.raw);
        self
    }
}
impl<W> Default for Parts<W> {
    fn default() -> Self {
        Self {
            raw: ResolvedParts::ZERO,
            marker: PhantomData,
        }
    }
}
impl<W> From<Parts<W>> for ResolvedParts {
    fn from(style: Parts<W>) -> Self {
        style.resolved()
    }
}

macro_rules! control {
    ($widget:ident, $class:ident; $($method:ident: $role:ident),*) => {
        impl StyledControl for $widget { const CLASS: PartClass = PartClass::$class; }
        impl $widget {
            pub const fn parts() -> Parts<Self> {
                Parts { raw: ResolvedParts::ZERO, marker: PhantomData }
            }
        }
        impl Parts<$widget> {
            $(pub const fn $method(mut self, style: PartStyle) -> Self {
                self.raw = self.raw.apply_part(WidgetPart::$role, style);
                self
            })*
        }
    };
}
macro_rules! markers {
    ($($name:ident),+) => { $(#[derive(Copy, Clone, Debug)] pub enum $name {})+ };
}
markers!(
    Row,
    Gauge,
    ProgressBar,
    Toggle,
    Scrollbar,
    Sparkline,
    Tab,
    TextField
);
control!(Slider, Slider; background: Background, track: Track, indicator: Indicator, knob: Knob, focus_ring: FocusRing);
control!(Gauge, Gauge; background: Background, track: Track, indicator: Indicator);
control!(ProgressBar, ProgressBar; background: Background, track: Track, indicator: Indicator);
control!(Button, Button; background: Background, content: Content, icon: Icon, focus_ring: FocusRing);
control!(Toggle, Toggle; track: Track, knob: Knob, indicator: Indicator, focus_ring: FocusRing);
control!(Scrollbar, Scrollbar; knob: Knob, track: Track);
control!(Tab, Tab; background: Background, content: Content, track: Track, indicator: Indicator, icon: Icon);
control!(Sparkline, Sparkline; line: Foreground);
control!(TextField, TextField; background: Background, content: Content, focus_ring: FocusRing);
control!(Row, Row; background: Background);
control!(Column, Column; background: Background);
control!(Root, Root; background: Background);
control!(Label, Label; content: Content, icon: Icon);

/// Shared assignments on a value scale, independent of its shape and editability.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScaleParts(ResolvedParts);

impl ScaleParts {
    pub const fn new() -> Self {
        Self(ResolvedParts::ZERO)
    }
    pub const fn background(self, style: PartStyle) -> Self {
        Self(self.0.apply_part(WidgetPart::Background, style))
    }
    pub const fn track(self, style: PartStyle) -> Self {
        Self(self.0.apply_part(WidgetPart::Track, style))
    }
    pub const fn indicator(self, style: PartStyle) -> Self {
        Self(self.0.apply_part(WidgetPart::Indicator, style))
    }
}
macro_rules! scale_control {
    ($($widget:ident),*) => { $(impl Parts<$widget> {
        pub const fn with(self, scale: ScaleParts) -> Self {self.overlay(scale.0)}
    })* };
}
scale_control!(Slider, Gauge, ProgressBar);

impl ResolvedParts {
    const fn apply_paint(&mut self, role: WidgetPart, style: StatePaint) {
        if let Some(c) = style.solid_color() {
            match role {
                WidgetPart::Background if style.color.is_some() => {
                    self.present |= HAS_BODY_COLOR;
                    self.body_color = c;
                    #[cfg(feature = "surfaces")]
                    {
                        self.fills[0] = None;
                    }
                }
                WidgetPart::Content => {
                    self.present |= HAS_CONTENT_COLOR;
                    self.content_color = c;
                }
                WidgetPart::Track => self.set_track_color(c),
                WidgetPart::Knob => self.set_knob_color(c),
                WidgetPart::Indicator | WidgetPart::Foreground => self.set_indicator_color(c),
                WidgetPart::FocusRing => self.set_focused_border(c),
                WidgetPart::Icon => self.set_icon_color(c),
                _ => {}
            };
        }
        #[cfg(feature = "surfaces")]
        if let Some(fill) = style.fill
            && let Some(i) = fill_slot(role)
        {
            self.fills[i] = Some(fill);
        }
        if let Some((c, w)) = style.border {
            match role {
                WidgetPart::Background => {
                    self.present |= HAS_BODY_BORDER;
                    self.body_border = (c, w);
                }
                WidgetPart::Indicator => {
                    self.present |= HAS_INDICATOR_BORDER;
                    self.indicator_border = (c, w);
                }
                WidgetPart::Track => self.set_track_border(c, w),
                WidgetPart::Knob => self.set_knob_border(c, w),
                WidgetPart::FocusRing => {
                    self.present |= HAS_FOCUS_WIDTH;
                    self.focus_width = w;
                    self.set_focused_border(c)
                }
                _ => {}
            };
        }
        if let Some(r) = style.radius {
            match role {
                WidgetPart::Track => self.set_track_radius(r),
                WidgetPart::Knob => self.set_knob_radius(r),
                WidgetPart::Indicator => self.set_indicator_radius(r),
                WidgetPart::Background => {
                    self.set_corner_radii(crate::composition::CornerRadii::uniform(r))
                }
                _ => {}
            };
        }
        #[cfg(feature = "surfaces")]
        if matches!(role, WidgetPart::Background)
            && let Some(corners) = style.corners
        {
            self.set_corner_radii(corners);
        }
    }
    /// Lower a part declaration into the retained representation.
    pub(crate) const fn apply_part(mut self, role: WidgetPart, style: PartStyle) -> Self {
        self.apply_paint(role, style.paint_properties());
        match role {
            WidgetPart::Track => {
                if let Some(t) = style.thickness {
                    self.set_track_size(t);
                }
                if let Some(h) = style.hidden {
                    self.set_hide_scrollbar(h);
                }
            }
            WidgetPart::Knob => {
                if let Some((w, h)) = style.size {
                    self.set_knob_size(w, h);
                }
            }
            WidgetPart::Indicator => {
                if let Some(i) = style.inset {
                    self.set_indicator_inset(i);
                }
                if let Some(l) = style.layout {
                    self.set_indicator_layout(l);
                }
                if let Some(m) = style.motion {
                    self.set_indicator_motion(m);
                }
            }
            WidgetPart::Icon => {
                #[cfg(feature = "part-painters")]
                if let Some(p) = style.painter {
                    self.icon_painter = Some(p);
                }
                if let Some((w, _)) = style.size {
                    self.set_icon_size(w);
                }
                if let Some(w) = style.min_width {
                    self.set_icon_min_width(w);
                }
                if let Some(g) = style.gap {
                    self.set_icon_gap(g);
                }
                if let Some(p) = style.position {
                    self.set_icon_pos(p);
                }
            }
            WidgetPart::Foreground => {
                if let Some(w) = style.thickness {
                    self.set_sparkline_width(w);
                }
            }
            _ => {}
        }
        if style.state_count as usize > AUTHOR_STATES {
            self.rule_count = Self::OVER_CAPACITY.rule_count;
            return self;
        }
        let mut i = 0;
        while i < style.state_count as usize {
            let mut rule = style.states[i];
            rule.key |= StateRule::role_id(role);
            self.insert_rule(rule);
            i += 1;
        }
        self
    }
}

#[cfg(feature = "surfaces")]
pub(super) const fn fill_slot(role: WidgetPart) -> Option<usize> {
    match role {
        WidgetPart::Background => Some(0),
        WidgetPart::Track => Some(1),
        WidgetPart::Indicator => Some(2),
        WidgetPart::Knob => Some(3),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct StatePaint {
    color: Option<Rgb565>,
    border: Option<(Rgb565, u8)>,
    radius: Option<u8>,
    #[cfg(feature = "surfaces")]
    fill: Option<&'static PartFill>,
    #[cfg(feature = "surfaces")]
    corners: Option<crate::composition::CornerRadii>,
}
impl StatePaint {
    const EMPTY: Self = Self {
        color: None,
        border: None,
        radius: None,
        #[cfg(feature = "surfaces")]
        fill: None,
        #[cfg(feature = "surfaces")]
        corners: None,
    };
    pub(super) const fn solid_color(self) -> Option<Rgb565> {
        #[cfg(feature = "surfaces")]
        if let Some(PartFill::Solid(c)) = self.fill {
            return Some(*c);
        }
        self.color
    }
    pub(super) const fn corners(self) -> Option<crate::composition::CornerRadii> {
        #[cfg(feature = "surfaces")]
        if let Some(c) = self.corners {
            return Some(c);
        }
        match self.radius {
            Some(r) => Some(crate::composition::CornerRadii::uniform(r)),
            None => None,
        }
    }
    const fn merge(&mut self, over: Self) {
        if over.color.is_some() {
            self.color = over.color;
        }
        if over.border.is_some() {
            self.border = over.border;
        }
        if over.radius.is_some() {
            self.radius = over.radius;
        }
        #[cfg(feature = "surfaces")]
        {
            if over.color.is_some() || over.fill.is_some() {
                self.fill = over.fill;
                self.color = over.color;
            }
            if over.corners.is_some() || over.radius.is_some() {
                self.corners = over.corners;
            }
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) struct StateRule {
    // High nibble sorts by cascade priority; low nibble identifies a native role.
    key: u8,
    fields: u8,
    color: Rgb565,
    stroke: Rgb565,
    width: u8,
    radius: u8,
    #[cfg(feature = "surfaces")]
    corners: crate::composition::CornerRadii,
    #[cfg(feature = "surfaces")]
    fill: Option<&'static PartFill>,
}
impl StateRule {
    const COLOR: u8 = 1;
    const BORDER: u8 = 2;
    const RADIUS: u8 = 4;
    #[cfg(feature = "surfaces")]
    const CORNERS: u8 = 8;
    pub(super) const EMPTY: Self = Self::new(0, StatePaint::EMPTY);

    const fn new(key: u8, paint: StatePaint) -> Self {
        let black = Rgb565::new(0, 0, 0);
        let mut rule = Self {
            key,
            fields: 0,
            color: black,
            stroke: black,
            width: 0,
            radius: 0,
            #[cfg(feature = "surfaces")]
            corners: crate::composition::CornerRadii::ZERO,
            #[cfg(feature = "surfaces")]
            fill: paint.fill,
        };
        if let Some(color) = paint.color {
            rule.fields |= Self::COLOR;
            rule.color = color;
        }
        if let Some((color, width)) = paint.border {
            rule.fields |= Self::BORDER;
            rule.stroke = color;
            rule.width = width;
        }
        if let Some(radius) = paint.radius {
            rule.fields |= Self::RADIUS;
            rule.radius = radius;
        }
        #[cfg(feature = "surfaces")]
        if let Some(corners) = paint.corners {
            rule.fields |= Self::CORNERS;
            rule.corners = corners;
        }
        rule
    }

    const fn paint(self) -> StatePaint {
        StatePaint {
            color: if self.fields & Self::COLOR != 0 {
                Some(self.color)
            } else {
                None
            },
            border: if self.fields & Self::BORDER != 0 {
                Some((self.stroke, self.width))
            } else {
                None
            },
            radius: if self.fields & Self::RADIUS != 0 {
                Some(self.radius)
            } else {
                None
            },
            #[cfg(feature = "surfaces")]
            corners: if self.fields & Self::CORNERS != 0 {
                Some(self.corners)
            } else {
                None
            },
            #[cfg(feature = "surfaces")]
            fill: self.fill,
        }
    }
    const fn overlay(&mut self, change: StatePaint) {
        let mut paint = self.paint();
        paint.merge(change);
        *self = Self::new(self.key, paint);
    }
    // Keep a canonical ordering for interning. A count beyond the slice length
    // records overflow without losing or modifying a previously installed style.
    const fn insert(rules: &mut [Self], count: &mut u8, rule: Self) {
        if *count as usize > rules.len() {
            return;
        }
        let mut i = 0;
        while i < *count as usize {
            if rules[i].key == rule.key {
                rules[i].overlay(rule.paint());
                return;
            }
            if rules[i].key > rule.key {
                break;
            }
            i += 1;
        }
        let mut end = *count as usize;
        *count += 1;
        if end == rules.len() {
            return;
        } // Report exhaustion at mount, before mutating the scene.
        while end > i {
            rules[end] = rules[end - 1];
            end -= 1;
        }
        rules[i] = rule;
    }
    const STATES: [VisualState; 6] = [
        VisualState::CHECKED,
        VisualState::FOCUSED,
        VisualState::HOVERED,
        VisualState::EDITING,
        VisualState::PRESSED,
        VisualState::DISABLED,
    ];
    const ROLES: [WidgetPart; 9] = [
        WidgetPart::Main,
        WidgetPart::Background,
        WidgetPart::Track,
        WidgetPart::Indicator,
        WidgetPart::Knob,
        WidgetPart::Content,
        WidgetPart::FocusRing,
        WidgetPart::Icon,
        WidgetPart::Foreground,
    ];
    const fn priority(state: VisualState) -> u8 {
        match state {
            VisualState::CHECKED => 0,
            VisualState::FOCUSED => 1,
            VisualState::HOVERED => 2,
            VisualState::EDITING => 3,
            VisualState::PRESSED => 4,
            VisualState::DISABLED => 5,
            _ => panic!("expected one visual state"),
        }
    }
    const fn role_id(role: WidgetPart) -> u8 {
        match role {
            WidgetPart::Main => 0,
            WidgetPart::Background => 1,
            WidgetPart::Track => 2,
            WidgetPart::Indicator => 3,
            WidgetPart::Knob => 4,
            WidgetPart::Content => 5,
            WidgetPart::FocusRing => 6,
            WidgetPart::Icon => 7,
            WidgetPart::Foreground => 8,
            WidgetPart::Custom(_) => panic!("unsupported state role"),
        }
    }
    const fn state(self) -> VisualState {
        Self::STATES[(self.key >> 4) as usize]
    }
    const fn role(self) -> WidgetPart {
        Self::ROLES[(self.key & 15) as usize]
    }
}

impl ResolvedParts {
    #[cfg(feature = "surfaces")]
    pub(crate) fn higher_body_radius_than(&self, state: VisualState) -> bool {
        self.rules
            .iter()
            .take(usize::from(self.rule_count))
            .rev()
            .find(|rule| {
                rule.key & 15 == StateRule::role_id(WidgetPart::Background)
                    && rule.fields & (StateRule::CORNERS | StateRule::RADIUS) != 0
                    && self.paint_state.contains(rule.state())
                    // The pressed channel blends over the current checked shape;
                    // only an immediate rule can replace that interpolation.
                    && !matches!(rule.state(), VisualState::CHECKED | VisualState::PRESSED)
            })
            .is_some_and(|rule| (rule.key >> 4) > StateRule::priority(state))
    }
    pub(super) fn active_color(&self, role: WidgetPart, state: VisualState) -> Option<Rgb565> {
        let focus = self.paint_state.0 & (VisualState::FOCUSED.0 | VisualState::EDITING.0);
        let state = VisualState(state.0 | focus);
        if self.state_mask & state.0 == 0 {
            return None;
        }
        self.rules
            .iter()
            .take(usize::from(self.rule_count))
            .rev()
            .filter(|rule| {
                rule.key & 15 == StateRule::role_id(role) && state.contains(rule.state())
            })
            .find_map(|rule| rule.paint().solid_color())
    }
    pub(super) const fn state_paint(&self, role: WidgetPart, state: VisualState) -> StatePaint {
        if self.state_mask & state.0 != 0 {
            let key = (StateRule::priority(state) << 4) | StateRule::role_id(role);
            let mut i = 0;
            while i < self.rule_count as usize && i < self.rules.len() {
                let rule = self.rules[i];
                if rule.key == key {
                    return rule.paint();
                }
                i += 1;
            }
        }
        StatePaint::EMPTY
    }
    pub(super) const fn insert_rule(&mut self, rule: StateRule) {
        StateRule::insert(&mut self.rules, &mut self.rule_count, rule);
        if self.rule_count as usize <= self.rules.len() {
            self.state_mask |= rule.state().0;
        }
    }
    pub(crate) fn for_state(&self, state: VisualState) -> Option<Self> {
        if self.state_mask & state.0 == 0 {
            return None;
        }
        let mut resolved = *self;
        for rule in &self.rules[..usize::from(self.rule_count)] {
            if state.contains(rule.state()) {
                let patch = rule.paint();
                #[cfg(feature = "surfaces")]
                let patch = if matches!(rule.role(), WidgetPart::Background)
                    && matches!(rule.state(), VisualState::PRESSED | VisualState::CHECKED)
                {
                    // Body corners interpolate from the resting shape in resolve_node_radii.
                    StatePaint {
                        radius: None,
                        corners: None,
                        ..patch
                    }
                } else {
                    patch
                };
                resolved.apply_paint(rule.role(), patch);
            }
        }
        let base_colors = HAS_BODY_COLOR | HAS_CONTENT_COLOR;
        resolved.present = (resolved.present & !base_colors) | (self.present & base_colors);
        resolved.body_color = self.body_color;
        resolved.content_color = self.content_color;
        resolved.paint_state = state;
        Some(resolved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_zero_paint_overrides_inherited_state_properties() {
        if crate::capacity::MAX_PART_STATES == 0 {
            return;
        }
        let light = Rgb565::new(31, 63, 31);
        let black = Rgb565::new(0, 0, 0);
        let base =
            Slider::parts().knob(PartStyle::new().solid(light).border(light, 3).radius(7).on(
                VisualState::PRESSED,
                PartStyle::new().solid(light).border(light, 2).radius(5),
            ));
        let page = Slider::parts().knob(
            PartStyle::new()
                .on(VisualState::PRESSED, PartStyle::new().solid(black))
                .on(
                    VisualState::PRESSED,
                    PartStyle::new().border(black, 0).radius(0),
                ),
        );
        let style = base.merge(page).resolved();
        assert_eq!(style.state_rule_count(), 1);
        assert_eq!(style.knob_color(), Some(light));
        assert_eq!(style.knob_radius(), Some(7));
        let pressed = style.for_state(VisualState::PRESSED).unwrap();
        assert_eq!(pressed.knob_color(), Some(black));
        assert_eq!(pressed.knob_radius(), Some(0));
        assert_eq!(
            pressed.part_border(WidgetPart::Knob, Some(light), 3),
            (Some(black), 0)
        );
    }

    #[test]
    fn state_budget_counts_pairs_and_rejects_overflow_before_replacing_a_style() {
        if MAX_PART_STYLES == 0 {
            return;
        }
        let mut table = PartStyles::EMPTY;
        let color = Rgb565::new(5, 10, 15);
        let normal = Slider::parts().knob(PartStyle::new().solid(color));
        table.merge(0, normal.resolved()).unwrap();
        let mut pairs = 0;
        for role in [
            WidgetPart::Background,
            WidgetPart::Track,
            WidgetPart::Indicator,
            WidgetPart::Knob,
        ] {
            for state in [
                VisualState::CHECKED,
                VisualState::PRESSED,
                VisualState::DISABLED,
            ] {
                let change = PartStyle::new().on(state, PartStyle::new().solid(color));
                let add = ResolvedParts::ZERO.apply_part(role, change);
                let before = *table.get(0);
                if pairs == crate::capacity::MAX_PART_STATES {
                    assert_eq!(table.merge(0, add), Err(BuildError::PartStyles));
                    assert_eq!(*table.get(0), before);
                    return;
                }
                table.merge(0, add).unwrap();
                table.merge(0, add).unwrap();
                pairs += 1;
                assert_eq!(table.get(0).state_rule_count(), pairs);
            }
        }
    }
}
