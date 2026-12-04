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

#[derive(Clone, Copy, PartialEq, Eq)]
enum PointerHit {
    Back,
    Item(u16),
}

/// Single-pane keyboard/encoder presenter. Owns only the open path, per-level cursors
/// and the most recent outgoing path. Storage is independent of the number of siblings.
pub struct MenuPainter<const DEPTH: usize> {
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
    inset: u16,
    rtl: bool,
    pointer_hit: Option<PointerHit>,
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
            inset: 2,
            rtl: false,
            pointer_hit: None,
            #[cfg(feature = "flow-motion")]
            reduced: false,
            held: false,
        }
    }
    #[inline]
    pub fn with_inset(mut self, inset: u16) -> Self {
        self.inset = inset;
        self
    }
    #[inline]
    pub fn set_inset(&mut self, inset: u16) {
        self.inset = inset;
    }
    #[inline]
    pub fn with_rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }
    #[inline]
    pub fn set_rtl(&mut self, rtl: bool) {
        self.rtl = rtl;
    }
    #[inline]
    pub fn is_rtl(&self) -> bool {
        self.rtl
    }
    #[inline]
    pub fn bounds(&self) -> Rect {
        self.bounds
    }
    #[inline]
    pub(crate) fn is_held(&self) -> bool {
        self.held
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
    /// Laid-out header rectangle when inside a submenu (`depth > 0`).
    pub fn header_rect<A: Copy, const N: usize, const H: u16, const R: u16>(
        &self,
        menu: &Menu<'_, A, N, H, R>,
    ) -> Option<Rect> {
        if self.state.depth == 0 || self.bounds.is_empty() {
            return None;
        }
        let header = u32::from(menu.header_height(&self.state));
        (header > 0).then(|| Rect::new(self.bounds.x, self.bounds.y, self.bounds.w, header))
    }
    /// Laid-out visible rectangle of row `id` on the active depth.
    pub fn row_rect<A: Copy, const N: usize, const H: u16, const R: u16>(
        &self,
        menu: &Menu<'_, A, N, H, R>,
        id: u16,
    ) -> Option<Rect> {
        if self.bounds.is_empty() {
            return None;
        }
        let depth = self.state.depth;
        let header = if depth > 0 {
            u32::from(menu.header_height(&self.state))
        } else {
            0
        };
        let body = Rect::new(
            self.bounds.x,
            self.bounds.y + header as i32,
            self.bounds.w,
            self.bounds.h.saturating_sub(header),
        );
        if body.is_empty() {
            return None;
        }
        let items = menu.level(&self.state, depth)?;
        let idx = items.iter().position(|item| item.id == id)?;
        let row = i32::from(self.state.row.max(1));
        let offset = self.state.levels[depth].offset;
        let y = body.y - offset + (idx as i32).saturating_mul(row);
        let rect = Rect::new(body.x, y, body.w, row as u32).intersect(body);
        (!rect.is_empty()).then_some(rect)
    }
    fn hit_test<A: Copy, const N: usize, const H: u16, const R: u16>(
        &self,
        menu: &Menu<'_, A, N, H, R>,
        pos: Point,
    ) -> Option<PointerHit> {
        if !self.bounds.contains_point(pos) {
            return None;
        }
        if let Some(hdr) = self.header_rect(menu)
            && hdr.contains_point(pos)
        {
            return Some(PointerHit::Back);
        }
        let depth = self.state.depth;
        let header = if depth > 0 {
            i32::from(menu.header_height(&self.state))
        } else {
            0
        };
        let body = Rect::new(
            self.bounds.x,
            self.bounds.y + header,
            self.bounds.w,
            self.bounds.h.saturating_sub(header.max(0) as u32),
        );
        if !body.contains_point(pos) {
            return None;
        }
        let items = menu.level(&self.state, depth)?;
        let row = i32::from(self.state.row.max(1));
        let offset = self.state.levels[depth].offset;
        let rel_y = pos.y - body.y + offset;
        if rel_y < 0 {
            return None;
        }
        let idx = (rel_y / row) as usize;
        let item = items.get(idx)?;
        item.enabled.then_some(PointerHit::Item(item.id))
    }
    /// Select an enabled item by its stable `id` on the current level without `Nav` stepping.
    pub fn select_item_by_id<A: Copy, const N: usize, const H: u16, const R: u16>(
        &mut self,
        menu: &Menu<'_, A, N, H, R>,
        id: u16,
        now: InstantMs,
    ) -> bool {
        let depth = self.state.depth;
        let prev = (
            self.state.levels[depth].selected,
            self.state.levels[depth].offset,
        );
        if !menu.select_item_by_id(&mut self.state, id) {
            return false;
        }
        if prev
            != (
                self.state.levels[depth].selected,
                self.state.levels[depth].offset,
            )
        {
            self.aim(now);
        }
        true
    }
    /// Handle a pointer sample inside `self.bounds` using the actual header and row geometry.
    pub fn on_pointer<A: Copy, const N: usize, const H: u16, const R: u16>(
        &mut self,
        menu: &Menu<'_, A, N, H, R>,
        pos: Point,
        phase: PointerPhase,
        now: InstantMs,
    ) -> MenuOutcome<A> {
        match phase {
            PointerPhase::Cancel => {
                self.pointer_hit = None;
                if self.held {
                    self.set_pressed(false, now);
                }
                MenuOutcome::Ignored
            }
            PointerPhase::Down => {
                let Some(hit) = self.hit_test(menu, pos) else {
                    self.pointer_hit = None;
                    return MenuOutcome::Ignored;
                };
                self.pointer_hit = Some(hit);
                match hit {
                    PointerHit::Back => MenuOutcome::Ignored,
                    PointerHit::Item(id) => {
                        let changed = self.state.selected() != Some(id);
                        let _ = self.select_item_by_id(menu, id, now);
                        self.set_pressed(true, now);
                        if changed {
                            MenuOutcome::Navigated
                        } else {
                            MenuOutcome::Ignored
                        }
                    }
                }
            }
            PointerPhase::Move => {
                if let Some(expected) = self.pointer_hit
                    && self.hit_test(menu, pos) != Some(expected)
                {
                    self.pointer_hit = None;
                    if self.held {
                        self.set_pressed(false, now);
                    }
                }
                MenuOutcome::Ignored
            }
            PointerPhase::Up => {
                let pressed = self.pointer_hit.take();
                if self.held {
                    self.set_pressed(false, now);
                }
                let Some(hit) = self.hit_test(menu, pos) else {
                    return MenuOutcome::Ignored;
                };
                if pressed != Some(hit) {
                    return MenuOutcome::Ignored;
                }
                match hit {
                    PointerHit::Back => self.input(menu, RawInput::Back, now),
                    PointerHit::Item(id) => {
                        if self.select_item_by_id(menu, id, now) {
                            self.input(menu, RawInput::Activate, now)
                        } else {
                            MenuOutcome::Ignored
                        }
                    }
                }
            }
        }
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
        let hdr_pad = i32::from(self.inset);
        let pad_x = u32::from(self.inset).saturating_add(1);
        let mark_w = font.width("*").max(font.width(">")).max(font.width("<"));
        let mark_pad = mark_w.saturating_add(pad_x);
        let avail_w =
            b.w.saturating_sub(pad_x.saturating_add(2).saturating_add(mark_pad));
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
            let x = if self.rtl {
                b.x.saturating_sub((depth as i32).saturating_mul(w))
                    .saturating_add(self.page.value())
            } else {
                b.x.saturating_add((depth as i32).saturating_mul(w))
                    .saturating_sub(self.page.value())
            };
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
                if self.rtl {
                    let back_w = font.width(menu.back_label);
                    let back_x =
                        (header_bounds.right64() - i64::from(hdr_pad) - i64::from(back_w)) as i32;
                    h.text(back_x, b.y, menu.back_label, font);
                    let title_x = x + hdr_pad;
                    let title_max = (i64::from(back_x - 2) - i64::from(title_x)).max(0) as u32;
                    let tw = font.width(title);
                    if tw <= title_max {
                        h.text(back_x - 2 - tw as i32, b.y, title, font);
                    } else {
                        h.text_truncated(title_x, b.y, title_max, title, font);
                    }
                } else {
                    let pen = h.text(x + hdr_pad, b.y, menu.back_label, font);
                    let title_w = (header_bounds.right64() - i64::from(pen + 2)).max(0) as u32;
                    h.text_truncated(pen + 2, b.y, title_w, title, font);
                }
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
            for (i, item) in items.iter().enumerate().skip(first).take(count) {
                let y = origin + (i as i32).saturating_mul(row);
                let dy = (row - i32::from(font.line_height())).max(0) / 2;
                let mark = if item.checked {
                    "*"
                } else if matches!(item.target, MenuTarget::Branch(_)) {
                    if self.rtl { "<" } else { ">" }
                } else {
                    ""
                };
                if self.rtl {
                    area.text(x + pad_x as i32, y + dy, mark, font);
                    let label_x = x + pad_x as i32 + mark_w as i32 + 2;
                    let mut label = area.clipped(Rect::new(label_x, y, avail_w, row as u32));
                    let label_right = label_x + avail_w as i32;
                    if let Some(value) = item.value {
                        let title_w = font.width(item.title);
                        let val_full_w = font.width(value);
                        if title_w.saturating_add(3).saturating_add(val_full_w) <= avail_w {
                            let title_x = label_right - title_w as i32;
                            let val_x = title_x - 3 - val_full_w as i32;
                            label.text(title_x, y + dy, item.title, font);
                            label.text(val_x, y + dy, value, font);
                        } else {
                            let val_w = val_full_w.min(avail_w / 2);
                            let title_max = avail_w.saturating_sub(val_w.saturating_add(3));
                            label.text_truncated(label_x, y + dy, val_w, value, font);
                            let title_x = if title_w <= title_max {
                                label_right - title_w as i32
                            } else {
                                label_x + val_w as i32 + 3
                            };
                            label.text_truncated(title_x, y + dy, title_max, item.title, font);
                        }
                    } else {
                        let title_w = font.width(item.title);
                        if title_w <= avail_w {
                            label.text(label_right - title_w as i32, y + dy, item.title, font);
                        } else {
                            label.text_truncated(label_x, y + dy, avail_w, item.title, font);
                        }
                    }
                } else {
                    let lx = x + pad_x as i32;
                    let mut label = area.clipped(Rect::new(lx, y, avail_w, row as u32));
                    if let Some(value) = item.value {
                        let title_w = font.width(item.title);
                        let val_full_w = font.width(value);
                        if title_w.saturating_add(3).saturating_add(val_full_w) <= avail_w {
                            let pen = label.text(lx, y + dy, item.title, font);
                            label.text(pen + 3, y + dy, value, font);
                        } else {
                            let val_w = val_full_w.min(avail_w / 2);
                            let title_max = avail_w.saturating_sub(val_w.saturating_add(3));
                            label.text_truncated(lx, y + dy, title_max, item.title, font);
                            let vx = lx + avail_w.saturating_sub(val_w) as i32;
                            label.text_truncated(vx, y + dy, val_w, value, font);
                        }
                    } else {
                        label.text_truncated(lx, y + dy, avail_w, item.title, font);
                    }
                    area.text(x + w - mark_pad as i32, y + dy, mark, font);
                }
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
