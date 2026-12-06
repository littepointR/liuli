//! Optional exclusive raster timings. Pixel counts are clipped command visits, including overdraw.
use crate::paint::PaintCmd;
use core::cell::Cell;

#[derive(Clone, Copy, Debug)]
#[repr(usize)]
pub enum RasterStage {
    Flat,
    Text,
    Path,
    Composite,
    Gradient,
    Shadow,
}
impl RasterStage {
    pub const COUNT: usize = Self::Shadow as usize + 1;

    pub fn for_command(cmd: &PaintCmd) -> Self {
        use PaintCmd::*;
        match cmd {
            Group { .. } | MaskGroup { .. } => Self::Composite,
            #[cfg(feature = "surfaces")]
            RevealGroup { .. } => Self::Composite,
            Text { .. } | SubText { .. } | InlineText { .. } => Self::Text,
            StaticPath { .. } | PathRun { .. } | PathRing { .. } => Self::Path,
            OutlineShadow { .. } | Shadow { .. } | WideRoundShadow { .. } => Self::Shadow,
            GradientRect { .. } => Self::Gradient,
            #[cfg(feature = "surfaces")]
            GradientArea { .. }
            | RampRect { .. }
            | RampArc { .. }
            | RampCorners { .. }
            | RampPath { .. } => Self::Gradient,
            #[cfg(feature = "surfaces")]
            GradientBorder { .. } | RadialGradient { .. } | PathRadial { .. } => Self::Gradient,
            _ => Self::Flat,
        }
    }
}
#[derive(Clone, Copy, Default, Debug)]
pub struct RasterSample {
    pub microseconds: [u64; RasterStage::COUNT],
    pub pixel_visits: [u64; RasterStage::COUNT],
}
pub struct RasterProfile {
    clock: Cell<Option<fn() -> u64>>,
    sample: Cell<RasterSample>,
}
impl Default for RasterProfile {
    fn default() -> Self {
        Self::new()
    }
}
impl RasterProfile {
    pub const fn new() -> Self {
        Self {
            clock: Cell::new(None),
            sample: Cell::new(RasterSample {
                microseconds: [0; RasterStage::COUNT],
                pixel_visits: [0; RasterStage::COUNT],
            }),
        }
    }
    pub fn begin(&self, clock: fn() -> u64) {
        self.sample.set(Default::default());
        self.clock.set(Some(clock));
    }
    pub fn finish(&self) -> RasterSample {
        self.clock.set(None);
        self.sample.get()
    }
    pub fn enter(&self, stage: RasterStage, pixels: u64) -> Option<RasterSpan<'_>> {
        let clock = self.clock.get()?;
        let mut s = self.sample.get();
        s.pixel_visits[stage as usize] += pixels;
        self.sample.set(s);
        Some(RasterSpan {
            profile: self,
            clock,
            started: clock(),
            previous: s.microseconds.iter().sum(),
            stage,
        })
    }
}
pub struct RasterSpan<'a> {
    profile: &'a RasterProfile,
    clock: fn() -> u64,
    started: u64,
    previous: u64,
    stage: RasterStage,
}
impl Drop for RasterSpan<'_> {
    fn drop(&mut self) {
        let elapsed = (self.clock)().saturating_sub(self.started);
        let mut s = self.profile.sample.get();
        let nested = s.microseconds.iter().sum::<u64>() - self.previous;
        s.microseconds[self.stage as usize] += elapsed.saturating_sub(nested);
        self.profile.sample.set(s);
    }
}
