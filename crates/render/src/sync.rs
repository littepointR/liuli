use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use liuli_core::capacity::FrameCounters;
use liuli_core::capacity::{FrameMetrics, PresentError, PresentStatus};
use liuli_core::damage::DamageSet;
use liuli_core::geometry::Rect;
use liuli_core::paint::{CommandList, SceneResources};
use liuli_text::{FontProvider, FontSet};

use crate::band::{BandIter, BandTarget};
use crate::display::DisplaySink;
use crate::raster::blend_solid;
#[derive(Debug, PartialEq, Eq)]
pub enum FrameError<D, F> {
    Display(PresentError<D>),
    Font(F),
    ShortGlyph { needed: usize, actual: usize },
}
impl<D, F> From<PresentError<D>> for FrameError<D, F> {
    fn from(e: PresentError<D>) -> Self {
        Self::Display(e)
    }
}
impl<D> FrameError<D, core::convert::Infallible> {
    pub fn into_display(self) -> PresentError<D> {
        match self {
            Self::Display(e) => e,
            Self::ShortGlyph { needed, actual } => PresentError::ShortGlyph { needed, actual },
            Self::Font(never) => match never {},
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn present_sync<T, R>(
    target: &mut T,
    scratch: &mut [u16],
    screen: Rect,
    configured_band_h: u32,
    cmds: &CommandList,
    damage: &mut DamageSet,
    resources: &R,
    fonts: &FontSet<'_>,
) -> Result<(PresentStatus, FrameMetrics), PresentError<T::Error>>
where
    T: DrawTarget<Color = Rgb565>,
    R: SceneResources + ?Sized,
{
    present_sync_with(
        target,
        scratch,
        screen,
        configured_band_h,
        cmds,
        damage,
        resources,
        fonts,
        |_| Ok(()),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn present_sync_with<T, R, Fin>(
    target: &mut T,
    scratch: &mut [u16],
    screen: Rect,
    configured_band_h: u32,
    cmds: &CommandList,
    damage: &mut DamageSet,
    resources: &R,
    fonts: &FontSet<'_>,
    finish: Fin,
) -> Result<(PresentStatus, FrameMetrics), PresentError<T::Error>>
where
    T: DrawTarget<Color = Rgb565>,
    R: SceneResources + ?Sized,
    Fin: FnMut(&mut T) -> Result<(), T::Error>,
{
    present_sync_with_blend(
        target,
        scratch,
        screen,
        configured_band_h,
        cmds,
        damage,
        resources,
        fonts,
        finish,
        blend_solid,
    )
}

struct EgFinishSink<'a, T, Fin> {
    target: &'a mut T,
    finish: Fin,
}

impl<T, Fin> DisplaySink for EgFinishSink<'_, T, Fin>
where
    T: DrawTarget<Color = Rgb565>,
    Fin: FnMut(&mut T) -> Result<(), T::Error>,
{
    type Error = T::Error;

    fn flush_rect(&mut self, rect: Rect, pixels: &[u16]) -> Result<(), Self::Error> {
        crate::display::flush_eg_rect(self.target, rect, pixels)
    }

    fn finish_frame(&mut self) -> Result<(), Self::Error> {
        (self.finish)(self.target)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn present_sync_with_blend<T, R, Fin>(
    target: &mut T,
    scratch: &mut [u16],
    screen: Rect,
    configured_band_h: u32,
    cmds: &CommandList,
    damage: &mut DamageSet,
    resources: &R,
    fonts: &FontSet<'_>,
    finish: Fin,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
) -> Result<(PresentStatus, FrameMetrics), PresentError<T::Error>>
where
    T: DrawTarget<Color = Rgb565>,
    R: SceneResources + ?Sized,
    Fin: FnMut(&mut T) -> Result<(), T::Error>,
{
    present_sync_with_provider(
        target,
        scratch,
        screen,
        configured_band_h,
        cmds,
        damage,
        resources,
        fonts,
        finish,
        blend,
    )
    .map_err(FrameError::into_display)
}

#[allow(clippy::too_many_arguments)]
pub fn present_sync_with_provider<T, R, Fin, F: FontProvider>(
    target: &mut T,
    scratch: &mut [u16],
    screen: Rect,
    configured_band_h: u32,
    cmds: &CommandList,
    damage: &mut DamageSet,
    resources: &R,
    fonts: &F,
    finish: Fin,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
) -> Result<(PresentStatus, FrameMetrics), FrameError<T::Error, F::Error>>
where
    T: DrawTarget<Color = Rgb565>,
    R: SceneResources + ?Sized,
    Fin: FnMut(&mut T) -> Result<(), T::Error>,
{
    let mut sink = EgFinishSink { target, finish };
    present_sink_with_blend(
        &mut sink,
        scratch,
        screen,
        configured_band_h,
        cmds,
        damage,
        resources,
        fonts,
        blend,
    )
}

/// Presents damaged bands of a single or dual-page [`crate::composite::RenderFrame`] into an
/// `embedded-graphics` [`DrawTarget`].
#[allow(clippy::too_many_arguments)]
pub fn present_frame_sync_with_provider<T, R, Fin, F: FontProvider>(
    target: &mut T,
    scratch: &mut [u16],
    screen: Rect,
    configured_band_h: u32,
    frame: &crate::composite::RenderFrame<'_, R>,
    damage: &mut DamageSet,
    fonts: &F,
    finish: Fin,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
) -> Result<(PresentStatus, FrameMetrics), FrameError<T::Error, F::Error>>
where
    T: DrawTarget<Color = Rgb565>,
    R: SceneResources + ?Sized,
    Fin: FnMut(&mut T) -> Result<(), T::Error>,
{
    let mut sink = EgFinishSink { target, finish };
    present_frame_sink_with_accel(
        &mut sink,
        scratch,
        screen,
        configured_band_h,
        frame,
        damage,
        fonts,
        blend,
        &mut crate::accel::SoftAccel,
    )
}

/// Presents damaged bands into any bus-agnostic [`DisplaySink`] using `fonts`.
#[allow(clippy::too_many_arguments)]
pub fn present_sink<S, R, F: FontProvider>(
    sink: &mut S,
    scratch: &mut [u16],
    screen: Rect,
    configured_band_h: u32,
    cmds: &CommandList,
    damage: &mut DamageSet,
    resources: &R,
    fonts: &F,
) -> Result<(PresentStatus, FrameMetrics), FrameError<S::Error, F::Error>>
where
    S: DisplaySink + ?Sized,
    R: SceneResources + ?Sized,
{
    present_sink_with_blend(
        sink,
        scratch,
        screen,
        configured_band_h,
        cmds,
        damage,
        resources,
        fonts,
        blend_solid,
    )
}

/// Presents damaged bands into any [`DisplaySink`] with a custom overlay blend kernel.
#[allow(clippy::too_many_arguments)]
pub fn present_sink_with_blend<S, R, F: FontProvider>(
    sink: &mut S,
    scratch: &mut [u16],
    screen: Rect,
    configured_band_h: u32,
    cmds: &CommandList,
    damage: &mut DamageSet,
    resources: &R,
    fonts: &F,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
) -> Result<(PresentStatus, FrameMetrics), FrameError<S::Error, F::Error>>
where
    S: DisplaySink + ?Sized,
    R: SceneResources + ?Sized,
{
    present_sink_with_accel(
        sink,
        scratch,
        screen,
        configured_band_h,
        cmds,
        damage,
        resources,
        fonts,
        blend,
        &mut crate::accel::SoftAccel,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn present_sink_with_accel<S, R, F: FontProvider>(
    sink: &mut S,
    scratch: &mut [u16],
    screen: Rect,
    configured_band_h: u32,
    cmds: &CommandList,
    damage: &mut DamageSet,
    resources: &R,
    fonts: &F,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
    accel: &mut impl crate::accel::DrawAccel,
) -> Result<(PresentStatus, FrameMetrics), FrameError<S::Error, F::Error>>
where
    S: DisplaySink + ?Sized,
    R: SceneResources + ?Sized,
{
    let frame = crate::composite::RenderFrame::single(cmds, resources);
    present_frame_sink_with_accel(
        sink,
        scratch,
        screen,
        configured_band_h,
        &frame,
        damage,
        fonts,
        blend,
        accel,
    )
}

/// Presents damaged bands of a single or dual-page [`crate::composite::RenderFrame`] into any [`DisplaySink`].
#[allow(clippy::too_many_arguments)]
pub fn present_frame_sink_with_accel<S, R, F: FontProvider>(
    sink: &mut S,
    scratch: &mut [u16],
    screen: Rect,
    configured_band_h: u32,
    frame: &crate::composite::RenderFrame<'_, R>,
    damage: &mut DamageSet,
    fonts: &F,
    blend: impl Fn(&mut [u16], Rgb565, u8) + Copy,
    accel: &mut impl crate::accel::DrawAccel,
) -> Result<(PresentStatus, FrameMetrics), FrameError<S::Error, F::Error>>
where
    S: DisplaySink + ?Sized,
    R: SceneResources + ?Sized,
{
    if damage.is_empty() {
        return Ok((PresentStatus::Idle, FrameMetrics::default()));
    }
    fonts.begin_frame();
    present_sink_frame(
        sink,
        scratch,
        (!frame.is_dual()).then(|| (frame.primary_cmds(), frame.primary_resources())),
        screen,
        configured_band_h,
        damage,
        |target| {
            crate::composite::render_frame_band_with_provider_accel(
                target, frame, fonts, blend, accel,
            )
            .map_err(|err| match err {
                crate::raster::GlyphReadError::Source(e) => FrameError::Font(e),
                crate::raster::GlyphReadError::Short { needed, actual } => {
                    FrameError::ShortGlyph { needed, actual }
                }
            })
        },
    )
}

/// Present an immediate page through the same aligned, retryable band submission
/// as a command-backed scene. The painter reconstructs every pixel of each strip.
/// A failed flush or frame swap leaves a full-screen retry in `damage`.
pub fn present_regions<S: DisplaySink + ?Sized>(
    sink: &mut S,
    scratch: &mut [u16],
    screen: Rect,
    band_height: u32,
    damage: &mut DamageSet,
    mut paint: impl FnMut(&mut BandTarget<'_>),
) -> Result<(PresentStatus, FrameMetrics), PresentError<S::Error>> {
    if damage.is_empty() {
        return Ok((PresentStatus::Idle, FrameMetrics::default()));
    }
    present_sink_frame::<S, dyn SceneResources, core::convert::Infallible>(
        sink, scratch, None, screen, band_height, damage, |band| {
            paint(band);
            Ok(0)
        },
    ).map_err(FrameError::into_display)
}

// Advance the retained baseline only after successful scanout. A font, transfer, copy or
// swap failure may have changed the pending buffer; a retry must overwrite the full frame.
fn present_sink_frame<S: DisplaySink + ?Sized, R: SceneResources + ?Sized, F>(
    sink: &mut S,
    scratch: &mut [u16],
    _history_source: Option<(&CommandList, &R)>,
    screen: Rect,
    band_h: u32,
    damage: &mut DamageSet,
    mut render: impl FnMut(&mut BandTarget<'_>) -> Result<u32, FrameError<S::Error, F>>,
) -> Result<(PresentStatus, FrameMetrics), FrameError<S::Error, F>> {
    if scratch.len() < screen.w as usize {
        return Err(PresentError::BufferTooSmall.into());
    }
    #[cfg(feature = "scroll-copy")]
    let mut copied = 0;
    let present = sink.present_cost();
    let y_align = sink.y_align().max(1);
    let x_align = sink.x_align().max(1);
    if x_align > 1 {
        damage.align_x(x_align, screen);
    }
    if y_align > 1 {
        damage.align_y(y_align, screen);
    }
    let band_h = if y_align > 1 {
        let max_rows = (scratch.len() / (screen.w.max(1) as usize)).max(1) as u32;
        if max_rows < y_align && screen.h > max_rows {
            return Err(PresentError::BufferTooSmall.into());
        }
        if max_rows >= y_align {
            let aligned = (band_h.max(y_align) / y_align) * y_align;
            aligned.min((max_rows / y_align) * y_align).max(y_align)
        } else {
            band_h
        }
    } else {
        band_h
    };
    #[cfg(not(feature = "scroll-copy"))]
    damage.plan_for_present(screen, present, band_h, scratch.len());
    #[cfg(feature = "scroll-copy")]
    if let Some((cmds, resources)) = _history_source {
        let submission = crate::scroll_copy::Submission {
            screen,
            present,
            band_height: band_h,
            buffer_words: scratch.len(),
        };
        if let Some((from, to, redraw)) = submission.choose(
            sink.scroll_history(),
            cmds,
            resources,
            damage,
        ) {
            match sink.copy_from_committed(from, to) {
                Ok(true) => {
                    copied = to.area64().min(u64::from(u32::MAX)) as u32;
                    *damage = redraw;
                    if x_align > 1 {
                        damage.align_x(x_align, screen);
                    }
                    if y_align > 1 {
                        damage.align_y(y_align, screen);
                    }
                }
                Ok(false) => {}
                Err(e) => {
                    if let Some(h) = sink.scroll_history() {
                        h.clear();
                    }
                    damage.mark_full_screen(screen);
                    return Err(PresentError::Target(e).into());
                }
            }
        }
    } else {
        if let Some(history) = sink.scroll_history() {
            history.clear();
        }
        damage.plan_for_present(screen, present, band_h, scratch.len());
    }
    let result = (|| {
        let mut metrics = FrameCounters::default();
        for rect in BandIter::new(damage.as_slice(), screen, band_h, scratch.len())? {
            let mut band = BandTarget::new(scratch, rect)?;
            metrics.replayed(render(&mut band)?);
            sink.flush_rect(rect, band.words())
                .map_err(PresentError::Target)?;
            metrics.sent(rect.w.saturating_mul(rect.h));
        }
        sink.finish_frame().map_err(PresentError::Target)?;
        Ok((PresentStatus::Presented, metrics.snapshot()))
    })();
    match result {
        Ok((status, metrics)) => {
            #[cfg(feature = "scroll-copy")]
            let metrics = {
                if let Some(h) = sink.scroll_history() {
                    if let Some((cmds, resources)) = _history_source {
                        h.commit(cmds, resources);
                    } else {
                        h.clear();
                    }
                }
                FrameMetrics {
                    pixels_copied: if liuli_core::capacity::METRICS {
                        copied
                    } else {
                        0
                    },
                    ..metrics
                }
            };
            damage.clear();
            Ok((status, metrics))
        }
        Err(e) => {
            #[cfg(feature = "scroll-copy")]
            if let Some(h) = sink.scroll_history() {
                h.clear();
            }
            damage.mark_full_screen(screen);
            Err(e)
        }
    }
}
