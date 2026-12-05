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

#[cfg(feature = "mono")]
impl liuli::core::layout::flow::FlowNode for FlowItem {
    fn parent(&self) -> usize {
        self.parent
    }
    fn axis(&self) -> Option<liuli::core::layout::flow::Axis> {
        use liuli::core::layout::flow::Axis;
        match self.control {
            Control::Column => Some(Axis::Vertical),
            Control::Row => Some(Axis::Horizontal),
            _ => None,
        }
    }
    fn grows(&self, axis: liuli::core::layout::flow::Axis) -> bool {
        self.control
            .grows(axis == liuli::core::layout::flow::Axis::Horizontal)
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

/// Declare the same keyed hierarchy for a retained page and a direct monochrome framebuffer.
/// The compiler derives the parent indices; only the existing immutable layout is retained.
#[macro_export]
macro_rules! flow_page {
    (@count $($kind:ident($key:expr) { $($children:tt)* })*) => {
        0usize $(+ { let _ = stringify!($kind); 1 + $crate::flow_page!(@count $($children)*) })*
    };
    (@write $items:ident, $next:ident, $parent:expr; $($kind:ident($key:expr) { $($children:tt)* })*) => {
        $({
            let slot = $next;
            $items[slot] = $crate::flow::FlowItem::new($parent, $key, $crate::flow::Control::$kind);
            $next += 1;
            $crate::flow_page!(@write $items, $next, slot; $($children)*);
        })*
    };
    ($root:ident($key:expr) { $($children:tt)* }) => {{
        let mut items = [
            $crate::flow::FlowItem::new(0, $key, $crate::flow::Control::$root);
            1 + $crate::flow_page!(@count $($children)*)
        ];
        let mut next = 1;
        $crate::flow_page!(@write items, next, 0; $($children)*);
        let _ = next;
        $crate::flow::FlowLayout::new(items)
    }};
}
pub use crate::flow_page as page;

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
        let theme = theme.borrow();
        self.mount_with(ui, values, theme, |key, ui| {
            if key != menu.key {
                return Err(BuildError::InvalidRange);
            }
            ui.show(menu.component(state, theme))
        })
    }
    /// Mount each declared menu by its stable key. A page without menus never calls the callback.
    pub fn mount_with(
        &self,
        ui: &mut Children<'_, '_>,
        values: &impl FlowValues,
        theme: &Theme,
        mut mount_menu: impl FnMut(Key, &mut Children<'_, '_>) -> Result<(), BuildError>,
    ) -> Result<(), BuildError> {
        self.mount_item(0, ui, values, theme, &mut mount_menu)
    }

    fn mount_item(
        &self,
        index: usize,
        ui: &mut Children<'_, '_>,
        values: &impl FlowValues,
        t: &Theme,
        mount_menu: &mut impl FnMut(Key, &mut Children<'_, '_>) -> Result<(), BuildError>,
    ) -> Result<(), BuildError> {
        let item = self.items[index];
        let fill = Length::Fill(1);
        match item.control {
            Control::Column | Control::Row => {
                let children = |group: &mut Children<'_, '_>| {
                    for i in index + 1..N {
                        if self.items[i].parent == index {
                            self.mount_item(i, group, values, t, mount_menu)?;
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
                    ui.container(item.key, NodeKind::Column, props, children)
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
                ui.leaf(item.key, NodeKind::Label, style.text(text))
            }
            Control::ProgressBar => {
                ui.progress_bar(
                    item.key,
                    t.progress_bar(i16::from(values.percent(item.key)))
                        .width(fill),
                )?;
                Ok(())
            }
            Control::Menu => mount_menu(item.key, ui),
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
