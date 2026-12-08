use core::fmt;
use liuli::prelude::*;

/// Fixed storage for a displayed string. A full slot clips at a UTF-8 boundary.
#[derive(Clone, Copy)]
pub struct InlineText<const BYTES: usize> {
    bytes: [u8; BYTES],
    len: u16,
}

impl<const BYTES: usize> InlineText<BYTES> {
    const EMPTY: Self = {
        assert!(BYTES <= u16::MAX as usize);
        Self { bytes: [0; BYTES], len: 0 }
    };

    pub const fn new(text: &str) -> Self {
        let mut result = Self::EMPTY;
        let len = text.floor_char_boundary(BYTES);
        result.bytes.split_at_mut(len).0.copy_from_slice(text.as_bytes().split_at(len).0);
        result.len = len as u16;
        result
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..usize::from(self.len)]).unwrap()
    }
}

impl<const BYTES: usize> fmt::Write for InlineText<BYTES> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let start = usize::from(self.len);
        let mut len = s.len().min(BYTES - start);
        while !s.is_char_boundary(len) {
            len -= 1;
        }
        self.bytes[start..start + len].copy_from_slice(&s.as_bytes()[..len]);
        self.len += len as u16;
        Ok(())
    }
}

impl<const BYTES: usize> fmt::Display for InlineText<BYTES> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Text and progress destinations for a fixed page. Keys live in the page's
/// flash tables. Only the values and their lengths occupy this storage.
#[derive(Clone, Copy)]
pub struct LeafStorage<const TEXTS: usize, const METERS: usize, const BYTES: usize> {
    text: [InlineText<BYTES>; TEXTS],
    percent: [u8; METERS],
    mounted: bool,
}

/// The compact destinations of a page's ordinary output programs.
pub struct LeafPlan<const OUTPUTS: usize, const TEXTS: usize, const METERS: usize> {
    page: &'static liuli::core::view::fixed_page::PageOutputs<OUTPUTS>,
    text: [Key; TEXTS],
    meters: [Key; METERS],
}

impl<const O: usize, const T: usize, const M: usize> LeafPlan<O, T, M> {
    pub const fn new(page: &'static liuli::core::view::fixed_page::PageOutputs<O>) -> Self {
        Self { page, text: page.targets(NodeKind::Label), meters: page.targets(NodeKind::ProgressBar) }
    }

    /// Evaluate the changed programs once. Keep both versions available while
    /// the presenter measures damage, then publish the new values together.
    pub fn commit<const BYTES: usize, R>(
        &self, storage: &mut LeafStorage<T, M, BYTES>, model: OutputValues<'_>, change: Change,
        present: impl FnOnce(Option<&LeafStorage<T, M, BYTES>>, &LeafStorage<T, M, BYTES>) -> R,
    ) -> Result<R, BuildError> {
        let change = if storage.mounted { change } else { Change::View };
        let sources = match change {
            Change::Unchanged | Change::Sources(0) => return Ok(present(None, storage)),
            Change::Sources(mask) => Some(mask),
            Change::View => None,
        };
        let next = storage.updated(self, model, sources)?;
        let result = present(Some(storage), &next);
        *storage = next;
        Ok(result)
    }

    /// Read published fields by their declared target. The host supplies only
    /// unbound content and theme overrides, such as a footer or elevation.
    pub fn values<'a, const B: usize, const N: usize>(
        &'a self, storage: &'a LeafStorage<T, M, B>, extras: super::LeafValues<'a, N>,
    ) -> impl super::PageValues + 'a {
        struct Published<'a, const T: usize, const M: usize, const B: usize, const N: usize> {
            text: &'a [Key; T],
            meters: &'a [Key; M],
            storage: &'a LeafStorage<T, M, B>,
            extras: super::LeafValues<'a, N>,
        }
        impl<const T: usize, const M: usize, const B: usize, const N: usize> super::PageValues
            for Published<'_, T, M, B, N>
        {
            fn text(&self, key: Key) -> &str {
                self.text.iter().position(|target| *target == key)
                    .map_or_else(|| self.extras.text(key), |slot| self.storage.text(slot))
            }
            fn percent(&self, key: Key) -> u8 {
                self.meters.iter().position(|target| *target == key)
                    .map_or_else(|| self.extras.percent(key), |slot| self.storage.percent(slot))
            }
            fn elevation(&self, key: Key) -> crate::Elevation { self.extras.elevation(key) }
        }
        Published { text: &self.text, meters: &self.meters, storage, extras }
    }
}

impl<const T: usize, const M: usize, const B: usize> LeafStorage<T, M, B> {
    pub const EMPTY: Self = Self { text: [InlineText::EMPTY; T], percent: [0; M], mounted: false };

    pub const fn mounted(&self) -> bool { self.mounted }

    pub fn updated<const OUTPUTS: usize>(
        self, plan: &LeafPlan<OUTPUTS, T, M>,
        values: OutputValues<'_>, changed: Option<u32>,
    ) -> Result<Self, BuildError> {
        struct Writer<'a, const T: usize, const M: usize, const B: usize> {
            storage: &'a mut LeafStorage<T, M, B>,
            text: &'a [Key; T],
            meters: &'a [Key; M],
        }
        impl<const T: usize, const M: usize, const B: usize> Properties for Writer<'_, T, M, B> {
            fn text(&mut self, key: Key, value: fmt::Arguments<'_>) -> Result<(), BuildError> {
                use fmt::Write;
                page_trace!("PAGE_OUTPUT {}", key.0);
                let slot = self.text.iter().position(|k| *k == key).ok_or(BuildError::InvalidKind)?;
                let dest = &mut self.storage.text[slot];
                dest.len = 0;
                dest.write_fmt(value).map_err(|_| BuildError::TextBytes)
            }
            fn value(&mut self, key: Key, kind: NodeKind, value: i16) -> Result<(), BuildError> {
                page_trace!("PAGE_OUTPUT {}", key.0);
                if kind != NodeKind::ProgressBar {
                    return Err(BuildError::InvalidKind);
                }
                let slot = self.meters.iter().position(|k| *k == key).ok_or(BuildError::InvalidKind)?;
                self.storage.percent[slot] = value.clamp(0, 100) as u8;
                Ok(())
            }
        }
        let mut next = self;
        let mut writer = Writer {
            storage: &mut next,
            text: &plan.text,
            meters: &plan.meters,
        };
        if let Some(mask) = changed {
            plan.page.write(mask, values, &mut writer)?;
        } else {
            plan.page.mount(values, &mut writer)?;
        }
        next.mounted = true;
        Ok(next)
    }

    pub fn text(&self, slot: usize) -> &str {
        self.text[slot].as_str()
    }

    pub fn percent(&self, slot: usize) -> u8 {
        self.percent[slot]
    }
}
