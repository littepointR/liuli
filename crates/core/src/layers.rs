//! Bounded pixel storage reserved while the command list is still a candidate.
use crate::surface::{Plane, piece};
use crate::{
    capacity::BuildError,
    effects::Layer,
    geometry::{Rect, Rgb565},
    paint::{CommandList, PaintCmd, SceneResources},
    view::Key,
};
use core::cell::RefCell;

/// Host and fallback default layer RAM budget (`512 KiB`).
///
/// Intended as a convenience default for host simulation and fallback paths only;
/// boards should declare their layer RAM budget explicitly via
/// [`LayerCache::with_budget`], [`CommandList::with_layer_budget`], or
/// `Engine::set_layer_budget`.
pub const DEFAULT_LAYER_BYTES: usize = 512 * 1024;

#[derive(Default)]
pub struct GroupPixels {
    pub color: Plane<u16>,
    /// Packed 4-bit alpha (`0..=15`), 2 pixels per byte (low nibble even, high nibble odd).
    pub alpha: Plane<u8>,
    pub ready: bool,
    pub reused: bool,
}

pub use crate::composition::{get_a4, set_a4};

pub struct Backdrop {
    pub pixels: Plane<u16>,
    pub clear: Option<Rgb565>,
    pub grade: (Option<(Rgb565, u8)>, u8, u8),
}

#[cfg(feature = "raster-profile")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum CacheReuse {
    Cold,
    SizeChanged,
    SourceUnready,
    NoOverlap,
    ContentChanged,
    Partial,
    Full,
}

pub struct LayerCache {
    #[cfg(feature = "raster-profile")]
    pub reuse: CacheReuse,
    pub layout: Rect,
    pub composition: Option<crate::composition::SurfaceComposition>,
    pub shadow: Option<crate::effects::Shadow>,
    pub key: Key,
    pub style: Layer,
    pub radius: u8,
    pub source: Rect,
    /// Pixels inherited from the preceding frame, expressed at the new screen position.
    pub retained: Rect,
    pub output: Rect,
    pub capture: Rect,
    pub start: usize,
    pub backdrop_end: usize,
    bytes: usize,
    #[cfg(feature = "layer-pool")]
    _reservation: Option<crate::layer_memory::Reservation>,
    pub group: RefCell<GroupPixels>,
    pub backdrop: RefCell<Backdrop>,
}

impl LayerCache {
    /// Creates a [`CommandList`] with an explicit layer RAM budget (`bytes`).
    ///
    /// Prefer this over relying on the host/fallback [`DEFAULT_LAYER_BYTES`] constant.
    #[inline]
    pub const fn with_budget(bytes: usize) -> CommandList {
        CommandList::ZERO.with_layer_budget(bytes)
    }
}

impl CommandList {
    #[cfg(feature = "layer-pool")]
    pub fn configure_pair(
        lists: &mut [Self; 2],
        memory: crate::layer_memory::LayerMemory,
    ) -> Result<(), BuildError> {
        if lists
            .iter()
            .any(|list| list.layers.as_ref().is_some_and(|v| !v.is_empty()))
        {
            return Err(BuildError::InvalidRange);
        }
        let bindings = memory.bind_pair([
            lists[0].layer_memory.as_ref(),
            lists[1].layer_memory.as_ref(),
        ])?;
        for list in lists.iter_mut() {
            list.layers
                .items()
                .try_reserve_exact(crate::effects::MAX_EFFECTS)
                .map_err(|_| BuildError::LayerPixels)?;
        }
        for (list, binding) in lists.iter_mut().zip(bindings) {
            list.layer_memory = Some(binding);
        }
        Ok(())
    }
    #[cfg(feature = "layer-pool")]
    pub fn configured_memory_stats(&self) -> Option<crate::layer_memory::LayerMemoryStats> {
        self.layer_memory.as_ref().map(|m| m.stats())
    }
    #[cfg(feature = "layer-pool")]
    pub fn rollback_layer_memory(&mut self) {
        if self.layer_memory.is_some() {
            if let Some(layers) = self.layers.as_mut() {
                layers.clear();
            }
            self.used_layers = 0;
        }
    }
    pub(crate) fn begin_layer(
        &mut self,
        key: Key,
        rect: Rect,
        clip: Rect,
        source: Rect,
        style: Layer,
        radius: u8,
        backdrop_end: usize,
    ) -> Result<usize, BuildError> {
        let out_rect = style.output_bounds(rect);
        let output = out_rect.intersect(clip).intersect(self.screen);
        let capture = if style.has_backdrop_filter() {
            output
                .expand(style.backdrop_radius.into())
                .intersect(self.screen)
        } else {
            Rect::ZERO
        };
        let bytes = source
            .area64()
            .saturating_mul(2)
            .saturating_add(source.area64().div_ceil(2))
            .saturating_add(capture.area64().saturating_mul(2));
        let layers = self.layers.items();
        let slot = usize::from(self.used_layers);
        let used: usize = layers[..slot].iter().map(|l| l.bytes).sum();
        #[cfg(not(feature = "layer-pool"))]
        let limit = self.layer_budget.unwrap_or(DEFAULT_LAYER_BYTES);
        #[cfg(feature = "layer-pool")]
        let limit = if let Some(memory) = &self.layer_memory {
            let limit = self.layer_budget.unwrap_or(memory.budget_bytes());
            memory.check(
                key,
                crate::layer_memory::LayerResource::PixelBudget,
                usize::try_from(bytes).map_err(|_| BuildError::LayerPixels)?,
                limit.saturating_sub(used),
            )?;
            limit
        } else {
            self.layer_budget.unwrap_or(DEFAULT_LAYER_BYTES)
        };
        if bytes > limit.saturating_sub(used) as u64 {
            return Err(BuildError::LayerPixels);
        }
        let start = self.count;
        let index = self.used_layers;
        if usize::from(index) >= crate::effects::MAX_EFFECTS {
            return Err(BuildError::Effects);
        }
        let count = source.area64() as usize;
        if let Some(existing) = layers.get_mut(slot)
            && existing.source.size() == source.size()
            && existing.capture.size() == capture.size()
        {
            existing.layout = rect;
            existing.output = output;
            existing.shadow = None;
            existing.composition = None;
            existing.key = key;
            existing.style = style;
            existing.radius = radius;
            existing.source = source;
            existing.retained = Rect::ZERO;
            #[cfg(feature = "raster-profile")]
            {
                existing.reuse = CacheReuse::Cold;
            }
            existing.capture = capture;
            existing.start = start;
            existing.backdrop_end = backdrop_end;
            existing.group.get_mut().ready = false;
            existing.group.get_mut().reused = false;
            existing.backdrop.get_mut().clear = None;
            existing.backdrop.get_mut().grade = (None, 8, 0);
        } else {
            layers.truncate(slot);
            layers.try_reserve(1).map_err(|_| BuildError::LayerPixels)?;
            let allocate_linear = || {
                Ok::<_, BuildError>((
                    Plane::linear(count)?,
                    Plane::linear(count.div_ceil(2))?,
                    Plane::linear(capture.area64() as usize)?,
                ))
            };
            #[cfg(feature = "layer-pool")]
            let ((color, alpha, pixels), reservation) = if let Some(memory) = &self.layer_memory {
                let (c, a, b, r) =
                    memory.allocate(key, count, count.div_ceil(2), capture.area64() as usize)?;
                ((c, a, b), Some(r))
            } else {
                (allocate_linear()?, None)
            };
            #[cfg(not(feature = "layer-pool"))]
            let (color, alpha, pixels) = allocate_linear()?;
            layers.push(LayerCache {
                #[cfg(feature = "layer-pool")]
                _reservation: reservation,
                #[cfg(feature = "raster-profile")]
                reuse: CacheReuse::Cold,
                layout: rect,
                output,
                shadow: None,
                composition: None,
                key,
                style,
                radius,
                source,
                retained: Rect::ZERO,
                capture,
                start,
                backdrop_end,
                bytes: bytes as usize,
                group: RefCell::new(GroupPixels {
                    color,
                    alpha,
                    ready: false,
                    reused: false,
                }),
                backdrop: RefCell::new(Backdrop {
                    pixels,
                    clear: None,
                    grade: (None, 8, 0),
                }),
            });
        }
        self.used_layers += 1;
        self.push(PaintCmd::Group {
            rect: out_rect.union(rect),
            clip,
            index,
            end: 0,
        })?;
        Ok(start)
    }
    pub fn layer_bytes(&self) -> usize {
        self.layers
            .as_ref()
            .into_iter()
            .flatten()
            .map(|l| l.bytes)
            .sum()
    }
}

/// Return whether the backdrop preceding `src_backdrop_end` and `dst_backdrop_end` over `capture` is identical.
fn backdrop_matches(
    prev_cmds: &[PaintCmd],
    next_cmds: &[PaintCmd],
    capture: Rect,
    old: &impl SceneResources,
    new: &impl SceneResources,
) -> bool {
    let next_visible = |cmds: &[PaintCmd], idx: &mut usize| -> Option<PaintCmd> {
        while let Some(&cmd) = cmds.get(*idx) {
            let next_idx = match cmd {
                PaintCmd::Group { end, .. } => usize::from(end).max(*idx + 1),
                _ => *idx + 1,
            };
            let matches_rect = !matches!(cmd, PaintCmd::Empty) && cmd.bounds().intersects(capture);
            *idx = next_idx;
            if matches_rect {
                return Some(cmd);
            }
        }
        None
    };

    let (mut i, mut j) = (0usize, 0usize);
    loop {
        let a = next_visible(prev_cmds, &mut i);
        let b = next_visible(next_cmds, &mut j);
        match (a, b) {
            (None, None) => return true,
            (Some(l), Some(r)) => {
                if l != r {
                    return false;
                }
                match l {
                    PaintCmd::Text { text, .. } | PaintCmd::SubText { text, .. } => {
                        if old.text(text) != new.text(text) {
                            return false;
                        }
                    }
                    PaintCmd::Sparkline { series, .. } => {
                        if old.sparkline(series) != new.sparkline(series) {
                            return false;
                        }
                    }
                    PaintCmd::Group { .. }
                    | PaintCmd::Surface { .. }
                    | PaintCmd::PathRun { .. }
                    | PaintCmd::MaskGroup { .. } => return false,
                    #[cfg(feature = "surfaces")]
                    PaintCmd::RevealGroup { .. } => return false,
                    _ => {}
                }
            }
            _ => return false,
        }
    }
}

/// Compare the pixels that both source windows contain. Commands outside this window
/// can appear or disappear as children enter a scroll viewport.
fn same_content(
    left: &[PaintCmd],
    right: &[PaintCmd],
    old: &impl SceneResources,
    new: &impl SceneResources,
    src: Rect,
    dst: Rect,
) -> bool {
    let translated = src.top_left() != dst.top_left();
    let supported = |c: &PaintCmd| match c {
        // These commands own a range or refer to frame-local image storage.
        PaintCmd::Group { .. }
        | PaintCmd::MaskGroup { .. }
        | PaintCmd::Surface { .. }
        | PaintCmd::PathRun { .. }
        | PaintCmd::PathEdges { .. } => false,
        #[cfg(feature = "surfaces")]
        PaintCmd::RevealGroup { .. } => false,
        PaintCmd::Shadow { shadow, .. }
        | PaintCmd::WideRoundShadow { shadow, .. }
        | PaintCmd::OutlineShadow { shadow, .. } => !translated || !shadow.dither(),
        _ => true,
    };
    if !left.iter().chain(right).all(supported) {
        return false;
    }
    let mut a = left.iter().filter(|c| c.bounds().intersects(src));
    let mut b = right.iter().filter(|c| c.bounds().intersects(dst));
    loop {
        let (l, r) = match (a.next(), b.next()) {
            (Some(l), Some(r)) => (l, r),
            (None, None) => return true,
            _ => return false,
        };
        let mut l = l.relative_to(src.top_left(), Some(src));
        let mut r = r.relative_to(dst.top_left(), Some(dst));
        match (&mut l, &mut r) {
            (PaintCmd::Text { text: a, .. }, PaintCmd::Text { text: b, .. })
            | (PaintCmd::SubText { text: a, .. }, PaintCmd::SubText { text: b, .. }) => {
                if old.text(*a) != new.text(*b) {
                    return false;
                }
                *a = *b;
            }
            (PaintCmd::Sparkline { series: a, .. }, PaintCmd::Sparkline { series: b, .. }) => {
                if old.sparkline(*a) != new.sparkline(*b) {
                    return false;
                }
                *a = *b;
            }
            _ => {}
        }
        if l != r {
            return false;
        }
    }
}

impl GroupPixels {
    fn copy_overlap(&mut self, source: &Self, old: Rect, from: Rect, new: Rect, to: Rect) {
        for row in 0..to.h as usize {
            let a = (from.y - old.y) as usize * old.w as usize
                + (from.x - old.x) as usize
                + row * old.w as usize;
            let b = (to.y - new.y) as usize * new.w as usize
                + (to.x - new.x) as usize
                + row * new.w as usize;
            let n = to.w as usize;
            self.color.copy_from_plane(b, &source.color, a, n);
            if (a | b | n) & 1 == 0 {
                self.alpha
                    .copy_from_plane(b / 2, &source.alpha, a / 2, n / 2);
            } else {
                for i in 0..n {
                    self.alpha.set_coverage(b + i, source.alpha.coverage(a + i));
                }
            }
        }
    }

    /// Hand each missing strip to the regular contiguous RGB565/A4 rasterizer.
    pub fn paint_missing<E>(
        &mut self,
        source: Rect,
        kept: Rect,
        mut paint: impl FnMut(Rect, &mut [u16], &mut [u8]) -> Result<(), E>,
    ) -> Result<(), E> {
        let mut strip = |rect: Rect| -> Result<(), E> {
            let mut done = 0;
            while done < rect.area64() as usize {
                let x = done % rect.w as usize;
                let y = done / rect.w as usize;
                let start = (rect.y - source.y) as usize * source.w as usize
                    + (rect.x - source.x) as usize
                    + y * source.w as usize
                    + x;
                let odd = start & 1;
                let available = self
                    .color
                    .span(start)
                    .len()
                    .min(self.alpha.span(start / 2).len().saturating_mul(2) - odd);
                let available = if rect.w == source.w {
                    available
                } else {
                    available.min(rect.w as usize - x)
                };
                let r = piece(rect, done, available);
                let n = r.area64() as usize;
                let end = start + n;
                // The rasterizer packs its first pixel in the low nibble. Preserve
                // neighboring pixels when a clipped run begins or ends mid-byte.
                let head = (odd != 0).then(|| self.alpha.coverage(start - 1));
                let tail = (end & 1 != 0).then(|| self.alpha.coverage(end));
                let result = paint(
                    r,
                    &mut self.color.span_mut(start)[..n],
                    &mut self.alpha.span_mut(start / 2)[..n.div_ceil(2)],
                );
                if let Some(saved) = head {
                    for i in (start..end).rev() {
                        let a = self.alpha.coverage(i - 1);
                        self.alpha.set_coverage(i, a);
                    }
                    self.alpha.set_coverage(start - 1, saved);
                }
                if let Some(saved) = tail {
                    self.alpha.set_coverage(end, saved);
                }
                result?;
                done += n;
            }
            Ok(())
        };
        if kept.is_empty() {
            return strip(source);
        }
        strip(Rect::new(
            source.x,
            source.y,
            source.w,
            (kept.y - source.y) as u32,
        ))?;
        strip(Rect::new(
            source.x,
            kept.y,
            (kept.x - source.x) as u32,
            kept.h,
        ))?;
        strip(Rect::new(
            kept.right64() as i32,
            kept.y,
            (source.right64() - kept.right64()) as u32,
            kept.h,
        ))?;
        strip(Rect::new(
            source.x,
            kept.bottom64() as i32,
            source.w,
            (source.bottom64() - kept.bottom64()) as u32,
        ))
    }
}

/// An unchanged subtree can reuse its rasterization when only its plane or opacity changes,
/// and reuse its blurred backdrop when preceding commands intersecting `capture` (excluding
/// own shadow) and tint settings are unchanged.
/// Resource IDs are scoped to a frame; equal indices alone cannot establish equality.
pub fn reuse_groups(
    lists: &mut [CommandList; 2],
    active: usize,
    old: &impl SceneResources,
    new: &impl SceneResources,
) {
    if lists[0].used_layers == 0 && lists[1].used_layers == 0 {
        return;
    }
    let (a, b) = lists.split_at_mut(1);
    let (prev, next) = if active == 0 {
        (&mut a[0], &mut b[0])
    } else {
        (&mut b[0], &mut a[0])
    };
    let (Some(before), Some(after)) = (prev.layers.as_ref(), next.layers.as_mut()) else {
        return;
    };
    for dst in &mut after[..usize::from(next.used_layers)] {
        let Some(src) = before[..usize::from(prev.used_layers)]
            .iter()
            .find(|s| s.key == dst.key)
        else {
            continue;
        };
        if src.layout.size() != dst.layout.size() {
            #[cfg(feature = "raster-profile")]
            {
                dst.reuse = CacheReuse::SizeChanged;
            }
            continue;
        }
        let expected_grade = (
            (dst.style.tint_alpha > 0).then_some((dst.style.tint_color, dst.style.tint_alpha)),
            dst.style.saturation_q3,
            dst.style.noise_alpha,
        );
        if dst.style.has_backdrop_filter()
            && src.style.backdrop_radius == dst.style.backdrop_radius
            && src.capture == dst.capture
            && prev.root_bg == next.root_bg
            && src.backdrop.borrow().clear == Some(prev.root_bg)
            && src.backdrop.borrow().grade == expected_grade
            && backdrop_matches(
                &prev.cmds[..src.backdrop_end],
                &next.cmds[..dst.backdrop_end],
                dst.capture,
                old,
                new,
            )
        {
            core::mem::swap(
                &mut *src.backdrop.borrow_mut(),
                &mut *dst.backdrop.borrow_mut(),
            );
        }
        if !src.group.borrow().ready {
            #[cfg(feature = "raster-profile")]
            {
                dst.reuse = CacheReuse::SourceUnready;
            }
            continue;
        }
        let (PaintCmd::Group { end: e1, .. }, PaintCmd::Group { end: e2, .. }) =
            (prev.cmds[src.start], next.cmds[dst.start])
        else {
            continue;
        };
        let left = &prev.cmds[src.start + 1..usize::from(e1)];
        let right = &next.cmds[dst.start + 1..usize::from(e2)];
        let src_local = src
            .source
            .translate(src.layout.x.saturating_neg(), src.layout.y.saturating_neg());
        let dst_local = dst
            .source
            .translate(dst.layout.x.saturating_neg(), dst.layout.y.saturating_neg());
        let overlap = src_local.intersect(dst_local);
        if overlap.is_empty() {
            #[cfg(feature = "raster-profile")]
            {
                dst.reuse = CacheReuse::NoOverlap;
            }
            continue;
        }
        let from = overlap.translate(src.layout.x, src.layout.y);
        let to = overlap.translate(dst.layout.x, dst.layout.y);
        let exact = from == to
            && left == right
            && left.iter().all(|c| match *c {
                PaintCmd::Text { text, .. } | PaintCmd::SubText { text, .. } => {
                    old.text(text) == new.text(text)
                }
                PaintCmd::Sparkline { series, .. } => {
                    old.sparkline(series) == new.sparkline(series)
                }
                PaintCmd::MaskGroup { slot, .. } => old.geometry(slot) == new.geometry(slot),
                PaintCmd::Group { .. } | PaintCmd::Surface { .. } => false,
                _ => true,
            });
        if !exact && !same_content(left, right, old, new, from, to) {
            #[cfg(feature = "raster-profile")]
            {
                dst.reuse = CacheReuse::ContentChanged;
            }
            continue;
        }
        dst.retained = to;
        let group = dst.group.get_mut();
        if from == src.source && to == dst.source {
            core::mem::swap(&mut *src.group.borrow_mut(), group);
        } else {
            group.copy_overlap(&src.group.borrow(), src.source, from, dst.source, to);
        }
        group.ready = to == dst.source;
        group.reused = group.ready;
        #[cfg(feature = "raster-profile")]
        {
            dst.reuse = if group.ready {
                CacheReuse::Full
            } else {
                CacheReuse::Partial
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::{Layer, Projection, Shadow};
    use crate::paint::{SliceSceneResources, TextId};
    use crate::view::{FontId, TextAlign};

    #[test]
    fn packed_a4_roundtrips_even_and_odd_nibbles() {
        let mut buf = [0u8; 4];
        for i in 0..8 {
            let v = ((i * 3 + 1) & 15) as u8;
            set_a4(&mut buf, i, v);
            assert_eq!(get_a4(&buf, i), v);
        }
        for i in 0..8 {
            let v = ((i * 3 + 1) & 15) as u8;
            assert_eq!(get_a4(&buf, i), v);
        }
    }

    #[test]
    fn repainting_exposed_edges_preserves_the_neighbouring_alpha_nibble() {
        let source = Rect::new(10, 11, 7, 5);
        for kept in [
            Rect::new(11, 12, 3, 3),
            Rect::new(10, 12, 7, 3),
            Rect::new(13, 11, 4, 5),
        ] {
            let mut group = GroupPixels {
                color: alloc::vec![1;35].into(),
                alpha: alloc::vec![0xaa;18].into(),
                ..Default::default()
            };
            let mut painted = 0;
            group
                .paint_missing(source, kept, |r, color, alpha| {
                    assert!(!r.intersects(kept));
                    painted += r.area64();
                    color.fill(2);
                    alpha.fill(0x33);
                    Ok::<_, ()>(())
                })
                .unwrap();
            assert_eq!(painted + kept.area64(), source.area64());
            for i in 0..group.color.len() {
                let color = group.color[i];
                let inside = kept.contains_point(crate::geometry::Point::new(
                    10 + (i % 7) as i32,
                    11 + (i / 7) as i32,
                ));
                assert_eq!(
                    (color, group.alpha.coverage(i)),
                    if inside { (1, 10) } else { (2, 3) }
                );
            }
        }
    }

    #[test]
    fn reuse_backdrop_survives_own_shadow_and_text_change_and_checks_tint() {
        let mut lists = [CommandList::new(), CommandList::new()];
        let rect = Rect::new(20, 20, 80, 60);
        let bg = Rgb565::new(2, 4, 2);
        let style = Layer {
            backdrop_radius: 4,
            opacity: 15,
            tint_color: bg,
            tint_alpha: 6,
            ..Layer::OPAQUE
        };

        for (i, list) in lists.iter_mut().enumerate() {
            list.screen = Rect::new(0, 0, 200, 120);
            list.root_bg = bg;
            list.push(PaintCmd::FillRect {
                rect: Rect::new(0, 0, 120, 120),
                clip: list.screen,
                color: Rgb565::new(10, 20, 10),
            })
            .unwrap();
            // Non-overlapping command can differ across frames without invalidating backdrop.
            list.push(PaintCmd::FillRect {
                rect: Rect::new(150, 0, 20, 20),
                clip: list.screen,
                color: Rgb565::new(i as u8, 0, 0),
            })
            .unwrap();
            let backdrop_end = list.count;
            // Own rotating shadow before Group can change without invalidating backdrop.
            list.push(PaintCmd::Shadow {
                rect,
                clip: list.screen,
                shadow: Shadow {
                    x: 0,
                    y: 4,
                    blur: 8,
                    opacity: 9,
                    color: Rgb565::new(0, 0, 0),
                },
                projection: Projection((i * 12) as u8),
                radius: 8,
            })
            .unwrap();
            let start = list
                .begin_layer(
                    Key(303),
                    rect,
                    list.screen,
                    rect.intersect(list.screen),
                    style,
                    8,
                    backdrop_end,
                )
                .unwrap();
            list.push(PaintCmd::text(
                rect.top_left(),
                rect,
                TextId(0),
                Rgb565::new(31, 63, 31),
                80,
                1,
                false,
                FontId::Body16,
                TextAlign::Start,
            ))
            .unwrap();
            let end = list.count as u16;
            if let PaintCmd::Group { end: slot, .. } = &mut list.cmds[start] {
                *slot = end;
            }
        }
        {
            let layers = lists[0].layers.as_ref().unwrap();
            layers[0].group.borrow_mut().ready = true;
            let mut bd = layers[0].backdrop.borrow_mut();
            bd.clear = Some(bg);
            bd.grade = (Some((bg, 6)), 8, 0);
            bd.pixels[0] = 0x1234;
        }

        let old_res = SliceSceneResources {
            texts: &["Front"],
            sparklines: &[],
        };
        let new_res = SliceSceneResources {
            texts: &["Back"],
            sparklines: &[],
        };
        reuse_groups(&mut lists, 0, &old_res, &new_res);

        {
            let next_layers = lists[1].layers.as_ref().unwrap();
            assert!(!next_layers[0].group.borrow().ready);
            assert_eq!(next_layers[0].backdrop.borrow().clear, Some(bg));
            assert_eq!(
                next_layers[0].backdrop.borrow().grade,
                (Some((bg, 6)), 8, 0)
            );
            assert_eq!(next_layers[0].backdrop.borrow().pixels[0], 0x1234);
        }

        // Changing tint_alpha must invalidate the cached backdrop.
        lists[0].layers.as_mut().unwrap()[0].style.tint_alpha = 8;
        reuse_groups(&mut lists, 1, &new_res, &old_res);
        let invalidated = lists[0].layers.as_ref().unwrap();
        assert_eq!(invalidated[0].backdrop.borrow().clear, None);
    }
}
