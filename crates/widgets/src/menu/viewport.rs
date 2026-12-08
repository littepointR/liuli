//! Direct, bounded menu presentation for small monochrome displays. Menu actions and open
//! paths use the same stable IDs and navigation contract as the retained component.
use super::*;
use liuli::render::mono::{DirectCanvas, InkSurface, MonoFont, MonoInk};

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

/// Allocated viewport state for a menu with a pixel surface.
pub struct MenuViewport<const DEPTH: usize> {
    #[cfg(feature = "flow-motion")]
    outgoing: MenuPath<DEPTH>,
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
impl<const D: usize> MenuState<D, MenuViewport<D>> {
    pub fn in_viewport(bounds: Rect, row_height: u16) -> Self {
        let path = MenuPath {
            row: row_height.max(1),
            viewport: bounds.h.min(u16::MAX.into()) as u16,
            ..MenuPath::default()
        };
        let presentation = MenuViewport {
            #[cfg(feature = "flow-motion")]
            outgoing: path.clone(),
            #[cfg(feature = "flow-motion")]
            rows: [RowMotion::new(i32::from(path.row)); D],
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
        };
        Self { path, presentation }
    }
    #[inline]
    pub fn with_inset(mut self, inset: u16) -> Self {
        self.presentation.inset = inset;
        self
    }
    #[inline]
    pub fn set_inset(&mut self, inset: u16) {
        self.presentation.inset = inset;
    }
    #[inline]
    pub fn with_rtl(mut self, rtl: bool) -> Self {
        self.presentation.rtl = rtl;
        self
    }
    #[inline]
    pub fn set_rtl(&mut self, rtl: bool) {
        self.presentation.rtl = rtl;
    }
    #[inline]
    pub fn is_rtl(&self) -> bool {
        self.presentation.rtl
    }
    #[inline]
    pub fn bounds(&self) -> Rect {
        self.presentation.bounds
    }
    #[inline]
    pub(crate) fn is_held(&self) -> bool {
        self.presentation.held
    }
    #[cfg(feature = "flow-motion")]
    pub fn moving(&self) -> bool {
        self.presentation.page.is_settling()
            || self.presentation.press.is_settling()
            || self.presentation.rows.iter().any(|row| {
                row.top.is_settling() || row.bottom.is_settling() || row.scroll.is_settling()
            })
    }
    pub fn set_pressed(&mut self, down: bool, _now: InstantMs) {
        self.presentation.held = down;
        #[cfg(feature = "flow-motion")]
        self.presentation.press.follow(if down { 4 } else { 0 }, _now);
        #[cfg(feature = "flow-motion")]
        if self.presentation.reduced {
            self.presentation.press.set_drag(self.presentation.press.detents()[0]);
        }
    }
    /// Apply the product's reduced-motion preference even during a transition.
    #[cfg(feature = "flow-motion")]
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.presentation.reduced = reduced;
        if reduced {
            self.settle();
        }
    }
    #[cfg(feature = "flow-motion")]
    fn settle(&mut self) {
        for row in &mut self.presentation.rows {
            for s in [&mut row.top, &mut row.bottom, &mut row.scroll] {
                s.set_drag(s.detents()[0]);
            }
        }
        self.presentation.page.set_drag(self.presentation.page.detents()[0]);
        self.presentation.press.set_drag(self.presentation.press.detents()[0]);
    }
    #[cfg(feature = "flow-motion")]
    pub fn advance(&mut self, now: InstantMs) -> bool {
        let mut changed = self.presentation.page.advance(now) | self.presentation.press.advance(now);
        for row in &mut self.presentation.rows {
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
        self.presentation.bounds = bounds;
        menu.arrange(&mut self.path, bounds.h.min(u16::MAX.into()) as u16, row);
        self.aim(now);
    }
    #[cfg(not(feature = "flow-motion"))]
    fn aim(&mut self, _: InstantMs) {}
    #[cfg(feature = "flow-motion")]
    fn aim(&mut self, now: InstantMs) {
        let depth = self.path.depth;
        let level = self.path.levels[depth];
        self.presentation.rows[depth].target(level.index, level.offset, i32::from(self.path.row), now);
        self.presentation.page
            .follow((depth as i32).saturating_mul(self.presentation.bounds.w as i32), now);
        if self.presentation.reduced {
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
        let depth = self.path.depth;
        #[cfg(feature = "flow-motion")]
        if matches!(input, RawInput::Back)
            && depth > 0
            && self.presentation.page.value() <= (depth as i32).saturating_mul(self.presentation.bounds.w as i32)
        {
            self.presentation.outgoing = self.path.clone();
        }
        let result = menu.input(&mut self.path, input);
        if matches!(result, MenuOutcome::Navigated) {
            #[cfg(feature = "flow-motion")]
            if self.path.depth > depth {
                self.presentation.rows[self.path.depth] = RowMotion::new(i32::from(self.path.row));
                self.presentation.outgoing = self.path.clone();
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
        let header = self.current_pane(menu).header;
        (!header.is_empty()).then_some(header)
    }

    fn current_pane<'m, A: Copy, const N: usize, const H: u16, const R: u16>(
        &self, menu: &Menu<'m, A, N, H, R>,
    ) -> MenuPane<'m, A> {
        menu.pane(&self.path, self.path.depth, self.presentation.bounds, self.path.offset())
    }

    /// Visible rectangle of the row with this stable identity.
    pub fn row_rect<A: Copy, const N: usize, const H: u16, const R: u16>(
        &self, menu: &Menu<'_, A, N, H, R>, id: u16,
    ) -> Option<Rect> {
        let pane = self.current_pane(menu);
        let index = pane.items.iter().position(|item| item.id == id)?;
        let rect = pane.row_rect(index).intersect(pane.body);
        (!rect.is_empty()).then_some(rect)
    }

    fn hit_test<A: Copy, const N: usize, const H: u16, const R: u16>(
        &self, menu: &Menu<'_, A, N, H, R>, pos: Point,
    ) -> Option<PointerHit> {
        let pane = self.current_pane(menu);
        let mut targets = liuli::core::focus::PointerTargets::new();
        targets.offer(PointerHit::Back, pane.header, self.presentation.bounds, Some(pos));
        let pixel = Rect::new(pos.x, pos.y, 1, 1);
        if let Some(index) = pane.visible(pixel).next() {
            let item = &pane.items[index];
            if item.enabled {
                targets.offer(PointerHit::Item(item.id), pane.row_rect(index), pane.body, Some(pos));
            }
        }
        targets.finish()
    }
    /// Select an enabled item by its stable `id` on the current level without `Nav` stepping.
    pub fn select_item_by_id<A: Copy, const N: usize, const H: u16, const R: u16>(
        &mut self,
        menu: &Menu<'_, A, N, H, R>,
        id: u16,
        now: InstantMs,
    ) -> bool {
        let depth = self.path.depth;
        let prev = (
            self.path.levels[depth].selected,
            self.path.levels[depth].offset,
        );
        if !menu.select_item_by_id(&mut self.path, id) {
            return false;
        }
        if prev
            != (
                self.path.levels[depth].selected,
                self.path.levels[depth].offset,
            )
        {
            self.aim(now);
        }
        true
    }
    /// Handle a pointer sample inside `self.presentation.bounds` using the actual header and row geometry.
    pub fn on_pointer<A: Copy, const N: usize, const H: u16, const R: u16>(
        &mut self,
        menu: &Menu<'_, A, N, H, R>,
        pos: Point,
        phase: PointerPhase,
        now: InstantMs,
    ) -> MenuOutcome<A> {
        match phase {
            PointerPhase::Cancel => {
                self.presentation.pointer_hit = None;
                if self.presentation.held {
                    self.set_pressed(false, now);
                }
                MenuOutcome::Ignored
            }
            PointerPhase::Down => {
                let Some(hit) = self.hit_test(menu, pos) else {
                    self.presentation.pointer_hit = None;
                    return MenuOutcome::Ignored;
                };
                self.presentation.pointer_hit = Some(hit);
                match hit {
                    PointerHit::Back => MenuOutcome::Ignored,
                    PointerHit::Item(id) => {
                        let changed = self.path.selected() != Some(id);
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
                if let Some(expected) = self.presentation.pointer_hit
                    && self.hit_test(menu, pos) != Some(expected)
                {
                    self.presentation.pointer_hit = None;
                    if self.presentation.held {
                        self.set_pressed(false, now);
                    }
                }
                MenuOutcome::Ignored
            }
            PointerPhase::Up => {
                let pressed = self.presentation.pointer_hit.take();
                if self.presentation.held {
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
    fn depths(&self) -> core::ops::RangeInclusive<usize> {
        #[cfg(feature = "flow-motion")]
        { 0..=self.path.depth.max(self.presentation.outgoing.depth) }
        #[cfg(not(feature = "flow-motion"))]
        { self.path.depth..=self.path.depth }
    }

    fn visible_pane<'m, A: Copy, const N: usize, const H: u16, const R: u16>(
        &self, menu: &Menu<'m, A, N, H, R>, depth: usize,
    ) -> Option<(&MenuPath<D>, MenuPane<'m, A>, Rect)> {
        let b = self.presentation.bounds;
        #[cfg(feature = "flow-motion")]
        let (path, x, offset) = {
            let path = if depth <= self.path.depth { &self.path } else { &self.presentation.outgoing };
            let shift = (depth as i32).saturating_mul(b.w as i32);
            let x = if self.presentation.rtl {
                b.x.saturating_sub(shift).saturating_add(self.presentation.page.value())
            } else {
                b.x.saturating_add(shift).saturating_sub(self.presentation.page.value())
            };
            (path, x, self.presentation.rows[depth].scroll.value())
        };
        #[cfg(not(feature = "flow-motion"))]
        let (path, x, offset) = (&self.path, b.x, self.path.offset());
        let bounds = Rect { x, ..b };
        let clip = bounds.intersect(b);
        if clip.is_empty() { return None; }
        Some((path, menu.pane(path, depth, bounds, offset), clip))
    }

    pub(crate) fn reads_checks<A: Copy, const N: usize, const H: u16, const R: u16>(
        &self, menu: &Menu<'_, A, N, H, R>, changed: u32,
    ) -> bool {
        if menu.checked.is_none() { return false; }
        for depth in self.depths() {
            if let Some((_, pane, clip)) = self.visible_pane(menu, depth)
                && pane.items[pane.visible(clip)].iter().any(|item| item.checked_sources & changed != 0)
            { return true; }
        }
        false
    }

    pub(crate) fn visible_check_count<A: Copy, const N: usize, const H: u16, const R: u16>(
        &self, menu: &Menu<'_, A, N, H, R>,
    ) -> usize {
        if menu.checked.is_none() { return 0; }
        let mut count = 0;
        for depth in self.depths() {
            if let Some((_, pane, clip)) = self.visible_pane(menu, depth) {
                count += pane.items[pane.visible(clip)].iter().filter(|item| item.checked_sources != 0).count();
            }
        }
        count
    }

    pub(crate) fn paint_checked<'m, A: Copy, const N: usize, const H: u16, const R: u16, S: InkSurface>(
        &self, menu: &Menu<'m, A, N, H, R>, canvas: &mut DirectCanvas<'_, S>,
        font: MonoFont<'_>, mut checked: impl FnMut(&MenuItem<'m, A>) -> bool,
    ) {
        let b = self.presentation.bounds;
        let mut canvas = canvas.clipped(b);
        canvas.fill(b, MonoInk::Clear);
        #[cfg(not(feature = "flow-motion"))]
        let row = i32::from(self.path.row);
        let hdr_pad = i32::from(self.presentation.inset);
        let pad_x = u32::from(self.presentation.inset).saturating_add(1);
        let mark_w = font.width("*").max(font.width(">")).max(font.width("<"));
        for depth in self.depths() {
            let Some((path, pane, page)) = self.visible_pane(menu, depth) else { continue; };
            let mut page_canvas = canvas.clipped(page);
            let x = pane.body.x;
            if let Some(header) = menu.header(path, depth, pane.header) {
                let title = header.title;
                let header_bounds = header.bounds;
                let mut h = page_canvas.clipped(header_bounds);
                if self.presentation.rtl {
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
            let mut area = page_canvas.clipped(pane.body);
            #[cfg(feature = "flow-motion")]
            let motion = &self.presentation.rows[depth];
            let origin = pane.origin();
            let rows = pane.visible(area.bounds());
            let Ok(()) = pane.visit_rows(rows.clone(), rows, &mut checked, |_, entry| {
                let item = entry.item;
                let row_bounds = entry.bounds;
                let rtl = self.presentation.rtl;
                let icon = entry.icon(rtl);
                let mark = match icon {
                    IconKind::Check => "*",
                    IconKind::ChevronLeft => "<",
                    IconKind::ChevronRight => ">",
                    _ => "",
                };
                let inner = row_bounds.inset(pad_x, 0, pad_x, 0);
                let line_height = u32::from(font.line_height());
                let content = liuli::core::paint::ControlContent::arrange(
                    inner, Size::new(0, line_height), TextAlign::Start, rtl,
                    if rtl { IconPosition::Left } else { IconPosition::Right },
                    mark_w, line_height, 2, true, false,
                );
                use liuli::core::paint::ButtonContentPart;
                content.paint(area.bounds(), |part, clip| {
                    let mut area = area.clipped(clip);
                    let (origin, available) = match part {
                        ButtonContentPart::Icon(marker) => {
                            area.text(marker.x, marker.y, mark, font);
                            return Ok::<(), core::convert::Infallible>(());
                        }
                        ButtonContentPart::Text { origin, width, .. } => (origin, width),
                    };
                    let label = Rect::new(origin.x, row_bounds.y, available, row_bounds.h);
                    let mut label_canvas = area.clipped(label);
                    let title = item.title;
                    let title_width = font.width(title);
                    let value = item.value.unwrap_or("");
                    let value_width = font.width(value);
                    let gap = if item.value.is_some() { 3 } else { 0 };
                    let fits = title_width.saturating_add(gap).saturating_add(value_width) <= available;
                    let value_room = if fits { value_width } else { value_width.min(available / 2) };
                    let title_room = available.saturating_sub(value_room.saturating_add(gap));
                    let title_offset = if rtl { available - title_width.min(title_room) } else { 0 };
                    let value_offset = match (rtl, fits) {
                        (false, true) => title_width + gap,
                        (false, false) => available - value_room,
                        (true, true) => title_offset - gap - value_room,
                        (true, false) => 0,
                    };
                    label_canvas.text_truncated(label.x + title_offset as i32, origin.y, title_room, title, font);
                    if item.value.is_some() {
                        label_canvas.text_truncated(label.x + value_offset as i32, origin.y, value_room, value, font);
                    }
                    Ok(())
                })
            });
            if path.levels[depth].selected.is_some() {
                #[cfg(not(feature = "flow-motion"))]
                let (inset, top, height) = (
                    u32::from(self.presentation.held),
                    row.saturating_mul(path.levels[depth].index as i32),
                    row as u32,
                );
                #[cfg(feature = "flow-motion")]
                let inset = if depth == self.path.depth {
                    self.presentation.press.value().clamp(i32::from(self.presentation.held), 4) as u32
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

#[cfg(all(test, feature = "flow-motion", feature = "output-routing"))]
mod tests {
    use super::*;

    #[test]
    fn outgoing_rows_remain_subscribed_while_visible() {
        let rows = [MenuItem::action(2, "Preset", ()).checked_from(1)];
        let root = [MenuItem::branch(1, "Settings", &rows).checked_from(0)];
        let mut menu = Menu::<_, 2>::new(Key(20), &root, "Back");
        menu.checked = Some(&|_| true);
        let bounds = Rect::new(0, 0, 128, 64);
        let mut painter = MenuState::<2, _>::in_viewport(bounds, 12);
        painter.set_reduced_motion(true);
        painter.arrange(&menu, bounds, 12, InstantMs(0));
        assert!(!painter.reads_checks(&menu, 1));
        painter.input(&menu, RawInput::Activate, InstantMs(1));
        painter.set_reduced_motion(false);
        painter.input(&menu, RawInput::Back, InstantMs(2));
        painter.advance(InstantMs(34));
        assert_eq!(painter.depth(), 0);
        assert!(painter.reads_checks(&menu, 1));
        assert!(!painter.reads_checks(&menu, 2));
        painter.set_reduced_motion(true);
        assert!(!painter.reads_checks(&menu, 1));
    }
}
