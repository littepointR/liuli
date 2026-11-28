//! B1 and display adapters for the shared settings application.
use super::{Button, SCREEN};
use liuli::prelude::*;
use liuli::render::mono::{MonoFont, MonoFrame};
use liuli::text::misc_fixed::{bold_8x13, medium_6x10};
use liuli_menu_demo::{PAGE, Setting, Values, with_menu};
use liuli_widgets::{
    MenuOutcome, MenuState,
    flow::mono::{MonoPage, MonoStyle},
};

pub type Frame = MonoFrame<128, 8>;
pub struct AnimatedDemo {
    page: MonoPage<'static, { PAGE.node_count() }, 3, { PAGE.meters() }>,
    pub level: u8,
    pub inverted: bool,
    button: Button,
}
impl Default for AnimatedDemo {
    #[inline(never)]
    fn default() -> Self {
        let style = MonoStyle {
            title: MonoFont::new(bold_8x13()).unwrap(),
            body: MonoFont::new(medium_6x10()).unwrap(),
            inset: 2,
            gap: 3,
            row_height: 13,
            meter_height: 6,
            title_leading: 1,
        };
        Self {
            page: MonoPage::new(&PAGE, style, SCREEN),
            level: 25,
            inverted: false,
            button: Button::default(),
        }
    }
}
impl AnimatedDemo {
    pub fn needs_frame(&self) -> bool {
        self.page.needs_frame()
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
        match with_menu(false, self.level, self.inverted, |m| {
            self.page.input(m, input, now)
        }) {
            MenuOutcome::Action(Setting::Level(v)) => {
                self.level = v;
                self.page.invalidate_values();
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
        if !self.page.needs_frame() {
            return false;
        }
        let values = Values::new("U545 ", "Tap >  Hold OK  2s <", self.level);
        with_menu(false, self.level, self.inverted, |menu| {
            self.page.draw(frame, &values, menu, now)
        })
    }
}
