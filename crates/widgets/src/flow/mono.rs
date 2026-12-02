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
pub struct MonoPage<'a, const N: usize, const D: usize, const METERS: usize> {
    layout: &'a FlowLayout<N>,
    style: MonoStyle<'a>,
    rects: [Rect; N],
    bounds: Rect,
    menu: MenuPainter<D>,
    layout_dirty: bool,
    menu_dirty: bool,
    inverted: bool,
    #[cfg(feature = "flow-motion")]
    meters: [SpringDetents<1>; METERS],
    #[cfg(feature = "flow-motion")]
    initialized: bool,
    #[cfg(feature = "flow-motion")]
    reduced: bool,
}
impl<const N: usize> FlowLayout<N> {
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
impl<'a, const N: usize, const D: usize, const M: usize> MonoPage<'a, N, D, M> {
    pub fn new(layout: &'a FlowLayout<N>, style: MonoStyle<'a>, bounds: Rect) -> Self {
        assert!(M == layout.meters());
        assert!(
            layout
                .items
                .iter()
                .filter(|i| i.control == Control::Menu)
                .count()
                == 1
        );
        let menu = MenuPainter::new(Rect::ZERO, style.row_height);
        Self {
            layout,
            style,
            bounds,
            rects: [Rect::ZERO; N],
            menu,
            layout_dirty: true,
            menu_dirty: true,
            inverted: false,
            #[cfg(feature = "flow-motion")]
            meters: [SpringDetents::new([0], 0); M],
            #[cfg(feature = "flow-motion")]
            initialized: false,
            #[cfg(feature = "flow-motion")]
            reduced: false,
        }
    }
    pub fn menu_state(&self) -> &MenuState<D, ()> {
        self.menu.state()
    }
    pub fn needs_frame(&self) -> bool {
        let dirty = self.layout_dirty || self.menu_dirty;
        #[cfg(feature = "flow-motion")]
        let dirty =
            dirty || self.menu.moving() || self.meters.iter().any(SpringDetents::is_settling);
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
    pub fn pressed(&mut self, value: bool, now: InstantMs) {
        self.menu.set_pressed(value, now);
        self.menu_dirty = true;
    }
    #[cfg(feature = "flow-motion")]
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced = reduced;
        self.menu.set_reduced_motion(reduced);
        self.invalidate_values();
    }
    pub fn input<A: Copy, const I: usize, const H: u16, const R: u16>(
        &mut self,
        menu: Menu<'_, A, I, H, R>,
        input: RawInput,
        now: InstantMs,
    ) -> crate::MenuOutcome<A> {
        let result = self.menu.input(&menu, input, now);
        self.menu_dirty |= !matches!(result, crate::MenuOutcome::Ignored);
        result
    }
    // Measure bottom-up and place top-down using the same slots. There is no recursive stack.
    #[inline(never)]
    fn arrange(&mut self, values: &impl FlowValues) {
        let items = &self.layout.items;
        let gap = u32::from(self.style.gap);
        for i in (0..N).rev() {
            let item = items[i];
            let (w, h) = match item.control {
                Control::Label | Control::Title => {
                    let title = item.control == Control::Title;
                    let f = if title {
                        self.style.title
                    } else {
                        self.style.body
                    };
                    (
                        f.width(values.text(item.key)),
                        u32::from(f.line_height())
                            + if title {
                                u32::from(self.style.title_leading)
                            } else {
                                0
                            },
                    )
                }
                Control::ProgressBar => (0, u32::from(self.style.meter_height)),
                Control::Menu => (0, 0),
                axis => {
                    let mut w = 0u32;
                    let mut h = 0u32;
                    let mut count = 0;
                    for j in i + 1..N {
                        if items[j].parent == i {
                            let r = self.rects[j];
                            count += 1;
                            if axis == Control::Row {
                                w = w.saturating_add(r.w);
                                h = h.max(r.h);
                            } else {
                                h = h.saturating_add(r.h);
                                w = w.max(r.w);
                            }
                        }
                    }
                    if axis == Control::Row && count > 0 {
                        w = w.saturating_add(gap * (count - 1));
                    }
                    (w, h)
                }
            };
            self.rects[i] = Rect::new(0, 0, w, h);
        }
        let inset = u32::from(self.style.inset).min(self.bounds.w / 2);
        self.rects[0] = Rect::new(
            self.bounds.x.saturating_add(inset as i32),
            self.bounds.y,
            self.bounds.w - 2 * inset,
            self.bounds.h,
        );
        for i in 0..N {
            let row = items[i].control == Control::Row;
            if !row && items[i].control != Control::Column {
                continue;
            }
            let b = self.rects[i];
            let extent = if row { b.w } else { b.h };
            let mut occupied = 0u32;
            let mut flex = 0u32;
            let mut count = 0u32;
            for j in i + 1..N {
                if items[j].parent == i {
                    let natural = if row {
                        self.rects[j].w
                    } else {
                        self.rects[j].h
                    };
                    let grows = items[j].control.grows(row);
                    if grows {
                        flex += 1;
                    } else {
                        occupied = occupied.saturating_add(natural);
                    }
                    count += 1;
                }
            }
            let spacing = if row { gap } else { 0 };
            let mut spare = extent.saturating_sub(
                occupied.saturating_add(spacing.saturating_mul(count.saturating_sub(1))),
            );
            let mut cursor = 0u32;
            for j in i + 1..N {
                if items[j].parent == i {
                    let natural = self.rects[j];
                    let grows = items[j].control.grows(row);
                    let size = if grows {
                        let n = spare / flex;
                        spare -= n;
                        flex -= 1;
                        n
                    } else if row {
                        natural.w
                    } else {
                        natural.h
                    };
                    let size = size.min(extent.saturating_sub(cursor));
                    self.rects[j] = if row {
                        let h = if items[j].control.grows(false) {
                            b.h
                        } else {
                            b.h.min(natural.h)
                        };
                        Rect::new(
                            b.x.saturating_add(cursor as i32),
                            b.y.saturating_add(((b.h - h) / 2) as i32),
                            size,
                            h,
                        )
                    } else {
                        Rect::new(b.x, b.y.saturating_add(cursor as i32), b.w, size)
                    };
                    cursor = cursor.saturating_add(size).saturating_add(spacing);
                }
            }
        }
    }
    #[inline(never)]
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
        let full = self.layout_dirty;
        if full {
            self.arrange(values);
        }
        let body = self.menu_dirty || full;
        #[cfg(feature = "flow-motion")]
        let body = body | self.menu.advance(now);
        let mut changed = body || full;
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
                Control::Title | Control::Label if full => {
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
                    let value = i32::from(values.percent(item.key).min(100));
                    #[cfg(feature = "flow-motion")]
                    let (paint, value) = {
                        let spring = &mut self.meters[meter];
                        meter += 1;
                        if full {
                            spring.follow(value, now);
                            if !self.initialized || self.reduced {
                                spring.set_drag(value);
                            }
                        }
                        (spring.advance(now) || full, spring.value().clamp(0, 100))
                    };
                    #[cfg(not(feature = "flow-motion"))]
                    let paint = full;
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
                Control::Menu if body => {
                    assert_eq!(menu.key, item.key);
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
                    if full {
                        self.menu
                            .arrange(&menu, menu_rect, self.style.row_height, now);
                    }
                    self.menu.paint(&menu, &mut canvas, self.style.body);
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
        self.layout_dirty = false;
        self.menu_dirty = false;
        changed
    }
}
