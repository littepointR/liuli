//! A bounded row/column declaration shared by retained and direct page backends.
//! Nodes are in parent-before-child order. Groups have stable keys like leaf widgets.
use crate::{Menu, MenuState, Theme};
use liuli::prelude::*;

#[cfg(feature = "mono")]
pub mod mono;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Column,
    Row,
    Label,
    Title,
    ProgressBar,
    Menu,
}

impl Control {
    /// Fill the available major axis for a group or flexible leaf.
    fn grows(self, horizontal: bool) -> bool {
        match self {
            Self::Column | Self::Menu => true,
            Self::Row | Self::ProgressBar => horizontal,
            Self::Label | Self::Title => false,
        }
    }
}

#[derive(Clone, Copy)]
pub struct FlowItem {
    pub parent: usize,
    pub key: Key,
    pub control: Control,
}
impl FlowItem {
    pub const fn new(parent: usize, key: Key, control: Control) -> Self {
        Self {
            parent,
            key,
            control,
        }
    }
}

/// Live values are separate from the immutable layout, which can reside in flash.
pub trait FlowValues {
    fn text(&self, key: Key) -> &str;
    fn percent(&self, key: Key) -> u8;
    /// A flat surface is the default. The retained backend resolves this token in the theme.
    fn elevation(&self, _key: Key) -> crate::Elevation {
        crate::Elevation::Flat
    }
}

pub struct FlowLayout<const N: usize> {
    items: [FlowItem; N],
}
impl<const N: usize> FlowLayout<N> {
    pub const fn node_count(&self) -> usize {
        N
    }

    pub const fn new(items: [FlowItem; N]) -> Self {
        assert!(N > 0 && matches!(items[0].control, Control::Column | Control::Row));
        let mut i = 1;
        while i < N {
            assert!(
                items[i].parent < i
                    && matches!(
                        items[items[i].parent].control,
                        Control::Column | Control::Row
                    )
            );
            let mut j = 0;
            while j < i {
                assert!(items[j].key.0 != items[i].key.0);
                j += 1;
            }
            i += 1;
        }
        Self { items }
    }

    /// Use the standard layout engine, progress style, navigation and hit testing.
    pub fn mount<A: Copy, const D: usize, const I: usize, const H: u16, const R: u16>(
        &self,
        ui: &mut Children<'_, '_>,
        values: &impl FlowValues,
        menu: Menu<'_, A, I, H, R>,
        state: &MenuState<D>,
        theme: impl core::borrow::Borrow<Theme>,
    ) -> Result<(), BuildError> {
        self.mount_item(0, ui, values, menu, state, theme.borrow())
    }
    fn mount_item<A: Copy, const D: usize, const I: usize, const H: u16, const R: u16>(
        &self,
        index: usize,
        ui: &mut Children<'_, '_>,
        values: &impl FlowValues,
        menu: Menu<'_, A, I, H, R>,
        state: &MenuState<D>,
        t: &Theme,
    ) -> Result<(), BuildError> {
        let item = self.items[index];
        let fill = Length::Fill(1);
        match item.control {
            Control::Column | Control::Row => {
                let children = |group: &mut Children<'_, '_>| {
                    for i in index + 1..N {
                        if self.items[i].parent == index {
                            self.mount_item(i, group, values, menu, state, t)?;
                        }
                    }
                    Ok(())
                };
                let mut props = NodeProps::new();
                if index == 0 || item.control.grows(true) {
                    props = props.width(fill);
                }
                if index == 0 || item.control.grows(false) {
                    props = props.height(fill);
                }
                if index == 0 {
                    props = props
                        .bg(t.background)
                        .padding(EdgeInsets::symmetric(t.density.pad_x, 0));
                }
                if item.control == Control::Column {
                    ui.column(item.key, props, children)
                } else {
                    ui.row(
                        item.key,
                        props.gap(t.spacing()).align_cross(Align::Center),
                        children,
                    )
                }
            }
            Control::Title | Control::Label => {
                let text = ui.text_dyn(values.text(item.key))?;
                let style = if item.control == Control::Title {
                    t.title()
                } else {
                    t.caption()
                };
                ui.label(item.key, style.text(text))
            }
            Control::ProgressBar => {
                ui.progress_bar(
                    item.key,
                    t.progress_bar(i16::from(values.percent(item.key)))
                        .width(fill),
                )?;
                Ok(())
            }
            Control::Menu => {
                if item.key != menu.key {
                    return Err(BuildError::InvalidRange);
                }
                ui.show(menu.component(state, t))
            }
        }?;
        #[cfg(feature = "flow-elevation")]
        {
            let elevation = values.elevation(item.key);
            if elevation != crate::Elevation::Flat {
                ui.decorate(item.key, t.elevation(elevation))?;
            }
        }
        Ok(())
    }
}
