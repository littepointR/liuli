use core::fmt;
use liuli::prelude::*;

use crate::style::{ButtonVariant, Elevation, SurfaceSpec};
use crate::theme::{Style, Theme};
use crate::tokens::{ComponentParts, Density, EffectsConfig, Shape};
use crate::{DialogKeys, DialogSpec, dialog, number_editor, selector, tabs, toast};

#[inline]
fn apply_mono(mut props: NodeProps, theme: &Theme) -> NodeProps {
    if props.monochrome.is_none() {
        props.monochrome = Some(theme.is_monochrome());
    }
    props
}

/// Stack-scoped UI builder pairing `Children` with a `Theme` for consistent styling,
/// automatic `SurfaceSpec` material/effect resolution, and clean local theme scoping.
pub struct ThemedUi<'a, 'b, 'p> {
    ui: &'p mut Children<'a, 'b>,
    theme: Theme,
}

impl<'a, 'b, 'p> ThemedUi<'a, 'b, 'p> {
    #[inline]
    pub fn new(ui: &'p mut Children<'a, 'b>, theme: impl core::borrow::Borrow<Theme>) -> Self {
        Self {
            ui,
            theme: *theme.borrow(),
        }
    }

    #[inline]
    pub fn theme(&self) -> Theme {
        self.theme
    }

    #[inline]
    pub fn raw(&mut self) -> &mut Children<'a, 'b> {
        self.ui
    }

    #[inline]
    pub fn with_theme<R>(
        &mut self,
        theme: impl core::borrow::Borrow<Theme>,
        f: impl FnOnce(&mut ThemedUi<'a, '_, '_>) -> R,
    ) -> R {
        let mut theme = *theme.borrow();
        theme.motion.reduced |= self.theme.motion.reduced;
        let mut child = ThemedUi { ui: self.ui, theme };
        f(&mut child)
    }

    #[inline]
    #[track_caller]
    pub fn with_style<R>(
        &mut self,
        style: Style,
        f: impl FnOnce(&mut ThemedUi<'a, '_, '_>) -> R,
    ) -> R {
        let next = self.theme.with(style);
        self.with_theme(next, f)
    }

    #[inline]
    #[track_caller]
    pub fn with_effects<R>(
        &mut self,
        effects: EffectsConfig,
        f: impl FnOnce(&mut ThemedUi<'a, '_, '_>) -> R,
    ) -> R {
        let next = self.theme.with_effects(effects);
        self.with_theme(next, f)
    }

    #[inline]
    #[track_caller]
    pub fn with_density<R>(
        &mut self,
        density: Density,
        f: impl FnOnce(&mut ThemedUi<'a, '_, '_>) -> R,
    ) -> R {
        let next = self.theme.with_density(density);
        self.with_theme(next, f)
    }

    #[inline]
    #[track_caller]
    pub fn with_shape<R>(
        &mut self,
        shape: Shape,
        f: impl FnOnce(&mut ThemedUi<'a, '_, '_>) -> R,
    ) -> R {
        let next = self.theme.with_shape(shape);
        self.with_theme(next, f)
    }

    #[inline]
    #[track_caller]
    pub fn with_parts<R>(
        &mut self,
        parts: ComponentParts,
        f: impl FnOnce(&mut ThemedUi<'a, '_, '_>) -> R,
    ) -> R {
        let next = self.theme.with_parts(parts);
        self.with_theme(next, f)
    }

    #[inline]
    pub fn row<F>(&mut self, key: Key, props: NodeProps, f: F) -> Result<(), BuildError>
    where
        F: FnOnce(&mut ThemedUi<'a, '_, '_>) -> Result<(), BuildError>,
    {
        let t = self.theme;
        self.ui
            .row(key, apply_mono(props, &t), |c| f(&mut ThemedUi::new(c, t)))
    }

    #[inline]
    pub fn column<F>(&mut self, key: Key, props: NodeProps, f: F) -> Result<(), BuildError>
    where
        F: FnOnce(&mut ThemedUi<'a, '_, '_>) -> Result<(), BuildError>,
    {
        let t = self.theme;
        self.ui
            .column(key, apply_mono(props, &t), |c| f(&mut ThemedUi::new(c, t)))
    }

    #[inline]
    pub fn stack<F>(&mut self, key: Key, props: NodeProps, f: F) -> Result<(), BuildError>
    where
        F: FnOnce(&mut ThemedUi<'a, '_, '_>) -> Result<(), BuildError>,
    {
        let t = self.theme;
        self.ui
            .stack(key, apply_mono(props, &t), |c| f(&mut ThemedUi::new(c, t)))
    }

    #[inline]
    pub fn scroll_y<F>(&mut self, key: Key, props: NodeProps, f: F) -> Result<(), BuildError>
    where
        F: FnOnce(&mut ThemedUi<'a, '_, '_>) -> Result<(), BuildError>,
    {
        let t = self.theme;
        let props = apply_mono(
            NodeProps {
                scroll: props
                    .scroll
                    .or(t.motion.reduced.then_some(ScrollPolicy::DIRECT))
                    .map(|p| t.scroll_policy(p)),
                parts: t
                    .parts
                    .resolve(crate::WidgetClass::SCROLLBAR)
                    .merge(props.parts),
                ..props
            },
            &t,
        );
        self.ui
            .scroll_y(key, props, |c| f(&mut ThemedUi::new(c, t)))
    }

    #[inline]
    pub fn scroll_x<F>(&mut self, key: Key, props: NodeProps, f: F) -> Result<(), BuildError>
    where
        F: FnOnce(&mut ThemedUi<'a, '_, '_>) -> Result<(), BuildError>,
    {
        let t = self.theme;
        let props = apply_mono(
            NodeProps {
                scroll: props
                    .scroll
                    .or(t.motion.reduced.then_some(ScrollPolicy::DIRECT))
                    .map(|p| t.scroll_policy(p)),
                parts: t
                    .parts
                    .resolve(crate::WidgetClass::SCROLLBAR)
                    .merge(props.parts),
                ..props
            },
            &t,
        );
        self.ui
            .scroll_x(key, props, |c| f(&mut ThemedUi::new(c, t)))
    }

    #[inline]
    pub fn grid<F>(&mut self, key: Key, cols: u8, props: NodeProps, f: F) -> Result<(), BuildError>
    where
        F: FnOnce(&mut ThemedUi<'a, '_, '_>) -> Result<(), BuildError>,
    {
        let t = self.theme;
        self.ui.grid(key, cols, apply_mono(props, &t), |c| {
            f(&mut ThemedUi::new(c, t))
        })
    }

    /// Build a themed track grid. Cell order follows direct child declaration order.
    #[cfg(feature = "grid-tracks")]
    pub fn grid_tracks<F>(
        &mut self,
        key: Key,
        template: &'static GridTemplate,
        props: NodeProps,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut ThemedUi<'a, '_, '_>) -> Result<(), BuildError>,
    {
        let t = self.theme;
        self.ui
            .grid_tracks(key, template, apply_mono(props, &t), |c| {
                f(&mut ThemedUi::new(c, t))
            })
    }

    /// Select the track template using the available inner width of this container.
    #[cfg(feature = "responsive-grid")]
    pub fn responsive_grid<F>(
        &mut self,
        key: Key,
        base: &'static GridTemplate,
        breakpoint: &'static GridBreakpoint,
        props: NodeProps,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut ThemedUi<'a, '_, '_>) -> Result<(), BuildError>,
    {
        let t = self.theme;
        self.ui
            .responsive_grid(key, base, breakpoint, apply_mono(props, &t), |c| {
                f(&mut ThemedUi::new(c, t))
            })
    }

    #[inline]
    pub fn wrap<F>(&mut self, key: Key, props: NodeProps, f: F) -> Result<(), BuildError>
    where
        F: FnOnce(&mut ThemedUi<'a, '_, '_>) -> Result<(), BuildError>,
    {
        let t = self.theme;
        self.ui
            .wrap(key, apply_mono(props, &t), |c| f(&mut ThemedUi::new(c, t)))
    }

    #[inline]
    pub fn custom_container<F>(
        &mut self,
        key: Key,
        props: NodeProps,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut ThemedUi<'a, '_, '_>) -> Result<(), BuildError>,
    {
        let t = self.theme;
        self.ui
            .custom_container(key, apply_mono(props, &t), |c| f(&mut ThemedUi::new(c, t)))
    }

    /// Declare a themed column container with resolved `SurfaceSpec` props & effects.
    #[track_caller]
    pub fn surface_column<F>(
        &mut self,
        key: Key,
        spec: SurfaceSpec,
        base: NodeProps,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut ThemedUi<'a, '_, '_>) -> Result<(), BuildError>,
    {
        let t = self.theme;
        let resolved = t.resolve_surface(spec, base);
        self.ui
            .column(key, resolved.props, |c| f(&mut ThemedUi::new(c, t)))?;
        self.decorate_if_needed(key, resolved.effect)
    }

    /// Declare a themed row container with resolved `SurfaceSpec` props & effects.
    #[track_caller]
    pub fn surface_row<F>(
        &mut self,
        key: Key,
        spec: SurfaceSpec,
        base: NodeProps,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut ThemedUi<'a, '_, '_>) -> Result<(), BuildError>,
    {
        let t = self.theme;
        let resolved = t.resolve_surface(spec, base);
        self.ui
            .row(key, resolved.props, |c| f(&mut ThemedUi::new(c, t)))?;
        self.decorate_if_needed(key, resolved.effect)
    }

    /// Declare a themed stack container with resolved `SurfaceSpec` props & effects.
    #[track_caller]
    pub fn surface_stack<F>(
        &mut self,
        key: Key,
        spec: SurfaceSpec,
        base: NodeProps,
        f: F,
    ) -> Result<(), BuildError>
    where
        F: FnOnce(&mut ThemedUi<'a, '_, '_>) -> Result<(), BuildError>,
    {
        let t = self.theme;
        let resolved = t.resolve_surface(spec, base);
        self.ui
            .stack(key, resolved.props, |c| f(&mut ThemedUi::new(c, t)))?;
        self.decorate_if_needed(key, resolved.effect)
    }

    /// Declare a standard card container (vertical stretch column with card padding and spacing).
    #[track_caller]
    pub fn card<F>(&mut self, key: Key, spec: SurfaceSpec, f: F) -> Result<(), BuildError>
    where
        F: FnOnce(&mut ThemedUi<'a, '_, '_>) -> Result<(), BuildError>,
    {
        let base = self.theme.card();
        self.surface_column(key, spec, base, f)
    }

    #[track_caller]
    pub fn button(
        &mut self,
        key: Key,
        label: impl Into<TextRef>,
        icon: IconKind,
        variant: ButtonVariant,
    ) -> Result<(), BuildError> {
        self.ui.button(
            key,
            NodeProps {
                text: label.into(),
                icon,
                ..self.theme.button(variant)
            },
        )?;
        #[cfg(feature = "interactive-overlays")]
        if self.theme.interaction.proximity_radius > 0 {
            let _ = self
                .ui
                .try_set_proximity_hover(key, self.theme.interaction.proximity_radius);
        }
        Ok(())
    }

    #[track_caller]
    pub fn button_enabled(
        &mut self,
        key: Key,
        label: impl Into<TextRef>,
        icon: IconKind,
        variant: ButtonVariant,
        enabled: bool,
    ) -> Result<(), BuildError> {
        self.ui.button(
            key,
            NodeProps {
                text: label.into(),
                icon,
                ..self.theme.button_state(variant, enabled)
            },
        )?;
        #[cfg(feature = "interactive-overlays")]
        if enabled && self.theme.interaction.proximity_radius > 0 {
            let _ = self
                .ui
                .try_set_proximity_hover(key, self.theme.interaction.proximity_radius);
        }
        Ok(())
    }

    #[track_caller]
    pub fn button_props(
        &mut self,
        key: Key,
        variant: ButtonVariant,
        overrides: NodeProps,
    ) -> Result<(), BuildError> {
        let base = self.theme.button(variant);
        let mut overrides = overrides;
        if overrides.motion_state == MotionState::None {
            overrides = overrides.state_motion(self.theme.motion.state(MotionState::Pressed, None));
        } else if self.theme.motion.reduced {
            overrides.motion_ms = 0;
        }
        self.ui.button(
            key,
            NodeProps {
                style_source: base.style_source,
                parts: base.parts.merge(overrides.parts),
                ..overrides
            },
        )?;
        #[cfg(feature = "interactive-overlays")]
        if self.theme.interaction.proximity_radius > 0 {
            let _ = self
                .ui
                .try_set_proximity_hover(key, self.theme.interaction.proximity_radius);
        }
        Ok(())
    }

    #[track_caller]
    pub fn button_styled(
        &mut self,
        key: Key,
        label: impl Into<TextRef>,
        icon: IconKind,
        variant: ButtonVariant,
        part: WidgetPartStyle,
    ) -> Result<(), BuildError> {
        self.button(key, label, icon, variant)?;
        self.ui.style_parts(key, part)
    }

    #[track_caller]
    pub fn elevated_button(
        &mut self,
        key: Key,
        label: impl Into<TextRef>,
        icon: IconKind,
        variant: ButtonVariant,
        elevation: Elevation,
    ) -> Result<(), BuildError> {
        self.button(key, label, icon, variant)?;
        self.decorate_if_needed(key, self.theme.elevation(elevation))
    }

    #[track_caller]
    pub fn title(&mut self, key: Key, text: TextRef) -> Result<(), BuildError> {
        self.ui.label(
            key,
            NodeProps {
                text,
                ..self.theme.title()
            },
        )
    }

    #[track_caller]
    pub fn display(&mut self, key: Key, text: TextRef) -> Result<(), BuildError> {
        self.ui.label(
            key,
            NodeProps {
                text,
                ..self.theme.display()
            },
        )
    }

    #[track_caller]
    pub fn paragraph(&mut self, key: Key, text: TextRef) -> Result<(), BuildError> {
        self.ui.label(
            key,
            NodeProps {
                text,
                ..self.theme.paragraph()
            },
        )
    }

    #[track_caller]
    pub fn caption(&mut self, key: Key, text: TextRef) -> Result<(), BuildError> {
        self.ui.label(
            key,
            NodeProps {
                text,
                ..self.theme.caption()
            },
        )
    }

    #[track_caller]
    pub fn marquee_label(
        &mut self,
        key: Key,
        text: TextRef,
        marquee: &crate::Marquee,
    ) -> Result<(), BuildError> {
        let mut st = *marquee;
        st.apply_motion(self.theme.motion);
        let mut props = self.theme.caption();
        props.text = text;
        props.monochrome = Some(self.theme.is_monochrome());
        crate::marquee_label(self.ui, key, props, &st)
    }

    #[track_caller]
    pub fn label(&mut self, key: Key, props: NodeProps) -> Result<(), BuildError> {
        self.ui.label(key, props)
    }

    #[track_caller]
    pub fn toggle(&mut self, key: Key, checked: bool) -> Result<(), BuildError> {
        self.ui.toggle(key, self.theme.toggle(checked))
    }

    #[track_caller]
    pub fn toggle_styled(
        &mut self,
        key: Key,
        checked: bool,
        part: WidgetPartStyle,
    ) -> Result<(), BuildError> {
        self.toggle(key, checked)?;
        self.ui.style_parts(key, part)
    }

    /// Standard labeled card row with a stretched text label and a trailing `Toggle`.
    #[track_caller]
    pub fn toggle_row(
        &mut self,
        row_key: Key,
        label_key: Key,
        toggle_key: Key,
        label: TextRef,
        checked: bool,
    ) -> Result<(), BuildError> {
        let t = self.theme;
        let min_h =
            t.density
                .control_height
                .saturating_add(8)
                .max(if t.font() == FontId::Display28 {
                    crate::font_min_line_height(FontId::Display28).saturating_add(8)
                } else {
                    0
                });
        let row_props = NodeProps {
            padding: EdgeInsets::symmetric(t.density.pad_x, t.density.pad_y + 2),
            height: Length::Content,
            align_cross: Align::Center,
            ..t.card()
        };
        self.ui.row(row_key, row_props, |r| {
            r.label(
                label_key,
                NodeProps {
                    text: label,
                    fg: t.text,
                    font: t.font(),
                    wrap: t.typography.wrap,
                    text_gamma: t.typography.gamma,
                    subpixel: t.typography.subpixel,
                    letter_spacing: t.typography.letter_spacing,
                    line_spacing: t.typography.line_spacing,
                    align_cross: Align::Center,
                    width: Length::Fill(1),
                    height: Length::Content,
                    style_source: t.source.declared(),
                    ..NodeProps::new()
                },
            )?;
            r.toggle(toggle_key, t.toggle(checked))
        })?;
        #[cfg(feature = "interactive-overlays")]
        {
            self.ui
                .set_layout_constraints(row_key, None, None, Some(min_h), None)?;
        }
        #[cfg(not(feature = "interactive-overlays"))]
        let _ = min_h;
        Ok(())
    }

    #[track_caller]
    pub fn slider(&mut self, key: Key, value: i16) -> Result<(), BuildError> {
        self.ui.slider(key, self.theme.slider(value))
    }

    #[track_caller]
    pub fn slider_range(
        &mut self,
        key: Key,
        min: i16,
        max: i16,
        step: i16,
        value: i16,
    ) -> Result<(), BuildError> {
        self.ui.slider(
            key,
            NodeProps {
                min,
                max,
                step,
                ..self.theme.slider(value.clamp(min, max))
            },
        )
    }

    #[track_caller]
    pub fn slider_styled(
        &mut self,
        key: Key,
        value: i16,
        part: WidgetPartStyle,
    ) -> Result<(), BuildError> {
        self.slider(key, value)?;
        self.ui.style_parts(key, part)
    }

    #[track_caller]
    pub fn progress_bar(&mut self, key: Key, value: i16) -> Result<(), BuildError> {
        self.ui.progress_bar(key, self.theme.progress_bar(value))
    }

    #[track_caller]
    pub fn progress_bar_styled(
        &mut self,
        key: Key,
        value: i16,
        part: WidgetPartStyle,
    ) -> Result<(), BuildError> {
        self.progress_bar(key, value)?;
        self.ui.style_parts(key, part)
    }

    #[track_caller]
    pub fn sparkline(&mut self, key: Key, samples: &[i16]) -> Result<(), BuildError> {
        self.ui.sparkline(key, samples, self.theme.sparkline())
    }

    #[track_caller]
    pub fn sparkline_ring<const N: usize>(
        &mut self,
        key: Key,
        ring: &SampleRing<N>,
    ) -> Result<(), BuildError> {
        self.ui.sparkline_ring(key, ring, self.theme.sparkline())
    }

    #[inline]
    pub fn tabs(
        &mut self,
        key: Key,
        items: &[(Key, TextRef)],
        selected: Key,
    ) -> Result<(), BuildError> {
        tabs(self.ui, key, items, selected, self.theme)
    }

    pub fn tab_view<Id: Copy + Eq, M>(
        &mut self,
        keys: [Key; 2],
        pages: &[crate::TabPage<Id, M>],
        active: Id,
        model: &M,
    ) -> Result<(), BuildError> {
        crate::Tabs::new(pages, active)?.view(self.ui, keys, model, self.theme)
    }

    pub fn tab_strip(
        &mut self,
        key: Key,
        items: &[(Key, TextRef)],
        active: Key,
        layout: crate::TabLayout,
    ) -> Result<(), BuildError> {
        crate::tab_strip(self.ui, key, items, active, layout, self.theme)
    }

    #[inline]
    pub fn selector(
        &mut self,
        key: Key,
        items: &[(Key, TextRef)],
        selected: Key,
    ) -> Result<(), BuildError> {
        selector(self.ui, key, items, selected, self.theme)
    }

    #[inline]
    pub fn number_editor(
        &mut self,
        key: Key,
        range: core::ops::RangeInclusive<i16>,
        value: i16,
        step: i16,
    ) -> Result<(), BuildError> {
        number_editor(self.ui, key, range, value, step, self.theme)
    }

    #[inline]
    pub fn toast(&mut self, key: Key, text: TextRef) -> Result<(), BuildError> {
        toast(self.ui, key, text, self.theme)
    }

    #[inline]
    pub fn dialog(&mut self, keys: DialogKeys, spec: DialogSpec) -> Result<(), BuildError> {
        dialog(self.ui, keys, spec, self.theme)
    }

    #[inline]
    pub fn custom(&mut self, key: Key, props: NodeProps) -> Result<(), BuildError> {
        self.ui.custom(key, apply_mono(props, &self.theme))
    }

    #[inline]
    pub fn decorate(&mut self, key: Key, style: SurfaceStyle) -> Result<(), BuildError> {
        self.ui.decorate(key, style)
    }

    #[inline]
    pub fn style_parts(&mut self, key: Key, style: WidgetPartStyle) -> Result<(), BuildError> {
        self.ui.style_parts(key, style)
    }

    #[inline]
    pub fn set_offset(&mut self, key: Key, dx: i16, dy: i16) -> Result<(), BuildError> {
        self.ui.set_offset(key, dx, dy)
    }

    #[inline]
    pub fn set_custom_rev(&mut self, key: Key, rev: u32) -> Result<(), BuildError> {
        self.ui.set_custom_rev(key, rev)
    }

    #[cfg(feature = "widget-behaviors")]
    #[inline]
    pub fn set_custom_target(
        &mut self,
        key: Key,
        channel: u8,
        target: i32,
        modular_count: u16,
        immediate: bool,
    ) -> Result<(), BuildError> {
        self.ui
            .set_custom_target(key, channel, target, modular_count, immediate)
    }

    #[track_caller]
    #[inline]
    pub fn checkbox(&mut self, key: Key, label: TextRef, checked: bool) -> Result<(), BuildError> {
        crate::inputs::checkbox(self.ui, key, label, checked, self.theme)
    }

    #[track_caller]
    #[inline]
    pub fn radio(&mut self, key: Key, label: TextRef, selected: bool) -> Result<(), BuildError> {
        crate::inputs::radio(self.ui, key, label, selected, self.theme)
    }

    #[track_caller]
    #[inline]
    pub fn ticked_slider(
        &mut self,
        key: Key,
        range: core::ops::RangeInclusive<i16>,
        value: i16,
        step: i16,
        ticks: u8,
    ) -> Result<(), BuildError> {
        crate::controls::ticked_slider(self.ui, key, range, value, step, ticks, self.theme)
    }

    #[track_caller]
    #[inline]
    pub fn control<S: crate::WidgetControl>(
        &mut self,
        ctrl: &crate::Control<S>,
        width: Length,
    ) -> Result<(), BuildError> {
        ctrl.mount(self.ui, width, self.theme)
    }

    #[track_caller]
    #[inline]
    pub fn roller(
        &mut self,
        key: Key,
        width: Length,
        height: u16,
        state: crate::inputs::RollerState<'_>,
    ) -> Result<(), BuildError> {
        crate::inputs::roller(self.ui, key, width, height, state, self.theme)
    }

    #[track_caller]
    #[inline]
    pub fn gauge(&mut self, key: Key, spec: crate::data::GaugeSpec) -> Result<(), BuildError> {
        crate::data::gauge(self.ui, key, spec, self.theme)
    }

    #[track_caller]
    #[inline]
    pub fn spinner(&mut self, key: Key, diameter: u16, now: InstantMs) -> Result<(), BuildError> {
        crate::data::spinner(self.ui, key, diameter, now, self.theme)
    }

    #[track_caller]
    #[inline]
    pub fn rich_text(&mut self, key: Key, width: Length, height: u16) -> Result<(), BuildError> {
        crate::data::rich_text(self.ui, key, width, height, self.theme)
    }

    #[track_caller]
    #[inline]
    pub fn rich_text_with_input(
        &mut self,
        key: Key,
        width: Length,
        height: u16,
        input: InputSpec,
    ) -> Result<(), BuildError> {
        crate::data::rich_text_with_input(self.ui, key, width, height, input, self.theme)
    }

    #[track_caller]
    #[inline]
    pub fn multi_line_editor<const CAP: usize>(
        &mut self,
        key: Key,
        width: Length,
        height: u16,
        state: &crate::inputs::MultiLineState<CAP>,
    ) -> Result<(), BuildError> {
        crate::inputs::multi_line_editor(self.ui, key, width, height, state, self.theme)
    }

    #[track_caller]
    #[inline]
    pub fn dropdown<O: Copy + Into<TextRef>>(
        &mut self,
        keys: [Key; 3],
        item_base_key: u32,
        options: &[O],
        state: crate::inputs::DropdownState,
    ) -> Result<(), BuildError> {
        crate::inputs::dropdown(self.ui, keys, item_base_key, options, state, self.theme)
    }

    #[track_caller]
    #[inline]
    pub fn data_table<C: Copy + Into<TextRef>>(
        &mut self,
        base_key: u32,
        cols: &[crate::data::TableColumn],
        rows: &[&[C]],
        selected_row: Option<usize>,
        row_height: u16,
    ) -> Result<(), BuildError> {
        crate::data::data_table(
            self.ui,
            base_key,
            cols,
            rows,
            selected_row,
            row_height,
            self.theme,
        )
    }

    #[inline]
    fn decorate_if_needed(&mut self, key: Key, style: SurfaceStyle) -> Result<(), BuildError> {
        if style.composition.is_some() || style.shadow.is_some() || style.layer().is_some() {
            self.ui.decorate(key, style)
        } else {
            Ok(())
        }
    }

    #[inline]
    pub fn text_fmt(&mut self, args: fmt::Arguments<'_>) -> Result<TextRef, BuildError> {
        self.ui.text_fmt(args)
    }

    #[inline]
    pub fn text_dyn(&mut self, s: &str) -> Result<TextRef, BuildError> {
        self.ui.text_dyn(s)
    }
}
