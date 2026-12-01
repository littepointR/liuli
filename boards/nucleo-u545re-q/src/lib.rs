#![no_std]
#![forbid(unsafe_code)]

use liuli::prelude::*;

pub mod animated;
pub mod panel;
pub const WIDTH: usize = 128;
pub const HEIGHT: usize = 64;
pub const SCREEN: Rect = Rect::new(0, 0, WIDTH as u32, HEIGHT as u32);
/// B1 is active high. Classify exactly once on the debounced release so a
/// two-second Back never sends an earlier Activate into a different level.
#[derive(Default, Copy, Clone, Eq, PartialEq, Debug)]
pub struct Button {
    inner: SingleButton,
}
impl Button {
    pub const fn new() -> Self {
        Self {
            inner: SingleButton::new(),
        }
    }

    pub const fn pressed(&self) -> bool {
        self.inner.is_pressed()
    }

    pub fn sample(&mut self, pressed: bool, now: InstantMs) -> Option<RawInput> {
        self.inner.sample(pressed, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn b1_debounces_both_edges_and_classifies_once_on_release() {
        for (duration, expected) in [
            (20, None),
            (599, Some(RawInput::Nav(NavDir::Next))),
            (600, Some(RawInput::Activate)),
            (1999, Some(RawInput::Activate)),
            (2000, Some(RawInput::Back)),
        ] {
            let mut b = Button::default();
            for t in 0..duration + 100 {
                let bouncing =
                    matches!(t, 0 | 2 | 4) || (t >= duration && matches!(t - duration, 0 | 2 | 4));
                let pressed = (t < duration) ^ bouncing;
                let event = b.sample(pressed, InstantMs(t));
                if t == duration + 35 {
                    assert_eq!(event, expected, "{duration}");
                } else {
                    assert_eq!(event, None, "{duration}, {t}");
                }
            }
        }
    }
}
