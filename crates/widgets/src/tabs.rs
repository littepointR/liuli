//! A controlled tab set. Pages use stable keys for input and typed IDs for application state.
use crate::Theme;
use liuli::prelude::*;

pub use liuli::core::view::{FocusScope, TabLayout};

/// Explicit product UX policy for how [`Tabs`] handles bar wrapping, activation timing, and panel focus trapping.
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub enum TabActivation {
    /// Moving focus across tab headers immediately switches the active tab page.
    Immediate,
    /// Moving focus across tab headers highlights the tab and waits for explicit `Activate` to switch pages.
    OnConfirm,
}

/// Product-level focus & activation policy for [`Tabs`].
#[derive(Clone, Copy, Eq, PartialEq, Debug)]
pub struct TabsPolicy {
    pub activation: TabActivation,
    pub wrap: bool,
    pub panel_scope: FocusScope,
}

impl TabsPolicy {
    /// Immediate activation on arrow/rotary move, wrapping ends, pass-through panel focus.
    pub const DEFAULT: Self = Self {
        activation: TabActivation::Immediate,
        wrap: true,
        panel_scope: FocusScope::None,
    };

    /// Cyclic focus loop inside each tab panel (`Back` exits back to the active tab header).
    pub const CYCLIC_PANEL: Self = Self {
        activation: TabActivation::Immediate,
        wrap: true,
        panel_scope: FocusScope::ScopeCycle,
    };

    /// 2D arrows exit the tab panel edges while linear `Next/Prev` cycles inside the panel.
    pub const DIRECTIONAL_PANEL: Self = Self {
        activation: TabActivation::Immediate,
        wrap: true,
        panel_scope: FocusScope::ScopeDirectionalExit,
    };

    #[inline]
    pub const fn with_activation(mut self, activation: TabActivation) -> Self {
        self.activation = activation;
        self
    }

    #[inline]
    pub const fn with_wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }

    #[inline]
    pub const fn with_panel_scope(mut self, panel_scope: FocusScope) -> Self {
        self.panel_scope = panel_scope;
        self
    }

    /// Map this tab-bar policy to its engine [`FocusScope`].
    #[inline]
    pub const fn bar_focus_scope(self) -> FocusScope {
        match (self.wrap, self.activation) {
            (true, TabActivation::Immediate) => FocusScope::GroupImmediateWrap,
            (false, TabActivation::Immediate) => FocusScope::GroupImmediateClamp,
            (true, TabActivation::OnConfirm) => FocusScope::GroupDeferredWrap,
            (false, TabActivation::OnConfirm) => FocusScope::GroupDeferredClamp,
        }
    }
}

impl Default for TabsPolicy {
    fn default() -> Self {
        Self::DEFAULT
    }
}

pub struct TabPage<Id, M> {
    pub id: Id,
    pub key: Key,
    pub title: TextRef,
    pub icon: IconKind,
    pub build: fn(&M, Theme, &mut Children<'_, '_>) -> Result<(), BuildError>,
}

impl<Id, M> TabPage<Id, M> {
    pub const fn new(
        id: Id,
        key: Key,
        title: TextRef,
        build: fn(&M, Theme, &mut Children<'_, '_>) -> Result<(), BuildError>,
    ) -> Self {
        Self {
            id,
            key,
            title,
            build,
            icon: IconKind::None,
        }
    }
}

impl<Id, M> TabPage<Id, M> {
    pub const fn with_icon(mut self, icon: IconKind) -> Self {
        self.icon = icon;
        self
    }
}

/// The header, action mapping and lazy panel share the same page declarations.
pub struct TabController<'a, Id, M> {
    pages: &'a [TabPage<Id, M>],
    selected: &'a TabPage<Id, M>,
    policy: TabsPolicy,
    bar_customize: Option<fn(NodeProps) -> NodeProps>,
}
impl<'a, Id: Copy + Eq, M> TabController<'a, Id, M> {
    pub fn new(pages: &'a [TabPage<Id, M>], selected: Id) -> Result<Self, BuildError> {
        for (i, p) in pages.iter().enumerate() {
            if pages[..i]
                .iter()
                .any(|other| other.id == p.id || other.key == p.key)
            {
                return Err(BuildError::DuplicateKey);
            }
        }
        let selected = pages
            .iter()
            .find(|p| p.id == selected)
            .ok_or(BuildError::InvalidRange)?;
        Ok(Self {
            pages,
            selected,
            policy: TabsPolicy::DEFAULT,
            bar_customize: None,
        })
    }

    #[inline]
    pub const fn with_policy(mut self, policy: TabsPolicy) -> Self {
        self.policy = policy;
        self
    }

    #[inline]
    pub const fn with_bar_props(mut self, customize: fn(NodeProps) -> NodeProps) -> Self {
        self.bar_customize = Some(customize);
        self
    }

    #[inline]
    pub fn is_tab_key(&self, key: Key) -> bool {
        Self::contains_tab_key(self.pages, key)
    }

    #[inline]
    pub fn contains_tab_key(pages: &[TabPage<Id, M>], key: Key) -> bool {
        pages.iter().any(|p| p.key == key)
    }

    pub fn selection(&self, event: UiAction) -> Option<Id> {
        if event.kind != ActionKind::Activate {
            return None;
        }
        self.pages.iter().find(|p| p.key == event.key).map(|p| p.id)
    }
    /// Build the header and lazy panel inside the caller's column.
    pub fn view(
        &self,
        ui: &mut Children<'_, '_>,
        keys: [Key; 2],
        model: &M,
        t: impl core::borrow::Borrow<Theme>,
    ) -> Result<(), BuildError> {
        let t = t.borrow();
        self.header(ui, keys[0], TabLayout::Scroll, t)?;
        self.panel(
            ui,
            keys[1],
            NodeProps::new().size(Length::Fill(1), Length::Fill(1)),
            model,
            t,
        )
    }

    pub fn header(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        layout: TabLayout,
        t: impl core::borrow::Borrow<Theme>,
    ) -> Result<(), BuildError> {
        self.header_with(ui, key, layout, t, |_| Ok(()), |_| Ok(()))
    }
    /// Accessories use their measured widths. The strip receives a separate line when needed.
    pub fn header_with(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        layout: TabLayout,
        t: impl core::borrow::Borrow<Theme>,
        leading: impl FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
        trailing: impl FnOnce(&mut Children<'_, '_>) -> Result<(), BuildError>,
    ) -> Result<(), BuildError> {
        let t = t.borrow();
        let mut props = bar_props(t).focus_scope(self.policy.bar_focus_scope());
        if let Some(f) = self.bar_customize {
            props = f(props);
        }
        ui.tab_bar(key, layout, props, |bar| {
            leading(bar)?;
            for page in self.pages {
                tab_item(bar, page.key, page.title, page.icon, self.selected.key, t)?;
            }
            trailing(bar)
        })
    }
    pub fn panel(
        &self,
        ui: &mut Children<'_, '_>,
        key: Key,
        props: NodeProps,
        model: &M,
        t: impl core::borrow::Borrow<Theme>,
    ) -> Result<(), BuildError> {
        let t = *t.borrow();
        let eff_props = if props.focus_scope == FocusScope::None
            && self.policy.panel_scope != FocusScope::None
        {
            props.focus_scope(self.policy.panel_scope)
        } else {
            props
        };
        let page = ui.variant_with(self.selected, self.pages.len(), |i| &self.pages[i]);
        ui.tab_panel(key, page.key, eff_props, |panel| {
            (page.build)(model, t, panel)
        })
    }
}

fn bar_props(t: &Theme) -> NodeProps {
    let tab_parts = t.parts.resolve(crate::WidgetClass::TAB);
    let is_fill = tab_parts.indicator_layout().shape == IndicatorShape::Fill;
    let bg = if is_fill {
        tab_parts.track_color().or(Some(t.surface_alt))
    } else {
        Some(t.surface)
    };
    NodeProps {
        scroll: Some(t.scroll_policy(ScrollPolicy::FREE)),
        width: Length::Fill(1),
        height: Length::Content,
        gap: t.spacing(),
        bg,
        fg: t.text,
        accent: t.accent,
        focus_color: t.focus,
        overlay_color: t.border,
        radius: t.radius(),
        style_source: t.source.declared().with_variant("tab-bar"),
        ..NodeProps::new()
    }
}
fn tab_item(
    ui: &mut Children<'_, '_>,
    key: Key,
    title: TextRef,
    icon: IconKind,
    selected: Key,
    t: &Theme,
) -> Result<(), BuildError> {
    let checked = key == selected;
    let tab_parts = t.parts.resolve(crate::WidgetClass::TAB);
    let ind_shape = tab_parts.indicator_layout().shape;
    let is_invert = ind_shape == IndicatorShape::Invert;
    let is_fill = ind_shape == IndicatorShape::Fill;
    let checked_motion = t.motion.state(MotionState::Checked, None);
    let fg = if is_fill {
        if checked {
            let ind_bg = tab_parts.indicator_color().unwrap_or(t.accent);
            crate::canvas_ext::contrast_text_on(ind_bg, t.text, t.on_accent)
        } else {
            let track_bg = tab_parts.track_color().unwrap_or(t.surface_alt);
            let preferred = crate::canvas_ext::contrast_text_on(track_bg, t.text_muted, t.text);
            if crate::tokens::contrast_ratio_x10(track_bg, preferred) >= 45 {
                preferred
            } else {
                crate::canvas_ext::contrast_text_on(
                    track_bg,
                    crate::rgb8(0, 0, 0),
                    crate::rgb8(255, 255, 255),
                )
            }
        }
    } else if checked && !is_invert {
        let surface_bg = t.surface;
        if crate::tokens::contrast_ratio_x10(surface_bg, t.accent) >= 45 {
            t.accent
        } else {
            crate::canvas_ext::contrast_text_on(surface_bg, t.text, t.accent)
        }
    } else {
        t.text
    };
    let mut props = NodeProps {
        parts: tab_parts,
        width: Length::Content,
        height: Length::Content,
        text: title,
        icon,
        checked,
        min: t.density.control_height as i16,
        max_lines: 1,
        ellipsis: EllipsisMode::End,
        focusable: true,
        clickable: true,
        fg,
        accent: t.accent,
        overlay_color: t.border,
        align_cross: Align::Center,
        padding: EdgeInsets::symmetric(t.density.pad_x, t.density.pad_y),
        radius: t.radius(),
        smooth_corners: t.shape.smooth_corners,
        font: t.typography.body,
        letter_spacing: t.typography.letter_spacing,
        focus_color: t.focus,
        focus_ring: FocusRingStyle {
            offset: 0,
            ..t.interaction.focus
        },
        press_feedback: t.interaction.press_surface,
        style_source: t.source.declared().with_variant("tab"),
        ..NodeProps::new()
    };
    if is_invert {
        props = props.state_motion_channels(
            StateMotionMask::PRESSED,
            checked_motion.duration_ms,
            checked_motion.easing,
        );
    }
    let props = props.state_motion(checked_motion);
    ui.leaf(key, NodeKind::Tab, props)
}

/// Standalone tab header bar for callers that manage the content panel separately.
#[derive(Clone, Copy, Debug)]
pub struct Tabs<'a> {
    pub items: &'a [(Key, TextRef)],
    pub selected: Key,
    pub layout: TabLayout,
}

impl<'a> Tabs<'a> {
    #[inline]
    pub const fn new(items: &'a [(Key, TextRef)], selected: Key) -> Self {
        Self {
            items,
            selected,
            layout: TabLayout::Scroll,
        }
    }

    #[inline]
    pub const fn layout(mut self, layout: TabLayout) -> Self {
        self.layout = layout;
        self
    }

    #[track_caller]
    pub fn show(
        self,
        ui: &mut Children<'_, '_>,
        key: Key,
        theme: impl core::borrow::Borrow<Theme>,
    ) -> Result<(), BuildError> {
        let t = theme.borrow();
        let props = bar_props(t).focus_scope(TabsPolicy::DEFAULT.bar_focus_scope());
        ui.tab_bar(key, self.layout, props, |bar| {
            for &(id, title) in self.items {
                tab_item(bar, id, title, IconKind::None, self.selected, t)?;
            }
            Ok(())
        })
    }
}
