//! Values, bindings and storage for a compiled page.
use liuli::prelude::*;
pub use liuli::core::view::PageBody;
#[cfg(feature = "mono")]
use liuli::core::view::PageContent;
#[cfg(feature = "mono")]
use liuli::core::view::PageSite;

#[cfg(feature = "mono")]
mod state;
#[cfg(feature = "mono")]
pub use state::{InkDisplay, InkStyle, PageCapacityError, PagePointer, PageResource, PageState, RowCheck};
#[cfg(feature = "output-routing")]
mod outputs;
#[cfg(feature = "output-routing")]
pub use outputs::{InlineText, LeafPlan, LeafStorage};

/// Live values are separate from the immutable layout, which can reside in flash.
pub trait PageValues {
    fn text(&self, key: Key) -> &str;
    fn percent(&self, key: Key) -> u8;
    /// A flat surface is the default. The retained backend resolves this token in the theme.
    fn elevation(&self, _key: Key) -> crate::Elevation {
        crate::Elevation::Flat
    }
}

/// Additional content supplied by the parent of a shared page.
#[derive(Clone, Copy)]
pub enum LeafValue<'a> {
    Text(&'a str),
    Percent(u8),
}

#[derive(Clone, Copy)]
pub struct LeafValues<'a, const N: usize> {
    pub values: [(Key, LeafValue<'a>); N],
    pub raised: &'a [Key],
}

impl<'a, const N: usize> LeafValues<'a, N> {
    pub(crate) fn get(&self, key: Key) -> Option<&LeafValue<'a>> {
        self.values.iter().find(|(target, _)| *target == key).map(|(_, v)| v)
    }
}

impl<const N: usize> PageValues for LeafValues<'_, N> {
    fn text(&self, key: Key) -> &str {
        match self.get(key) {
            Some(LeafValue::Text(text)) => text,
            _ => "",
        }
    }
    fn percent(&self, key: Key) -> u8 {
        match self.get(key) {
            Some(LeafValue::Percent(value)) => *value,
            _ => 0,
        }
    }
    fn elevation(&self, key: Key) -> crate::Elevation {
        if self.raised.contains(&key) { crate::Elevation::Raised } else { crate::Elevation::Flat }
    }
}

#[cfg(feature = "mono")]
fn page_text<'a>(body: &PageBody, site: &PageSite, values: &'a impl PageValues) -> &'a str {
    match body.literal(site) {
        Some(PageContent::Text(text)) => text,
        _ => values.text(site.key),
    }
}

#[cfg(feature = "mono")]
fn page_percent(body: &PageBody, site: &PageSite, values: &impl PageValues) -> u8 {
    match body.literal(site) {
        Some(PageContent::Progress(value)) => value.clamp(0, 100) as u8,
        _ => values.percent(site.key).min(100),
    }
}
