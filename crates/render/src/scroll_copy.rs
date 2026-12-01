//! Optional framebuffer scroll reuse. The sink owns the proof of what it actually presented.
//! Compare ordered paint operations over the overlap. Screen-dependent and resource-backed
//! operations are repainted at both positions unless their inputs can be proven identical.
use alloc::vec::Vec;
use liuli_core::{
    damage::{DamageSet, PresentCost},
    geometry::{Point, Rect, Rgb565},
    paint::{CommandList, PaintCmd, SceneResources},
    view::Key,
};

/// Relative costs in one backend-defined unit (for example, cycles). Use the *additional*
/// work of a copy, excluding waits or frame swaps shared with direct redraw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollCopyCost {
    /// Cost of rendering and submitting one ordinary pixel. PresentCost band/repair
    /// equivalents use the same scale.
    pub redraw_pixel: u32,
    /// Additional raster cost of one pixel of a translucent rectangular overlay.
    pub blend_pixel: u32,
    pub copy_pixel: u32,
    /// Includes per-row maintenance, e.g. cleaning a full framebuffer stride.
    pub copy_row: u32,
    pub copy_setup: u32,
}

#[derive(Default)]
pub struct ScrollHistory {
    cost: Option<ScrollCopyCost>,
    scrolls: Vec<(Key, Rect, Point)>,
    commands: Vec<PaintCmd>,
    background: Option<Rgb565>,
}
impl ScrollHistory {
    /// Enable scroll planning with the backend's cost profile. A default history
    /// has no profile and retains no per-frame data.
    pub fn new(cost: ScrollCopyCost) -> Self {
        Self {
            cost: Some(cost),
            ..Self::default()
        }
    }
    pub fn clear(&mut self) {
        self.background = None;
        self.scrolls.clear();
        self.commands.clear();
    }
    pub(crate) fn commit(
        &mut self,
        cmds: &CommandList,
        resources: &(impl SceneResources + ?Sized),
    ) {
        if self.cost.is_none() {
            return;
        }
        self.clear();
        let mut complete = true;
        resources.visit_scrolls(&mut |k, r, p| {
            if self.scrolls.len() < liuli_core::capacity::MAX_NODES
                && self.scrolls.try_reserve(1).is_ok()
            {
                self.scrolls.push((k, r, p));
            } else {
                complete = false;
            }
        });
        if complete && !self.scrolls.is_empty() && self.commands.try_reserve(cmds.count).is_ok() {
            self.commands.extend_from_slice(cmds.as_slice());
            self.background = Some(cmds.root_bg);
        }
    }
    fn best_copy(
        &self,
        cmds: &CommandList,
        resources: &(impl SceneResources + ?Sized),
        requested: &DamageSet,
        submission: &Submission,
        cost: ScrollCopyCost,
        direct: &DamageSet,
    ) -> Option<(Rect, Rect, DamageSet)> {
        let screen = submission.screen;
        let mut best = None;
        // Most frames have no moved viewport. Score direct redraw only on the first candidate.
        let mut best_cost = None;
        resources.visit_scrolls(&mut |key, viewport, new| {
            let Some(&(_, _, old)) = self
                .scrolls
                .iter()
                .find(|(k, r, _)| *k == key && *r == viewport)
            else {
                return;
            };
            let delta = Point::new(old.x.saturating_sub(new.x), old.y.saturating_sub(new.y));
            if delta == Point::zero() {
                return;
            }
            let viewport = viewport.intersect(screen);
            let overlap = viewport.intersect(viewport.translate(delta.x, delta.y));
            // Only copy a destination that was requested for repaint.
            for &window in requested.as_slice() {
                let to = window.intersect(overlap);
                if to.is_empty() {
                    continue;
                }
                let Some((from, mut repaint)) =
                    self.repaint_for(cmds, requested, screen, delta, to)
                else {
                    continue;
                };
                submission.plan(&mut repaint, to);
                let current = best_cost
                    .get_or_insert_with(|| submission.score(direct, Rect::ZERO, cost, cmds));
                let score = submission.score(&repaint, to, cost, cmds);
                if score < *current {
                    *current = score;
                    best = Some((from, to, repaint));
                }
            }
        });
        best
    }

    fn repaint_for(
        &self,
        cmds: &CommandList,
        damage: &DamageSet,
        screen: Rect,
        delta: Point,
        to: Rect,
    ) -> Option<(Rect, DamageSet)> {
        let from = to.translate(delta.x.checked_neg()?, delta.y.checked_neg()?);
        // Relative command coordinates and differences must remain representable.
        if [to.x, to.y, from.x, from.y].contains(&i32::MIN) {
            return None;
        }
        let mut repaint = DamageSet::new();
        for &rect in damage.as_slice() {
            for piece in rect.excluding(to) {
                repaint.add(piece, screen);
            }
        }
        let mut old = visible(&self.commands, from);
        let mut new = visible(cmds.as_slice(), to);
        loop {
            match (old.next(), new.next()) {
                (None, None) => break,
                (a, b) => {
                    if let (Some(a), Some(b)) = (a, b)
                        && equivalent(a, b, from, to)
                    {
                        continue;
                    }
                    if let Some(a) = a {
                        repaint.add(
                            a.bounds().intersect(from).translate(delta.x, delta.y),
                            screen,
                        );
                    }
                    if let Some(b) = b {
                        repaint.add(b.bounds().intersect(to), screen);
                    }
                }
            }
        }
        Some((from, repaint))
    }
}

pub(crate) struct Submission {
    pub screen: Rect,
    pub present: PresentCost,
    pub band_height: u32,
    pub buffer_words: usize,
}
impl Submission {
    fn plan(&self, damage: &mut DamageSet, written: Rect) {
        damage.plan_with_written(
            self.screen,
            self.present,
            self.band_height,
            self.buffer_words,
            written,
        );
    }

    /// Leave the planned direct path in damage, including when the backend declines a copy.
    pub fn choose(
        &self,
        history: Option<&mut ScrollHistory>,
        cmds: &CommandList,
        resources: &(impl SceneResources + ?Sized),
        damage: &mut DamageSet,
    ) -> Option<(Rect, Rect, DamageSet)> {
        if let Some(history) = history
            && let Some(cost) = history.cost
            && !damage.is_full_screen()
            && history.background == Some(cmds.root_bg)
        {
            let requested = damage.clone();
            self.plan(damage, Rect::ZERO);
            return history.best_copy(cmds, resources, &requested, self, cost, damage);
        }
        self.plan(damage, Rect::ZERO);
        None
    }

    fn score(
        &self,
        redraw: &DamageSet,
        copy: Rect,
        cost: ScrollCopyCost,
        cmds: &CommandList,
    ) -> u64 {
        let windows = redraw.as_slice();
        let work =
            self.present
                .estimate_with_written(windows, self.band_height, self.buffer_words, copy);
        let mut total = work.saturating_mul(u64::from(cost.redraw_pixel));
        if cost.blend_pixel != 0 {
            // Isolated groups are replayed through their own cache. Their children do
            // not incur a separate top-level blend cost.
            for &window in windows {
                for cmd in visible(cmds.as_slice(), window) {
                    if let PaintCmd::Overlay {
                        alpha: 1..=14 | liuli_core::paint::INVERT_ALPHA,
                        ..
                    }
                    | PaintCmd::RoundedOverlay {
                        alpha: 1..=14 | liuli_core::paint::INVERT_ALPHA,
                        ..
                    } = cmd
                    {
                        let pixels = cmd.bounds().intersect(window).area64();
                        total = total
                            .saturating_add(pixels.saturating_mul(u64::from(cost.blend_pixel)));
                    }
                }
            }
        }
        if !copy.is_empty() {
            total = total
                .saturating_add(u64::from(cost.copy_setup))
                .saturating_add(u64::from(copy.h) * u64::from(cost.copy_row))
                .saturating_add(copy.area64().saturating_mul(u64::from(cost.copy_pixel)));
        }
        total
    }
}
// Children of isolated groups affect only their enclosing output, including its effects.
// Path chunks are data and have no independent output.
fn visible(list: &[PaintCmd], region: Rect) -> impl Iterator<Item = PaintCmd> + '_ {
    let mut i = 0;
    core::iter::from_fn(move || {
        while let Some(&cmd) = list.get(i) {
            i += 1;
            match cmd {
                PaintCmd::Group { end, .. } | PaintCmd::MaskGroup { end, .. } => {
                    i = usize::from(end).clamp(i, list.len())
                }
                #[cfg(feature = "surfaces")]
                PaintCmd::RevealGroup { end, .. } => i = usize::from(end).clamp(i, list.len()),
                PaintCmd::PathRun { chunks, .. } => i = (i + usize::from(chunks)).min(list.len()),
                _ => {}
            }
            if cmd.bounds().intersects(region) {
                return Some(cmd);
            }
        }
        None
    })
}
fn equivalent(a: PaintCmd, b: PaintCmd, from: Rect, to: Rect) -> bool {
    use PaintCmd::*;
    let normalized = |cmd: PaintCmd, area: Rect| {
        Some(match cmd {
            FillRect { color, .. } => {
                let rect = cmd.bounds().intersect(area).translate(-area.x, -area.y);
                FillRect {
                    rect,
                    clip: rect,
                    color,
                }
            }
            StrokeRect { .. }
            | StrokeRoundedRect { .. }
            | FillRoundedRect { .. }
            | RoundedOverlay { .. }
            | Overlay { .. }
            | Icon { .. }
            | WideRound { .. }
            | Line { .. }
            | Circle { .. }
            | Arc { .. }
            | Bitmap { .. }
            | InlineText { .. }
            | AlphaMask { .. } => cmd.relative_to(area.top_left(), Some(area)),
            GradientRect { start, end, .. } => {
                if start != end
                    && ((to.x - from.x).rem_euclid(4) != 0 || (to.y - from.y).rem_euclid(4) != 0)
                {
                    return None;
                }
                cmd.relative_to(area.top_left(), Some(area))
            }
            Shadow { shadow, .. } | WideRoundShadow { shadow, .. } => {
                if cfg!(feature = "surfaces")
                    && shadow.dither()
                    && ((to.x - from.x).rem_euclid(4) != 0 || (to.y - from.y).rem_euclid(4) != 0)
                {
                    return None;
                }
                cmd.relative_to(area.top_left(), Some(area))
            }
            #[cfg(feature = "surfaces")]
            SmoothRoundedRect { alpha, .. } if alpha != liuli_core::paint::INVERT_ALPHA => {
                cmd.relative_to(area.top_left(), Some(area))
            }
            // This includes mutable text/series, backdrop capture, dithered paints and
            // isolated groups whose source depends on other commands or frame-local handles.
            _ => return None,
        })
    };
    normalized(a, from).is_some_and(|v| Some(v) == normalized(b, to))
}
