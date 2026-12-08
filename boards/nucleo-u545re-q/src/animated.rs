//! B1 and display adapters for the shared settings application.
use super::{Button, SCREEN};
use core::ops::{Deref, DerefMut};
use liuli::prelude::*;
use liuli::render::mono::MonoFrame;
use liuli_menu_demo::MonoMenuDemo;

pub type Frame = MonoFrame<128, 8>;

pub struct AnimatedDemo {
    demo: MonoMenuDemo<{ super::HEIGHT as u16 }>,
    button: Button,
}

impl Default for AnimatedDemo {
    #[inline(never)]
    fn default() -> Self {
        Self {
            demo: MonoMenuDemo::with_help(SCREEN, "U545 ", const { liuli_menu_demo::ButtonHelp::new(Button::CONFIG) }),
            button: Button::default(),
        }
    }
}

impl Deref for AnimatedDemo {
    type Target = MonoMenuDemo<{ super::HEIGHT as u16 }>;
    fn deref(&self) -> &Self::Target {
        &self.demo
    }
}

impl DerefMut for AnimatedDemo {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.demo
    }
}

impl AnimatedDemo {
    pub fn sample(&mut self, pressed: bool, now: InstantMs) {
        let old = self.button.pressed();
        let input = self.button.sample(pressed, now);
        if old != self.button.pressed() {
            self.demo.pressed(self.button.pressed(), now);
        }
        if let Some(input) = input {
            self.demo.input(input, now);
        }
    }

    #[inline(never)]
    pub fn frame(&mut self, frame: &mut Frame, now: InstantMs) -> bool {
        self.demo.frame(frame, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    extern crate std;

    #[test]
    fn shared_menu_presets_replay_all_oled_bytes_against_rearrangement() {
        let mut routed = AnimatedDemo::default();
        let mut full = AnimatedDemo::default();
        let mut screen = Frame::default();
        let mut expected = Frame::default();
        // Enter Level > Presets, then select several two-digit values, a
        // three-digit value, and finally the single-digit Reset in the parent.
        let frames = [
            (0, None),
            (300, Some(RawInput::Activate)),
            (620, Some(RawInput::Activate)),
            (940, Some(RawInput::Adjust(1))),
            (1260, Some(RawInput::Activate)),
            (1290, None),
            (1360, None),
            (1700, Some(RawInput::Adjust(1))),
            (2020, Some(RawInput::Activate)),
            (2050, None),
            (2120, None),
            (2460, Some(RawInput::Adjust(1))),
            (2780, Some(RawInput::Activate)),
            (3100, Some(RawInput::Back)),
            (3420, Some(RawInput::Adjust(1))),
            (3740, Some(RawInput::Activate)),
            (3800, None),
        ];
        for (time, event) in frames {
            let now = InstantMs(time);
            let before = full.level;
            if let Some(raw) = event {
                routed.input(raw, now);
                full.input(raw, now);
            }
            if before != full.level {
                full.invalidate_values();
            }
            let drawn = routed.frame(&mut screen, now);
            full.frame(&mut expected, now);
            assert_eq!(routed.level, full.level);
            assert_eq!(screen.0, expected.0, "{event:?} at {time}");
            let hash = screen
                .0
                .iter()
                .flatten()
                .fold(0xcbf29ce484222325u64, |h, b| {
                    (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
                });
            std::println!(
                "menu-oled,{},{time},{event:?},{before},{},{drawn},{hash:016x}",
                cfg!(feature = "motion"),
                routed.level
            );
        }
        assert_eq!(routed.level, 0);
    }
}
