//! Static, allocation-free fills shared by widget parts and drawing commands.
use crate::geometry::Rgb565;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GradientDirection {
    Horizontal,
    Vertical,
    /// Increasing value: follows layout direction on a line and signed sweep on an arc.
    AlongTrack,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Gradient {
    pub direction: GradientDirection,
    stops: &'static [(u8, Rgb565)],
}

impl Gradient {
    /// Stop positions must strictly increase from 0 to 255.
    pub const fn new(direction: GradientDirection, stops: &'static [(u8, Rgb565)]) -> Self {
        assert!(stops.len() >= 2 && stops[0].0 == 0 && stops[stops.len() - 1].0 == 255);
        let mut i = 1;
        while i < stops.len() {
            assert!(stops[i].0 > stops[i - 1].0);
            i += 1;
        }
        Self { direction, stops }
    }

    pub const fn stops(&self) -> &'static [(u8, Rgb565)] {
        self.stops
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PartFill {
    Transparent,
    Solid(Rgb565),
    Gradient(Gradient),
}

impl PartFill {
    /// A closed hue cycle; the two sides of a full-turn seam have the same red.
    pub const SPECTRUM: Self = Self::along_track(&[
        (0, Rgb565::new(31, 0, 0)),
        (43, Rgb565::new(31, 63, 0)),
        (85, Rgb565::new(0, 63, 0)),
        (128, Rgb565::new(0, 63, 31)),
        (170, Rgb565::new(0, 0, 31)),
        (213, Rgb565::new(31, 0, 31)),
        (255, Rgb565::new(31, 0, 0)),
    ]);

    pub const fn along_track(stops: &'static [(u8, Rgb565)]) -> Self {
        Self::Gradient(Gradient::new(GradientDirection::AlongTrack, stops))
    }
    pub const fn vertical(stops: &'static [(u8, Rgb565)]) -> Self {
        Self::Gradient(Gradient::new(GradientDirection::Vertical, stops))
    }
    pub const fn horizontal(stops: &'static [(u8, Rgb565)]) -> Self {
        Self::Gradient(Gradient::new(GradientDirection::Horizontal, stops))
    }
}
