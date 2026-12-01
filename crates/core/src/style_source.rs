//! Theme provenance for the desktop inspector. Firmware builds use a zero-sized marker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StyleSource {
    #[cfg(feature = "inspector")]
    pub theme: &'static str,
    #[cfg(feature = "inspector")]
    pub token_names: &'static [&'static str],
    #[cfg(feature = "inspector")]
    pub variant: Option<&'static str>,
    #[cfg(feature = "inspector")]
    pub material: Option<&'static str>,
    #[cfg(feature = "inspector")]
    pub declaration: Option<&'static core::panic::Location<'static>>,
    #[cfg(feature = "inspector")]
    pub overrides: [Option<&'static core::panic::Location<'static>>; 14],
}
impl StyleSource {
    pub const fn named(_theme: &'static str) -> Self {
        Self::with_schema(_theme, &[])
    }
    pub const fn with_schema(_theme: &'static str, _token_names: &'static [&'static str]) -> Self {
        Self {
            #[cfg(feature = "inspector")]
            theme: _theme,
            #[cfg(feature = "inspector")]
            token_names: _token_names,
            #[cfg(feature = "inspector")]
            variant: None,
            #[cfg(feature = "inspector")]
            material: None,
            #[cfg(feature = "inspector")]
            declaration: None,
            #[cfg(feature = "inspector")]
            overrides: [None; 14],
        }
    }
    #[track_caller]
    pub const fn declared(self) -> Self {
        #[cfg(feature = "inspector")]
        {
            Self {
                declaration: Some(core::panic::Location::caller()),
                ..self
            }
        }
        #[cfg(not(feature = "inspector"))]
        {
            self
        }
    }
    pub const fn with_variant(self, _variant: &'static str) -> Self {
        #[cfg(feature = "inspector")]
        {
            Self {
                variant: Some(_variant),
                ..self
            }
        }
        #[cfg(not(feature = "inspector"))]
        {
            self
        }
    }
    pub const fn with_material(self, _material: &'static str) -> Self {
        #[cfg(feature = "inspector")]
        {
            Self {
                material: Some(_material),
                ..self
            }
        }
        #[cfg(not(feature = "inspector"))]
        {
            self
        }
    }
    #[track_caller]
    pub fn scoped_tokens(self, _changed: [bool; 14]) -> Self {
        #[cfg(feature = "inspector")]
        {
            let mut next = self;
            for (source, changed) in next.overrides.iter_mut().zip(_changed) {
                if changed {
                    *source = Some(core::panic::Location::caller());
                }
            }
            next
        }
        #[cfg(not(feature = "inspector"))]
        {
            self
        }
    }
    #[track_caller]
    pub fn scoped_index(self, _index: usize) -> Self {
        #[cfg(feature = "inspector")]
        {
            let mut next = self;
            if let Some(slot) = next.overrides.get_mut(_index) {
                *slot = Some(core::panic::Location::caller());
            }
            next
        }
        #[cfg(not(feature = "inspector"))]
        {
            self
        }
    }
    #[cfg(feature = "inspector")]
    pub fn override_entries(
        &self,
    ) -> impl Iterator<Item = (&'static str, &'static core::panic::Location<'static>)> + '_ {
        const FALLBACK_NAMES: [&str; 14] = [
            "token[0]",
            "token[1]",
            "token[2]",
            "token[3]",
            "token[4]",
            "token[5]",
            "token[6]",
            "token[7]",
            "token[8]",
            "token[9]",
            "token[10]",
            "token[11]",
            "token[12]",
            "token[13]",
        ];
        self.overrides.iter().enumerate().filter_map(|(i, loc)| {
            loc.map(|l| {
                let name = self
                    .token_names
                    .get(i)
                    .copied()
                    .unwrap_or(FALLBACK_NAMES[i]);
                (name, l)
            })
        })
    }
}
#[cfg(feature = "inspector")]
#[derive(Default)]
pub struct StyleInspection {
    pub(crate) staging: alloc::vec::Vec<(crate::view::Key, StyleSource)>,
    active: alloc::vec::Vec<(crate::view::Key, StyleSource)>,
}
#[cfg(feature = "inspector")]
impl StyleInspection {
    pub fn commit(&mut self) {
        core::mem::swap(&mut self.active, &mut self.staging);
    }
    pub fn record_override(
        &mut self,
        key: crate::view::Key,
        index: usize,
        loc: &'static core::panic::Location<'static>,
    ) {
        if let Some((_, src)) = self.staging.iter_mut().rfind(|(k, _)| *k == key)
            && let Some(slot) = src.overrides.get_mut(index)
        {
            *slot = Some(loc);
        }
    }
    pub fn source(&self, key: crate::view::Key) -> Option<&StyleSource> {
        self.active
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, source)| source)
    }
}
