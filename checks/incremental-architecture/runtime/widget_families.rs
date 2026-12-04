use embedded_graphics_core::pixelcolor::RgbColor;
use liuli::prelude::Rgb565;
use liuli::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Family {
    Label,
    Slider,
}

pub mod text {
    pub const FAMILY: super::Family = super::Family::Label;
}
pub mod slider {
    pub const FAMILY: super::Family = super::Family::Slider;
}

impl Family {
    pub fn mount(
        self,
        ui: &mut Children<'_, '_>,
        key: Key,
        multiline: bool,
    ) -> Result<(), BuildError> {
        match self {
            Self::Slider => ui.slider(
                key,
                Props::new()
                    .size(Length::Px(100), Length::Px(12))
                    .range(0, 100, 1)
                    .fg(Rgb565::WHITE)
                    .accent(Rgb565::GREEN)
                    .bg(Rgb565::BLUE),
            ),
            Self::Label => ui.label(
                key,
                Props::new()
                    .size(Length::Px(105), Length::Content)
                    .max_lines(if multiline { 2 } else { 1 })
                    .fg(Rgb565::WHITE),
            ),
        }
    }
    pub fn emit(self, out: &mut dyn Properties, key: Key, bytes: &[u8]) -> Result<(), BuildError> {
        match self {
            Self::Slider => {
                let position = if bytes.len() == 6 { bytes[3] } else { 0 };
                out.slider(key, i16::from(position))
            }
            Self::Label => out.text(
                key,
                format_args!("{}", core::str::from_utf8(bytes).unwrap()),
            ),
        }
    }
}
