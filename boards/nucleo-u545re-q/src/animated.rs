//! B1 and display adapters for the shared settings application.
use super::{Button, SCREEN};
use liuli::prelude::*;
use liuli::render::mono::{MonoFont, MonoFrame};
use liuli::text::misc_fixed::{BOLD_8X13, MEDIUM_6X10};
use liuli_menu_demo::{PAGE, Setting, Values, level_readers, with_menu};
use liuli_widgets::{
    MenuOutcome, MenuState,
    flow::mono::{MonoPage, MonoStyle},
};

const MONO_STYLE: MonoStyle<'static> = MonoStyle {
    title: match MonoFont::new(BOLD_8X13) {
        Some(f) => f,
        None => panic!("invalid 8x13B mono face"),
    },
    body: match MonoFont::new(MEDIUM_6X10) {
        Some(f) => f,
        None => panic!("invalid 6x10 mono face"),
    },
    inset: 2,
    gap: 3,
    row_height: 13,
    meter_height: 6,
    title_leading: 1,
};

pub type Frame = MonoFrame<128, 8>;
pub struct AnimatedDemo {
    page: MonoPage<'static, { PAGE.node_count() }, 3, { PAGE.meters() }>,
    pub level: u8,
    published_level: u8,
    pub inverted: bool,
    button: Button,
}
impl Default for AnimatedDemo {
    #[inline(never)]
    fn default() -> Self {
        Self {
            page: MonoPage::new(&PAGE, MONO_STYLE, SCREEN),
            level: 25,
            published_level: 25,
            inverted: false,
            button: Button::default(),
        }
    }
}
impl AnimatedDemo {
    pub fn needs_frame(&self) -> bool {
        self.level != self.published_level || self.page.needs_frame()
    }
    pub fn menu_state(&self) -> &MenuState<3, ()> {
        self.page.menu_state()
    }
    pub fn sample(&mut self, pressed: bool, now: InstantMs) {
        let old = self.button.pressed();
        let input = self.button.sample(pressed, now);
        if old != self.button.pressed() {
            self.page.pressed(self.button.pressed(), now);
        }
        if let Some(input) = input {
            self.input(input, now);
        }
    }
    pub fn input(&mut self, input: RawInput, now: InstantMs) {
        match with_menu::<{ super::HEIGHT as u16 }, { MONO_STYLE.row_height }, _>(
            false,
            self.level,
            self.inverted,
            |m| self.page.input(m, input, now),
        ) {
            MenuOutcome::Action(Setting::Level(v)) => {
                self.level = v;
            }
            MenuOutcome::Action(Setting::Invert(v)) => {
                self.inverted = v;
                self.page.invert(v);
            }
            _ => (),
        }
    }
    #[inline(never)]
    pub fn frame(&mut self, frame: &mut Frame, now: InstantMs) -> bool {
        if !self.needs_frame() {
            return false;
        }
        let values = |level| Values::new("U545 ", "Tap >  Hold OK  2s <", level);
        let previous = self.published_level;
        self.published_level = self.level;
        with_menu::<{ super::HEIGHT as u16 }, { MONO_STYLE.row_height }, _>(
            false,
            self.level,
            self.inverted,
            |menu| {
                if previous == self.level {
                    self.page.draw(frame, &values(self.level), menu, now)
                } else {
                    self.page.draw_updated(
                        frame,
                        &values(previous),
                        &values(self.level),
                        level_readers(self.page.menu_state()),
                        menu,
                        now,
                    )
                }
            },
        )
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
                full.page.invalidate_values();
                full.published_level = full.level;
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
