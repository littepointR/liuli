//! Optional UART envelope backed by the shared `liuli::core::trace` wire formatter.
use core::ffi::{c_char, c_int};
use core::fmt::{self, Write as _};
use liuli::core::trace::format_raw_input;
use liuli::prelude::{InstantMs, RawInput};

unsafe extern "C" {
    fn printf(format: *const c_char, ...) -> c_int;
}

struct FixedTraceBuf {
    buf: [u8; 128],
    len: usize,
}

impl FixedTraceBuf {
    const fn new() -> Self {
        Self {
            buf: [0u8; 128],
            len: 0,
        }
    }

    fn push_nul(&mut self) -> *const c_char {
        let idx = self.len.min(self.buf.len() - 1);
        self.buf[idx] = 0;
        self.buf.as_ptr().cast()
    }
}

impl fmt::Write for FixedTraceBuf {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let rem = self.buf.len().saturating_sub(1).saturating_sub(self.len);
        if s.len() > rem {
            return Err(fmt::Error);
        }
        self.buf[self.len..self.len + s.len()].copy_from_slice(s.as_bytes());
        self.len += s.len();
        Ok(())
    }
}

pub(super) struct Recorder {
    origin: InstantMs,
    sequence: u32,
}
impl Recorder {
    pub fn start(origin: InstantMs) -> Self {
        unsafe { printf(c"LIULI_TRACE 0 liuli-trace 1\n".as_ptr()) };
        Self {
            origin,
            sequence: 0,
        }
    }
    pub fn tick(&mut self, now: InstantMs) {
        self.sequence = self.sequence.wrapping_add(1);
        unsafe {
            printf(
                c"LIULI_TRACE %u %llu tick\n".as_ptr(),
                self.sequence,
                now.saturating_sub(self.origin),
            )
        };
    }
    pub fn input(&mut self, now: InstantMs, input: RawInput) {
        let mut buf = FixedTraceBuf::new();
        if format_raw_input(input, &mut buf).is_err() {
            return;
        }
        self.sequence = self.sequence.wrapping_add(1);
        let elapsed = now.saturating_sub(self.origin);
        unsafe {
            printf(
                c"LIULI_TRACE %u %llu %s\n".as_ptr(),
                self.sequence,
                elapsed,
                buf.push_nul(),
            )
        };
    }
}
