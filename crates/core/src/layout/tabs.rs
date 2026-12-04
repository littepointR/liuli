//! Intrinsic tab tracks and accessory slots. Measurement and arrangement share the
//! same line breaker. All scratch storage is independent of the number of tabs.
use super::{
    NodeKind, Rect, RetainedTree, child_outer_size, first_visible_child, next_visible_sibling,
};

#[derive(Default)]
struct Flow {
    width: u32,
    lines: u32,
    end: u32,
}

impl Flow {
    fn place(&mut self, width: u32, gap: u32, limit: u32) -> (u32, u32) {
        let mut x = if self.lines == 0 {
            self.lines = 1;
            0
        } else {
            self.end + gap
        };
        if x > 0 && x.saturating_add(width) > limit {
            self.lines += 1;
            x = 0;
        }
        self.end = x.saturating_add(width);
        self.width = self.width.max(self.end);
        (x, self.lines - 1)
    }
}

pub(super) struct BarLayout {
    pub width: u32,
    pub height: u32,
    leading: u32,
    viewport: u32,
    tab_width: u32,
    tab_height: u32,
    tools_height: u32,
    tools_rows: u32,
    tab_count: u32,
    rows: u32,
    columns: u32,
    gap: u32,
}

impl BarLayout {
    pub fn measure(tree: &RetainedTree, slot: u16, width: u32) -> Self {
        let bar = &tree.nodes[slot as usize];
        let children = || {
            core::iter::successors(first_visible_child(tree, bar.first_child), |&idx| {
                next_visible_sibling(tree, idx)
            })
        };
        let gap = u32::from(bar.props.gap);
        let mut tools = Flow::default();
        let mut leading = 0;
        let mut tools_height = 0;

        let mut tab_height = 0;
        let mut longest = 0;
        let mut tab_count = 0u32;
        let mut tools_count = 0;
        for i in children() {
            let n = &tree.nodes[usize::from(i)];
            let size = child_outer_size(tree, i);
            if n.kind == NodeKind::Tab {
                longest = longest.max(size.width);
                tab_height = tab_height.max(size.height);
                tab_count += 1;
            } else {
                tools_count += 1;
                tools.place(size.width, gap, width);
                tools_height = tools_height.max(size.height);
                if tab_count == 0 {
                    leading += size.width + gap;
                }
            }
        }
        let inline_width =
            width.saturating_sub(tools.width + if tools_count > 0 { gap } else { 0 });
        let stacked = tools_count > 0 && (tools.lines > 1 || inline_width < longest);
        let tools_rows = if stacked { tools.lines } else { 0 };
        let viewport = if stacked { width } else { inline_width };
        let mut flow = Flow::default();
        let mut tab_width = 0;
        for i in children().filter(|&i| tree.nodes[usize::from(i)].kind == NodeKind::Tab) {
            let w = child_outer_size(tree, i).width.min(viewport);
            flow.place(w, 0, viewport);
            tab_width += w;
        }
        let columns = u32::from(bar.props.grid_cols());
        let rows = if columns > 0 {
            tab_count.div_ceil(columns)
        } else if flow.lines <= tree.numeric_range(usize::from(slot)).max.max(1) as u32 {
            flow.lines
        } else {
            1
        };
        let tabs_h = rows * tab_height;
        let height = if stacked {
            tools_rows * (tools_height + gap) + tabs_h
        } else {
            tabs_h.max(tools_height)
        };
        Self {
            width,
            height,
            leading: if stacked { 0 } else { leading },
            viewport,
            tab_width,
            tab_height,
            tools_height,
            tools_rows,
            tab_count,
            rows,
            columns,
            gap,
        }
    }

    /// Equal growth among intrinsic tracks, redistributing the share of capped tabs.
    fn track_growth(&self, tree: &RetainedTree, first: super::SlotLink) -> (u32, u32) {
        let spare = self.viewport.saturating_sub(self.tab_width);
        if spare == 0 || self.columns != 0 || self.tab_count == 0 {
            return (0, 0);
        }
        let rooms = || {
            core::iter::successors(first_visible_child(tree, first), |&i| {
                next_visible_sibling(tree, i)
            })
            .filter(|&i| tree.nodes[usize::from(i)].kind == NodeKind::Tab)
            .map(|i| {
                let n = &tree.nodes[usize::from(i)];
                let max = tree.layout_extras.get(usize::from(i)).max_w;
                if max == 0 {
                    u32::MAX
                } else {
                    u32::from(max).saturating_sub(n.measured_size.width)
                }
            })
        };
        let share = spare / self.tab_count;
        if rooms().all(|room| room >= spare.div_ceil(self.tab_count)) {
            return (share, spare % self.tab_count);
        }
        let allocated = |grow: u32| rooms().fold(0u64, |sum, room| sum + u64::from(room.min(grow)));
        let (mut low, mut high) = (share, spare);
        while low < high {
            let mid = low + (high - low).div_ceil(2);
            if allocated(mid) <= u64::from(spare) {
                low = mid;
            } else {
                high = mid - 1;
            }
        }
        (low, spare - allocated(low) as u32)
    }

    pub(crate) fn tabs_viewport(&self, content: Rect, rtl: bool) -> Rect {
        let tools_h = self.tools_rows * (self.tools_height + self.gap);
        let tabs_y = content.y
            + tools_h as i32
            + if self.tools_rows == 0 {
                (content.h.saturating_sub(self.rows * self.tab_height) / 2) as i32
            } else {
                0
            };
        let x = if rtl {
            content.x + (content.w as i32 - self.leading as i32 - self.viewport as i32)
        } else {
            content.x + self.leading as i32
        };
        Rect::new(x, tabs_y, self.viewport, self.rows * self.tab_height)
    }

    pub fn arrange(
        &self,
        tree: &mut RetainedTree,
        slot: u16,
        content: Rect,
        clip: Rect,
        force_reveal: bool,
        prev_overflow: u32,
    ) {
        let bar = &tree.nodes[slot as usize];
        let rtl = bar.props.is_rtl();
        let viewport = self.tabs_viewport(content, rtl);
        let tabs_y = viewport.y;
        let ltr_viewport_right = content.x + self.leading as i32 + self.viewport as i32;
        let overflow = if self.rows == 1 && self.columns == 0 {
            self.tab_width.saturating_sub(self.viewport)
        } else {
            0
        };
        let reveal = force_reveal || prev_overflow != overflow || bar.scroll_y < 0;
        let mut offset = bar.scroll_y.clamp(0, overflow as i32);
        let mut flow = Flow::default();
        let mut tools = Flow::default();
        let (growth, mut bonus) = self.track_growth(tree, bar.first_child);
        let mut ordinal = 0;
        let mut prev_tab_w = 0u32;
        let mut trailing_x = ltr_viewport_right + self.gap as i32;
        let mut child = first_visible_child(tree, bar.first_child);
        while let Some(i) = child {
            child = next_visible_sibling(tree, i);
            let size = child_outer_size(tree, i);
            let extra = tree.pools.layout_extras.get(i as usize);
            let is_checked_tab = tree.nodes[i as usize].kind == NodeKind::Tab
                && reveal
                && tree.nodes[i as usize].props.checked();
            let next_tab_w = if is_checked_tab {
                let mut cur = child;
                let mut nw = 0u32;
                while let Some(j) = cur {
                    if tree.nodes[j as usize].kind == NodeKind::Tab {
                        nw = child_outer_size(tree, j).width.min(self.viewport);
                        break;
                    }
                    cur = next_visible_sibling(tree, j);
                }
                nw
            } else {
                0
            };
            let n = &mut tree.nodes[i as usize];
            if n.kind == NodeKind::Tab {
                let (x, row, w) = if self.columns > 0 {
                    let col = ordinal % self.columns;
                    let start = col * self.viewport / self.columns;
                    (
                        start,
                        ordinal / self.columns,
                        (col + 1) * self.viewport / self.columns - start,
                    )
                } else {
                    let base = size.width.min(self.viewport);
                    let room = if extra.max_w == 0 {
                        u32::MAX
                    } else {
                        u32::from(extra.max_w).saturating_sub(n.measured_size.width)
                    };
                    let add_one = u32::from(bonus > 0 && room > growth);
                    bonus -= add_one;
                    let w = base + room.min(growth) + add_one;
                    let (x, row) = flow.place(
                        w,
                        0,
                        if self.rows <= 1 {
                            u32::MAX
                        } else {
                            self.viewport
                        },
                    );
                    (x, row, w)
                };
                ordinal += 1;
                let rect = Rect::new(
                    viewport.x + x as i32,
                    tabs_y + (row * self.tab_height) as i32,
                    w,
                    self.tab_height,
                );
                let rect = if rtl {
                    Rect::new(
                        viewport.x + (viewport.w as i32 - (rect.x - viewport.x) - rect.w as i32),
                        rect.y,
                        rect.w,
                        rect.h,
                    )
                } else {
                    rect
                };
                let m = extra.margin;
                let rect = rect.inset(m.left.into(), m.top.into(), m.right.into(), m.bottom.into());
                let rect = extra.fit_slot(rect);
                if is_checked_tab {
                    let (scrolled_rect, lp_w, rp_w) = if rtl {
                        (rect.translate(offset, 0), next_tab_w, prev_tab_w)
                    } else {
                        (rect.translate(-offset, 0), prev_tab_w, next_tab_w)
                    };
                    let delta = reveal_offset_with_peek(
                        viewport,
                        scrolled_rect,
                        compute_peek(lp_w, viewport.w),
                        compute_peek(rp_w, viewport.w),
                    );
                    let signed_delta = if rtl { -delta } else { delta };
                    offset = (offset + signed_delta).clamp(0, overflow as i32);
                }
                prev_tab_w = w;
                n.ink_rect = rect;
                n.clip_rect = viewport.intersect(clip);
            } else {
                let (x, y) = if self.tools_rows > 0 {
                    let (x, row) = tools.place(size.width, self.gap, content.w);
                    (
                        content.x + x as i32,
                        content.y
                            + (row * (self.tools_height + self.gap)
                                + (self.tools_height - size.height) / 2)
                                as i32,
                    )
                } else {
                    let x = if ordinal == 0 {
                        content.x + tools.place(size.width, self.gap, content.w).0 as i32
                    } else {
                        let x = trailing_x;
                        trailing_x += (size.width + self.gap) as i32;
                        x
                    };
                    (
                        x,
                        content.y + (content.h.saturating_sub(size.height) / 2) as i32,
                    )
                };
                let m = extra.margin;
                let tool_rect = Rect::new(x, y, size.width, size.height);
                let tool_rect = if rtl {
                    Rect::new(
                        content.x
                            + (content.w as i32 - (tool_rect.x - content.x) - tool_rect.w as i32),
                        tool_rect.y,
                        tool_rect.w,
                        tool_rect.h,
                    )
                } else {
                    tool_rect
                };
                n.ink_rect =
                    tool_rect.inset(m.left.into(), m.top.into(), m.right.into(), m.bottom.into());
                n.clip_rect = clip.intersect(n.ink_rect);
            }
        }
        let bar = &mut tree.nodes[slot as usize];
        bar.content_height = bar.layout_rect.w.saturating_add(overflow);
        bar.scroll_y = offset;
        if offset > 0 {
            let scroll_shift = if rtl { offset } else { -offset };
            let mut child = first_visible_child(tree, tree.nodes[slot as usize].first_child);
            while let Some(i) = child {
                child = next_visible_sibling(tree, i);
                let n = &mut tree.nodes[i as usize];
                if n.kind == NodeKind::Tab {
                    n.ink_rect = n.ink_rect.translate(scroll_shift, 0);
                }
            }
        }
    }
}

#[inline]
fn compute_peek(neighbor_w: u32, viewport_w: u32) -> u32 {
    if neighbor_w == 0 {
        0
    } else {
        (neighbor_w / 2).min(viewport_w / 3)
    }
}

pub(super) fn reveal_offset_with_peek(
    viewport: Rect,
    target: Rect,
    left_peek: u32,
    right_peek: u32,
) -> i32 {
    if target.w >= viewport.w {
        return target.x - viewport.x;
    }
    let avail = viewport.w - target.w;
    let (lp, rp) = if left_peek.saturating_add(right_peek) <= avail {
        (left_peek, right_peek)
    } else {
        let half = avail / 2;
        if left_peek <= half {
            (left_peek, avail - left_peek)
        } else if right_peek <= half {
            (avail - right_peek, right_peek)
        } else {
            (half, avail - half)
        }
    };
    let min_x = viewport.x.saturating_add(lp as i32);
    let max_right = viewport.right64() - i64::from(rp);
    if target.x < min_x {
        target.x - min_x
    } else if target.right64() > max_right {
        (target.right64() - max_right) as i32
    } else {
        0
    }
}

pub(crate) fn tab_bar_viewport(tree: &RetainedTree, bar_slot: u16, content: Rect) -> Rect {
    let layout = BarLayout::measure(tree, bar_slot, content.w);
    layout.tabs_viewport(content, tree.nodes[bar_slot as usize].props.is_rtl())
}

pub(super) fn reveal_tab_in_bar(
    tree: &RetainedTree,
    bar_slot: u16,
    tab_slot: u16,
    target: Rect,
) -> i32 {
    let bar = &tree.nodes[bar_slot as usize];
    let rtl = bar.props.is_rtl();
    let pad = bar.props.padding;
    let content = bar.layout_rect.inset(
        pad.left.into(),
        pad.top.into(),
        pad.right.into(),
        pad.bottom.into(),
    );
    let viewport = tab_bar_viewport(tree, bar_slot, content);
    let mut prev_w = 0u32;
    let mut next_w = 0u32;
    let mut seen_target = false;
    let mut cur = first_visible_child(tree, bar.first_child);
    while let Some(i) = cur {
        if tree.nodes[i as usize].kind == NodeKind::Tab {
            let w = child_outer_size(tree, i).width.min(viewport.w);
            if i == tab_slot {
                seen_target = true;
            } else if !seen_target {
                prev_w = w;
            } else {
                next_w = w;
                break;
            }
        }
        cur = next_visible_sibling(tree, i);
    }
    let (lp_w, rp_w) = if rtl {
        (next_w, prev_w)
    } else {
        (prev_w, next_w)
    };
    let delta = reveal_offset_with_peek(
        viewport,
        target,
        compute_peek(lp_w, viewport.w),
        compute_peek(rp_w, viewport.w),
    );
    if rtl { -delta } else { delta }
}
