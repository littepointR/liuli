//! Allocation-free page backend. Geometry is bounded by the declaration; only progress
//! controls reserve meter tracks, and a build without flow-motion has no clock state.
use super::*;
use crate::menu::direct::MenuPainter;
use liuli::render::mono::{MonoFont, MonoFrame, MonoInk};

pub struct MonoStyle<'a> {
    pub title: MonoFont<'a>,
    pub body: MonoFont<'a>,
    pub inset: u16,
    pub gap: u16,
    pub row_height: u16,
    pub meter_height: u16,
    pub title_leading: u16,
}
/// MENUS bounds the number of menu presenters, each with D levels. Set both to
/// zero for a status page that reserves no menu storage.
pub struct MonoPage<'a, const N: usize, const D: usize, const METERS: usize, const MENUS: usize = 1>
{
    layout: &'a FlowLayout<N>,
    style: MonoStyle<'a>,
    rects: [Rect; N],
    bounds: Rect,
    menus: [Option<MenuPainter<D>>; MENUS],
    layout_dirty: bool,
    menu_dirty: [bool; MENUS],
    inverted: bool,
    #[cfg(feature = "flow-motion")]
    meters: [SpringDetents<1>; METERS],
    #[cfg(feature = "flow-motion")]
    initialized: bool,
    #[cfg(feature = "flow-motion")]
    reduced: bool,
}
impl<const N: usize> FlowLayout<N> {
    pub const fn menus(&self) -> usize {
        let mut count = 0;
        let mut i = 0;
        while i < N {
            if matches!(self.items[i].control, Control::Menu) {
                count += 1;
            }
            i += 1;
        }
        count
    }
    pub const fn meters(&self) -> usize {
        let mut n = 0;
        let mut i = 0;
        while i < N {
            if matches!(self.items[i].control, Control::ProgressBar) {
                n += 1;
            }
            i += 1;
        }
        n
    }
}
impl<'a, const N: usize, const D: usize, const M: usize, const Q: usize> MonoPage<'a, N, D, M, Q> {
    pub fn new(layout: &'a FlowLayout<N>, style: MonoStyle<'a>, bounds: Rect) -> Self {
        assert!(M == layout.meters());
        let menu_count = layout.menus();
        assert!(
            menu_count <= Q,
            "menu capacity is smaller than the declaration"
        );
        let menus = core::array::from_fn(|index| {
            (index < menu_count).then(|| MenuPainter::new(Rect::ZERO, style.row_height))
        });
        Self {
            layout,
            style,
            bounds,
            rects: [Rect::ZERO; N],
            menus,
            layout_dirty: true,
            menu_dirty: [false; Q],
            inverted: false,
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
            .items
            .iter()
            .filter(|item| item.control == Control::Menu)
            .position(|item| item.key == key)
    }

    pub fn menu_state_for(&self, key: Key) -> Option<&MenuState<D, ()>> {
        self.menu_slot(key)
            .and_then(|slot| self.menus[slot].as_ref())
            .map(MenuPainter::state)
    }
    pub fn needs_frame(&self) -> bool {
        let dirty = self.layout_dirty || self.menu_dirty.contains(&true);
        #[cfg(feature = "flow-motion")]
        let dirty = dirty
            || self.menus.iter().flatten().any(MenuPainter::moving)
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
    pub fn invert(&mut self, value: bool) {
        if self.inverted != value {
            self.inverted = value;
            self.invalidate_values();
        }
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
    #[inline(never)]
    fn arrange(&mut self, values: &impl FlowValues) {
        let style = &self.style;
        let items = &self.layout.items;
        let inset = u32::from(style.inset).min(self.bounds.w / 2);
        let bounds = Rect::new(
            self.bounds.x.saturating_add(inset as i32),
            self.bounds.y,
            self.bounds.w - 2 * inset,
            self.bounds.h,
        );
        liuli::core::layout::flow::arrange(items, &mut self.rects, bounds, style.gap, |i| {
            let item = items[i];
            match item.control {
                Control::Label | Control::Title => {
                    let (font, leading) = if item.control == Control::Title {
                        (style.title, style.title_leading)
                    } else {
                        (style.body, 0)
                    };
                    Size::new(
                        font.width(values.text(item.key)),
                        u32::from(font.line_height()) + u32::from(leading),
                    )
                }
                Control::ProgressBar => Size::new(0, u32::from(style.meter_height)),
                _ => Size::zero(),
            }
        });
    }
    #[inline]
    /// Supply the menus in declaration order.
    pub fn draw_menus<
        A: Copy,
        const I: usize,
        const H: u16,
        const R: u16,
        const W: usize,
        const P: usize,
    >(
        &mut self,
        frame: &mut MonoFrame<W, P>,
        values: &impl FlowValues,
        menus: &[Menu<'_, A, I, H, R>],
        now: InstantMs,
    ) -> bool {
        self.draw_values(frame, None, values, &[], menus, now)
    }

    /// Publish the listed flow values against the last drawn values. Include every
    /// changed key in this batch. Equal measured text widths reuse the existing
    /// rectangles. Changes in elevation or text width require a fresh arrangement.
    #[inline]
    pub fn draw_menus_updated<
        V: FlowValues,
        A: Copy,
        const I: usize,
        const H: u16,
        const R: u16,
        const W: usize,
        const P: usize,
    >(
        &mut self,
        frame: &mut MonoFrame<W, P>,
        previous: &V,
        values: &V,
        changed_keys: &[Key],
        menus: &[Menu<'_, A, I, H, R>],
        now: InstantMs,
    ) -> bool {
        self.draw_values(frame, Some(previous), values, changed_keys, menus, now)
    }

    #[inline(never)]
    fn draw_values<
        V: FlowValues,
        A: Copy,
        const I: usize,
        const H: u16,
        const R: u16,
        const W: usize,
        const P: usize,
    >(
        &mut self,
        frame: &mut MonoFrame<W, P>,
        previous: Option<&V>,
        values: &V,
        changed_keys: &[Key],
        menus: &[Menu<'_, A, I, H, R>],
        now: InstantMs,
    ) -> bool {
        let full = self.layout_dirty
            || previous.is_some_and(|old| {
                self.layout
                    .items
                    .iter()
                    .filter(|item| changed_keys.contains(&item.key))
                    .any(|item| {
                        #[cfg(feature = "flow-elevation")]
                        if old.elevation(item.key) != values.elevation(item.key) {
                            return true;
                        }
                        let font = match item.control {
                            Control::Title => self.style.title,
                            Control::Label => self.style.body,
                            _ => return false,
                        };
                        let before = old.text(item.key);
                        let after = values.text(item.key);
                        before != after && font.width(before) != font.width(after)
                    })
            });
        if full {
            self.arrange(values);
        }
        let mut changed = full;
        let mut menu_slot = 0;
        let mut canvas = frame.canvas(self.bounds);
        if full {
            canvas.fill(
                self.bounds,
                if self.inverted {
                    MonoInk::Set
                } else {
                    MonoInk::Clear
                },
            );
        }
        #[cfg(feature = "flow-motion")]
        let mut meter = 0;
        for (i, item) in self.layout.items.iter().enumerate() {
            let rect = self.rects[i];
            match item.control {
                Control::Title | Control::Label
                    if full
                        || changed_keys.contains(&item.key)
                            && previous
                                .is_some_and(|old| old.text(item.key) != values.text(item.key)) =>
                {
                    changed = true;
                    let font = if item.control == Control::Title {
                        self.style.title
                    } else {
                        self.style.body
                    };
                    let mut c = canvas.clipped(rect);
                    c.fill(rect, MonoInk::Clear);
                    c.text_truncated(rect.x, rect.y, rect.w, values.text(item.key), font);
                    if self.inverted {
                        c.fill(rect, MonoInk::Invert);
                    }
                }
                Control::ProgressBar => {
                    let target = if full || changed_keys.contains(&item.key) {
                        let value = i32::from(values.percent(item.key).min(100));
                        (full
                            || previous.is_some_and(|old| {
                                i32::from(old.percent(item.key).min(100)) != value
                            }))
                        .then_some(value)
                    } else {
                        None
                    };
                    #[cfg(feature = "flow-motion")]
                    let (paint, value) = {
                        let spring = &mut self.meters[meter];
                        meter += 1;
                        if let Some(value) = target {
                            spring.follow(value, now);
                            if !self.initialized || self.reduced {
                                spring.set_drag(value);
                            }
                        }
                        (
                            spring.advance(now) || target.is_some(),
                            spring.value().clamp(0, 100),
                        )
                    };
                    #[cfg(not(feature = "flow-motion"))]
                    let (paint, value) = (target.is_some(), target.unwrap_or(0));
                    if paint {
                        changed = true;
                        #[cfg(feature = "flow-elevation")]
                        let elevated = values.elevation(item.key) != crate::Elevation::Flat
                            && rect.w > 2
                            && rect.h > 2;
                        #[cfg(not(feature = "flow-elevation"))]
                        let elevated = false;
                        let body = if elevated {
                            Rect::new(rect.x, rect.y, rect.w - 1, rect.h - 1)
                        } else {
                            rect
                        };
                        canvas.fill(body, MonoInk::Set);
                        let inner = Rect::new(
                            body.x + 1,
                            body.y + 1,
                            body.w.saturating_sub(2),
                            body.h.saturating_sub(2),
                        );
                        canvas.fill(inner, MonoInk::Clear);
                        canvas.fill(
                            Rect::new(
                                inner.x,
                                inner.y,
                                inner.w.saturating_mul(value as u32) / 100,
                                inner.h,
                            ),
                            MonoInk::Set,
                        );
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
                    }
                }
                Control::Menu => {
                    let slot = menu_slot;
                    menu_slot += 1;
                    let menu = menus.get(slot).expect("missing menu from page declaration");
                    assert_eq!(menu.key, item.key, "menus must follow declaration order");
                    let painter = self.menus[slot].as_mut().unwrap();
                    let arrange = full || changed_keys.contains(&item.key);
                    let dirty = arrange || self.menu_dirty[slot];
                    #[cfg(feature = "flow-motion")]
                    let dirty = dirty | painter.advance(now);
                    if !dirty {
                        continue;
                    }
                    changed = true;
                    #[cfg(feature = "flow-elevation")]
                    let elevated = values.elevation(item.key) != crate::Elevation::Flat
                        && rect.w > 2
                        && rect.h > 2;
                    #[cfg(not(feature = "flow-elevation"))]
                    let elevated = false;
                    let menu_rect = if elevated {
                        Rect::new(rect.x, rect.y, rect.w - 1, rect.h - 1)
                    } else {
                        rect
                    };
                    if arrange {
                        painter.arrange(menu, menu_rect, self.style.row_height, now);
                    }
                    painter.paint(menu, &mut canvas, self.style.body);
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
                }
                _ => (),
            }
        }
        #[cfg(feature = "flow-motion")]
        {
            self.initialized = true;
        }
        assert_eq!(
            menu_slot,
            menus.len(),
            "extra menu outside page declaration"
        );
        self.layout_dirty = false;
        self.menu_dirty.fill(false);
        changed
    }
}

impl<'a, const N: usize, const D: usize, const M: usize> MonoPage<'a, N, D, M> {
    pub fn menu_state(&self) -> &MenuState<D, ()> {
        self.menus[0].as_ref().expect("page has no menu").state()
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
        const W: usize,
        const P: usize,
    >(
        &mut self,
        frame: &mut MonoFrame<W, P>,
        values: &impl FlowValues,
        menu: Menu<'_, A, I, H, R>,
        now: InstantMs,
    ) -> bool {
        self.draw_values(frame, None, values, &[], &[menu], now)
    }

    /// Publish the listed flow values against the last drawn values. Include every
    /// changed key in this batch. Equal measured text widths reuse the existing
    /// rectangles. Changes in elevation or text width require a fresh arrangement.
    #[inline]
    pub fn draw_updated<
        V: FlowValues,
        A: Copy,
        const I: usize,
        const H: u16,
        const R: u16,
        const W: usize,
        const P: usize,
    >(
        &mut self,
        frame: &mut MonoFrame<W, P>,
        previous: &V,
        values: &V,
        changed_keys: &[Key],
        menu: Menu<'_, A, I, H, R>,
        now: InstantMs,
    ) -> bool {
        self.draw_values(frame, Some(previous), values, changed_keys, &[menu], now)
    }
}

/// Drawing a status page requires no menu state or item type.
impl<const N: usize, const D: usize, const M: usize, const Q: usize> MonoPage<'_, N, D, M, Q> {
    pub fn draw_content<const W: usize, const P: usize>(
        &mut self,
        frame: &mut MonoFrame<W, P>,
        values: &impl FlowValues,
        now: InstantMs,
    ) -> bool {
        self.draw_values(frame, None, values, &[], &[] as &[Menu<'_, (), 0>; 0], now)
    }
    pub fn draw_content_updated<V: FlowValues, const W: usize, const P: usize>(
        &mut self,
        frame: &mut MonoFrame<W, P>,
        previous: &V,
        values: &V,
        changed_keys: &[Key],
        now: InstantMs,
    ) -> bool {
        self.draw_values(
            frame,
            Some(previous),
            values,
            changed_keys,
            &[] as &[Menu<'_, (), 0>; 0],
            now,
        )
    }
}
