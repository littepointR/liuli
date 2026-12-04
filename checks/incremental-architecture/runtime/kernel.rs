use core::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Value {
    bytes: [u8; 16],
    len: u8,
}

impl Value {
    pub const fn empty() -> Self {
        Self {
            bytes: [0; 16],
            len: 0,
        }
    }
    pub fn as_slice(&self) -> &[u8] {
        &self.bytes[..usize::from(self.len)]
    }
    pub fn push(&mut self, data: &[u8]) {
        let start = usize::from(self.len);
        self.bytes[start..start + data.len()].copy_from_slice(data);
        self.len += data.len() as u8;
    }
}

impl fmt::Write for Value {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        if usize::from(self.len) + s.len() > self.bytes.len() {
            return Err(fmt::Error);
        }
        self.push(s.as_bytes());
        Ok(())
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Work {
    pub groups: u32,
    pub candidates: u32,
    pub evaluations: u32,
    pub writes: u32,
}

macro_rules! count {
    ($self:ident, $field:ident) => {
        #[cfg(count_work)]
        {
            $self.work.$field += 1;
        }
    };
}

// Keep only sources touched in the batch in the dirty mask. Compare against
// the last published value so a round trip within a frame cancels itself.
#[cfg_attr(deliver, derive(Clone))]
#[cfg_attr(fixed_header, repr(C, align(4)))]
pub struct Runtime {
    values: [i16; FIELD_COUNT],
    published: [i16; FIELD_COUNT],
    dirty: u16,
    pub slots: [Option<Value>; SLOT_COUNT],
    #[cfg(deliver)]
    pub changed_outputs: u128,
    #[cfg(deliver)]
    pub structure_changed: bool,
    #[cfg(count_work)]
    pub work: Work,
}

impl Runtime {
    pub const fn empty() -> Self {
        Self {
            values: [0; FIELD_COUNT],
            published: [0; FIELD_COUNT],
            dirty: 0,
            slots: [None; SLOT_COUNT],
            #[cfg(deliver)]
            changed_outputs: 0,
            #[cfg(deliver)]
            structure_changed: false,
            #[cfg(count_work)]
            work: Work {
                groups: 0,
                candidates: 0,
                evaluations: 0,
                writes: 0,
            },
        }
    }
    pub fn set(&mut self, field: usize, value: i16) {
        self.values[field] = value;
        let bit = 1 << field;
        if value == self.published[field] {
            self.dirty &= !bit;
        } else {
            self.dirty |= bit;
        }
    }
    pub fn reset_sources(&mut self) {
        self.values.fill(0);
        self.published.fill(0);
        self.dirty = 0;
    }
    fn write(&mut self, slot: usize, next: Option<Value>) {
        if self.slots[slot] != next {
            #[cfg(deliver)]
            {
                self.changed_outputs |= 1_u128 << slot;
                self.structure_changed |= self.slots[slot].is_some() != next.is_some();
            }
            count!(self, writes);
            self.slots[slot] = next;
        }
    }
    #[cfg(not(worker_schedule))]
    fn visit(&mut self, slot: usize) {
        let next = self.expected(slot);
        if next.is_some() {
            count!(self, evaluations);
        }
        self.write(slot, next);
    }
    pub fn mount(&mut self) {
        #[cfg(worker_schedule)]
        self.mount_workers();
        #[cfg(not(worker_schedule))]
        for slot in 0..SLOT_COUNT {
            let next = self.expected(slot);
            self.write(slot, next);
        }
        self.published = self.values;
        self.dirty = 0;
    }
    pub fn flush(&mut self) {
        let dirty = self.dirty;
        if dirty == 0 {
            return;
        }
        self.route(dirty);
        let mut left = dirty;
        while left != 0 {
            let field = left.trailing_zeros() as usize;
            self.published[field] = self.values[field];
            left &= left - 1;
        }
        self.dirty = 0;
    }
}
