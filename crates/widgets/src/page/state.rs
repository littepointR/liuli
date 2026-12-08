//! Allocation-free page backend. Geometry is bounded by the declaration; only progress
//! controls reserve meter tracks, and a build without flow-motion has no clock state.
use super::*;
use crate::{Menu, MenuState};
use crate::menu::{MenuPath, MenuViewport};
use liuli::render::mono::{DirectCanvas, InkSurface, MonoFont, MonoInk};

pub struct InkStyle<'a> {
    pub title: MonoFont<'a>,
    pub body: MonoFont<'a>,
    pub inset: u16,
    pub gap: u16,
    pub row_height: u16,
    pub meter_height: u16,
    pub title_leading: u16,
}
/// Pointer outcome returned by [`PageState::on_pointer_with_softkeys`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PagePointer<A> {
    Menu(crate::MenuOutcome<A>),
    Softkey(usize),
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum PageResource {
    Nodes,
    Menus,
    MenuDepth,
    MeterAnimations,
    VisibleChecks,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct PageCapacityError {
    pub root: Key,
    pub resource: PageResource,
    pub required: usize,
    pub available: usize,
}

/// One memoized row binding for a replayable frame. A packed framebuffer
/// paints each row once and therefore does not reserve these entries.
#[derive(Clone, Copy, Default)]
pub struct RowCheck {
    menu: Key,
    item: u16,
    value: bool,
}

/// MENUS bounds the number of menu presenters, each with D levels. Set both to
/// zero for a status page that reserves no menu storage.
pub struct PageState<'a, const N: usize, const D: usize, const METERS: usize, const MENUS: usize = 1>
{
    layout: &'a PageBody,
    style: &'a InkStyle<'a>,
    rects: [Rect; N],
    bounds: Rect,
    menus: [Option<MenuState<D, MenuViewport<D>>>; MENUS],
    layout_dirty: bool,
    menu_dirty: [bool; MENUS],
    inverted: bool,
    rtl: bool,
    softkey_pressed: Option<usize>,
    #[cfg(feature = "flow-motion")]
    meters: [SpringDetents<1>; METERS],
    #[cfg(feature = "flow-motion")]
    initialized: bool,
    #[cfg(feature = "flow-motion")]
    reduced: bool,
}

impl<'a, const N: usize, const D: usize, const M: usize, const Q: usize> PageState<'a, N, D, M, Q> {
    pub const fn check_capacity(layout: &PageBody) -> Result<(), PageCapacityError> {
        let menus = layout.count(NodeKind::Custom);
        let meters = layout.count(NodeKind::ProgressBar);
        let limit = if layout.sites().len() != N {
            (PageResource::Nodes, layout.sites().len(), N)
        } else if menus > Q {
            (PageResource::Menus, menus, Q)
        } else if menus != 0 && D == 0 {
            (PageResource::MenuDepth, 1, D)
        } else if cfg!(feature = "flow-motion") && meters > M {
            (PageResource::MeterAnimations, meters, M)
        } else {
            return Ok(());
        };
        Err(PageCapacityError { root: layout.sites()[0].key, resource: limit.0, required: limit.1, available: limit.2 })
    }
    pub fn new(layout: &'a PageBody, style: &'a InkStyle<'a>, bounds: Rect) -> Self {
        assert!(
            Self::check_capacity(layout).is_ok(),
            "compact page capacity exceeded"
        );
        Self::allocate(layout, style, bounds)
    }

    /// Inspect a product's limits before constructing or replacing a live page.
    pub fn try_new(layout: &'a PageBody, style: &'a InkStyle<'a>, bounds: Rect) -> Result<Self, PageCapacityError> {
        Self::check_capacity(layout)?;
        Ok(Self::allocate(layout, style, bounds))
    }

    fn allocate(layout: &'a PageBody, style: &'a InkStyle<'a>, bounds: Rect) -> Self {
        let used = layout.count(NodeKind::Custom);
        let menus = core::array::from_fn(|i| (i < used).then(||
            MenuState::in_viewport(Rect::ZERO, style.row_height).with_inset(style.inset)));
        Self {
            layout,
            style,
            bounds,
            rects: [Rect::ZERO; N],
            menus,
            layout_dirty: true,
            menu_dirty: [false; Q],
            inverted: false,
            rtl: false,
            softkey_pressed: None,
            #[cfg(feature = "flow-motion")]
            meters: [SpringDetents::new([0], 0); M],
            #[cfg(feature = "flow-motion")]
            initialized: false,
            #[cfg(feature = "flow-motion")]
            reduced: false,
        }
    }
    fn menu_slot(&self, key: Key) -> Option<usize> {
        self.layout
            .sites()
            .iter()
            .find(|item| item.kind == NodeKind::Custom && item.key == key)
            .map(|site| usize::from(site.state_index))
    }

    pub fn menu_state_for(&self, key: Key) -> Option<&MenuPath<D>> {
        self.menus[self.menu_slot(key)?].as_ref().map(MenuState::path)
    }
    pub fn needs_frame(&self) -> bool {
        let dirty = self.layout_dirty || self.menu_dirty.contains(&true);
        #[cfg(feature = "flow-motion")]
        let dirty = dirty
            || self.menus.iter().flatten().any(MenuState::moving)
            || self.meters.iter().any(SpringDetents::is_settling);
        dirty
    }
    pub fn invalidate_values(&mut self) {
        self.layout_dirty = true;
    }
    pub fn resize(&mut self, bounds: Rect) {
        self.bounds = bounds;
        self.invalidate_values();
    }
    pub fn is_inverted(&self) -> bool { self.inverted }
    pub fn invert(&mut self, value: bool) {
        if self.inverted != value {
            self.inverted = value;
            self.invalidate_values();
        }
    }
    pub fn with_rtl(mut self, rtl: bool) -> Self {
        self.set_rtl(rtl);
        self
    }
    pub fn set_rtl(&mut self, rtl: bool) {
        if self.rtl != rtl {
            self.rtl = rtl;
            for menu in self.menus.iter_mut().flatten() {
                menu.set_rtl(rtl);
            }
            self.invalidate_values();
        }
    }
    pub fn is_rtl(&self) -> bool {
        self.rtl
    }
    pub fn item_rect(&self, key: Key) -> Option<Rect> {
        let idx = self.layout.sites().iter().position(|item| item.key == key)?;
        let rect = self.rects[idx];
        (!rect.is_empty()).then_some(rect)
    }
    pub fn menu_header_rect<A: Copy, const I: usize, const H: u16, const R: u16>(
        &self,
        menu: Menu<'_, A, I, H, R>,
    ) -> Option<Rect> {
        let slot = self.menu_slot(menu.key)?;
        self.menus[slot].as_ref()?.header_rect(&menu)
    }
    pub fn menu_row_rect<A: Copy, const I: usize, const H: u16, const R: u16>(
        &self,
        menu: Menu<'_, A, I, H, R>,
        id: u16,
    ) -> Option<Rect> {
        let slot = self.menu_slot(menu.key)?;
        self.menus[slot].as_ref()?.row_rect(&menu, id)
    }
    pub fn set_menu_pressed(&mut self, key: Key, value: bool, now: InstantMs) {
        if let Some(slot) = self.menu_slot(key) {
            self.menus[slot].as_mut().unwrap().set_pressed(value, now);
            self.menu_dirty[slot] = true;
        }
    }
    #[cfg(feature = "flow-motion")]
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced = reduced;
        for menu in self.menus.iter_mut().flatten() {
            menu.set_reduced_motion(reduced);
        }
        self.invalidate_values();
    }
    pub fn input<A: Copy, const I: usize, const H: u16, const R: u16>(
        &mut self,
        menu: Menu<'_, A, I, H, R>,
        input: RawInput,
        now: InstantMs,
    ) -> crate::MenuOutcome<A> {
        let Some(slot) = self.menu_slot(menu.key) else {
            return crate::MenuOutcome::Ignored;
        };
        let result = self.menus[slot].as_mut().unwrap().input(&menu, input, now);
        self.menu_dirty[slot] |= !matches!(result, crate::MenuOutcome::Ignored);
        result
    }
    /// Select an enabled menu item by its stable `id` on the active depth.
    pub fn select_item_by_id<A: Copy, const I: usize, const H: u16, const R: u16>(
        &mut self,
        menu: Menu<'_, A, I, H, R>,
        id: u16,
        now: InstantMs,
    ) -> bool {
        let Some(slot) = self.menu_slot(menu.key) else {
            return false;
        };
        let painter = self.menus[slot].as_mut().unwrap();
        let before = (
            painter.path().selected(),
            painter.path().offset(),
            painter.path().depth(),
        );
        let found = painter.select_item_by_id(&menu, id, now);
        let after = (
            painter.path().selected(),
            painter.path().offset(),
            painter.path().depth(),
        );
        self.menu_dirty[slot] |= found && before != after;
        found
    }
    /// Route a pointer sample to `menu` using the laid-out header and row rectangles.
    pub fn on_pointer<A: Copy, const I: usize, const H: u16, const R: u16>(
        &mut self,
        menu: Menu<'_, A, I, H, R>,
        pos: Point,
        phase: PointerPhase,
        now: InstantMs,
    ) -> crate::MenuOutcome<A> {
        let Some(slot) = self.menu_slot(menu.key) else {
            return crate::MenuOutcome::Ignored;
        };
        let painter = self.menus[slot].as_mut().unwrap();
        let was_held = painter.is_held();
        let result = painter.on_pointer(&menu, pos, phase, now);
        self.menu_dirty[slot] |=
            !matches!(result, crate::MenuOutcome::Ignored) || was_held != painter.is_held();
        result
    }
    fn softkey_hit(&self, softkey_key: Key, softkey_count: usize, pos: Point) -> Option<usize> {
        if softkey_count == 0 {
            return None;
        }
        let idx = self
            .layout
            .sites()
            .iter()
            .position(|item| item.key == softkey_key)?;
        let rect = self.rects[idx];
        if rect.is_empty() {
            return None;
        }
        if self.layout.sites()[idx].kind == NodeKind::Row {
            let mut child_idx = 0usize;
            for (i, item) in self.layout.sites().iter().enumerate().skip(idx + 1) {
                if item.content_parent() != idx {
                    continue;
                }
                if child_idx >= softkey_count {
                    break;
                }
                if self.rects[i].contains_point(pos) {
                    return Some(if self.rtl {
                        softkey_count - 1 - child_idx
                    } else {
                        child_idx
                    });
                }
                child_idx += 1;
            }
            if child_idx > 0 {
                return None;
            }
        }
        let inset = u32::from(self.style.inset).min(self.bounds.w / 2);
        let bar = Rect::new(
            self.bounds.x.saturating_add(inset as i32),
            rect.y,
            self.bounds.w - 2 * inset,
            rect.h,
        );
        if !bar.contains_point(pos) {
            return None;
        }
        let rel_x = (pos.x - bar.x) as u64;
        let seg = ((rel_x * softkey_count as u64) / u64::from(bar.w.max(1))) as usize;
        let clamped = seg.min(softkey_count - 1);
        Some(if self.rtl {
            softkey_count - 1 - clamped
        } else {
            clamped
        })
    }
    /// Route a pointer sample to either a laid-out softkey bar (`softkey_key`) or `menu`.
    pub fn on_pointer_with_softkeys<A: Copy, const I: usize, const H: u16, const R: u16>(
        &mut self,
        menu: Menu<'_, A, I, H, R>,
        softkey_key: Key,
        softkey_count: usize,
        pos: Point,
        phase: PointerPhase,
        now: InstantMs,
    ) -> PagePointer<A> {
        match phase {
            PointerPhase::Cancel => {
                self.softkey_pressed = None;
                PagePointer::Menu(self.on_pointer(menu, pos, phase, now))
            }
            PointerPhase::Down => {
                if let Some(idx) = self.softkey_hit(softkey_key, softkey_count, pos) {
                    self.softkey_pressed = Some(idx);
                    PagePointer::Menu(crate::MenuOutcome::Ignored)
                } else {
                    self.softkey_pressed = None;
                    PagePointer::Menu(self.on_pointer(menu, pos, phase, now))
                }
            }
            PointerPhase::Move => {
                if let Some(pressed) = self.softkey_pressed {
                    if self.softkey_hit(softkey_key, softkey_count, pos) != Some(pressed) {
                        self.softkey_pressed = None;
                    }
                    PagePointer::Menu(crate::MenuOutcome::Ignored)
                } else {
                    PagePointer::Menu(self.on_pointer(menu, pos, phase, now))
                }
            }
            PointerPhase::Up => {
                if let Some(pressed) = self.softkey_pressed.take() {
                    if self.softkey_hit(softkey_key, softkey_count, pos) == Some(pressed) {
                        return PagePointer::Softkey(pressed);
                    }
                    return PagePointer::Menu(crate::MenuOutcome::Ignored);
                }
                PagePointer::Menu(self.on_pointer(menu, pos, phase, now))
            }
        }
    }
    #[inline(never)]
    fn arrange(&mut self, values: &impl PageValues) {
        let style = self.style;
        let items = self.layout.sites();
        let inset = u32::from(style.inset).min(self.bounds.w / 2);
        let bounds = Rect::new(
            self.bounds.x.saturating_add(inset as i32),
            self.bounds.y,
            self.bounds.w - 2 * inset,
            self.bounds.h,
        );
        liuli::core::layout::flow::arrange(items, &mut self.rects, bounds, style.gap, |i| {
            Self::measure_leaf(self.layout, style, items[i], values)
        });
    }
    fn measure_leaf(body: &PageBody, style: &InkStyle<'_>, item: PageSite, values: &impl PageValues) -> Size {
        page_trace!("PAGE_MEASURE {}", item.key.0);
        match item.kind {
            NodeKind::Label => {
                let (font, leading) = if item.label_variant == LabelVariant::Title {
                    (style.title, style.title_leading)
                } else {
                    (style.body, 0)
                };
                let logical = Size::new(font.width(page_text(body, &item, values)),
                    u32::from(font.line_height()) + u32::from(leading));
                liuli::core::layout::label_intrinsic_size(logical, Rect::ZERO, Length::Content)
            }
            NodeKind::ProgressBar => Size::new(0, u32::from(style.meter_height)),
            _ => Size::zero(),
        }
    }
    #[inline]
    /// Supply the menus in declaration order.
    pub fn draw_menus<
        A: Copy,
        const I: usize,
        const H: u16,
        const R: u16,
    >(
        &mut self,
        frame: &mut impl InkSurface,
        values: &impl PageValues,
        menus: &[Menu<'_, A, I, H, R>],
        now: InstantMs,
    ) -> bool {
        self.draw_values(frame, None, values, 0, menus, now)
    }

    #[inline(never)]
    fn draw_values<
        V: PageValues,
        A: Copy,
        const I: usize,
        const H: u16,
        const R: u16,
    >(
        &mut self,
        frame: &mut impl InkSurface,
        previous: Option<&V>,
        values: &V,
        fields: u32,
        menus: &[Menu<'_, A, I, H, R>],
        now: InstantMs,
    ) -> bool {
        let Some(damage) = self.prepare(previous, values, fields, menus, now) else { return false; };
        self.paint_region(frame, damage, values, menus, |slot, item| menus[slot].item_checked(item));
        true
    }

    /// Apply the model change returned by the application and paint its affected
    /// regions. A full view change also remeasures externally supplied content.
    #[cfg(feature = "output-routing")]
    pub fn draw_model<
        const O: usize, const T: usize, const G: usize, const B: usize, const E: usize,
        A: Copy, const I: usize, const H: u16, const R: u16,
    >(
        &mut self, frame: &mut impl InkSurface, plan: &LeafPlan<O, T, G>,
        storage: &mut LeafStorage<T, G, B>, model: OutputValues<'_>, change: Change,
        extras: LeafValues<'_, E>, menus: &[Menu<'_, A, I, H, R>], now: InstantMs,
    ) -> Result<bool, BuildError> {
        let change = if storage.mounted() { change } else { Change::View };
        plan.commit(storage, model, change, |previous, next| {
            let fields = match change {
                Change::View => { self.invalidate_values(); u32::MAX }
                Change::Sources(mask) => mask,
                Change::Unchanged => 0,
            };
            let old = previous.map(|values| plan.values(values, extras));
            let current = plan.values(next, extras);
            self.draw_values(frame, old.as_ref(), &current, fields, menus, now)
        })
    }

    /// Commit changed bindings to a packed framebuffer. Check marks affect paint
    /// only, so moving a mark keeps the existing focus, animation and geometry.
    pub fn draw_outputs<
        V: PageValues, A: Copy, const I: usize, const H: u16, const R: u16,
       
    >(
        &mut self, frame: &mut impl InkSurface, previous: &V, values: &V,
        changed: u32,
        menus: &[Menu<'_, A, I, H, R>],
        now: InstantMs,
    ) -> bool {
        self.draw_values(frame, Some(previous), values, changed, menus, now)
    }

    /// Create one painter for all strips and transfer retries of this committed frame.
    /// Only currently visible rows with model-driven check marks require scratch.
    pub fn band_painter<'f, 'm, V: PageValues, A: Copy, const I: usize, const H: u16, const R: u16>(
        &'f self, values: &'f V, menus: &'f [Menu<'m, A, I, H, R>],
        checks: &'f mut [RowCheck], background: u16, foreground: u16,
    ) -> Result<impl FnMut(&mut liuli::render::BandTarget<'_>) + 'f, PageCapacityError> {
        let required = self.menus.iter().flatten().zip(menus)
            .map(|(painter, menu)| painter.visible_check_count(menu)).sum();
        if required > checks.len() {
            return Err(PageCapacityError { root: self.layout.sites()[0].key,
                resource: PageResource::VisibleChecks, required, available: checks.len() });
        }
        let mut used = 0;
        Ok(move |band: &mut liuli::render::BandTarget<'_>| {
            let mut target = liuli::render::mono::InkBand::new(band, background, foreground);
            self.paint_region(&mut target, self.bounds, values, menus, |slot, item| {
                let menu = &menus[slot];
                if item.checked_sources == 0 || menu.checked.is_none() { return item.checked; }
                if let Some(row) = checks[..used].iter().find(|row| row.menu == menu.key && row.item == item.id) {
                    return row.value;
                }
                let value = menu.item_checked(item);
                checks[used] = RowCheck { menu: menu.key, item: item.id, value };
                used += 1;
                value
            });
        })
    }

    fn paint_region<'m, A: Copy, const I: usize, const H: u16, const R: u16>(
        &self, target: &mut impl InkSurface, damage: Rect, values: &impl PageValues, menus: &[Menu<'m, A, I, H, R>],
        mut checked: impl FnMut(usize, &crate::MenuItem<'m, A>) -> bool,
    ) {
        let mut canvas = DirectCanvas::new(target, damage.intersect(self.bounds));
        let clip = canvas.bounds();
        if clip.is_empty() { return; }
        page_trace!("PAGE_PAINT {} {} {} {}", clip.x, clip.y, clip.w, clip.h);
        canvas.fill(clip, if self.inverted { MonoInk::Set } else { MonoInk::Clear });
        let painted = liuli::core::view::walk_page::<false>(&mut self.layout.order(), 0, |visit| {
            let i = usize::from(visit.slot);
            let item = self.layout.sites()[i];
            let rect = self.rects[i];
            let slot = usize::from(item.state_index);
            if !rect.intersects(clip) { return Ok(false); }
            #[cfg(feature = "flow-elevation")]
            let elevated = item.kind != NodeKind::Label && values.elevation(item.key) != crate::Elevation::Flat
                && rect.w > 2
                && rect.h > 2;
            #[cfg(not(feature = "flow-elevation"))]
            let elevated = false;
            match item.kind {
                NodeKind::Label => {
                    let font = if item.label_variant == LabelVariant::Title {
                        self.style.title
                    } else {
                        self.style.body
                    };
                    use liuli::core::paint::{LabelPart, paint_label};
                    let mut c = canvas.clipped(rect);
                    let Ok(()) = paint_label(rect, None, c.bounds(), |part, clip| {
                        match part {
                            LabelPart::Background => c.fill(clip, MonoInk::Clear),
                            LabelPart::Text(inner) => {
                                let text = page_text(self.layout, &item, values);
                                let offset = if self.rtl {
                                    liuli::text::layout::line_align_offset(TextAlign::Start, true, inner.w, font.width(text))
                                } else { 0 };
                                c.text_truncated(inner.x.saturating_add(offset), inner.y, inner.w, text, font);
                            }
                            LabelPart::Icon(_) => {}
                        }
                        Ok::<(), core::convert::Infallible>(())
                    });
                }
                NodeKind::ProgressBar => {
                    #[cfg(feature = "flow-motion")]
                    let value = self.meters[slot].value().clamp(0, 100);
                    #[cfg(not(feature = "flow-motion"))]
                    let value = i32::from(page_percent(self.layout, &item, values));
                    let body = if elevated {
                        Rect::new(rect.x, rect.y, rect.w - 1, rect.h - 1)
                    } else {
                        rect
                    };
                    use liuli::core::paint::{PixelSnap, ProgressLayer, ProgressTrack};
                    let track = ProgressTrack { rect: body, inset: 1, rtl: self.rtl };
                    let range = liuli::core::view::NumericRange { min: 0, max: 100, step: 1 };
                    let Ok(()) = track.paint(range, value as i16, PixelSnap::Floor, |_, w| w, |layer, shape| {
                        canvas.fill(shape, MonoInk::Set);
                        if matches!(layer, ProgressLayer::Track) { canvas.fill(track.inner(), MonoInk::Clear); }
                        Ok::<(), core::convert::Infallible>(())
                    });
                }
                NodeKind::Custom => {
                    self.menus[slot].as_ref().unwrap().paint_checked(&menus[slot], &mut canvas, self.style.body,
                        |item| checked(slot, item));
                }
                _ => return Ok(true),
            }
            if elevated {
                canvas.fill(
                    Rect::new(rect.x + 1, rect.y + rect.h as i32 - 1, rect.w - 1, 1),
                    MonoInk::Set,
                );
                canvas.fill(
                    Rect::new(rect.x + rect.w as i32 - 1, rect.y + 1, 1, rect.h - 1),
                    MonoInk::Set,
                );
            }
            if self.inverted {
                canvas.fill(rect, MonoInk::Invert);
            }
            Ok(true)
        });
        debug_assert!(painted.is_ok()); // a valid preorder has depth at most N
    }

    /// Advance this page once and return the bounds that need presenting. A band
    /// target can repaint those bounds in any number of strips, including retries.
    #[inline(never)]
    pub fn prepare<V: PageValues, A: Copy, const I: usize, const H: u16, const R: u16>(
        &mut self, previous: Option<&V>, values: &V, fields: u32,
        menus: &[Menu<'_, A, I, H, R>], now: InstantMs,
    ) -> Option<Rect> {
        let mut full = self.layout_dirty;
        let mut rows = [false; N];
        if fields != 0 && previous.is_some() {
            for ((slot, dirty), menu) in self.menus.iter().zip(&mut self.menu_dirty).zip(menus) {
                *dirty |= slot.as_ref().is_some_and(|state| state.reads_checks(menu, fields));
            }
        }
        if !full && fields != 0 && let Some(old) = previous {
            for item in self.layout.sites() {
                if item.sources & fields == 0 { continue; }
                #[cfg(feature = "flow-elevation")]
                if old.elevation(item.key) != values.elevation(item.key) {
                    full = true;
                    break;
                }
                let font = match item.kind {
                    NodeKind::Label if item.label_variant == LabelVariant::Title => self.style.title,
                    NodeKind::Label => self.style.body,
                    _ => continue,
                };
                if self.layout.sites()[item.content_parent()].kind == NodeKind::Row {
                    let before = page_text(self.layout, &item, old);
                    let after = page_text(self.layout, &item, values);
                    if before != after && font.width(before) != font.width(after) {
                        rows[item.content_parent()] = true;
                    }
                }
            }
            for (i, repair) in rows.iter().copied().enumerate() {
                if repair && !liuli::core::layout::flow::arrange_leaf_row(
                    self.layout.sites(), &mut self.rects, i, self.style.gap,
                    |j| Self::measure_leaf(self.layout, self.style, self.layout.sites()[j], values),
                ) {
                    full = true;
                    break;
                }
            }
        }
        if full {
            self.arrange(values);
        }
        let mut damage = if full { self.bounds } else { Rect::ZERO };
        for (i, item) in self.layout.sites().iter().enumerate() {
            let rect = self.rects[i];
            if !full && rows[i] {
                damage = damage.union(rect);
            }
            let repaint = full || rows[item.content_parent()];
            match item.kind {
                NodeKind::Label
                    if repaint
                        || item.sources & fields != 0
                            && previous
                                .is_some_and(|old| page_text(self.layout, &item, old) != page_text(self.layout, &item, values)) =>
                {
                    damage = damage.union(rect);
                }
                NodeKind::ProgressBar => {
                    let target = if repaint || item.sources & fields != 0 {
                        let value = i32::from(page_percent(self.layout, &item, values));
                        (repaint
                            || previous.is_some_and(|old| {
                                i32::from(page_percent(self.layout, &item, old)) != value
                            }))
                        .then_some(value)
                    } else {
                        None
                    };
                    #[cfg(feature = "flow-motion")]
                    let redraw = {
                        let spring = &mut self.meters[usize::from(item.state_index)];
                        if let Some(value) = target {
                            spring.follow(value, now);
                            if !self.initialized || self.reduced {
                                spring.set_drag(value);
                            }
                        }
                        spring.advance(now) || target.is_some()
                    };
                    #[cfg(not(feature = "flow-motion"))]
                    let redraw = target.is_some();
                    if redraw {
                        damage = damage.union(rect);
                    }
                }
                NodeKind::Custom => {
                    let slot = usize::from(item.state_index);
                    let menu = menus.get(slot).expect("missing menu from page declaration");
                    assert!(menu.key == item.key, "menus must follow declaration order");
                    let painter = self.menus[slot].as_mut().unwrap();
                    let arrange = repaint || item.sources & fields != 0;
                    let dirty = arrange || self.menu_dirty[slot];
                    #[cfg(feature = "flow-motion")]
                    let dirty = dirty | painter.advance(now);
                    if !dirty {
                        continue;
                    }
                    if arrange {
                        let elevated = cfg!(feature = "flow-elevation")
                            && values.elevation(item.key) != crate::Elevation::Flat && rect.w > 2 && rect.h > 2;
                        let bounds = if elevated { Rect::new(rect.x, rect.y, rect.w - 1, rect.h - 1) } else { rect };
                        painter.arrange(menu, bounds, self.style.row_height, now);
                    }
                    damage = damage.union(rect);
                }
                _ => (),
            }
        }
        #[cfg(feature = "flow-motion")]
        {
            self.initialized = true;
        }
        assert_eq!(
            self.layout.count(NodeKind::Custom),
            menus.len(),
            "extra menu outside page declaration"
        );
        self.layout_dirty = false;
        self.menu_dirty.fill(false);
        let damage = damage.intersect(self.bounds);
        (!damage.is_empty()).then_some(damage)
    }
}

impl<'a, const N: usize, const D: usize, const M: usize> PageState<'a, N, D, M> {
    pub fn menu_state(&self) -> &MenuPath<D> {
        self.menus[0].as_ref().expect("page has no menu").path()
    }
    pub fn pressed(&mut self, value: bool, now: InstantMs) {
        if let Some(menu) = &mut self.menus[0] {
            menu.set_pressed(value, now);
            self.menu_dirty[0] = true;
        }
    }
    #[inline]
    pub fn draw<
        A: Copy,
        const I: usize,
        const H: u16,
        const R: u16,
    >(
        &mut self,
        frame: &mut impl InkSurface,
        values: &impl PageValues,
        menu: Menu<'_, A, I, H, R>,
        now: InstantMs,
    ) -> bool {
        self.draw_values(frame, None, values, 0, &[menu], now)
    }
}

/// Drawing a status page requires no menu state or item type.
impl<const N: usize, const D: usize, const M: usize, const Q: usize> PageState<'_, N, D, M, Q> {
    pub fn draw_content(
        &mut self,
        frame: &mut impl InkSurface,
        values: &impl PageValues,
        now: InstantMs,
    ) -> bool {
        self.draw_values(frame, None, values, 0, &[] as &[Menu<'_, (), 0>; 0], now)
    }
}

/// The RAM available to a fixed page on a two-ink framebuffer or strip display.
pub struct InkDisplay<'a, const N: usize, const D: usize, const M: usize, const Q: usize = 1> {
    pub style: &'a InkStyle<'a>,
    pub bounds: Rect,
    pub state_bytes: usize,
}

impl<'a, P: 'static, const N: usize, const D: usize, const M: usize, const Q: usize>
    liuli::core::view::fixed_page::PageTarget<P> for InkDisplay<'a, N, D, M, Q>
{
    type Mounted = Result<PageState<'a, N, D, M, Q>, BuildError>;
    const INK_BYTES: usize = core::mem::size_of::<PageState<'a, N, D, M, Q>>();
    fn ink_budget(&self) -> Option<usize> { Some(self.state_bytes) }
    fn mount_ink(self, body: &'static PageBody) -> Self::Mounted {
        PageState::try_new(body, self.style, self.bounds).map_err(|_| BuildError::Nodes)
    }
    fn mount_retained(self, _: &'static P) -> Self::Mounted { Err(BuildError::InvalidKind) }
}
