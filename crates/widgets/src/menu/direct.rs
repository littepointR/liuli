//! Direct, bounded menu presentation for small monochrome displays. Menu actions and open
//! paths use the same stable IDs and navigation contract as the retained component.
use super::*;
use liuli::render::mono::{MonoCanvas, MonoFont, MonoInk};

#[cfg(feature = "flow-motion")]
#[derive(Clone, Copy)]
struct RowMotion {
    top: SpringDetents<1>,
    bottom: SpringDetents<1>,
    scroll: SpringDetents<1>,
}
#[cfg(feature = "flow-motion")]
impl RowMotion {
    const fn new(row: i32) -> Self {
        Self {
            top: SpringDetents::new([0], 0),
            bottom: SpringDetents::new([row], 0).with_config(SpringConfig::BOUNCY),
            scroll: SpringDetents::new([0], 0),
        }
    }
    fn target(&mut self, index: usize, offset: i32, row: i32, now: InstantMs) {
        let y = (index as i32).saturating_mul(row);
        self.top.follow(y, now);
        self.bottom.follow(y.saturating_add(row), now);
        self.scroll.follow(offset, now);
    }
    fn advance(&mut self, now: InstantMs) -> bool {
        self.top.advance(now) | self.bottom.advance(now) | self.scroll.advance(now)
    }
}

/// Single-pane keyboard/encoder presenter. Owns only the open path, per-level cursors
/// and the most recent outgoing path. Storage is independent of the number of siblings.
pub(crate) struct MenuPainter<const DEPTH: usize> {
    state: MenuState<DEPTH, ()>,
    #[cfg(feature = "flow-motion")]
    outgoing: MenuState<DEPTH, ()>,
    #[cfg(feature = "flow-motion")]
    rows: [RowMotion; DEPTH],
    #[cfg(feature = "flow-motion")]
    page: SpringDetents<1>,
    #[cfg(feature = "flow-motion")]
    press: SpringDetents<1>,
    bounds: Rect,
    #[cfg(feature = "flow-motion")]
    reduced: bool,
    held: bool,
}
impl<const D: usize> MenuPainter<D> {
    pub fn new(bounds: Rect, row_height: u16) -> Self {
        let state = MenuState {
            row: row_height.max(1),
            viewport: bounds.h.min(u16::MAX.into()) as u16,
            ..MenuState::default()
        };
        Self {
            #[cfg(feature = "flow-motion")]
            outgoing: state.clone(),
            #[cfg(feature = "flow-motion")]
            rows: [RowMotion::new(i32::from(state.row)); D],
            state,
            #[cfg(feature = "flow-motion")]
            page: SpringDetents::new([0], 0),
            #[cfg(feature = "flow-motion")]
            press: SpringDetents::new([0], 0),
            bounds,
            #[cfg(feature = "flow-motion")]
            reduced: false,
            held: false,
        }
    }
    #[cfg(feature = "flow-motion")]
    pub fn moving(&self) -> bool {
        self.page.is_settling()
            || self.press.is_settling()
            || self.rows.iter().any(|row| {
                row.top.is_settling() || row.bottom.is_settling() || row.scroll.is_settling()
            })
    }
    pub fn set_pressed(&mut self, down: bool, _now: InstantMs) {
        self.held = down;
        #[cfg(feature = "flow-motion")]
        self.press.follow(if down { 4 } else { 0 }, _now);
        #[cfg(feature = "flow-motion")]
        if self.reduced {
            self.press.set_drag(self.press.detents()[0]);
        }
    }
    /// Apply the product's reduced-motion preference even during a transition.
    #[cfg(feature = "flow-motion")]
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced = reduced;
        if reduced {
            self.settle();
        }
    }
    #[cfg(feature = "flow-motion")]
    fn settle(&mut self) {
        for row in &mut self.rows {
            for s in [&mut row.top, &mut row.bottom, &mut row.scroll] {
                s.set_drag(s.detents()[0]);
            }
        }
        self.page.set_drag(self.page.detents()[0]);
        self.press.set_drag(self.press.detents()[0]);
    }
    #[cfg(feature = "flow-motion")]
    pub fn advance(&mut self, now: InstantMs) -> bool {
        let mut changed = self.page.advance(now) | self.press.advance(now);
        for row in &mut self.rows {
            changed |= row.advance(now);
        }
        changed
    }
    pub fn arrange<A: Copy, const N: usize, const H: u16, const R: u16>(
        &mut self,
        menu: &Menu<'_, A, N, H, R>,
        bounds: Rect,
        row: u16,
        now: InstantMs,
    ) {
        self.bounds = bounds;
        menu.arrange(&mut self.state, bounds.h.min(u16::MAX.into()) as u16, row);
        self.aim(now);
    }
    pub fn state(&self) -> &MenuState<D, ()> {
        &self.state
    }
    #[cfg(not(feature = "flow-motion"))]
    fn aim(&mut self, _: InstantMs) {}
    #[cfg(feature = "flow-motion")]
    fn aim(&mut self, now: InstantMs) {
        let depth = self.state.depth;
        let level = self.state.levels[depth];
        self.rows[depth].target(level.index, level.offset, i32::from(self.state.row), now);
        self.page
            .follow((depth as i32).saturating_mul(self.bounds.w as i32), now);
        if self.reduced {
            self.settle();
        }
    }
    pub fn input<A: Copy, const N: usize, const H: u16, const R: u16>(
        &mut self,
        menu: &Menu<'_, A, N, H, R>,
        input: RawInput,
        now: InstantMs,
    ) -> MenuOutcome<A> {
        #[cfg(feature = "flow-motion")]
        let depth = self.state.depth;
        #[cfg(feature = "flow-motion")]
        if matches!(input, RawInput::Back)
            && depth > 0
            && self.page.value() <= (depth as i32).saturating_mul(self.bounds.w as i32)
        {
            self.outgoing = self.state.clone();
        }
        let result = menu.input(&mut self.state, input);
        if matches!(result, MenuOutcome::Navigated) {
            #[cfg(feature = "flow-motion")]
            if self.state.depth > depth {
                self.rows[self.state.depth] = RowMotion::new(i32::from(self.state.row));
                self.outgoing = self.state.clone();
            }
            self.aim(now);
        }
        result
    }
    /// Paint the visible parts of pages and cursor using the caller's packed surface.
    pub fn paint<
        A: Copy,
        const N: usize,
        const H: u16,
        const R: u16,
        const W: usize,
        const P: usize,
    >(
        &self,
        menu: &Menu<'_, A, N, H, R>,
        canvas: &mut MonoCanvas<'_, W, P>,
        font: MonoFont<'_>,
    ) {
        let b = self.bounds;
        let mut canvas = canvas.clipped(b);
        canvas.fill(b, MonoInk::Clear);
        #[cfg(not(feature = "flow-motion"))]
        let deepest = self.state.depth;
        #[cfg(feature = "flow-motion")]
        let deepest = self.state.depth.max(self.outgoing.depth);
        let row = i32::from(self.state.row);
        let w = b.w as i32;
        #[cfg(feature = "flow-motion")]
        let first_depth = 0;
        #[cfg(not(feature = "flow-motion"))]
        let first_depth = deepest;
        for depth in first_depth..=deepest {
            #[cfg(not(feature = "flow-motion"))]
            let (path, x) = (&self.state, b.x);
            #[cfg(feature = "flow-motion")]
            let path = if depth <= self.state.depth {
                &self.state
            } else {
                &self.outgoing
            };
            #[cfg(feature = "flow-motion")]
            let x =
                b.x.saturating_add((depth as i32).saturating_mul(w))
                    .saturating_sub(self.page.value());
            let page = Rect::new(x, b.y, b.w, b.h).intersect(b);
            if page.is_empty() {
                continue;
            }
            let Some(items) = menu.level(path, depth) else {
                continue;
            };
            let mut page_canvas = canvas.clipped(page);
            let header = if depth > 0 {
                i32::from(menu.header_height(path))
            } else {
                0
            };
            if depth > 0 {
                let title = menu
                    .level(path, depth - 1)
                    .and_then(|a| {
                        Menu::<A, N, H, R>::find(a, path.levels[depth - 1]).map(|i| a[i].title)
                    })
                    .unwrap_or("");
                let header_bounds = Rect::new(x, b.y, b.w, header as u32);
                let mut h = page_canvas.clipped(header_bounds);
                let pen = h.text(x + 2, b.y, menu.back_label, font);
                let title_w = (header_bounds.right64() - i64::from(pen + 2)).max(0) as u32;
                h.text_truncated(pen + 2, b.y, title_w, title, font);
            }
            let body = Rect::new(x, b.y + header, b.w, b.h.saturating_sub(header as u32));
            let mut area = page_canvas.clipped(body);
            #[cfg(not(feature = "flow-motion"))]
            let offset = path.levels[depth].offset;
            #[cfg(feature = "flow-motion")]
            let motion = &self.rows[depth];
            #[cfg(feature = "flow-motion")]
            let offset = motion.scroll.value().max(0);
            let origin = body.y - offset;
            let first = (offset / row) as usize;
            let count = (body.h as usize).div_ceil(row as usize) + 1;
            let avail_w = b.w.saturating_sub(14);
            for (i, item) in items.iter().enumerate().skip(first).take(count) {
                let y = origin + (i as i32).saturating_mul(row);
                let dy = (row - i32::from(font.line_height())).max(0) / 2;
                let mut label = area.clipped(Rect::new(x + 3, y, avail_w, row as u32));
                if let Some(value) = item.value {
                    let title_w = font.width(item.title);
                    let val_full_w = font.width(value);
                    if title_w.saturating_add(3).saturating_add(val_full_w) <= avail_w {
                        let pen = label.text(x + 3, y + dy, item.title, font);
                        label.text(pen + 3, y + dy, value, font);
                    } else {
                        let val_w = val_full_w.min(avail_w / 2);
                        let title_max = avail_w.saturating_sub(val_w.saturating_add(3));
                        label.text_truncated(x + 3, y + dy, title_max, item.title, font);
                        let vx = x + 3 + avail_w.saturating_sub(val_w) as i32;
                        label.text_truncated(vx, y + dy, val_w, value, font);
                    }
                } else {
                    label.text_truncated(x + 3, y + dy, avail_w, item.title, font);
                }
                let mark = if item.checked {
                    "*"
                } else if matches!(item.target, MenuTarget::Branch(_)) {
                    ">"
                } else {
                    ""
                };
                area.text(x + w - 9, y + dy, mark, font);
            }
            if path.levels[depth].selected.is_some() {
                #[cfg(not(feature = "flow-motion"))]
                let (inset, top, height) = (
                    u32::from(self.held),
                    row.saturating_mul(path.levels[depth].index as i32),
                    row as u32,
                );
                #[cfg(feature = "flow-motion")]
                let inset = if depth == self.state.depth {
                    self.press.value().clamp(i32::from(self.held), 4) as u32
                } else {
                    0
                };
                #[cfg(feature = "flow-motion")]
                let top = motion.top.value();
                #[cfg(feature = "flow-motion")]
                let height = (motion.bottom.value() - top).max(1) as u32;
                area.fill(
                    Rect::new(
                        x + inset as i32,
                        origin + top,
                        b.w.saturating_sub(2 * inset),
                        height,
                    ),
                    MonoInk::Invert,
                );
            }
        }
    }
}
