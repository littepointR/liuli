//! A bounded mounting experiment for keyed, fixed-height virtual rows.
#![no_std]
#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handle {
    slot: usize,
    generation: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MountError {
    Capacity,
    DuplicateKey,
    GenerationExhausted,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct Row {
    key: Option<u32>,
    generation: u32,
    draft: Option<i16>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window<const V: usize> {
    rows: [Row; V],
    // Kept in key order for source writes and in screen order for input.
    by_key: [usize; V],
    order: [usize; V],
    len: usize,
}

impl<const V: usize> Window<V> {
    pub fn new() -> Self {
        Self {
            rows: [Row::default(); V],
            by_key: [0; V],
            order: [0; V],
            len: 0,
        }
    }

    pub fn at(&self, index: usize) -> Option<Handle> {
        let slot = *self.order[..self.len].get(index)?;
        Some(Handle {
            slot,
            generation: self.rows[slot].generation,
        })
    }

    pub fn find(&self, key: u32) -> Option<Handle> {
        let i = self.by_key[..self.len]
            .binary_search_by_key(&Some(key), |&s| self.rows[s].key)
            .ok()?;
        let slot = self.by_key[i];
        Some(Handle {
            slot,
            generation: self.rows[slot].generation,
        })
    }

    pub fn read(&self, handle: Handle) -> Option<(u32, Option<i16>)> {
        let row = self.rows.get(handle.slot)?;
        let key = row.key?;
        (row.generation == handle.generation).then_some((key, row.draft))
    }

    pub fn edit(&mut self, handle: Handle, value: i16) -> Option<u32> {
        let (key, _) = self.read(handle)?;
        self.rows[handle.slot].draft = Some(value);
        Some(key)
    }

    // Only the next visible window is supplied by layout. Preflight capacity,
    // identity and generation before publishing any edits or delivering removals.
    pub fn mount(&mut self, keys: &[u32]) -> Result<(), MountError> {
        if keys.len() > V {
            return Err(MountError::Capacity);
        }
        let mut sorted = core::array::from_fn::<_, V, _>(|i| i);
        sorted[..keys.len()].sort_unstable_by_key(|&i| keys[i]);
        if sorted[..keys.len()]
            .windows(2)
            .any(|w| keys[w[0]] == keys[w[1]])
        {
            return Err(MountError::DuplicateKey);
        }
        let mut order = [usize::MAX; V];
        let mut keep = [false; V];
        for (i, &key) in keys.iter().enumerate() {
            if let Some(h) = self.find(key) {
                order[i] = h.slot;
                keep[h.slot] = true;
            }
        }
        let mut free = (0..V).filter(|&i| !keep[i]);
        for s in &mut order[..keys.len()] {
            if *s == usize::MAX {
                *s = free.next().expect("validated window capacity");
                if self.rows[*s].generation == u32::MAX {
                    return Err(MountError::GenerationExhausted);
                }
            }
        }
        for (slot, row) in self.rows.iter_mut().enumerate() {
            if !keep[slot] {
                row.key = None;
                row.draft = None;
            }
        }
        for (i, &key) in keys.iter().enumerate() {
            let row = &mut self.rows[order[i]];
            if row.key.is_none() {
                row.key = Some(key);
                row.generation += 1;
            }
            self.by_key[i] = order[sorted[i]];
        }
        self.order = order;
        self.len = keys.len();
        Ok(())
    }
}
