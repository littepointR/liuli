use crate::capacity::MAX_DAMAGE;
use crate::geometry::Rect;

/// Geometry copied from the committed framebuffer to the spare after a swap.
#[derive(Clone, Copy, Debug, Default)]
pub enum RepairCost {
    #[default]
    None,
    BoundingBox,
    #[cfg(feature = "sparse-repair")]
    Windows {
        setup_pixels: u32,
    },
}

#[cfg(feature = "sparse-repair")]
#[derive(Clone, Copy, Default)]
pub struct RepairWindows {
    windows: [Rect; 4],
    count: u8,
}

#[cfg(feature = "sparse-repair")]
impl RepairWindows {
    pub fn as_slice(&self) -> &[Rect] {
        &self.windows[..usize::from(self.count)]
    }

    /// Coalesce when the extra pixels cost at most one DMA launch. At capacity
    /// merge the cheapest pair, including the newly written rectangle.
    pub fn add(&mut self, mut rect: Rect, setup_pixels: u32) {
        if rect.is_empty() {
            return;
        }
        loop {
            let extra = |a: Rect, b: Rect| {
                a.union(b)
                    .area64()
                    .saturating_sub(a.area64())
                    .saturating_sub(b.area64())
            };
            let Some((mut i, mut cost)) = self
                .as_slice()
                .iter()
                .enumerate()
                .map(|(i, &r)| (i, extra(r, rect)))
                .min_by_key(|&(_, c)| c)
            else {
                self.windows[0] = rect;
                self.count = 1;
                return;
            };
            let len = usize::from(self.count);
            if cost > u64::from(setup_pixels) && len < self.windows.len() {
                self.windows[len] = rect;
                self.count += 1;
                return;
            }
            let mut other = None;
            if cost > u64::from(setup_pixels) {
                for (j, &a) in self.as_slice().iter().enumerate() {
                    for k in j + 1..len {
                        let penalty = extra(a, self.windows[k]);
                        if penalty < cost {
                            i = j;
                            other = Some(k);
                            cost = penalty;
                        }
                    }
                }
            }
            if let Some(k) = other {
                self.windows[i] = self.windows[i].union(self.windows[k]);
                i = k;
            } else {
                rect = rect.union(self.windows[i]);
            }
            self.count -= 1;
            self.windows[i] = self.windows[usize::from(self.count)];
        }
    }
}

/// Parts of a spare framebuffer that still contain an older frame. Only
/// successful writes may be removed. Keep the exact difference: merging across
/// a hole could copy old pixels back over a newly rendered control.
#[cfg(feature = "sparse-repair")]
#[derive(Default, Clone, Copy)]
pub struct PendingRepair {
    regions: [Rect; 16],
    count: u8,
}
#[cfg(feature = "sparse-repair")]
impl PendingRepair {
    pub fn from_writes(writes: &RepairWindows) -> Self {
        let mut pending = Self::default();
        let len = writes.as_slice().len();
        pending.count = len as u8;
        pending.regions[..len].copy_from_slice(writes.as_slice());
        pending
    }
    pub fn as_slice(&self) -> &[Rect] {
        &self.regions[..usize::from(self.count)]
    }
    /// Remove up to `rows` scanlines for an idle repair. A platform can take a
    /// band from a copy of this state and commit it after a successful transfer.
    pub fn take_band(&mut self, rows: core::num::NonZeroU32) -> Option<Rect> {
        let i = self.count.checked_sub(1)?;
        let idx = usize::from(i);
        let r = self.regions[idx];
        let height = r.h.min(rows.get());
        if height == r.h {
            self.count = i;
        } else {
            self.regions[idx].y = r.y.saturating_add_unsigned(height);
            self.regions[idx].h -= height;
        }
        Some(Rect::new(r.x, r.y, r.w, height))
    }
    /// Calculate the remainder before writing. On overflow the caller must
    /// repair the current set before issuing the write.
    pub fn excluding(&self, write: Rect) -> Option<Self> {
        let mut result = Self::default();
        for &rect in self.as_slice() {
            for piece in rect.excluding(write) {
                if !piece.is_empty() {
                    let idx = usize::from(result.count);
                    *result.regions.get_mut(idx)? = piece;
                    result.count += 1;
                }
            }
        }
        Some(result)
    }
}

/// Relative cost of submitting a band, expressed in equivalent raster/transfer pixels.
#[derive(Clone, Copy, Debug, Default)]
pub struct PresentCost {
    pub band_overhead_pixels: u32,
    pub repair: RepairCost,
}

impl PresentCost {
    fn rect_cost(self, r: Rect, band_height: u32, buffer_words: usize) -> u64 {
        if r.is_empty() {
            return 0;
        }
        let rows = (buffer_words / r.w as usize).clamp(1, band_height.max(1) as usize) as u32;
        r.area64()
            .saturating_add(u64::from(r.h.div_ceil(rows)) * u64::from(self.band_overhead_pixels))
    }

    pub fn estimate(self, rects: &[Rect], band_height: u32, buffer_words: usize) -> u64 {
        self.estimate_with_written(rects, band_height, buffer_words, Rect::ZERO)
    }

    /// Include pixels already written to the pending framebuffer in its eventual repair bounds.
    pub fn estimate_with_written(
        self,
        rects: &[Rect],
        band_height: u32,
        buffer_words: usize,
        written: Rect,
    ) -> u64 {
        let total = rects.iter().fold(0u64, |sum, &r| {
            sum.saturating_add(self.rect_cost(r, band_height, buffer_words))
        });
        let repair = match self.repair {
            RepairCost::None => 0,
            RepairCost::BoundingBox => rects.iter().copied().fold(written, Rect::union).area64(),
            #[cfg(feature = "sparse-repair")]
            RepairCost::Windows { setup_pixels } => {
                let mut plan = RepairWindows::default();
                plan.add(written, setup_pixels);
                for &r in rects {
                    plan.add(r, setup_pixels);
                }
                plan.as_slice().iter().fold(0u64, |sum, r| {
                    sum.saturating_add(r.area64())
                        .saturating_add(setup_pixels.into())
                })
            }
        };
        total.saturating_add(repair)
    }
}

#[derive(Clone, Debug)]
pub struct DamageSet {
    rects: [Rect; MAX_DAMAGE],
    count: u8,
    full_screen: bool,
}

impl DamageSet {
    pub const fn new() -> Self {
        Self {
            rects: [Rect::ZERO; MAX_DAMAGE],
            count: 0,
            full_screen: false,
        }
    }

    pub fn clear(&mut self) {
        self.count = 0;
        self.full_screen = false;
    }

    pub fn is_empty(&self) -> bool {
        !self.full_screen && self.count == 0
    }

    pub fn is_full_screen(&self) -> bool {
        self.full_screen
    }

    pub fn mark_full_screen(&mut self, screen: Rect) {
        if screen.is_empty() {
            return;
        }
        self.full_screen = true;
        self.rects[0] = screen;
        self.count = 1;
    }

    pub fn add(&mut self, rect: Rect, screen: Rect) {
        let clipped = rect.intersect(screen);
        if clipped.is_empty() || self.full_screen {
            return;
        }

        let len = usize::from(self.count);
        if len >= MAX_DAMAGE {
            if self
                .as_slice()
                .iter()
                .any(|r| r.intersect(clipped) == clipped)
            {
                return;
            }
            self.mark_full_screen(screen);
            return;
        }

        self.rects[len] = clipped;
        self.count += 1;
        self.normalize();
    }

    /// Expand to the display controller's address grid, measured from the screen origin.
    pub fn align_windows(
        &mut self,
        screen: Rect,
        x_step: core::num::NonZeroU16,
        y_step: core::num::NonZeroU16,
    ) {
        if self.is_empty() || self.full_screen {
            return;
        }
        let expand = |start: i32, len: u32, base: i32, limit: u32, step: core::num::NonZeroU16| {
            let step = u64::from(step.get());
            let start = (i64::from(start) - i64::from(base)).max(0) as u64;
            let left = start / step * step;
            let right = (start + u64::from(len)).div_ceil(step) * step;
            (
                (i64::from(base) + left as i64).clamp(i32::MIN.into(), i32::MAX.into()) as i32,
                right.min(limit.into()).saturating_sub(left) as u32,
            )
        };
        let len = usize::from(self.count);
        for rect in &mut self.rects[..len] {
            let (x, w) = expand(rect.x, rect.w, screen.x, screen.w, x_step);
            let (y, h) = expand(rect.y, rect.h, screen.y, screen.h, y_step);
            *rect = Rect::new(x, y, w, h);
        }
        self.normalize();
    }
    #[inline]
    pub fn align_y(&mut self, quantum: u32, screen: Rect) {
        if let Some(y_step) = u16::try_from(quantum)
            .ok()
            .and_then(core::num::NonZeroU16::new)
            && y_step.get() > 1
        {
            self.align_windows(screen, core::num::NonZeroU16::MIN, y_step);
        }
    }

    #[inline]
    pub fn align_x(&mut self, quantum: u32, screen: Rect) {
        if let Some(x_step) = u16::try_from(quantum)
            .ok()
            .and_then(core::num::NonZeroU16::new)
            && x_step.get() > 1
        {
            self.align_windows(screen, x_step, core::num::NonZeroU16::MIN);
        }
    }

    pub fn as_slice(&self) -> &[Rect] {
        &self.rects[..usize::from(self.count)]
    }

    fn normalize(&mut self) {
        if self.count <= 1 {
            return;
        }

        loop {
            let mut merged_any = false;
            let len = usize::from(self.count);
            'outer: for i in 0..len {
                for j in (i + 1)..len {
                    let a = self.rects[i];
                    let b = self.rects[j];
                    // Preserve disjoint windows until the target and band geometry are known.
                    let union = a.union(b);
                    if union.area64()
                        == a.area64()
                            .saturating_add(b.area64())
                            .saturating_sub(a.intersect(b).area64())
                    {
                        self.rects[i] = a.union(b);
                        self.count -= 1;
                        let last = usize::from(self.count);
                        self.rects[j] = self.rects[last];
                        self.rects[last] = Rect::ZERO;
                        merged_any = true;
                        break 'outer;
                    }
                }
            }
            if !merged_any {
                break;
            }
        }

        self.sort();
    }

    fn sort(&mut self) {
        // Insertion sort by (top, left)
        for i in 1..usize::from(self.count) {
            let key = self.rects[i];
            let mut j = i;
            while j > 0 && (self.rects[j - 1].y, self.rects[j - 1].x) > (key.y, key.x) {
                self.rects[j] = self.rects[j - 1];
                j -= 1;
            }
            self.rects[j] = key;
        }
    }

    /// Choose windows after address alignment and scratch capacity are known. A merge
    /// leaves the global repair bounds unchanged; a full frame can enlarge them.
    pub fn plan_for_present(
        &mut self,
        screen: Rect,
        cost: PresentCost,
        band_height: u32,
        buffer_words: usize,
    ) {
        self.plan_with_written(screen, cost, band_height, buffer_words, Rect::ZERO);
    }

    /// Plan the remaining bands after a framebuffer operation that covers `written`.
    pub fn plan_with_written(
        &mut self,
        screen: Rect,
        cost: PresentCost,
        band_height: u32,
        buffer_words: usize,
        written: Rect,
    ) {
        if MAX_DAMAGE < 2 || self.count < 2 {
            return;
        }
        loop {
            let mut best = None;
            let len = usize::from(self.count);
            for i in 0..len {
                for j in i + 1..len {
                    let (a, b) = (self.rects[i], self.rects[j]);
                    let separate = cost
                        .rect_cost(a, band_height, buffer_words)
                        .saturating_add(cost.rect_cost(b, band_height, buffer_words));
                    let merged = cost.rect_cost(a.union(b), band_height, buffer_words);
                    if merged <= separate
                        && best.is_none_or(|(_, _, saving)| separate - merged > saving)
                    {
                        best = Some((i, j, separate - merged));
                    }
                }
            }
            let Some((i, j, _)) = best else {
                break;
            };
            self.rects[i] = self.rects[i].union(self.rects[j]);
            self.count -= 1;
            self.rects[j] = self.rects[usize::from(self.count)];
        }
        self.sort();
        if self.as_slice() == [screen]
            || cost.estimate_with_written(&[screen], band_height, buffer_words, written)
                < cost.estimate_with_written(self.as_slice(), band_height, buffer_words, written)
        {
            self.mark_full_screen(screen);
        }
    }
}

impl Default for DamageSet {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "sparse-repair")]
    #[test]
    fn pending_repairs_preserve_written_holes_and_bound_idle_copies() {
        let mut writes = RepairWindows::default();
        writes.add(Rect::new(0, 0, 40, 5), 0);
        let mut stale = PendingRepair::from_writes(&writes);
        // 15 columns split the region into 16 islands, each with the full height.
        for x in (1..30).step_by(2) {
            stale = stale.excluding(Rect::new(x, 0, 1, 5)).unwrap();
        }
        assert!(stale.excluding(Rect::new(31, 0, 1, 5)).is_none());
        let mut visits = [[0; 40]; 5];
        while let Some(rect) = stale.take_band(core::num::NonZeroU32::new(2).unwrap()) {
            assert!(rect.h <= 2);
            for row in &mut visits[rect.y as usize..rect.y as usize + rect.h as usize] {
                for pixel in &mut row[rect.x as usize..rect.x as usize + rect.w as usize] {
                    *pixel += 1;
                }
            }
        }
        for row in visits {
            for (x, count) in row.into_iter().enumerate() {
                assert_eq!(count, u8::from(x >= 30 || x % 2 == 0));
            }
        }
    }

    #[cfg(feature = "sparse-repair")]
    #[test]
    fn repair_windows_preserve_all_writes_at_capacity_and_price_launches() {
        let pixels = |x, y| Rect::new(x, y, 16, 16);
        let mut plan = RepairWindows::default();
        plan.add(pixels(0, 0), 32);
        plan.add(pixels(17, 0), 32);
        assert_eq!(plan.as_slice(), &[Rect::new(0, 0, 33, 16)]);
        let writes = [
            pixels(0, 150),
            pixels(300, 150),
            pixels(500, 0),
            pixels(750, 350),
            pixels(20, 155),
        ];
        for &r in &writes {
            plan.add(r, 32);
        }
        assert!(plan.as_slice().len() <= 4);
        for r in writes.into_iter().chain([pixels(0, 0), pixels(17, 0)]) {
            assert!(plan.as_slice().iter().any(|&w| w.intersect(r) == r));
        }
        let a = pixels(0, 0);
        let b = pixels(750, 350);
        let cost = PresentCost {
            repair: RepairCost::Windows { setup_pixels: 32 },
            ..Default::default()
        };
        assert_eq!(
            cost.estimate_with_written(&[b], 32, 800, a),
            256 + 2 * (256 + 32)
        );
    }
    #[test]
    fn submission_can_trade_a_gap_for_one_less_window() {
        let screen = Rect::new(0, 0, 80, 40);
        let mut windows = DamageSet::new();
        windows.add(Rect::new(8, 4, 8, 4), screen);
        windows.add(Rect::new(17, 4, 8, 4), screen);
        let mut ram = windows.clone();
        ram.plan_for_present(screen, PresentCost::default(), 8, 320);
        assert_eq!(ram.as_slice().len(), 2);
        let bus = PresentCost {
            band_overhead_pixels: 16,
            repair: RepairCost::BoundingBox,
        };
        windows.plan_for_present(screen, bus, 8, 320);
        assert_eq!(windows.as_slice(), &[Rect::new(8, 4, 17, 4)]);
        assert_eq!(bus.estimate(windows.as_slice(), 8, 320), 68 + 16 + 68);
    }
}
