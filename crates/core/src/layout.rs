pub mod flow;
pub(crate) mod tabs;

use crate::capacity::{MAX_DEPTH, has_kind};

const HAS_FLEX: bool =
    has_kind(NodeKind::Row) || has_kind(NodeKind::Column) || has_kind(NodeKind::TabPanel);
const HAS_SCROLL: bool =
    crate::capacity::SCROLL && (has_kind(NodeKind::ScrollY) || has_kind(NodeKind::ScrollX));
const HAS_GRID: bool = has_kind(NodeKind::Grid);
const HAS_WRAP: bool = has_kind(NodeKind::Wrap);
const HAS_TAB_BAR: bool = has_kind(NodeKind::TabBar);
const HAS_CUSTOM_CONTAINER: bool = has_kind(NodeKind::CustomContainer);
use crate::geometry::{Point, Rect, Size};
use crate::node::{RetainedNode, RetainedTree, TextCache};
use crate::part_style::{ContentIcon, IconPosition};
use crate::view::{Align, FontId, Justify, Length, NodeKind, SlotLink, StackAlign, TextAlign};

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct Constraints {
    pub min_w: u32,
    pub max_w: u32,
    pub min_h: u32,
    pub max_h: u32,
}

impl Constraints {
    pub const ZERO: Self = Self {
        min_w: 0,
        max_w: 0,
        min_h: 0,
        max_h: 0,
    };

    pub const fn loose(max_w: u32, max_h: u32) -> Self {
        Self {
            min_w: 0,
            max_w,
            min_h: 0,
            max_h,
        }
    }

    pub const fn tight(w: u32, h: u32) -> Self {
        Self {
            min_w: w,
            max_w: w,
            min_h: h,
            max_h: h,
        }
    }

    pub fn clamp_size(self, s: Size) -> Size {
        Size::new(
            s.width.clamp(self.min_w, self.max_w.max(self.min_w)),
            s.height.clamp(self.min_h, self.max_h.max(self.min_h)),
        )
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct TextMeasureOut {
    pub size: Size,
    pub ink: Rect,
    pub lines: u16,
    pub cacheable: bool,
}

/// Compact specification for measuring a single string with [`TextMeasurer::measure`].
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct TextMeasureSpec {
    pub font: FontId,
    pub max_width: u32,
    pub max_lines: u8,
    pub ellipsis: crate::view::EllipsisMode,
    pub align: TextAlign,
    pub wrap: crate::view::WrapMode,
    pub letter_spacing: i8,
    pub line_spacing: i8,
}

impl TextMeasureSpec {
    #[inline]
    pub const fn new(font: FontId, max_width: u32) -> Self {
        Self {
            font,
            max_width,
            max_lines: 0,
            ellipsis: crate::view::EllipsisMode::None,
            align: TextAlign::Start,
            wrap: crate::view::WrapMode::Char,
            letter_spacing: 0,
            line_spacing: 0,
        }
    }

    #[inline]
    pub const fn max_lines(mut self, max_lines: u8) -> Self {
        self.max_lines = max_lines;
        self
    }

    #[inline]
    pub const fn ellipsis(mut self, ellipsis: crate::view::EllipsisMode) -> Self {
        self.ellipsis = ellipsis;
        self
    }

    #[inline]
    pub const fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    #[inline]
    pub const fn wrap(mut self, wrap: crate::view::WrapMode) -> Self {
        self.wrap = wrap;
        self
    }

    #[inline]
    pub const fn letter_spacing(mut self, letter_spacing: i8) -> Self {
        self.letter_spacing = letter_spacing;
        self
    }

    #[inline]
    pub const fn line_spacing(mut self, line_spacing: i8) -> Self {
        self.line_spacing = line_spacing;
        self
    }
}

pub trait TextMeasurer {
    /// Contextual shaping and bidirectional ordering need the complete logical string.
    fn shapes_full_runs(&self) -> bool {
        false
    }
    fn custom_size(
        &self,
        _key: crate::view::Key,
        _font: FontId,
        _available: Size,
        _metrics: crate::part_style::PartMetrics,
    ) -> Size {
        Size::zero()
    }

    fn layout_custom(
        &self,
        _key: crate::view::Key,
        _child_sizes: &[Size],
        _available: Size,
        _out_rects: &mut [Rect],
    ) -> Size {
        Size::zero()
    }

    fn line_height(&self, font: FontId) -> u32;
    fn ascent(&self, font: FontId) -> u16 {
        ((self.line_height(font) * 4) / 5).min(u16::MAX as u32) as u16
    }

    fn measure(&self, text: &str, spec: TextMeasureSpec) -> TextMeasureOut;

    /// Measure with physical left/right edges when the containing layout has resolved alignment.
    fn measure_with_resolved_align(
        &self,
        text: &str,
        spec: TextMeasureSpec,
        _resolved: bool,
    ) -> TextMeasureOut {
        self.measure(text, spec)
    }

    fn measure_text(
        &self,
        font: FontId,
        text: &str,
        max_width: u32,
        max_lines: u8,
        ellipsis: bool,
        align: TextAlign,
    ) -> TextMeasureOut {
        self.measure(
            text,
            TextMeasureSpec::new(font, max_width)
                .max_lines(max_lines)
                .ellipsis(crate::view::EllipsisMode::from_bool(ellipsis))
                .align(align),
        )
    }

    /// Single-line pixel X position of the caret at `byte_index` (clamped to a UTF-8 char boundary).
    fn caret_x(&self, text: &str, byte_index: usize, spec: TextMeasureSpec) -> i32 {
        let bytes = text.as_bytes();
        let mut idx = byte_index.min(bytes.len());
        while idx > 0 && (bytes.get(idx).copied().unwrap_or(0) as i8) < -0x40 {
            idx -= 1;
        }
        let mut single = spec
            .max_lines(1)
            .ellipsis(crate::view::EllipsisMode::None)
            .wrap(crate::view::WrapMode::None);
        single.max_width = u32::MAX / 4;
        self.measure(text.get(..idx).unwrap_or(""), single)
            .size
            .width as i32
    }

    /// Find the UTF-8 char boundary in `text` whose `caret_x` is closest to `target_x`.
    fn hit_byte_index(&self, text: &str, target_x: i32, spec: TextMeasureSpec) -> usize {
        if text.is_empty() || target_x <= 0 {
            return 0;
        }
        let end_x = self.caret_x(text, text.len(), spec);
        if target_x >= end_x {
            return text.len();
        }
        let bytes = text.as_bytes();
        let mut lo = 0usize;
        let mut hi = bytes.len();
        let mut x_lo = 0i32;
        let mut x_hi = end_x;
        while lo < hi {
            let b0 = bytes.get(lo).copied().unwrap_or(0);
            let step = if b0 < 0x80 {
                1
            } else if b0 < 0xE0 {
                2
            } else if b0 < 0xF0 {
                3
            } else {
                4
            };
            let next_after_lo = (lo + step).min(bytes.len());
            if next_after_lo >= hi {
                break;
            }
            let mut mid = lo + (hi - lo) / 2;
            while mid > lo && (bytes.get(mid).copied().unwrap_or(0) as i8) < -0x40 {
                mid -= 1;
            }
            if mid == lo {
                mid = next_after_lo;
            }
            let mx = self.caret_x(text, mid, spec);
            if mx <= target_x {
                lo = mid;
                x_lo = mx;
            } else {
                hi = mid;
                x_hi = mx;
            }
        }
        let dist_lo = (target_x - x_lo).abs();
        let dist_hi = (x_hi - target_x).abs();
        if dist_lo < dist_hi || (dist_lo == dist_hi && hi < bytes.len()) {
            lo
        } else {
            hi
        }
    }
}

impl<T: TextMeasurer + ?Sized> TextMeasurer for &T {
    fn shapes_full_runs(&self) -> bool {
        (**self).shapes_full_runs()
    }
    #[inline]
    fn custom_size(
        &self,
        key: crate::view::Key,
        font: FontId,
        available: Size,
        metrics: crate::part_style::PartMetrics,
    ) -> Size {
        (**self).custom_size(key, font, available, metrics)
    }

    #[inline]
    fn layout_custom(
        &self,
        key: crate::view::Key,
        child_sizes: &[Size],
        available: Size,
        out_rects: &mut [Rect],
    ) -> Size {
        (**self).layout_custom(key, child_sizes, available, out_rects)
    }

    #[inline]
    fn line_height(&self, font: FontId) -> u32 {
        (**self).line_height(font)
    }

    #[inline]
    fn ascent(&self, font: FontId) -> u16 {
        (**self).ascent(font)
    }

    #[inline]
    fn measure(&self, text: &str, spec: TextMeasureSpec) -> TextMeasureOut {
        (**self).measure(text, spec)
    }

    #[inline]
    fn measure_with_resolved_align(
        &self,
        text: &str,
        spec: TextMeasureSpec,
        resolved: bool,
    ) -> TextMeasureOut {
        (**self).measure_with_resolved_align(text, spec, resolved)
    }

    #[inline]
    fn caret_x(&self, text: &str, byte_index: usize, spec: TextMeasureSpec) -> i32 {
        (**self).caret_x(text, byte_index, spec)
    }

    #[inline]
    fn hit_byte_index(&self, text: &str, target_x: i32, spec: TextMeasureSpec) -> usize {
        (**self).hit_byte_index(text, target_x, spec)
    }
}

/// Returns the intrinsic pixel height for `lines` lines of `font` plus `vertical_padding`.
#[inline]
pub fn intrinsic_text_height(
    measurer: &dyn TextMeasurer,
    font: FontId,
    lines: u32,
    vertical_padding: u32,
) -> u32 {
    measurer
        .line_height(font)
        .saturating_mul(lines)
        .saturating_add(vertical_padding)
}

/// Adjust `current_scroll_x` so a caret at `caret_x` (plus a 3 px caret/margin allowance) stays
/// inside `[scroll, scroll + viewport_width)`.
#[inline]
pub fn ensure_caret_visible_scroll(
    caret_x: i32,
    text_width: i32,
    viewport_width: i32,
    current_scroll_x: i32,
) -> i32 {
    let vp = viewport_width.max(0);
    if vp <= 0 {
        return 0;
    }
    let max_scroll = text_width
        .max(caret_x)
        .saturating_add(3)
        .saturating_sub(vp)
        .max(0);
    let mut scroll = current_scroll_x.clamp(0, max_scroll);
    if caret_x < scroll {
        scroll = caret_x.max(0);
    } else if caret_x.saturating_add(3) > scroll.saturating_add(vp) {
        scroll = caret_x.saturating_add(3).saturating_sub(vp).max(0);
    }
    scroll.clamp(0, max_scroll)
}

/// Hit-test a single-line padded text box at widget-local `local_x`, accounting for `scroll_x` and `rtl`.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn caret_hit_with_padding(
    measurer: &impl TextMeasurer,
    text: &str,
    local_x: i32,
    box_width: u32,
    pad_x: i32,
    scroll_x: i32,
    spec: TextMeasureSpec,
    rtl: bool,
) -> usize {
    let effective_x = if rtl {
        (box_width.min(i32::MAX as u32) as i32).saturating_sub(local_x)
    } else {
        local_x
    };
    let target_x = effective_x
        .saturating_sub(pad_x)
        .saturating_add(scroll_x)
        .max(0);
    measurer.hit_byte_index(text, target_x, spec)
}

/// Visible and overscan row window computed by [`compute_virtual_range`].
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct VirtualRange {
    pub first: u32,
    pub end: u32,
    pub before_px: u32,
    pub after_px: u32,
    pub clamped_offset: i32,
}

/// Compute the materialized row window `[first, end)` and top/bottom spacer heights for a
/// fixed-row-height virtualized scroll container.
pub fn compute_virtual_range(
    count: u32,
    row_height: u32,
    offset: i32,
    viewport_height: u32,
    overscan: u32,
) -> Result<VirtualRange, crate::capacity::BuildError> {
    if row_height == 0 {
        return Err(crate::capacity::BuildError::InvalidRange);
    }
    let extent = count
        .checked_mul(row_height)
        .filter(|v| *v <= i32::MAX as u32)
        .ok_or(crate::capacity::BuildError::InvalidRange)?;
    let y = (offset.max(0) as u32).min(extent.saturating_sub(viewport_height));
    let first = (y / row_height).saturating_sub(overscan);
    let end = y
        .saturating_add(viewport_height)
        .div_ceil(row_height)
        .saturating_add(overscan)
        .min(count);
    let before_px = first * row_height;
    let after_px = (count - end) * row_height;
    Ok(VirtualRange {
        first,
        end,
        before_px,
        after_px,
        clamped_offset: y as i32,
    })
}

pub fn layout_tree<M: TextMeasurer>(
    tree: &mut RetainedTree,
    screen: Rect,
    measurer: &M,
) -> Result<u32, crate::capacity::LayoutError> {
    layout_tree_with_reveal(tree, screen, measurer, crate::capacity::NodeMask::ZERO)
}

pub(crate) fn layout_tree_with_reveal<M: TextMeasurer>(
    tree: &mut RetainedTree,
    screen: Rect,
    measurer: &M,
    revealed_tab_bars: crate::capacity::NodeMask,
) -> Result<u32, crate::capacity::LayoutError> {
    let Some(root) = tree.root.get_u16() else {
        return Err(crate::capacity::LayoutError::EmptyTree);
    };

    let mut measured_nodes = 0u32;

    if tree.nodes[root as usize].dirty_measure {
        let root_c = Constraints::tight(screen.w, screen.h);
        measured_nodes = measure_iterative(tree, root, root_c, measurer);
        arrange_iterative(
            tree,
            root,
            screen,
            screen,
            screen,
            Some(measurer as &dyn TextMeasurer),
            revealed_tab_bars,
        );
        if crate::node::HAS_OVERLAY_POOL && tree.overlay_len() > 0 {
            measured_nodes =
                measured_nodes.saturating_add(measure_portal_overlays(tree, screen, measurer));
            arrange_portal_overlays(
                tree,
                screen,
                Some(measurer as &dyn TextMeasurer),
                revealed_tab_bars,
            );
        }
    }

    let mut mask = tree.occupied_mask;
    while let Some(idx) = mask.pop_first() {
        tree.nodes[idx].dirty_measure = false;
    }

    Ok(measured_nodes)
}

pub fn relayout_scroll_subtree_with_damage(
    tree: &mut RetainedTree,
    scroll_slot: u16,
    screen: Rect,
    damage: &mut crate::damage::DamageSet,
) {
    if !tree.nodes[scroll_slot as usize].occupied {
        return;
    }
    let mut old_rects = [Rect::ZERO; crate::node::OVERLAY_POOL];
    let mut old_scrims = [false; crate::node::OVERLAY_POOL];
    if crate::node::HAS_OVERLAY_POOL && tree.overlay_len() > 0 {
        for (i, link) in tree.overlay_slots().iter().enumerate() {
            if let Some(s) = link.get_u16() {
                old_rects[i] = tree
                    .projected_style_bounds(s as usize)
                    .union(tree.screen_visible_rect(s));
                old_scrims[i] = tree.nodes[s as usize].has_active_scrim();
            }
        }
    }
    relayout_scroll_subtree(tree, scroll_slot, screen);
    if crate::node::HAS_OVERLAY_POOL && tree.overlay_len() > 0 {
        for (i, link) in tree.overlay_slots().iter().enumerate() {
            if let Some(s) = link.get_u16() {
                if old_scrims[i] != tree.nodes[s as usize].has_active_scrim() {
                    damage.mark_full_screen(screen);
                }
                let new_rect = tree
                    .projected_style_bounds(s as usize)
                    .union(tree.screen_visible_rect(s));
                if old_rects[i] != new_rect {
                    damage.add(old_rects[i], screen);
                    damage.add(new_rect, screen);
                }
            }
        }
    }
}

pub fn relayout_scroll_subtree(tree: &mut RetainedTree, scroll_slot: u16, screen: Rect) {
    if !tree.nodes[scroll_slot as usize].occupied {
        return;
    }
    let rect = tree.nodes[scroll_slot as usize].layout_rect;
    let clip = tree.nodes[scroll_slot as usize].clip_rect;
    arrange_iterative(
        tree,
        scroll_slot,
        rect,
        clip,
        screen,
        None,
        crate::capacity::NodeMask::ZERO,
    );
    if crate::node::HAS_OVERLAY_POOL && tree.overlay_len() > 0 {
        arrange_portal_overlays(tree, screen, None, crate::capacity::NodeMask::ZERO);
    }
}

fn overlay_ancestors_visible(tree: &RetainedTree, slot: u16) -> bool {
    let mut cur = tree.nodes[slot as usize].parent;
    while let Some(idx) = cur.get() {
        let n = &tree.nodes[idx];
        if !n.occupied || !n.props.visible() {
            return false;
        }
        cur = n.parent;
    }
    true
}

#[inline(never)]
fn hide_portal_subtree(tree: &mut RetainedTree, start_slot: u16) {
    let mut stack = [SlotLink::NONE; MAX_DEPTH + 2];
    let mut sp = 0usize;
    stack[0] = SlotLink::from_slot_u16(start_slot).unwrap_or(SlotLink::NONE);
    if stack[0].is_some() {
        sp = 1;
    }
    while sp > 0 {
        sp -= 1;
        let Some(idx) = stack[sp].get() else {
            continue;
        };
        let (first_child, next_sibling) = {
            let n = &mut tree.nodes[idx];
            n.layout_rect = Rect::ZERO;
            n.ink_rect = Rect::ZERO;
            n.clip_rect = Rect::ZERO;
            n.visible_rect = Rect::ZERO;
            (n.first_child, n.next_sibling)
        };
        if idx != start_slot as usize && sp < stack.len() {
            stack[sp] = next_sibling;
            if next_sibling.is_some() {
                sp += 1;
            }
        }
        if sp < stack.len() && first_child.is_some() {
            stack[sp] = first_child;
            sp += 1;
        }
    }
}

#[cfg(feature = "overlays")]
#[inline(never)]
fn resolve_anchor_rect(
    screen: Rect,
    anchor: Rect,
    outer_w: u32,
    outer_h: u32,
    spec: crate::part_style::AnchorSpec,
    rtl: bool,
) -> (i32, i32) {
    use crate::part_style::AnchorPlacement;
    let gap = i32::from(spec.gap);
    let mw = outer_w as i32;
    let mh = outer_h as i32;
    let mirror = |p: AnchorPlacement| -> AnchorPlacement {
        if !rtl {
            return p;
        }
        match p {
            AnchorPlacement::BottomStart => AnchorPlacement::BottomEnd,
            AnchorPlacement::BottomEnd => AnchorPlacement::BottomStart,
            AnchorPlacement::TopStart => AnchorPlacement::TopEnd,
            AnchorPlacement::TopEnd => AnchorPlacement::TopStart,
            other => other,
        }
    };
    let place = |p: AnchorPlacement| -> (i32, i32) {
        match mirror(p) {
            AnchorPlacement::BottomStart => (
                anchor.x,
                anchor.y.saturating_add(anchor.h as i32).saturating_add(gap),
            ),
            AnchorPlacement::BottomEnd => (
                anchor.x.saturating_add(anchor.w as i32).saturating_sub(mw),
                anchor.y.saturating_add(anchor.h as i32).saturating_add(gap),
            ),
            AnchorPlacement::TopStart => {
                (anchor.x, anchor.y.saturating_sub(mh).saturating_sub(gap))
            }
            AnchorPlacement::TopEnd => (
                anchor.x.saturating_add(anchor.w as i32).saturating_sub(mw),
                anchor.y.saturating_sub(mh).saturating_sub(gap),
            ),
            AnchorPlacement::RightStart => (
                anchor.x.saturating_add(anchor.w as i32).saturating_add(gap),
                anchor.y,
            ),
            AnchorPlacement::LeftStart => {
                (anchor.x.saturating_sub(mw).saturating_sub(gap), anchor.y)
            }
            AnchorPlacement::Center => (
                anchor.x.saturating_add((anchor.w as i32 - mw) / 2),
                anchor.y.saturating_add((anchor.h as i32 - mh) / 2),
            ),
        }
    };
    let mut placement = spec.placement;
    let (mut x, mut y) = place(placement);
    if spec.flip {
        let s_top = screen.y;
        let s_bottom = screen.y.saturating_add(screen.h as i32);
        let s_left = screen.x;
        let s_right = screen.x.saturating_add(screen.w as i32);
        let flipped = match placement {
            AnchorPlacement::BottomStart if y.saturating_add(mh) > s_bottom => {
                Some(AnchorPlacement::TopStart)
            }
            AnchorPlacement::BottomEnd if y.saturating_add(mh) > s_bottom => {
                Some(AnchorPlacement::TopEnd)
            }
            AnchorPlacement::TopStart if y < s_top => Some(AnchorPlacement::BottomStart),
            AnchorPlacement::TopEnd if y < s_top => Some(AnchorPlacement::BottomEnd),
            AnchorPlacement::RightStart if x.saturating_add(mw) > s_right => {
                Some(AnchorPlacement::LeftStart)
            }
            AnchorPlacement::LeftStart if x < s_left => Some(AnchorPlacement::RightStart),
            _ => None,
        };
        if let Some(alt) = flipped {
            let (ax, ay) = place(alt);
            let fits_primary = match alt {
                AnchorPlacement::TopStart | AnchorPlacement::TopEnd => ay >= s_top,
                AnchorPlacement::BottomStart | AnchorPlacement::BottomEnd => {
                    ay.saturating_add(mh) <= s_bottom
                }
                AnchorPlacement::LeftStart => ax >= s_left,
                AnchorPlacement::RightStart => ax.saturating_add(mw) <= s_right,
                AnchorPlacement::Center => true,
            };
            if fits_primary {
                placement = alt;
                x = ax;
                y = ay;
            }
        }
        let _ = placement;
    }
    if spec.clamp_to_screen {
        let max_x = screen
            .x
            .saturating_add(screen.w.saturating_sub(outer_w) as i32);
        let max_y = screen
            .y
            .saturating_add(screen.h.saturating_sub(outer_h) as i32);
        x = x.clamp(screen.x, max_x.max(screen.x));
        y = y.clamp(screen.y, max_y.max(screen.y));
    }
    (x, y)
}

fn measure_portal_overlays<M: TextMeasurer>(
    tree: &mut RetainedTree,
    screen: Rect,
    measurer: &M,
) -> u32 {
    let mut measured = 0u32;
    let count = tree.overlay_len().min(crate::node::OVERLAY_POOL);
    let mut slots = [SlotLink::NONE; crate::node::OVERLAY_POOL];
    slots[..count].copy_from_slice(&tree.overlay_slots()[..count]);

    for &link in &slots[..count] {
        let Some(slot) = link.get_u16() else {
            continue;
        };
        if !tree.nodes[slot as usize].occupied
            || !tree.nodes[slot as usize].props.visible()
            || !overlay_ancestors_visible(tree, slot)
        {
            continue;
        }
        let ch_c = child_constraints_stack(screen.w, screen.h, &tree.nodes[slot as usize]);
        measured = measured.saturating_add(measure_iterative(tree, slot, ch_c, measurer));
    }
    measured
}

#[inline(never)]
fn arrange_portal_overlays(
    tree: &mut RetainedTree,
    screen: Rect,
    measurer: Option<&dyn TextMeasurer>,
    revealed_tab_bars: crate::capacity::NodeMask,
) {
    let count = tree.overlay_len().min(crate::node::OVERLAY_POOL);
    let mut slots = [SlotLink::NONE; crate::node::OVERLAY_POOL];
    slots[..count].copy_from_slice(&tree.overlay_slots()[..count]);

    // Order overlays so targets inside another portal overlay arrange after that parent overlay.
    let mut done: u16 = 0;
    for _pass in 0..count {
        let mut arranged_any = false;
        #[cfg(feature = "overlays")]
        let force = _pass + 1 == count;
        for (idx, &link) in slots[..count].iter().enumerate() {
            let bit = 1u16 << idx;
            if (done & bit) != 0 {
                continue;
            }
            let Some(slot) = link.get_u16() else {
                done |= bit;
                continue;
            };
            #[cfg(feature = "overlays")]
            if !force
                && let Some(spec) = tree.layout_extras.get(slot as usize).anchor
                && let Some(a_slot) = tree.find_slot_by_key(spec.target)
            {
                let mut root = a_slot;
                while let Some(p) = tree.visual_parent_slot(root) {
                    root = p;
                }
                if root != slot
                    && tree.nodes[root as usize].kind == NodeKind::Modal
                    && let Some(dep_idx) = slots[..count]
                        .iter()
                        .position(|l| l.get_u16() == Some(root))
                    && (done & (1u16 << dep_idx)) == 0
                {
                    continue;
                }
            }
            done |= bit;
            arranged_any = true;
            if !tree.nodes[slot as usize].occupied
                || !tree.nodes[slot as usize].props.visible()
                || !overlay_ancestors_visible(tree, slot)
            {
                hide_portal_subtree(tree, slot);
                continue;
            }
            let cn = &tree.nodes[slot as usize];
            let extra = tree.layout_extras.get(slot as usize);
            let m = extra.margin;
            let outer_w = if matches!(cn.props.width_len(), Length::Fill(_)) {
                screen.w
            } else {
                cn.measured_size.width.saturating_add(m.horizontal())
            };
            let outer_h = if matches!(cn.props.height_len(), Length::Fill(_)) {
                screen.h
            } else {
                cn.measured_size.height.saturating_add(m.vertical())
            };
            let cw = outer_w.saturating_sub(m.horizontal());
            let ch_h = outer_h.saturating_sub(m.vertical());
            #[cfg(feature = "overlays")]
            let anchored = if let Some(spec) = extra.anchor {
                let Some(a_slot) = tree.find_slot_by_key(spec.target) else {
                    hide_portal_subtree(tree, slot);
                    continue;
                };
                let anchor_node = &tree.nodes[a_slot as usize];
                if !tree.is_slot_and_ancestors_visible(a_slot as usize)
                    || !anchor_node.is_effectively_visible()
                {
                    hide_portal_subtree(tree, slot);
                    continue;
                }
                let anchor_rect = tree.projected_screen_rect(a_slot);
                if anchor_rect.is_empty() {
                    hide_portal_subtree(tree, slot);
                    continue;
                }
                Some(resolve_anchor_rect(
                    screen,
                    anchor_rect,
                    outer_w,
                    outer_h,
                    spec,
                    cn.props.is_rtl(),
                ))
            } else {
                None
            };
            #[cfg(not(feature = "overlays"))]
            let anchored: Option<(i32, i32)> = None;
            let (bx, by) = anchored.unwrap_or_else(|| {
                let parent_align = cn
                    .parent
                    .get()
                    .filter(|&p| tree.nodes[p].kind == NodeKind::Root)
                    .map_or(Align::Start, |p| tree.nodes[p].props.align_cross());
                stack_child_origin(
                    screen,
                    outer_w,
                    outer_h,
                    false,
                    parent_align,
                    cn.props.stack_align(),
                    cn.props.is_rtl(),
                )
            });
            let base = Rect::new(
                bx.saturating_add(i32::from(m.left)),
                by.saturating_add(i32::from(m.top)),
                cw,
                ch_h,
            );
            let arranged = extra.motion.arrange(extra.fit_slot(base), screen);
            let final_rect = if !arranged.is_empty() && (extra.offset_x != 0 || extra.offset_y != 0)
            {
                arranged.translate(i32::from(extra.offset_x), i32::from(extra.offset_y))
            } else {
                arranged
            };
            arrange_iterative(
                tree,
                slot,
                final_rect,
                screen,
                screen,
                measurer,
                revealed_tab_bars,
            );
        }
        if !arranged_any {
            break;
        }
    }
}

#[inline]
fn resolve_axis_max(len: Length, parent_max: u32) -> u32 {
    match len {
        Length::Px(px) => px.min(parent_max),
        Length::Fill(_) | Length::Content => parent_max,
    }
}

#[inline]
fn resolve_axis_size(len: Length, content_with_pad: u32, max_bound: u32) -> u32 {
    match len {
        Length::Px(px) => px,
        Length::Fill(_) => max_bound,
        Length::Content => content_with_pad,
    }
}

#[inline]
fn is_main_fill(kind: NodeKind, child_w: Length, child_h: Length) -> Option<u16> {
    match kind {
        NodeKind::Row => match child_w {
            Length::Fill(w) => Some(w.max(1)),
            _ => None,
        },
        NodeKind::Column => match child_h {
            Length::Fill(w) => Some(w.max(1)),
            _ => None,
        },
        _ => None,
    }
}

fn first_visible_child(tree: &RetainedTree, mut ch: SlotLink) -> Option<u16> {
    while let Some(idx) = ch.get_u16() {
        let n = &tree.nodes[idx as usize];
        if n.occupied
            && n.props.visible()
            && (!crate::node::HAS_OVERLAY_POOL || n.kind != NodeKind::Modal)
        {
            return Some(idx);
        }
        ch = n.next_sibling;
    }
    None
}

fn next_visible_sibling(tree: &RetainedTree, ch: u16) -> Option<u16> {
    first_visible_child(tree, tree.nodes[ch as usize].next_sibling)
}

#[inline]
pub(crate) fn resolve_effective_max_lines(
    max_lines: u8,
    ellipsis: crate::view::EllipsisMode,
    avail_h: u32,
    line_height: u32,
    line_spacing: i8,
) -> u8 {
    if max_lines > 0 || !ellipsis.is_enabled() || avail_h >= u32::MAX / 8 {
        return max_lines;
    }
    let step = (line_height as i64 + i64::from(line_spacing)).max(1) as u32;
    let trail = line_spacing.max(0) as u32;
    avail_h
        .saturating_add(trail)
        .saturating_div(step)
        .clamp(1, 255) as u8
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_fitted_font<M: TextMeasurer + ?Sized>(
    base_font: FontId,
    fit_enabled: bool,
    text: &str,
    wrap_w: u32,
    eff_max_lines: u8,
    letter_spacing: i8,
    line_spacing: i8,
    measurer: &M,
) -> FontId {
    if !fit_enabled || text.is_empty() || wrap_w == 0 || eff_max_lines > 1 {
        return base_font;
    }
    let single_line = measurer.measure(
        text,
        TextMeasureSpec::new(base_font, u32::MAX / 4)
            .max_lines(1)
            .wrap(crate::view::WrapMode::None)
            .letter_spacing(letter_spacing)
            .line_spacing(line_spacing),
    );
    if single_line.size.width <= wrap_w && !text.contains(['\r', '\n']) {
        return base_font;
    }
    let base_lh = measurer.line_height(base_font);
    let slot_cap = crate::capacity::FONT_SLOTS;
    let mut best = base_font;
    let mut best_lh = 0u32;
    let mut smallest = base_font;
    let mut smallest_lh = base_lh;

    for raw in 0..slot_cap {
        let cand = FontId(raw as u8);
        if cand == base_font {
            continue;
        }
        let lh = measurer.line_height(cand);
        if lh == 0 || lh >= base_lh {
            continue;
        }
        if lh < smallest_lh {
            smallest = cand;
            smallest_lh = lh;
        }
        let m = measurer.measure(
            text,
            TextMeasureSpec::new(cand, u32::MAX / 4)
                .max_lines(1)
                .wrap(crate::view::WrapMode::None)
                .letter_spacing(letter_spacing)
                .line_spacing(line_spacing),
        );
        if m.size.width <= wrap_w && lh > best_lh {
            best = cand;
            best_lh = lh;
        }
    }
    if best_lh > 0 { best } else { smallest }
}

fn measure_leaf<M: TextMeasurer>(
    tree: &mut RetainedTree,
    slot: u16,
    c: Constraints,
    measurer: &M,
) -> Size {
    let n = &tree.nodes[slot as usize];
    let pad_w = n.props.padding.horizontal();
    let pad_h = n.props.padding.vertical();
    let kind = n.kind;
    let width_prop = n.props.width_len();
    let height_prop = n.props.height_len();
    let text_ref = n.props.text();
    let font = n.props.font();
    let prop_align = if matches!(kind, NodeKind::Label) {
        n.props.effective_text_align()
    } else {
        n.props.text_align()
    };
    let measure_align = if matches!(width_prop, Length::Content) {
        TextAlign::Start
    } else {
        prop_align
    };
    let max_lines = n.props.max_lines;
    let ellipsis = n.props.ellipsis();
    let wrap = n.props.wrap();
    let fit_font = n.props.fit_font();
    let letter_spacing = n.props.letter_spacing;
    let line_spacing = n.props.line_spacing;
    let icon = n.props.icon;

    if !has_kind(kind) {
        return c.clamp_size(Size::new(pad_w, pad_h));
    }

    match kind {
        NodeKind::Label if has_kind(NodeKind::Label) => {
            let avail_w = resolve_axis_max(width_prop, c.max_w);
            let avail_h = resolve_axis_max(height_prop, c.max_h).saturating_sub(pad_h);
            let text_str = tree.text_str(text_ref);
            let inner_w = avail_w.saturating_sub(pad_w);
            let icon = if crate::capacity::LABEL_ICONS && icon != crate::view::IconKind::None {
                ContentIcon::resolve(
                    icon,
                    tree.part_styles.get(usize::from(slot)),
                    avail_w,
                    n.props.is_rtl(),
                )
                .map(|i| i.fit(inner_w, avail_h))
            } else {
                None
            };
            let measure = |icon: Option<ContentIcon>| {
                let mut wrap_w = inner_w;
                let mut text_avail_h = avail_h;
                if let Some(i) = icon {
                    if i.horizontal() {
                        wrap_w = wrap_w.saturating_sub(i.size + i.gap);
                    } else {
                        text_avail_h = text_avail_h.saturating_sub(i.size + i.gap);
                    }
                }
                let mut eff_max_lines = resolve_effective_max_lines(
                    max_lines,
                    ellipsis,
                    text_avail_h,
                    measurer.line_height(font),
                    line_spacing,
                );
                let eff_font = resolve_fitted_font(
                    font,
                    fit_font,
                    text_str,
                    wrap_w,
                    eff_max_lines,
                    letter_spacing,
                    line_spacing,
                    measurer,
                );
                if eff_font != font {
                    eff_max_lines = resolve_effective_max_lines(
                        max_lines,
                        ellipsis,
                        text_avail_h,
                        measurer.line_height(eff_font),
                        line_spacing,
                    );
                }
                let tm = measurer.measure_with_resolved_align(
                    text_str,
                    TextMeasureSpec::new(eff_font, wrap_w)
                        .max_lines(eff_max_lines)
                        .ellipsis(ellipsis)
                        .align(measure_align)
                        .wrap(wrap)
                        .letter_spacing(letter_spacing)
                        .line_spacing(line_spacing),
                    n.props.is_rtl(),
                );
                let mut content_w = tm.size.width.max(tm.ink.w);
                let (_, mut block_height) =
                    label_vertical_bounds(height_prop, tm.size.height, tm.ink);
                if let Some(i) = icon {
                    let (width, height) = if text_str.is_empty() {
                        (i.size, i.size)
                    } else if i.horizontal() {
                        (
                            content_w.saturating_add(i.size + i.gap),
                            block_height.max(i.size),
                        )
                    } else {
                        (
                            content_w.max(i.size),
                            block_height.saturating_add(i.size + i.gap),
                        )
                    };
                    content_w = width;
                    block_height = height;
                }
                let cache = TextCache::new_with_font(
                    wrap_w,
                    tm.size,
                    tm.ink,
                    tm.lines,
                    tm.cacheable,
                    measure_align,
                    eff_font,
                );
                let w = resolve_axis_size(width_prop, content_w.saturating_add(pad_w), c.max_w);
                let h = resolve_axis_size(height_prop, block_height.saturating_add(pad_h), c.max_h);
                (c.clamp_size(Size::new(w, h)), cache)
            };
            let (mut size, mut cache) = measure(icon);
            if crate::capacity::LABEL_ICONS && icon.is_some() {
                let part = tree.part_styles.get(usize::from(slot));
                if !part.shows_icon_at_width(size.width) {
                    // Omitting the glyph can change wrapping, fitted font and height.
                    let (plain_size, plain_cache) = measure(None);
                    if part.shows_icon_at_width(plain_size.width) {
                        // The text alone would show the glyph again. Give the pair the
                        // width at which it was measured, keeping layout and paint in sync.
                        size.width = avail_w;
                    } else {
                        size = plain_size;
                        cache = plain_cache;
                    }
                }
            }
            tree.text_geometry.set(usize::from(slot), cache);
            size
        }
        NodeKind::Button | NodeKind::Tab
            if has_kind(NodeKind::Button) || has_kind(NodeKind::Tab) =>
        {
            let part = tree.part_styles.get(usize::from(slot));
            let avail_w = resolve_axis_max(width_prop, c.max_w);
            let rtl = tree.nodes[usize::from(slot)].props.is_rtl();
            let icon = ContentIcon::for_button_or_tab(kind, icon, part, avail_w, rtl);
            let has_icon = icon.is_some();
            let (icon_w, icon_gap, icon_pos) =
                icon.map_or((0, 0, IconPosition::Left), |i| (i.size, i.gap, i.position));
            let horiz_icon =
                has_icon && matches!(icon_pos, IconPosition::Left | IconPosition::Right);
            let vert_icon =
                has_icon && matches!(icon_pos, IconPosition::Top | IconPosition::Bottom);
            let icon_space = if horiz_icon { icon_w + icon_gap } else { 0 };
            let wrap_w = avail_w.saturating_sub(pad_w + icon_space);
            let eff_max_lines = max_lines.max(1);
            let text_str = tree.text_str(text_ref);
            let eff_font = resolve_fitted_font(
                font,
                fit_font,
                text_str,
                wrap_w,
                eff_max_lines,
                letter_spacing,
                line_spacing,
                measurer,
            );
            let tm = measurer.measure_with_resolved_align(
                text_str,
                TextMeasureSpec::new(eff_font, wrap_w)
                    .max_lines(eff_max_lines)
                    .ellipsis(ellipsis)
                    .align(measure_align)
                    .wrap(wrap)
                    .letter_spacing(letter_spacing)
                    .line_spacing(line_spacing),
                true,
            );
            let min_tab_width = if kind == NodeKind::Tab {
                tree.numeric_range(usize::from(slot)).min.max(0) as u32
            } else {
                0
            };
            let content_w = if vert_icon {
                tm.size.width.max(icon_w).saturating_add(pad_w)
            } else {
                tm.size.width.saturating_add(pad_w + icon_space)
            };
            let mut w = resolve_axis_size(width_prop, content_w.max(min_tab_width), c.max_w);
            // A content-sized button can finish narrower than its parent's constraint.
            // Its label already fits, so dropping the icon requires no second text measurement.
            let omit_intrinsic_icon = has_icon
                && matches!(width_prop, Length::Content)
                && !part.shows_icon_at_width(w.max(c.min_w));
            if omit_intrinsic_icon {
                w = tm.size.width.saturating_add(pad_w).max(min_tab_width);
            }
            tree.text_geometry.set(
                slot as usize,
                TextCache::new_with_font(
                    if omit_intrinsic_icon {
                        avail_w.saturating_sub(pad_w)
                    } else {
                        wrap_w
                    },
                    tm.size,
                    tm.ink,
                    tm.lines,
                    tm.cacheable,
                    measure_align,
                    eff_font,
                ),
            );
            let content_h = if omit_intrinsic_icon {
                tm.size.height.max(14).saturating_add(pad_h)
            } else if vert_icon {
                tm.size.height.saturating_add(icon_w + icon_gap + pad_h)
            } else {
                tm.size.height.max(icon_w.max(14)).saturating_add(pad_h)
            };
            let h = resolve_axis_size(
                height_prop,
                if kind == NodeKind::Tab {
                    content_h.max(min_tab_width)
                } else {
                    content_h
                },
                c.max_h,
            );
            c.clamp_size(Size::new(w, h))
        }
        NodeKind::Toggle if has_kind(NodeKind::Toggle) => {
            let metrics = tree.part_styles.get(usize::from(slot)).metrics();
            let base_h = metrics
                .track_thickness
                .map_or(24u32, |t| u32::from(t.max(4)));
            let knob_h = metrics.knob_size.map_or(0u32, |(_, kh)| u32::from(kh));
            let inner_h = base_h.max(knob_h);
            let inner_w = if metrics.track_thickness.is_some() || metrics.knob_size.is_some() {
                (inner_h * 5 / 3).max(28)
            } else {
                40
            };
            let w = resolve_axis_size(width_prop, inner_w.saturating_add(pad_w), c.max_w);
            let h = resolve_axis_size(height_prop, inner_h.saturating_add(pad_h), c.max_h);
            c.clamp_size(Size::new(w, h))
        }
        NodeKind::Slider if has_kind(NodeKind::Slider) => {
            let metrics = tree.part_styles.get(usize::from(slot)).metrics();
            let track_h = metrics.track_thickness.map_or(0u32, u32::from);
            let knob_h = metrics.knob_size.map_or(0u32, |(_, kh)| u32::from(kh));
            let inner_h = 24u32.max(track_h).max(knob_h);
            let w = resolve_axis_size(width_prop, 120u32.saturating_add(pad_w), c.max_w);
            let h = resolve_axis_size(height_prop, inner_h.saturating_add(pad_h), c.max_h);
            c.clamp_size(Size::new(w, h))
        }
        NodeKind::Custom if has_kind(NodeKind::Custom) => {
            let avail = Size::new(c.max_w.saturating_sub(pad_w), c.max_h.saturating_sub(pad_h));
            let part = tree.part_styles.get(usize::from(slot));
            let content = if let Some(b) = crate::part_style::effective_behavior(&n.props, &part)
                && let Some(measure_fn) = b.measure
            {
                tree.with_props(usize::from(slot), |props| {
                    measure_fn(props, part.metrics(), font, avail, measurer)
                })
            } else {
                measurer.custom_size(n.key, font, avail, part.metrics())
            };
            let w = resolve_axis_size(width_prop, content.width.saturating_add(pad_w), c.max_w);
            let h = resolve_axis_size(height_prop, content.height.saturating_add(pad_h), c.max_h);
            c.clamp_size(Size::new(w, h))
        }
        NodeKind::ProgressBar if has_kind(NodeKind::ProgressBar) => {
            let metrics = tree.part_styles.get(usize::from(slot)).metrics();
            let inner_h = metrics
                .track_thickness
                .map_or(12u32, |t| u32::from(t.max(2)));
            let w = resolve_axis_size(width_prop, 120u32.saturating_add(pad_w), c.max_w);
            let h = resolve_axis_size(height_prop, inner_h.saturating_add(pad_h), c.max_h);
            c.clamp_size(Size::new(w, h))
        }
        NodeKind::Sparkline
            if crate::capacity::MAX_SPARKLINES > 0 && has_kind(NodeKind::Sparkline) =>
        {
            let w = resolve_axis_size(width_prop, 120u32.saturating_add(pad_w), c.max_w);
            let h = resolve_axis_size(height_prop, 40u32.saturating_add(pad_h), c.max_h);
            c.clamp_size(Size::new(w, h))
        }
        _ => c.clamp_size(Size::new(pad_w, pad_h)),
    }
}

#[cfg(feature = "layout-plus")]
fn apply_node_aspect(tree: &mut RetainedTree, slot: u16, c: Constraints) {
    let n = &tree.nodes[slot as usize];
    let ratio = tree.layout_extras.aspect_ratio(slot as usize);
    if !ratio.is_active() {
        return;
    }
    let width_prop = n.props.width_len();
    let height_prop = n.props.height_len();
    let sz = n.measured_size;
    let (mut w, mut h) = (sz.width, sz.height);
    if !matches!(width_prop, Length::Content) && matches!(height_prop, Length::Content) {
        h = (u64::from(w) * u64::from(ratio.den) / u64::from(ratio.num)).min(u64::from(u32::MAX))
            as u32;
    } else if !matches!(height_prop, Length::Content) && matches!(width_prop, Length::Content) {
        w = (u64::from(h) * u64::from(ratio.num) / u64::from(ratio.den)).min(u64::from(u32::MAX))
            as u32;
    } else if w > 0 {
        h = (u64::from(w) * u64::from(ratio.den) / u64::from(ratio.num)).min(u64::from(u32::MAX))
            as u32;
    } else if h > 0 {
        w = (u64::from(h) * u64::from(ratio.num) / u64::from(ratio.den)).min(u64::from(u32::MAX))
            as u32;
    }
    tree.nodes[slot as usize].measured_size = c.clamp_size(Size::new(w, h));
}

#[cfg(feature = "layout-plus")]
fn child_baseline_in_outer(
    tree: &RetainedTree,
    slot: u16,
    measurer: Option<&dyn TextMeasurer>,
) -> u32 {
    let cn = &tree.nodes[slot as usize];
    let m = tree.layout_extras.get(slot as usize).margin;
    let pad_top = u32::from(cn.props.padding.top);
    let pad_v = cn.props.padding.vertical();
    let base_in_box = match cn.kind {
        NodeKind::Label => {
            let tc = tree.text_cache(usize::from(slot));
            let asc = measurer
                .map(|mr| u32::from(mr.ascent(cn.props.font())))
                .unwrap_or_else(|| {
                    if tc.valid() {
                        (tc.size().height * 4) / 5
                    } else {
                        12
                    }
                });
            let (glyph, text_rect) = label_boxes(
                cn,
                tree.part_styles.get(usize::from(slot)),
                Rect::from_point_size(Point::zero(), cn.measured_size),
            );
            let (top, inner_h) = if glyph.is_some() {
                (text_rect.y.max(0) as u32, text_rect.h)
            } else {
                (pad_top, cn.measured_size.height.saturating_sub(pad_v))
            };
            let text_top = if tc.valid() {
                let text_h = tc.size().height;
                match cn.props.align_cross() {
                    Align::Center if inner_h > text_h => (inner_h - text_h) / 2,
                    Align::End if inner_h > text_h => inner_h - text_h,
                    _ => 0,
                }
            } else {
                0
            };
            top.saturating_add(text_top).saturating_add(asc)
        }
        NodeKind::Button | NodeKind::Tab
            if has_kind(NodeKind::Button) || has_kind(NodeKind::Tab) =>
        {
            let tc = tree.text_cache(usize::from(slot));
            let asc = measurer
                .map(|mr| u32::from(mr.ascent(cn.props.font())))
                .unwrap_or_else(|| {
                    if tc.valid() {
                        (tc.size().height * 4) / 5
                    } else {
                        12
                    }
                });
            let inner_h = cn.measured_size.height.saturating_sub(pad_v);
            let text_h = if tc.valid() { tc.size().height } else { 16 };
            let text_top = inner_h.saturating_sub(text_h) / 2;
            pad_top.saturating_add(text_top).saturating_add(asc)
        }
        _ => cn.measured_size.height,
    };
    u32::from(m.top).saturating_add(base_in_box)
}

#[cfg(feature = "grid-tracks")]
const TRACK_INTRINSIC_WIDTH: u8 = 3;
#[cfg(feature = "grid-tracks")]
const TRACK_WRAPPED_HEIGHT: u8 = 4;
#[cfg(feature = "grid-tracks")]
const TRACK_FINAL: u8 = 5;

#[derive(Copy, Clone)]
struct MeasureFrame {
    #[cfg(feature = "grid-tracks")]
    track_fill: Option<u16>,
    slot: u16,
    constraints: Constraints,
    phase: u8,
    active_child: SlotLink,
    vis_count: u16,
    non_fill_used: u32,
    fill_used: u32,
    cross_max: u32,
    #[cfg(feature = "layout-plus")]
    base_max: u32,
    #[cfg(feature = "layout-plus")]
    descent_max: u32,
    inner_max_w: u32,
    inner_max_h: u32,
    total_fill_weight: u32,
    fill_min_main: u32,
    remaining_fill: u32,
    fill_rem_pixels: u32,
}

impl MeasureFrame {
    #[cfg(feature = "grid-tracks")]
    fn enter_track_pass(
        &mut self,
        tree: &mut RetainedTree,
        template: &crate::grid::GridTemplate,
        phase: u8,
    ) {
        self.phase = phase;
        if phase == TRACK_INTRINSIC_WIDTH
            && crate::grid::GridTemplate::needs_intrinsic(template.columns, self.inner_max_w)
        {
            return;
        }
        if phase <= TRACK_WRAPPED_HEIGHT {
            self.non_fill_used = crate::grid::assign_axis(
                tree,
                usize::from(self.slot),
                template,
                0,
                self.inner_max_w,
            );
            self.phase = TRACK_WRAPPED_HEIGHT;
            if crate::grid::GridTemplate::needs_intrinsic(template.rows, self.inner_max_h) {
                return;
            }
        }
        self.cross_max =
            crate::grid::assign_axis(tree, usize::from(self.slot), template, 1, self.inner_max_h);
        self.phase = TRACK_FINAL;
    }

    #[cfg(feature = "grid-tracks")]
    fn track_child(&mut self, tree: &mut RetainedTree, slot: u16) -> Self {
        self.active_child = SlotLink::from_slot_u16(slot).unwrap_or(SlotLink::NONE);
        self.track_fill = if self.phase == TRACK_FINAL {
            None
        } else {
            let child = &mut tree.nodes[usize::from(slot)];
            let length = if self.phase == TRACK_INTRINSIC_WIDTH {
                &mut child.props.width
            } else {
                &mut child.props.height
            };
            if let Length::Fill(weight) = length.unpack() {
                // Measure its intrinsic content before assigning the requested fill space.
                *length = crate::view::PackedLength::pack(Length::Content).with_aux4(length.aux4());
                child.last_measure = crate::node::CachedConstraints::NONE;
                Some(weight)
            } else {
                None
            }
        };
        let child = &tree.nodes[usize::from(slot)];
        let w = if self.phase == TRACK_INTRINSIC_WIDTH {
            self.inner_max_w
        } else {
            child.ink_rect.w
        };
        let h = if self.phase == TRACK_FINAL {
            child.ink_rect.h
        } else {
            self.inner_max_h
        };
        let mut constraints = Constraints::loose(w, h);
        if self.phase != TRACK_INTRINSIC_WIDTH
            && (tree.nodes[usize::from(self.slot)].props.align_cross() == Align::Stretch
                || matches!(child.props.width_len(), Length::Fill(_)))
        {
            constraints.min_w = w;
        }
        if self.phase == TRACK_FINAL && matches!(child.props.height_len(), Length::Fill(_)) {
            constraints.min_h = h;
        }
        Self {
            slot,
            constraints,
            ..Self::EMPTY
        }
    }

    const EMPTY: Self = Self {
        #[cfg(feature = "grid-tracks")]
        track_fill: None,
        slot: 0,
        constraints: Constraints::ZERO,
        phase: 0,
        active_child: SlotLink::NONE,
        vis_count: 0,
        non_fill_used: 0,
        fill_used: 0,
        cross_max: 0,
        #[cfg(feature = "layout-plus")]
        base_max: 0,
        #[cfg(feature = "layout-plus")]
        descent_max: 0,
        inner_max_w: 0,
        inner_max_h: 0,
        total_fill_weight: 0,
        fill_min_main: 0,
        remaining_fill: 0,
        fill_rem_pixels: 0,
    };
}

#[inline(never)]
fn measure_iterative<M: TextMeasurer>(
    tree: &mut RetainedTree,
    root: u16,
    root_constraints: Constraints,
    measurer: &M,
) -> u32 {
    let mut stack = [MeasureFrame::EMPTY; MAX_DEPTH + 2];
    let mut sp = 0usize;
    let mut measured_count = 0u32;

    stack[sp] = MeasureFrame {
        slot: root,
        constraints: root_constraints,
        ..MeasureFrame::EMPTY
    };
    sp += 1;

    while sp > 0 {
        let top = sp - 1;
        let slot = stack[top].slot;
        let c = stack[top].constraints;
        let n_kind = tree.nodes[slot as usize].kind.layout_kind();
        let n_occupied = tree.nodes[slot as usize].occupied;
        let n_visible = tree.nodes[slot as usize].props.visible();

        if !n_occupied || !n_visible {
            tree.nodes[slot as usize].measured_size = Size::new(0, 0);
            tree.nodes[slot as usize].last_measure = crate::node::CachedConstraints::NONE;
            sp -= 1;
            continue;
        }

        if stack[top].phase == 0 {
            let extra = tree.layout_extras.get(slot as usize);
            let c = if extra.is_zero() {
                c
            } else {
                let adj = apply_extra_to_constraints(c, extra);
                stack[top].constraints = adj;
                adj
            };
            if !tree.nodes[slot as usize].dirty_measure
                && tree.nodes[slot as usize].matches_last_measure(c)
            {
                sp -= 1;
                continue;
            }
            measured_count += u32::from(crate::capacity::METRICS);
            if !n_kind.is_container() {
                let sz = measure_leaf(tree, slot, c, measurer);
                tree.nodes[slot as usize].measured_size = sz;
                #[cfg(feature = "layout-plus")]
                apply_node_aspect(tree, slot, c);
                tree.nodes[slot as usize].set_last_measure(c);
                sp -= 1;
                continue;
            }

            let pad_w = tree.nodes[slot as usize].props.padding.horizontal();
            let pad_h = tree.nodes[slot as usize].props.padding.vertical();
            let width_prop = tree.nodes[slot as usize].props.width_len();
            let height_prop = tree.nodes[slot as usize].props.height_len();
            let align_cross = tree.nodes[slot as usize].props.align_cross();
            let gap = tree.nodes[slot as usize].props.gap;
            let first_child = tree.nodes[slot as usize].first_child;

            let inner_max_w = resolve_axis_max(width_prop, c.max_w).saturating_sub(pad_w);
            let inner_max_h = resolve_axis_max(height_prop, c.max_h).saturating_sub(pad_h);

            let mut vis_count = 0u16;
            let mut total_fill_weight = 0u32;
            let mut fill_min_main = 0u32;
            let mut first_non_fill: Option<u16> = None;
            let mut first_fill: Option<u16> = None;

            let mut ch = first_visible_child(tree, first_child);
            while let Some(ch_idx) = ch {
                vis_count += 1;
                let cn = &tree.nodes[ch_idx as usize];
                if let Some(w) = is_main_fill(n_kind, cn.props.width_len(), cn.props.height_len()) {
                    total_fill_weight += w as u32;
                    let c_extra = tree.layout_extras.get(ch_idx as usize);
                    let c_min = if n_kind == NodeKind::Row {
                        u32::from(c_extra.min_w).saturating_add(c_extra.margin.horizontal())
                    } else {
                        u32::from(c_extra.min_h).saturating_add(c_extra.margin.vertical())
                    };
                    fill_min_main = fill_min_main.saturating_add(c_min);
                    if first_fill.is_none() {
                        first_fill = Some(ch_idx);
                    }
                } else if first_non_fill.is_none() {
                    first_non_fill = Some(ch_idx);
                }
                ch = next_visible_sibling(tree, ch_idx);
            }

            if vis_count == 0 {
                #[cfg(feature = "grid-tracks")]
                let (pad_w, pad_h) = if HAS_GRID
                    && n_kind == NodeKind::Grid
                    && let Some(t) = tree.layout_extras.grid_at(slot as usize, inner_max_w)
                {
                    (
                        pad_w.saturating_add(crate::grid::assign_axis(
                            tree,
                            slot as usize,
                            t,
                            0,
                            inner_max_w,
                        )),
                        pad_h.saturating_add(crate::grid::assign_axis(
                            tree,
                            slot as usize,
                            t,
                            1,
                            inner_max_h,
                        )),
                    )
                } else {
                    (pad_w, pad_h)
                };
                #[cfg(feature = "responsive-grid")]
                let pad_w = extra
                    .grid_breakpoint
                    .filter(|b| inner_max_w >= u32::from(b.min_width))
                    .map_or(pad_w, |b| {
                        pad_w.max(
                            u32::from(b.min_width)
                                + tree.nodes[slot as usize].props.padding.horizontal(),
                        )
                    });
                let w = resolve_axis_size(width_prop, pad_w, c.max_w);
                let h = resolve_axis_size(height_prop, pad_h, c.max_h);
                if n_kind == NodeKind::ScrollY {
                    tree.nodes[slot as usize].content_height = pad_h;
                } else if n_kind == NodeKind::ScrollX {
                    tree.nodes[slot as usize].content_height = pad_w;
                }
                tree.nodes[slot as usize].measured_size = c.clamp_size(Size::new(w, h));
                #[cfg(feature = "layout-plus")]
                apply_node_aspect(tree, slot, c);
                tree.nodes[slot as usize].set_last_measure(c);
                sp -= 1;
                continue;
            }

            stack[top].vis_count = vis_count;
            stack[top].inner_max_w = inner_max_w;
            stack[top].inner_max_h = inner_max_h;
            stack[top].total_fill_weight = total_fill_weight;
            stack[top].fill_min_main = fill_min_main;

            match n_kind {
                NodeKind::Row | NodeKind::Column if HAS_FLEX => {
                    if let Some(fnf) = first_non_fill {
                        stack[top].phase = 1;
                        stack[top].active_child =
                            SlotLink::from_slot_u16(fnf).unwrap_or(SlotLink::NONE);
                        let fnf_node = &tree.nodes[fnf as usize];
                        let gap_total = if n_kind == NodeKind::Row {
                            (vis_count.saturating_sub(1) as u32) * (gap as u32)
                        } else {
                            vertical_gap_total(tree, first_child, vis_count, gap as u32)
                        };
                        let (eff_w, eff_h) = if n_kind == NodeKind::Row
                            && fill_min_main > 0
                            && inner_max_w < u32::MAX / 8
                            && matches!(fnf_node.props.width_len(), Length::Content)
                        {
                            (
                                inner_max_w.saturating_sub(gap_total.saturating_add(fill_min_main)),
                                inner_max_h,
                            )
                        } else if n_kind == NodeKind::Column
                            && fill_min_main > 0
                            && inner_max_h < u32::MAX / 8
                            && matches!(fnf_node.props.height_len(), Length::Content)
                        {
                            (
                                inner_max_w,
                                inner_max_h.saturating_sub(gap_total.saturating_add(fill_min_main)),
                            )
                        } else {
                            (inner_max_w, inner_max_h)
                        };
                        let child_c = child_constraints_flex(
                            n_kind,
                            align_cross,
                            width_prop,
                            height_prop,
                            eff_w,
                            eff_h,
                            fnf_node,
                            None,
                        );
                        stack[sp] = MeasureFrame {
                            slot: fnf,
                            constraints: child_c,
                            ..MeasureFrame::EMPTY
                        };
                        sp += 1;
                    } else if let Some(ff) = first_fill {
                        let gap_total = if n_kind == NodeKind::Row {
                            (vis_count.saturating_sub(1) as u32) * (gap as u32)
                        } else {
                            vertical_gap_total(tree, first_child, vis_count, gap as u32)
                        };
                        let avail_main = if n_kind == NodeKind::Row {
                            inner_max_w
                        } else {
                            inner_max_h
                        };
                        let remaining = avail_main.saturating_sub(gap_total);
                        let w_total = total_fill_weight.max(1);
                        let mut rem_left = remaining
                            - distribute_base_sum(tree, n_kind, first_child, remaining, w_total);
                        let cn = &tree.nodes[ff as usize];
                        let weight =
                            is_main_fill(n_kind, cn.props.width_len(), cn.props.height_len())
                                .unwrap_or(1) as u32;
                        let extra = if rem_left > 0 {
                            rem_left -= 1;
                            1
                        } else {
                            0
                        };
                        let first_share =
                            ((remaining as u64 * weight as u64) / w_total as u64) as u32 + extra;

                        stack[top].phase = 2;
                        stack[top].active_child =
                            SlotLink::from_slot_u16(ff).unwrap_or(SlotLink::NONE);
                        stack[top].remaining_fill = remaining;
                        stack[top].fill_rem_pixels = rem_left;

                        let child_c = child_constraints_flex(
                            n_kind,
                            align_cross,
                            width_prop,
                            height_prop,
                            inner_max_w,
                            inner_max_h,
                            cn,
                            Some(first_share),
                        );
                        stack[sp] = MeasureFrame {
                            slot: ff,
                            constraints: child_c,
                            ..MeasureFrame::EMPTY
                        };
                        sp += 1;
                    }
                }
                NodeKind::ScrollY | NodeKind::ScrollX if HAS_SCROLL => {
                    if let Some(first) = first_visible_child(tree, first_child) {
                        stack[top].phase = 2;
                        stack[top].active_child =
                            SlotLink::from_slot_u16(first).unwrap_or(SlotLink::NONE);
                        let ch_c = child_constraints_scroll_axis(
                            n_kind == NodeKind::ScrollX,
                            inner_max_w,
                            inner_max_h,
                            &tree.nodes[first as usize],
                        );
                        stack[sp] = MeasureFrame {
                            slot: first,
                            constraints: ch_c,
                            ..MeasureFrame::EMPTY
                        };
                        sp += 1;
                    }
                }
                #[cfg(feature = "grid-tracks")]
                NodeKind::Grid if HAS_GRID && tree.layout_extras.grid(slot as usize).is_some() => {
                    let first =
                        first_non_fill.expect("a grid with visible children has a first child");
                    let template = tree
                        .layout_extras
                        .grid_at(slot as usize, inner_max_w)
                        .expect("track grid template");
                    stack[top].enter_track_pass(tree, template, TRACK_INTRINSIC_WIDTH);
                    stack[sp] = stack[top].track_child(tree, first);
                    sp += 1;
                }
                NodeKind::Grid if HAS_GRID => {
                    if let Some(first) = first_visible_child(tree, first_child) {
                        let cols = u32::from(tree.nodes[slot as usize].props.grid_cols().max(1));
                        let cell_w = grid_cell_width(inner_max_w, u32::from(gap), cols);
                        stack[top].phase = 2;
                        stack[top].active_child =
                            SlotLink::from_slot_u16(first).unwrap_or(SlotLink::NONE);
                        let ch_c = child_constraints_grid(
                            cell_w,
                            inner_max_h,
                            &tree.nodes[first as usize],
                        );
                        stack[sp] = MeasureFrame {
                            slot: first,
                            constraints: ch_c,
                            ..MeasureFrame::EMPTY
                        };
                        sp += 1;
                    }
                }
                NodeKind::Root
                | NodeKind::Stack
                | NodeKind::Modal
                | NodeKind::Wrap
                | NodeKind::TabBar
                | NodeKind::CustomContainer => {
                    if let Some(first) = first_visible_child(tree, first_child) {
                        stack[top].phase = 2;
                        stack[top].active_child =
                            SlotLink::from_slot_u16(first).unwrap_or(SlotLink::NONE);
                        let ch_c = child_constraints_stack(
                            stack[top].inner_max_w,
                            stack[top].inner_max_h,
                            &tree.nodes[first as usize],
                        );
                        stack[sp] = MeasureFrame {
                            slot: first,
                            constraints: ch_c,
                            ..MeasureFrame::EMPTY
                        };
                        sp += 1;
                    }
                }
                _ => {
                    sp -= 1;
                }
            }
        } else if stack[top].phase == 1 {
            let Some(prev) = stack[top].active_child.get_u16() else {
                sp -= 1;
                continue;
            };
            let prev_sz = child_outer_size(tree, prev);
            if n_kind == NodeKind::Row {
                stack[top].non_fill_used = stack[top].non_fill_used.saturating_add(prev_sz.width);
                stack[top].cross_max = stack[top].cross_max.max(prev_sz.height);
                #[cfg(feature = "layout-plus")]
                if tree.nodes[slot as usize].props.align_cross() == Align::Baseline {
                    let base =
                        child_baseline_in_outer(tree, prev, Some(measurer)).min(prev_sz.height);
                    let desc = prev_sz.height.saturating_sub(base);
                    stack[top].base_max = stack[top].base_max.max(base);
                    stack[top].descent_max = stack[top].descent_max.max(desc);
                }
            } else {
                stack[top].non_fill_used = stack[top].non_fill_used.saturating_add(prev_sz.height);
                stack[top].cross_max = stack[top].cross_max.max(prev_sz.width);
            }

            let mut next = next_visible_sibling(tree, prev);
            while let Some(nx) = next {
                let cn = &tree.nodes[nx as usize];
                if is_main_fill(n_kind, cn.props.width_len(), cn.props.height_len()).is_none() {
                    break;
                }
                next = next_visible_sibling(tree, nx);
            }

            let width_prop = tree.nodes[slot as usize].props.width_len();
            let height_prop = tree.nodes[slot as usize].props.height_len();
            let align_cross = tree.nodes[slot as usize].props.align_cross();
            let gap = tree.nodes[slot as usize].props.gap;
            let first_child = tree.nodes[slot as usize].first_child;

            if let Some(nx) = next {
                stack[top].active_child = SlotLink::from_slot_u16(nx).unwrap_or(SlotLink::NONE);
                let nx_node = &tree.nodes[nx as usize];
                let gap_total = if n_kind == NodeKind::Row {
                    (stack[top].vis_count.saturating_sub(1) as u32) * (gap as u32)
                } else {
                    vertical_gap_total(tree, first_child, stack[top].vis_count, gap as u32)
                };
                let reserved = stack[top]
                    .non_fill_used
                    .saturating_add(gap_total)
                    .saturating_add(stack[top].fill_min_main);
                let (eff_w, eff_h) = if n_kind == NodeKind::Row
                    && (stack[top].fill_min_main > 0 || stack[top].non_fill_used > 0)
                    && stack[top].inner_max_w < u32::MAX / 8
                    && matches!(nx_node.props.width_len(), Length::Content)
                {
                    (
                        stack[top].inner_max_w.saturating_sub(reserved),
                        stack[top].inner_max_h,
                    )
                } else if n_kind == NodeKind::Column
                    && (stack[top].fill_min_main > 0 || stack[top].non_fill_used > 0)
                    && stack[top].inner_max_h < u32::MAX / 8
                    && matches!(nx_node.props.height_len(), Length::Content)
                {
                    (
                        stack[top].inner_max_w,
                        stack[top].inner_max_h.saturating_sub(reserved),
                    )
                } else {
                    (stack[top].inner_max_w, stack[top].inner_max_h)
                };
                let child_c = child_constraints_flex(
                    n_kind,
                    align_cross,
                    width_prop,
                    height_prop,
                    eff_w,
                    eff_h,
                    nx_node,
                    None,
                );
                stack[sp] = MeasureFrame {
                    slot: nx,
                    constraints: child_c,
                    ..MeasureFrame::EMPTY
                };
                sp += 1;
            } else {
                let first_fill = find_next_fill_child(tree, n_kind, first_child);
                if let Some(ff) = first_fill {
                    let gap_total = if n_kind == NodeKind::Row {
                        (stack[top].vis_count.saturating_sub(1) as u32) * (gap as u32)
                    } else {
                        vertical_gap_total(tree, first_child, stack[top].vis_count, gap as u32)
                    };
                    let avail_main = if n_kind == NodeKind::Row {
                        stack[top].inner_max_w
                    } else {
                        stack[top].inner_max_h
                    };
                    let remaining = avail_main
                        .saturating_sub(stack[top].non_fill_used.saturating_add(gap_total));
                    let w_total = stack[top].total_fill_weight.max(1);
                    let mut rem_left = remaining
                        - distribute_base_sum(tree, n_kind, first_child, remaining, w_total);
                    let cn = &tree.nodes[ff as usize];
                    let weight = is_main_fill(n_kind, cn.props.width_len(), cn.props.height_len())
                        .unwrap_or(1) as u32;
                    let extra = if rem_left > 0 {
                        rem_left -= 1;
                        1
                    } else {
                        0
                    };
                    let share =
                        ((remaining as u64 * weight as u64) / w_total as u64) as u32 + extra;

                    stack[top].phase = 2;
                    stack[top].active_child = SlotLink::from_slot_u16(ff).unwrap_or(SlotLink::NONE);
                    stack[top].remaining_fill = remaining;
                    stack[top].fill_rem_pixels = rem_left;

                    let child_c = child_constraints_flex(
                        n_kind,
                        align_cross,
                        width_prop,
                        height_prop,
                        stack[top].inner_max_w,
                        stack[top].inner_max_h,
                        cn,
                        Some(share),
                    );
                    stack[sp] = MeasureFrame {
                        slot: ff,
                        constraints: child_c,
                        ..MeasureFrame::EMPTY
                    };
                    sp += 1;
                } else {
                    finalize_flex_measure(tree, slot, &stack[top], c);
                    tree.nodes[slot as usize].set_last_measure(c);
                    sp -= 1;
                }
            }
        } else {
            let Some(prev) = stack[top].active_child.get_u16() else {
                sp -= 1;
                continue;
            };
            let prev_sz = child_outer_size(tree, prev);

            match n_kind {
                NodeKind::Row | NodeKind::Column if HAS_FLEX => {
                    if n_kind == NodeKind::Row {
                        stack[top].fill_used = stack[top].fill_used.saturating_add(prev_sz.width);
                        stack[top].cross_max = stack[top].cross_max.max(prev_sz.height);
                        #[cfg(feature = "layout-plus")]
                        if tree.nodes[slot as usize].props.align_cross() == Align::Baseline {
                            let base = child_baseline_in_outer(tree, prev, Some(measurer))
                                .min(prev_sz.height);
                            let desc = prev_sz.height.saturating_sub(base);
                            stack[top].base_max = stack[top].base_max.max(base);
                            stack[top].descent_max = stack[top].descent_max.max(desc);
                        }
                    } else {
                        stack[top].fill_used = stack[top].fill_used.saturating_add(prev_sz.height);
                        stack[top].cross_max = stack[top].cross_max.max(prev_sz.width);
                    }

                    let next_sib = tree.nodes[prev as usize].next_sibling;
                    let next_fill = find_next_fill_child(tree, n_kind, next_sib);
                    if let Some(nf) = next_fill {
                        let w_total = stack[top].total_fill_weight.max(1);
                        let remaining = stack[top].remaining_fill;
                        let width_prop = tree.nodes[slot as usize].props.width_len();
                        let height_prop = tree.nodes[slot as usize].props.height_len();
                        let align_cross = tree.nodes[slot as usize].props.align_cross();
                        let cn = &tree.nodes[nf as usize];
                        let weight =
                            is_main_fill(n_kind, cn.props.width_len(), cn.props.height_len())
                                .unwrap_or(1) as u32;
                        let extra = if stack[top].fill_rem_pixels > 0 {
                            stack[top].fill_rem_pixels -= 1;
                            1
                        } else {
                            0
                        };
                        let share =
                            ((remaining as u64 * weight as u64) / w_total as u64) as u32 + extra;
                        stack[top].active_child =
                            SlotLink::from_slot_u16(nf).unwrap_or(SlotLink::NONE);
                        let child_c = child_constraints_flex(
                            n_kind,
                            align_cross,
                            width_prop,
                            height_prop,
                            stack[top].inner_max_w,
                            stack[top].inner_max_h,
                            cn,
                            Some(share),
                        );
                        stack[sp] = MeasureFrame {
                            slot: nf,
                            constraints: child_c,
                            ..MeasureFrame::EMPTY
                        };
                        sp += 1;
                    } else {
                        finalize_flex_measure(tree, slot, &stack[top], c);
                        tree.nodes[slot as usize].set_last_measure(c);
                        sp -= 1;
                    }
                }
                NodeKind::ScrollY | NodeKind::ScrollX if HAS_SCROLL => {
                    let is_x = n_kind == NodeKind::ScrollX;
                    if is_x {
                        stack[top].non_fill_used =
                            stack[top].non_fill_used.saturating_add(prev_sz.width);
                        stack[top].cross_max = stack[top].cross_max.max(prev_sz.height);
                    } else {
                        stack[top].non_fill_used =
                            stack[top].non_fill_used.saturating_add(prev_sz.height);
                        stack[top].cross_max = stack[top].cross_max.max(prev_sz.width);
                    }
                    let next = next_visible_sibling(tree, prev);
                    if let Some(nx) = next {
                        stack[top].active_child =
                            SlotLink::from_slot_u16(nx).unwrap_or(SlotLink::NONE);
                        let ch_c = child_constraints_scroll_axis(
                            is_x,
                            stack[top].inner_max_w,
                            stack[top].inner_max_h,
                            &tree.nodes[nx as usize],
                        );
                        stack[sp] = MeasureFrame {
                            slot: nx,
                            constraints: ch_c,
                            ..MeasureFrame::EMPTY
                        };
                        sp += 1;
                    } else {
                        let pad_w = tree.nodes[slot as usize].props.padding.horizontal();
                        let pad_h = tree.nodes[slot as usize].props.padding.vertical();
                        let gap = tree.nodes[slot as usize].props.gap;
                        let width_prop = tree.nodes[slot as usize].props.width_len();
                        let height_prop = tree.nodes[slot as usize].props.height_len();
                        let first_child = tree.nodes[slot as usize].first_child;
                        let gap_total = if is_x {
                            (stack[top].vis_count.saturating_sub(1) as u32) * (gap as u32)
                        } else {
                            vertical_gap_total(tree, first_child, stack[top].vis_count, gap as u32)
                        };
                        let content_main = stack[top]
                            .non_fill_used
                            .saturating_add(gap_total)
                            .saturating_add(if is_x { pad_w } else { pad_h });
                        let (w, h) = if is_x {
                            (
                                resolve_axis_size(width_prop, content_main, c.max_w),
                                resolve_axis_size(
                                    height_prop,
                                    stack[top].cross_max.saturating_add(pad_h),
                                    c.max_h,
                                ),
                            )
                        } else {
                            (
                                resolve_axis_size(
                                    width_prop,
                                    stack[top].cross_max.saturating_add(pad_w),
                                    c.max_w,
                                ),
                                resolve_axis_size(height_prop, content_main, c.max_h),
                            )
                        };
                        let clamped = c.clamp_size(Size::new(w, h));
                        tree.nodes[slot as usize].content_height = content_main;
                        tree.nodes[slot as usize].measured_size = clamped;
                        #[cfg(feature = "layout-plus")]
                        apply_node_aspect(tree, slot, c);
                        // Arrangement clamps against the final allocated viewport.
                        tree.nodes[slot as usize].set_last_measure(c);
                        sp -= 1;
                    }
                }
                #[cfg(feature = "grid-tracks")]
                NodeKind::Grid if HAS_GRID && stack[top].phase >= TRACK_INTRINSIC_WIDTH => {
                    let phase = stack[top].phase;
                    if phase != TRACK_FINAL {
                        crate::grid::save_intrinsic(
                            tree,
                            prev,
                            usize::from(phase == TRACK_WRAPPED_HEIGHT),
                            stack[top].track_fill,
                        );
                    }
                    let mut next = next_visible_sibling(tree, prev);
                    if next.is_none() && phase != TRACK_FINAL {
                        let grid = slot as usize;
                        let template = tree
                            .layout_extras
                            .grid_at(grid, stack[top].inner_max_w)
                            .expect("template in track measurement");
                        stack[top].enter_track_pass(tree, template, phase + 1);
                        next = first_visible_child(tree, tree.nodes[grid].first_child);
                    }
                    if let Some(child) = next {
                        stack[sp] = stack[top].track_child(tree, child);
                        sp += 1;
                    } else {
                        #[cfg(feature = "responsive-grid")]
                        if let Some(b) = tree.layout_extras.get(slot as usize).grid_breakpoint
                            && stack[top].inner_max_w >= u32::from(b.min_width)
                        {
                            stack[top].non_fill_used =
                                stack[top].non_fill_used.max(u32::from(b.min_width));
                        }
                        let n = &mut tree.nodes[slot as usize];
                        let w = resolve_axis_size(
                            n.props.width_len(),
                            stack[top]
                                .non_fill_used
                                .saturating_add(n.props.padding.horizontal()),
                            c.max_w,
                        );
                        let h = resolve_axis_size(
                            n.props.height_len(),
                            stack[top]
                                .cross_max
                                .saturating_add(n.props.padding.vertical()),
                            c.max_h,
                        );
                        n.measured_size = c.clamp_size(Size::new(w, h));
                        n.set_last_measure(c);
                        #[cfg(feature = "layout-plus")]
                        apply_node_aspect(tree, slot, c);
                        sp -= 1;
                    }
                }
                NodeKind::Grid if HAS_GRID => {
                    let next = next_visible_sibling(tree, prev);
                    if let Some(nx) = next {
                        let gap = u32::from(tree.nodes[slot as usize].props.gap);
                        let cols = u32::from(tree.nodes[slot as usize].props.grid_cols().max(1));
                        let cell_w = grid_cell_width(stack[top].inner_max_w, gap, cols);
                        stack[top].active_child =
                            SlotLink::from_slot_u16(nx).unwrap_or(SlotLink::NONE);
                        let ch_c = child_constraints_grid(
                            cell_w,
                            stack[top].inner_max_h,
                            &tree.nodes[nx as usize],
                        );
                        stack[sp] = MeasureFrame {
                            slot: nx,
                            constraints: ch_c,
                            ..MeasureFrame::EMPTY
                        };
                        sp += 1;
                    } else {
                        finalize_grid_measure(tree, slot, c, stack[top].inner_max_w);
                        #[cfg(feature = "layout-plus")]
                        apply_node_aspect(tree, slot, c);
                        tree.nodes[slot as usize].set_last_measure(c);
                        sp -= 1;
                    }
                }
                NodeKind::Root
                | NodeKind::Stack
                | NodeKind::Modal
                | NodeKind::Wrap
                | NodeKind::TabBar
                | NodeKind::CustomContainer => {
                    stack[top].non_fill_used = stack[top].non_fill_used.max(prev_sz.width);
                    stack[top].cross_max = stack[top].cross_max.max(prev_sz.height);
                    let next = next_visible_sibling(tree, prev);
                    if let Some(nx) = next {
                        stack[top].active_child =
                            SlotLink::from_slot_u16(nx).unwrap_or(SlotLink::NONE);
                        let ch_c = child_constraints_stack(
                            stack[top].inner_max_w,
                            stack[top].inner_max_h,
                            &tree.nodes[nx as usize],
                        );
                        stack[sp] = MeasureFrame {
                            slot: nx,
                            constraints: ch_c,
                            ..MeasureFrame::EMPTY
                        };
                        sp += 1;
                    } else {
                        match n_kind {
                            NodeKind::TabBar if HAS_TAB_BAR => {
                                let plan =
                                    tabs::BarLayout::measure(tree, slot, stack[top].inner_max_w);
                                let node = &mut tree.nodes[slot as usize];
                                node.measured_size = c.clamp_size(Size::new(
                                    resolve_axis_size(
                                        node.props.width_len(),
                                        plan.width + node.props.padding.horizontal(),
                                        c.max_w,
                                    ),
                                    resolve_axis_size(
                                        node.props.height_len(),
                                        plan.height + node.props.padding.vertical(),
                                        c.max_h,
                                    ),
                                ));
                            }
                            NodeKind::Wrap if HAS_WRAP => {
                                finalize_wrap_measure(tree, slot, c, stack[top].inner_max_w);
                            }
                            NodeKind::CustomContainer if HAS_CUSTOM_CONTAINER => {
                                finalize_custom_measure(
                                    tree,
                                    slot,
                                    c,
                                    Size::new(stack[top].inner_max_w, stack[top].inner_max_h),
                                    measurer,
                                );
                            }
                            _ => {
                                let pad_w = tree.nodes[slot as usize].props.padding.horizontal();
                                let pad_h = tree.nodes[slot as usize].props.padding.vertical();
                                let width_prop = tree.nodes[slot as usize].props.width_len();
                                let height_prop = tree.nodes[slot as usize].props.height_len();
                                let w = resolve_axis_size(
                                    width_prop,
                                    stack[top].non_fill_used.saturating_add(pad_w),
                                    c.max_w,
                                );
                                let h = resolve_axis_size(
                                    height_prop,
                                    stack[top].cross_max.saturating_add(pad_h),
                                    c.max_h,
                                );
                                tree.nodes[slot as usize].measured_size =
                                    c.clamp_size(Size::new(w, h));
                            }
                        }
                        #[cfg(feature = "layout-plus")]
                        apply_node_aspect(tree, slot, c);
                        tree.nodes[slot as usize].set_last_measure(c);
                        sp -= 1;
                    }
                }
                _ => {
                    sp -= 1;
                }
            }
        }
    }

    measured_count
}

fn find_next_fill_child(
    tree: &RetainedTree,
    parent_kind: NodeKind,
    first: SlotLink,
) -> Option<u16> {
    let mut ch = first_visible_child(tree, first);
    while let Some(idx) = ch {
        let cn = &tree.nodes[idx as usize];
        if is_main_fill(parent_kind, cn.props.width_len(), cn.props.height_len()).is_some() {
            return Some(idx);
        }
        ch = next_visible_sibling(tree, idx);
    }
    None
}

fn distribute_base_sum(
    tree: &RetainedTree,
    parent_kind: NodeKind,
    first_child: SlotLink,
    remaining: u32,
    w_total: u32,
) -> u32 {
    let mut sum = 0u32;
    let mut ch = first_visible_child(tree, first_child);
    while let Some(idx) = ch {
        let cn = &tree.nodes[idx as usize];
        if let Some(w) = is_main_fill(parent_kind, cn.props.width_len(), cn.props.height_len()) {
            sum += ((remaining as u64 * w as u64) / w_total as u64) as u32;
        }
        ch = next_visible_sibling(tree, idx);
    }
    sum
}

#[allow(clippy::too_many_arguments)]
fn child_constraints_flex(
    parent_kind: NodeKind,
    parent_align: Align,
    parent_w: Length,
    parent_h: Length,
    inner_max_w: u32,
    inner_max_h: u32,
    child: &crate::node::RetainedNode,
    fill_share: Option<u32>,
) -> Constraints {
    if parent_kind == NodeKind::Row {
        let (min_w, max_w) = match fill_share {
            Some(s) => (s, s),
            None => (0, inner_max_w),
        };
        let parent_cross_fixed = !matches!(parent_h, Length::Content);
        let stretch_cross =
            parent_align == Align::Stretch || matches!(child.props.height_len(), Length::Fill(_));
        let (min_h, max_h) = if stretch_cross && parent_cross_fixed {
            (inner_max_h, inner_max_h)
        } else {
            (0, inner_max_h)
        };
        Constraints {
            min_w,
            max_w,
            min_h,
            max_h,
        }
    } else {
        let (min_h, max_h) = match fill_share {
            Some(s) => (s, s),
            None => (0, inner_max_h),
        };
        let parent_cross_fixed = !matches!(parent_w, Length::Content);
        let stretch_cross =
            parent_align == Align::Stretch || matches!(child.props.width_len(), Length::Fill(_));
        let (min_w, max_w) = if stretch_cross && parent_cross_fixed {
            (inner_max_w, inner_max_w)
        } else {
            (0, inner_max_w)
        };
        Constraints {
            min_w,
            max_w,
            min_h,
            max_h,
        }
    }
}

fn apply_extra_to_constraints(
    c: Constraints,
    extra: crate::part_style::LayoutExtra,
) -> Constraints {
    let mh = extra.margin.horizontal();
    let mv = extra.margin.vertical();
    let mut min_w = c.min_w.saturating_sub(mh);
    let mut max_w = c.max_w.saturating_sub(mh);
    let mut min_h = c.min_h.saturating_sub(mv);
    let mut max_h = c.max_h.saturating_sub(mv);
    if extra.max_w > 0 {
        max_w = max_w.min(u32::from(extra.max_w));
    }
    if extra.max_h > 0 {
        max_h = max_h.min(u32::from(extra.max_h));
    }
    if extra.min_w > 0 {
        min_w = min_w.max(u32::from(extra.min_w)).min(max_w);
    } else {
        min_w = min_w.min(max_w);
    }
    if extra.min_h > 0 {
        min_h = min_h.max(u32::from(extra.min_h)).min(max_h);
    } else {
        min_h = min_h.min(max_h);
    }
    Constraints {
        min_w,
        max_w,
        min_h,
        max_h,
    }
}

#[inline]
fn flow_scale_y_permille(tree: &RetainedTree, slot: u16) -> u32 {
    #[cfg(feature = "layout-plus")]
    {
        1000u32.saturating_sub(u32::from(tree.layout_extras.collapse_y(slot as usize)))
    }
    #[cfg(not(feature = "layout-plus"))]
    {
        let _ = (tree, slot);
        1000
    }
}

#[inline]
fn vertical_gap_after(tree: &RetainedTree, ch: u16, gap: u32) -> u32 {
    if gap == 0 {
        return 0;
    }
    let Some(nx) = next_visible_sibling(tree, ch) else {
        return 0;
    };
    #[cfg(feature = "layout-plus")]
    {
        let s_ch = flow_scale_y_permille(tree, ch);
        let s_nx = if next_visible_sibling(tree, nx).is_none() {
            flow_scale_y_permille(tree, nx)
        } else {
            1000
        };
        if s_ch >= 1000 && s_nx >= 1000 {
            return gap;
        }
        ((u64::from(gap) * u64::from(s_ch) * u64::from(s_nx) + 500_000) / 1_000_000) as u32
    }
    #[cfg(not(feature = "layout-plus"))]
    {
        let _ = nx;
        gap
    }
}

#[inline]
fn vertical_gap_total(tree: &RetainedTree, first_child: SlotLink, vis_count: u16, gap: u32) -> u32 {
    if gap == 0 || vis_count <= 1 {
        return 0;
    }
    #[cfg(feature = "layout-plus")]
    {
        let mut sum = 0u32;
        let mut ch = first_visible_child(tree, first_child);
        while let Some(idx) = ch {
            sum = sum.saturating_add(vertical_gap_after(tree, idx, gap));
            ch = next_visible_sibling(tree, idx);
        }
        sum
    }
    #[cfg(not(feature = "layout-plus"))]
    {
        let _ = (tree, first_child);
        (vis_count.saturating_sub(1) as u32) * gap
    }
}

#[inline]
fn child_outer_size(tree: &RetainedTree, slot: u16) -> Size {
    let n = &tree.nodes[slot as usize];
    let m = tree.layout_extras.get(slot as usize).margin;
    let raw_h = n.measured_size.height.saturating_add(m.vertical());
    let scale_y = flow_scale_y_permille(tree, slot);
    let outer_h = if scale_y >= 1000 {
        raw_h
    } else {
        ((u64::from(raw_h) * u64::from(scale_y) + 500) / 1000) as u32
    };
    Size::new(
        n.measured_size.width.saturating_add(m.horizontal()),
        outer_h,
    )
}

#[inline]
fn grid_cell_width(inner_max_w: u32, gap: u32, cols: u32) -> u32 {
    let c = cols.max(1);
    let gap_total = gap.saturating_mul(c.saturating_sub(1));
    inner_max_w.saturating_sub(gap_total) / c
}

fn child_constraints_scroll_axis(
    horizontal: bool,
    inner_max_w: u32,
    inner_max_h: u32,
    child: &crate::node::RetainedNode,
) -> Constraints {
    if horizontal {
        let stretch = matches!(child.props.height_len(), Length::Fill(_));
        Constraints {
            min_w: 0,
            max_w: u32::MAX / 4,
            min_h: if stretch { inner_max_h } else { 0 },
            max_h: inner_max_h,
        }
    } else {
        let min_w = if matches!(child.props.width_len(), Length::Fill(_)) {
            inner_max_w
        } else {
            0
        };
        Constraints {
            min_w,
            max_w: inner_max_w,
            min_h: 0,
            max_h: u32::MAX / 4,
        }
    }
}

fn child_constraints_grid(
    cell_w: u32,
    inner_max_h: u32,
    child: &crate::node::RetainedNode,
) -> Constraints {
    let min_w = if matches!(child.props.width_len(), Length::Fill(_)) {
        cell_w
    } else {
        0
    };
    Constraints {
        min_w,
        max_w: cell_w,
        min_h: 0,
        max_h: inner_max_h,
    }
}

fn child_constraints_stack(
    inner_max_w: u32,
    inner_max_h: u32,
    child: &crate::node::RetainedNode,
) -> Constraints {
    Constraints {
        min_w: if matches!(child.props.width_len(), Length::Fill(_)) {
            inner_max_w
        } else {
            0
        },
        max_w: inner_max_w,
        min_h: if matches!(child.props.height_len(), Length::Fill(_)) {
            inner_max_h
        } else {
            0
        },
        max_h: inner_max_h,
    }
}

use crate::capacity::MAX_CUSTOM_CHILDREN;

#[inline(never)]
fn finalize_wrap_measure(tree: &mut RetainedTree, slot: u16, c: Constraints, inner_max_w: u32) {
    let n = &tree.nodes[slot as usize];
    let gap_h = u32::from(n.props.gap);
    let row_gap = if n.props.line_spacing > 0 {
        n.props.line_spacing as u32
    } else {
        gap_h
    };
    let pad_w = n.props.padding.horizontal();
    let pad_h = n.props.padding.vertical();
    let width_prop = n.props.width_len();
    let height_prop = n.props.height_len();
    let mut row_w = 0u32;
    let mut row_h = 0u32;
    let mut max_row_w = 0u32;
    let mut total_h = 0u32;
    let mut ch = first_visible_child(tree, n.first_child);
    while let Some(idx) = ch {
        let cs = child_outer_size(tree, idx);
        if row_w > 0 && row_w.saturating_add(gap_h).saturating_add(cs.width) > inner_max_w {
            max_row_w = max_row_w.max(row_w);
            total_h = total_h.saturating_add(row_h).saturating_add(row_gap);
            row_w = cs.width;
            row_h = cs.height;
        } else {
            row_w = if row_w > 0 {
                row_w.saturating_add(gap_h).saturating_add(cs.width)
            } else {
                cs.width
            };
            row_h = row_h.max(cs.height);
        }
        ch = next_visible_sibling(tree, idx);
    }
    max_row_w = max_row_w.max(row_w);
    total_h = total_h.saturating_add(row_h);
    let w = resolve_axis_size(width_prop, max_row_w.saturating_add(pad_w), c.max_w);
    let h = resolve_axis_size(height_prop, total_h.saturating_add(pad_h), c.max_h);
    tree.nodes[slot as usize].measured_size = c.clamp_size(Size::new(w, h));
}

#[inline(never)]
fn finalize_grid_measure(tree: &mut RetainedTree, slot: u16, c: Constraints, inner_max_w: u32) {
    let n = &tree.nodes[slot as usize];
    let cols = usize::from(n.props.grid_cols().max(1));
    let col_gap = u32::from(n.props.gap);
    let row_gap = if n.props.line_spacing > 0 {
        n.props.line_spacing as u32
    } else {
        col_gap
    };
    let pad_w = n.props.padding.horizontal();
    let pad_h = n.props.padding.vertical();
    let width_prop = n.props.width_len();
    let height_prop = n.props.height_len();
    let cell_w = grid_cell_width(inner_max_w, col_gap, cols as u32);

    let mut col = 0usize;
    let mut vis_count = 0usize;
    let mut row_h = 0u32;
    let mut total_h = 0u32;
    let mut rows = 0u32;
    let mut ch = first_visible_child(tree, n.first_child);
    while let Some(idx) = ch {
        let cs = child_outer_size(tree, idx);
        if col == 0 {
            if rows > 0 {
                total_h = total_h.saturating_add(row_gap);
            }
            rows += 1;
            row_h = 0;
        }
        row_h = row_h.max(cs.height);
        col += 1;
        vis_count += 1;
        if col == cols {
            total_h = total_h.saturating_add(row_h);
            row_h = 0;
            col = 0;
        }
        ch = next_visible_sibling(tree, idx);
    }
    if col > 0 {
        total_h = total_h.saturating_add(row_h);
    }
    let used_cols = vis_count.min(cols) as u32;
    let content_w = if used_cols == 0 {
        0
    } else {
        used_cols
            .saturating_mul(cell_w)
            .saturating_add(col_gap.saturating_mul(used_cols.saturating_sub(1)))
    };
    let w = resolve_axis_size(width_prop, content_w.saturating_add(pad_w), c.max_w);
    let h = resolve_axis_size(height_prop, total_h.saturating_add(pad_h), c.max_h);
    tree.nodes[slot as usize].measured_size = c.clamp_size(Size::new(w, h));
}

#[inline(never)]
fn finalize_custom_measure<M: TextMeasurer>(
    tree: &mut RetainedTree,
    slot: u16,
    c: Constraints,
    avail: Size,
    measurer: &M,
) {
    let mut child_sizes = [Size::zero(); MAX_CUSTOM_CHILDREN];
    let mut out_rects = [Rect::ZERO; MAX_CUSTOM_CHILDREN];
    let mut count = 0usize;
    let first_child = tree.nodes[slot as usize].first_child;
    let key = tree.nodes[slot as usize].key;
    let pad_w = tree.nodes[slot as usize].props.padding.horizontal();
    let pad_h = tree.nodes[slot as usize].props.padding.vertical();
    let width_prop = tree.nodes[slot as usize].props.width_len();
    let height_prop = tree.nodes[slot as usize].props.height_len();
    let mut ch = first_visible_child(tree, first_child);
    while let Some(idx) = ch {
        if count < MAX_CUSTOM_CHILDREN {
            child_sizes[count] = tree.nodes[idx as usize].measured_size;
            count += 1;
        }
        ch = next_visible_sibling(tree, idx);
    }
    let content_sz = {
        let part = tree.part_styles.get(usize::from(slot));
        if let Some(layout_fn) =
            crate::part_style::effective_behavior(&tree.nodes[slot as usize].props, &part)
                .and_then(|b| b.layout)
        {
            tree.with_props(usize::from(slot), |props| {
                layout_fn(props, &child_sizes[..count], avail, &mut out_rects[..count])
            })
        } else {
            measurer.layout_custom(key, &child_sizes[..count], avail, &mut out_rects[..count])
        }
    };
    let w = resolve_axis_size(width_prop, content_sz.width.saturating_add(pad_w), c.max_w);
    let h = resolve_axis_size(
        height_prop,
        content_sz.height.saturating_add(pad_h),
        c.max_h,
    );
    tree.nodes[slot as usize].measured_size = c.clamp_size(Size::new(w, h));
}

#[inline(never)]
fn arrange_custom_children(
    tree: &mut RetainedTree,
    slot: u16,
    prev_rect: Rect,
    content: Rect,
    measurer: Option<&dyn TextMeasurer>,
) -> bool {
    let first_child = tree.nodes[slot as usize].first_child;
    let behavior_layout = {
        let part = tree.part_styles.get(usize::from(slot));
        crate::part_style::effective_behavior(&tree.nodes[slot as usize].props, &part)
            .and_then(|b| b.layout)
    };
    if measurer.is_none() && behavior_layout.is_none() {
        let padding = tree.nodes[slot as usize].props.padding;
        let dx = content.x - prev_rect.x - padding.left as i32;
        let dy = content.y - prev_rect.y - padding.top as i32;
        let mut ch = first_visible_child(tree, first_child);
        while let Some(idx) = ch {
            tree.nodes[idx as usize].ink_rect =
                tree.nodes[idx as usize].layout_rect.translate(dx, dy);
            ch = next_visible_sibling(tree, idx);
        }
        return true;
    }
    let mut child_sizes = [Size::zero(); MAX_CUSTOM_CHILDREN];
    let mut out_rects = [Rect::ZERO; MAX_CUSTOM_CHILDREN];
    let mut child_slots = [0u16; MAX_CUSTOM_CHILDREN];
    let mut count = 0usize;
    let key = tree.nodes[slot as usize].key;
    let mut ch = first_visible_child(tree, first_child);
    while let Some(idx) = ch {
        if count < MAX_CUSTOM_CHILDREN {
            child_sizes[count] = tree.nodes[idx as usize].measured_size;
            child_slots[count] = idx;
            count += 1;
        }
        ch = next_visible_sibling(tree, idx);
    }
    if let Some(layout_fn) = behavior_layout {
        tree.with_props(usize::from(slot), |props| {
            layout_fn(
                props,
                &child_sizes[..count],
                content.size(),
                &mut out_rects[..count],
            )
        });
    } else if let Some(m) = measurer {
        let _ = m.layout_custom(
            key,
            &child_sizes[..count],
            content.size(),
            &mut out_rects[..count],
        );
    }
    for i in 0..count {
        tree.nodes[child_slots[i] as usize].ink_rect = out_rects[i].translate(content.x, content.y);
    }
    false
}

fn stack_child_origin(
    content: Rect,
    cw: u32,
    ch: u32,
    is_modal: bool,
    parent_align: Align,
    child_align: StackAlign,
    rtl: bool,
) -> (i32, i32) {
    if is_modal && child_align == StackAlign::TopStart {
        return (
            content.x + ((content.w.saturating_sub(cw)) / 2) as i32,
            content.y + ((content.h.saturating_sub(ch)) / 2) as i32,
        );
    }
    if child_align == StackAlign::TopStart {
        let phys_align = if rtl {
            match parent_align {
                Align::Start => Align::End,
                Align::End => Align::Start,
                other => other,
            }
        } else {
            parent_align
        };
        let ax = match phys_align {
            Align::Center => content.x + ((content.w.saturating_sub(cw)) / 2) as i32,
            Align::End => content.x + content.w.saturating_sub(cw) as i32,
            _ => content.x,
        };
        (ax, content.y)
    } else {
        let eff_align = if rtl {
            match child_align {
                StackAlign::TopStart => StackAlign::TopEnd,
                StackAlign::TopEnd => StackAlign::TopStart,
                StackAlign::CenterStart => StackAlign::CenterEnd,
                StackAlign::CenterEnd => StackAlign::CenterStart,
                StackAlign::BottomStart => StackAlign::BottomEnd,
                StackAlign::BottomEnd => StackAlign::BottomStart,
                other => other,
            }
        } else {
            child_align
        };
        let x = match eff_align {
            StackAlign::TopStart | StackAlign::CenterStart | StackAlign::BottomStart => content.x,
            StackAlign::TopCenter | StackAlign::Center | StackAlign::BottomCenter => {
                content.x + ((content.w as i32 - cw as i32) / 2)
            }
            StackAlign::TopEnd | StackAlign::CenterEnd | StackAlign::BottomEnd => {
                content.x + (content.w as i32 - cw as i32)
            }
        };
        let y = match eff_align {
            StackAlign::TopStart | StackAlign::TopCenter | StackAlign::TopEnd => content.y,
            StackAlign::CenterStart | StackAlign::Center | StackAlign::CenterEnd => {
                content.y + ((content.h as i32 - ch as i32) / 2)
            }
            StackAlign::BottomStart | StackAlign::BottomCenter | StackAlign::BottomEnd => {
                content.y + (content.h as i32 - ch as i32)
            }
        };
        (x, y)
    }
}

fn finalize_flex_measure(tree: &mut RetainedTree, slot: u16, frame: &MeasureFrame, c: Constraints) {
    let n = &tree.nodes[slot as usize];
    let pad_w = n.props.padding.horizontal();
    let pad_h = n.props.padding.vertical();
    let gap_total = if n.kind == NodeKind::Row {
        (frame.vis_count.saturating_sub(1) as u32) * (n.props.gap as u32)
    } else {
        vertical_gap_total(tree, n.first_child, frame.vis_count, n.props.gap as u32)
    };
    let main_content = frame
        .non_fill_used
        .saturating_add(frame.fill_used)
        .saturating_add(gap_total);

    let row_cross_content = {
        #[cfg(feature = "layout-plus")]
        if n.props.align_cross() == Align::Baseline {
            frame
                .cross_max
                .max(frame.base_max.saturating_add(frame.descent_max))
        } else {
            frame.cross_max
        }
        #[cfg(not(feature = "layout-plus"))]
        {
            frame.cross_max
        }
    };

    let (w, h) = if n.kind == NodeKind::Row {
        (
            resolve_axis_size(
                n.props.width_len(),
                main_content.saturating_add(pad_w),
                c.max_w,
            ),
            resolve_axis_size(
                n.props.height_len(),
                row_cross_content.saturating_add(pad_h),
                c.max_h,
            ),
        )
    } else {
        (
            resolve_axis_size(
                n.props.width_len(),
                frame.cross_max.saturating_add(pad_w),
                c.max_w,
            ),
            resolve_axis_size(
                n.props.height_len(),
                main_content.saturating_add(pad_h),
                c.max_h,
            ),
        )
    };
    tree.nodes[slot as usize].measured_size = c.clamp_size(Size::new(w, h));
    #[cfg(feature = "layout-plus")]
    apply_node_aspect(tree, slot, c);
}

#[derive(Copy, Clone)]
struct ArrangeDepthFrame {
    slot: u16,
    phase: u8,
    is_modal: bool,
    custom_shifted: bool,
    next_child: SlotLink,
    rect_or_content: Rect,
    clip: Rect,
    hard_clip: Rect,
    cursor: i64,
    remaining: u32,
    w_total: u32,
    rem_left: u32,
    extra_gap: u16,
    extra_gap_rem: u16,
    grid_cols: u8,
    grid_col: u8,
    grid_row_h: u16,
    #[cfg(feature = "layout-plus")]
    row_baseline: u32,
}

impl ArrangeDepthFrame {
    const EMPTY: Self = Self {
        slot: 0,
        phase: 0,
        is_modal: false,
        custom_shifted: false,
        next_child: SlotLink::NONE,
        rect_or_content: Rect::ZERO,
        clip: Rect::ZERO,
        hard_clip: Rect::ZERO,
        cursor: 0,
        remaining: 0,
        w_total: 1,
        rem_left: 0,
        extra_gap: 0,
        extra_gap_rem: 0,
        grid_cols: 1,
        grid_col: 0,
        grid_row_h: 0,
        #[cfg(feature = "layout-plus")]
        row_baseline: 0,
    };
}

#[inline(never)]
fn arrange_iterative(
    tree: &mut RetainedTree,
    start_slot: u16,
    start_rect: Rect,
    start_clip: Rect,
    screen: Rect,
    measurer: Option<&dyn TextMeasurer>,
    revealed_tab_bars: crate::capacity::NodeMask,
) {
    let mut stack = [ArrangeDepthFrame::EMPTY; MAX_DEPTH + 2];
    let mut sp = 0usize;

    stack[sp] = ArrangeDepthFrame {
        slot: start_slot,
        phase: 0,
        rect_or_content: start_rect,
        clip: start_clip,
        hard_clip: start_clip,
        ..ArrangeDepthFrame::EMPTY
    };
    sp += 1;

    while sp > 0 {
        let top = sp - 1;
        let frame = stack[top];
        let slot = frame.slot;

        if frame.phase == 0 {
            let occupied = tree.nodes[slot as usize].occupied;
            let visible = tree.nodes[slot as usize].props.visible();
            if !occupied || !visible {
                let n = &mut tree.nodes[slot as usize];
                n.layout_rect = Rect::ZERO;
                n.ink_rect = Rect::ZERO;
                n.clip_rect = Rect::ZERO;
                n.visible_rect = Rect::ZERO;
                sp -= 1;
                continue;
            }

            let kind = tree.nodes[slot as usize].kind.layout_kind();
            let prev_rect = tree.nodes[slot as usize].layout_rect;
            let prev_content_h = tree.nodes[slot as usize].content_height;
            let rect = frame.rect_or_content;
            let style = tree.pools.effects.get(slot as usize);
            let has_transform_layer = style
                .layer()
                .is_some_and(|l| l.scale_permille != 1000 || l.projection.0 != 0);
            let has_mask_clip = style
                .composition
                .is_some_and(|c| !matches!(c.mask, crate::composition::Mask::Opaque))
                || {
                    #[cfg(feature = "surfaces")]
                    {
                        style.reveal.is_some()
                    }
                    #[cfg(not(feature = "surfaces"))]
                    {
                        false
                    }
                };
            let own_clip = match kind {
                NodeKind::Root | NodeKind::Modal => screen,
                NodeKind::ScrollY | NodeKind::ScrollX => frame.clip.intersect(rect),
                _ if tree.nodes[slot as usize].props.unbounded_clip() => frame.hard_clip,
                _ => frame.clip,
            };

            let padding = tree.nodes[slot as usize].props.padding;
            let border_width = tree.nodes[slot as usize].props.border_width as u32;
            let first_child = tree.nodes[slot as usize].first_child;
            let gap = tree.nodes[slot as usize].props.gap;

            {
                let part = tree.pools.part_styles.get(slot as usize);
                #[cfg(feature = "interactions")]
                let paint_overflow = tree.pools.layout_extras.paint_overflow(slot as usize);
                #[cfg(not(feature = "interactions"))]
                let paint_overflow = 0u8;
                let n = &mut tree.nodes[slot as usize];
                n.layout_rect = rect;
                n.clip_rect = own_clip;
                refresh_node_ink_rect_with(
                    n,
                    tree.text_geometry.get(slot as usize),
                    part,
                    &style,
                    paint_overflow,
                );
            }

            if !kind.is_container() {
                sp -= 1;
                continue;
            }

            let inner_box = rect.inset(border_width, border_width, border_width, border_width);
            let (child_clip, child_hard_clip) = if has_transform_layer {
                (inner_box, inner_box)
            } else if matches!(kind, NodeKind::Root | NodeKind::Modal) {
                if tree.nodes[slot as usize].props.clip_children() || has_mask_clip {
                    let c = screen.intersect(inner_box);
                    (c, c)
                } else {
                    (screen, screen)
                }
            } else if matches!(
                kind,
                NodeKind::ScrollY | NodeKind::ScrollX | NodeKind::TabBar
            ) || tree.nodes[slot as usize].props.clip_children()
                || has_mask_clip
            {
                let c = own_clip.intersect(inner_box);
                (c, c)
            } else {
                (own_clip.intersect(inner_box), frame.hard_clip)
            };
            let content = rect.inset(
                padding.left as u32,
                padding.top as u32,
                padding.right as u32,
                padding.bottom as u32,
            );

            match kind {
                NodeKind::Row | NodeKind::Column => {
                    let is_row = kind == NodeKind::Row;
                    let mut vis_count = 0u16;
                    let mut non_fill_sum = 0u32;
                    let mut total_weight = 0u32;

                    let mut ch = first_visible_child(tree, first_child);
                    while let Some(ch_idx) = ch {
                        vis_count += 1;
                        let cn = &tree.nodes[ch_idx as usize];
                        if let Some(w) =
                            is_main_fill(kind, cn.props.width_len(), cn.props.height_len())
                        {
                            total_weight += w as u32;
                        } else {
                            let outer = child_outer_size(tree, ch_idx);
                            non_fill_sum = non_fill_sum.saturating_add(if is_row {
                                outer.width
                            } else {
                                outer.height
                            });
                        }
                        ch = next_visible_sibling(tree, ch_idx);
                    }

                    let gap_total = if is_row {
                        (vis_count.saturating_sub(1) as u32) * (gap as u32)
                    } else {
                        vertical_gap_total(tree, first_child, vis_count, gap as u32)
                    };
                    let avail_main = if is_row { content.w } else { content.h };
                    let remaining =
                        avail_main.saturating_sub(non_fill_sum.saturating_add(gap_total));
                    let w_total = total_weight.max(1);
                    let rem_left = if total_weight > 0 {
                        remaining - distribute_base_sum(tree, kind, first_child, remaining, w_total)
                    } else {
                        0
                    };
                    let (justify_cursor, extra_gap, extra_gap_rem) =
                        if total_weight == 0 && vis_count > 0 && remaining > 0 {
                            let cnt = vis_count as u32;
                            match tree.nodes[slot as usize].props.justify() {
                                Justify::Start => (0i64, 0u16, 0u16),
                                Justify::Center => ((remaining / 2) as i64, 0, 0),
                                Justify::End => (remaining as i64, 0, 0),
                                Justify::SpaceBetween => {
                                    if cnt > 1 {
                                        let gaps = cnt - 1;
                                        (
                                            0,
                                            (remaining / gaps).min(u16::MAX as u32) as u16,
                                            (remaining % gaps).min(u16::MAX as u32) as u16,
                                        )
                                    } else {
                                        (0, 0, 0)
                                    }
                                }
                                Justify::SpaceAround => {
                                    let unit = remaining / cnt;
                                    let rem = remaining % cnt;
                                    (
                                        (unit / 2) as i64,
                                        unit.min(u16::MAX as u32) as u16,
                                        rem.min(u16::MAX as u32) as u16,
                                    )
                                }
                                Justify::SpaceEvenly => {
                                    let gaps = cnt + 1;
                                    let unit = remaining / gaps;
                                    let rem = remaining % gaps;
                                    let lead = u32::from(rem > 0);
                                    (
                                        (unit + lead) as i64,
                                        unit.min(u16::MAX as u32) as u16,
                                        rem.saturating_sub(lead).min(u16::MAX as u32) as u16,
                                    )
                                }
                            }
                        } else {
                            (0i64, 0u16, 0u16)
                        };

                    #[cfg(feature = "layout-plus")]
                    let row_baseline = if is_row
                        && tree.nodes[slot as usize].props.align_cross() == Align::Baseline
                    {
                        let mut base_max = 0u32;
                        let mut bch = first_visible_child(tree, first_child);
                        while let Some(b_idx) = bch {
                            let outer = child_outer_size(tree, b_idx);
                            let cb =
                                child_baseline_in_outer(tree, b_idx, measurer).min(outer.height);
                            base_max = base_max.max(cb);
                            bch = next_visible_sibling(tree, b_idx);
                        }
                        base_max
                    } else {
                        0
                    };

                    let rtl = tree.nodes[slot as usize].props.is_rtl();
                    stack[top].phase = 1;
                    stack[top].next_child = first_visible_child(tree, first_child)
                        .and_then(SlotLink::from_slot_u16)
                        .unwrap_or(SlotLink::NONE);
                    stack[top].rect_or_content = content;
                    stack[top].clip = child_clip;
                    stack[top].hard_clip = child_hard_clip;
                    stack[top].cursor = if is_row && rtl {
                        content.w as i64 - justify_cursor
                    } else {
                        justify_cursor
                    };
                    stack[top].remaining = remaining;
                    stack[top].w_total = w_total;
                    stack[top].rem_left = rem_left;
                    stack[top].extra_gap = extra_gap;
                    stack[top].extra_gap_rem = extra_gap_rem;
                    #[cfg(feature = "layout-plus")]
                    {
                        stack[top].row_baseline = row_baseline;
                    }
                }
                NodeKind::ScrollY | NodeKind::ScrollX if HAS_SCROLL => {
                    let is_x = kind == NodeKind::ScrollX;
                    let mut total_main = if is_x {
                        padding.horizontal()
                    } else {
                        padding.vertical()
                    };
                    let mut vis_count = 0u16;
                    let mut ch = first_visible_child(tree, first_child);
                    while let Some(ch_idx) = ch {
                        vis_count += 1;
                        let outer = child_outer_size(tree, ch_idx);
                        total_main = total_main.saturating_add(if is_x {
                            outer.width
                        } else {
                            outer.height
                        });
                        ch = next_visible_sibling(tree, ch_idx);
                    }
                    let gap_total = if is_x {
                        (vis_count.saturating_sub(1) as u32) * (gap as u32)
                    } else {
                        vertical_gap_total(tree, first_child, vis_count, gap as u32)
                    };
                    total_main = total_main.saturating_add(gap_total);
                    tree.nodes[slot as usize].content_height = total_main;
                    let max_scroll = tree.nodes[slot as usize].scroll_limit().unwrap_or(0);
                    let bounce = tree.nodes[slot as usize]
                        .props
                        .scroll_policy()
                        .map_or(0, |p| i32::from(p.bounce_px));
                    let scroll_off = if measurer.is_none() {
                        tree.nodes[slot as usize]
                            .scroll_y
                            .clamp(-65535, max_scroll.saturating_add(65535))
                    } else {
                        tree.nodes[slot as usize]
                            .scroll_y
                            .clamp(-bounce, max_scroll.saturating_add(bounce))
                    };
                    tree.nodes[slot as usize].scroll_y = scroll_off;

                    let rtl = tree.nodes[slot as usize].props.is_rtl();
                    stack[top].phase = 1;
                    stack[top].next_child = first_visible_child(tree, first_child)
                        .and_then(SlotLink::from_slot_u16)
                        .unwrap_or(SlotLink::NONE);
                    stack[top].rect_or_content = content;
                    stack[top].clip = child_clip;
                    stack[top].hard_clip = child_hard_clip;
                    stack[top].cursor = if is_x {
                        if rtl {
                            content.x as i64 + content.w as i64 + scroll_off as i64
                        } else {
                            content.x as i64 - scroll_off as i64
                        }
                    } else {
                        content.y as i64 - scroll_off as i64
                    };
                }
                NodeKind::Grid if HAS_GRID => {
                    stack[top].phase = 1;
                    stack[top].next_child = first_visible_child(tree, first_child)
                        .and_then(SlotLink::from_slot_u16)
                        .unwrap_or(SlotLink::NONE);
                    stack[top].rect_or_content = content;
                    stack[top].clip = child_clip;
                    stack[top].hard_clip = child_hard_clip;
                    stack[top].cursor = 0;
                    #[cfg(feature = "grid-tracks")]
                    if let Some(template) = tree.layout_extras.grid_at(slot as usize, content.w) {
                        crate::grid::arrange(tree, slot as usize, template, content);
                    }
                    stack[top].grid_cols = tree.nodes[slot as usize].props.grid_cols().max(1);
                    stack[top].grid_col = 0;
                    stack[top].grid_row_h = 0;
                }
                NodeKind::Root | NodeKind::Stack | NodeKind::Modal => {
                    stack[top].phase = 1;
                    stack[top].is_modal = kind == NodeKind::Modal;
                    stack[top].next_child = first_visible_child(tree, first_child)
                        .and_then(SlotLink::from_slot_u16)
                        .unwrap_or(SlotLink::NONE);
                    stack[top].rect_or_content = content;
                    stack[top].clip = child_clip;
                    stack[top].hard_clip = child_hard_clip;
                }
                NodeKind::Wrap if HAS_WRAP => {
                    stack[top].phase = 1;
                    stack[top].next_child = first_visible_child(tree, first_child)
                        .and_then(SlotLink::from_slot_u16)
                        .unwrap_or(SlotLink::NONE);
                    stack[top].rect_or_content = content;
                    stack[top].clip = child_clip;
                    stack[top].hard_clip = child_hard_clip;
                    stack[top].cursor = 0;
                    stack[top].remaining = 0;
                    stack[top].w_total = 0;
                }
                NodeKind::TabBar if HAS_TAB_BAR => {
                    let plan = tabs::BarLayout::measure(tree, slot, content.w);
                    let prev_overflow = prev_content_h.saturating_sub(prev_rect.w);
                    let force_reveal =
                        prev_rect.w != rect.w || revealed_tab_bars.get(slot as usize);
                    plan.arrange(tree, slot, content, child_clip, force_reveal, prev_overflow);
                    stack[top].phase = 1;
                    stack[top].next_child = first_visible_child(tree, first_child)
                        .and_then(SlotLink::from_slot_u16)
                        .unwrap_or(SlotLink::NONE);
                    stack[top].rect_or_content = content;
                    stack[top].clip = child_clip;
                    stack[top].hard_clip = child_hard_clip;
                }
                NodeKind::CustomContainer if HAS_CUSTOM_CONTAINER => {
                    let shifted = arrange_custom_children(tree, slot, prev_rect, content, measurer);
                    stack[top].phase = 1;
                    stack[top].custom_shifted = shifted;
                    stack[top].next_child = first_visible_child(tree, first_child)
                        .and_then(SlotLink::from_slot_u16)
                        .unwrap_or(SlotLink::NONE);
                    stack[top].rect_or_content = content;
                    stack[top].clip = child_clip;
                    stack[top].hard_clip = child_hard_clip;
                }
                _ => {
                    sp -= 1;
                }
            }
        } else {
            let Some(ch) = frame.next_child.get_u16() else {
                sp -= 1;
                continue;
            };
            stack[top].next_child = next_visible_sibling(tree, ch)
                .and_then(SlotLink::from_slot_u16)
                .unwrap_or(SlotLink::NONE);

            let kind = tree.nodes[slot as usize].kind.layout_kind();
            let align_cross = tree.nodes[slot as usize].props.align_cross();
            let rtl = tree.nodes[slot as usize].props.is_rtl();
            let gap = tree.nodes[slot as usize].props.gap as i64;
            let content = frame.rect_or_content;
            let child_clip = frame.clip;

            let child_rect = match kind {
                NodeKind::Row | NodeKind::Column if HAS_FLEX => {
                    let is_row = kind == NodeKind::Row;
                    let cn = &tree.nodes[ch as usize];
                    let m = tree.layout_extras.get(ch as usize).margin;
                    let (m_main, m_cross) = if is_row {
                        (m.horizontal(), m.vertical())
                    } else {
                        (m.vertical(), m.horizontal())
                    };
                    let (box_main, outer_main) = if let Some(w) =
                        is_main_fill(kind, cn.props.width_len(), cn.props.height_len())
                    {
                        let extra = if stack[top].rem_left > 0 {
                            stack[top].rem_left -= 1;
                            1
                        } else {
                            0
                        };
                        let total_main = ((frame.remaining as u64 * w as u64)
                            / frame.w_total as u64) as u32
                            + extra;
                        (total_main.saturating_sub(m_main), total_main)
                    } else {
                        let bm = if is_row {
                            cn.measured_size.width
                        } else {
                            cn.measured_size.height
                        };
                        let om = if is_row {
                            bm.saturating_add(m_main)
                        } else {
                            child_outer_size(tree, ch).height
                        };
                        (bm, om)
                    };

                    let avail_cross = if is_row { content.h } else { content.w };
                    let child_cross_len = if is_row {
                        cn.props.height_len()
                    } else {
                        cn.props.width_len()
                    };
                    let (box_cross, outer_cross) = if align_cross == Align::Stretch
                        || matches!(child_cross_len, Length::Fill(_))
                    {
                        (avail_cross.saturating_sub(m_cross), avail_cross)
                    } else {
                        let bc = if is_row {
                            cn.measured_size.height
                        } else {
                            cn.measured_size.width
                        };
                        (bc, bc.saturating_add(m_cross))
                    };
                    let eff_align_cross = if !is_row && rtl {
                        match align_cross {
                            Align::Start => Align::End,
                            Align::End => Align::Start,
                            other => other,
                        }
                    } else {
                        align_cross
                    };
                    let cross_off: i64 = match eff_align_cross {
                        Align::Start | Align::Stretch => 0,
                        #[cfg(feature = "layout-plus")]
                        Align::Baseline if is_row => {
                            let cb = child_baseline_in_outer(tree, ch, measurer).min(outer_cross);
                            (i64::from(frame.row_baseline) - i64::from(cb))
                                .min((avail_cross as i64) - (outer_cross as i64))
                        }
                        #[cfg(feature = "layout-plus")]
                        Align::Baseline => 0,
                        #[cfg(not(feature = "layout-plus"))]
                        Align::Center | Align::Baseline => {
                            ((avail_cross as i64) - (outer_cross as i64)) / 2
                        }
                        #[cfg(feature = "layout-plus")]
                        Align::Center => ((avail_cross as i64) - (outer_cross as i64)) / 2,
                        Align::End => (avail_cross as i64) - (outer_cross as i64),
                    }
                    .max(0);

                    let rect = if is_row {
                        let rx = if rtl {
                            content.x as i64 + frame.cursor - outer_main as i64 + i64::from(m.left)
                        } else {
                            content.x as i64 + frame.cursor + i64::from(m.left)
                        };
                        Rect::new(
                            rx.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
                            (content.y as i64 + cross_off + i64::from(m.top))
                                .clamp(i32::MIN as i64, i32::MAX as i64)
                                as i32,
                            box_main,
                            box_cross,
                        )
                    } else {
                        Rect::new(
                            (content.x as i64 + cross_off + i64::from(m.left))
                                .clamp(i32::MIN as i64, i32::MAX as i64)
                                as i32,
                            (content.y as i64 + frame.cursor + i64::from(m.top))
                                .clamp(i32::MIN as i64, i32::MAX as i64)
                                as i32,
                            box_cross,
                            box_main,
                        )
                    };
                    let mut step_extra = u32::from(frame.extra_gap);
                    if stack[top].extra_gap_rem > 0 {
                        stack[top].extra_gap_rem -= 1;
                        step_extra += 1;
                    }
                    let step_gap = if is_row {
                        gap
                    } else {
                        vertical_gap_after(tree, ch, gap.max(0) as u32) as i64
                    };
                    let step = outer_main as i64 + step_gap + step_extra as i64;
                    if is_row && rtl {
                        stack[top].cursor -= step;
                    } else {
                        stack[top].cursor += step;
                    }
                    rect
                }
                NodeKind::ScrollY if HAS_SCROLL => {
                    let cn = &tree.nodes[ch as usize];
                    let m = tree.layout_extras.get(ch as usize).margin;
                    let outer_w = if matches!(cn.props.width_len(), Length::Fill(_)) {
                        content.w
                    } else {
                        cn.measured_size
                            .width
                            .saturating_add(m.horizontal())
                            .min(content.w)
                    };
                    let cw = outer_w.saturating_sub(m.horizontal());
                    let ch_h = cn.measured_size.height;
                    let eff_cross = if rtl {
                        match align_cross {
                            Align::Start => Align::End,
                            Align::End => Align::Start,
                            other => other,
                        }
                    } else {
                        align_cross
                    };
                    let cx = match eff_cross {
                        Align::Center => {
                            content.x + ((content.w.saturating_sub(outer_w)) / 2) as i32
                        }
                        Align::End => content.x + content.w.saturating_sub(outer_w) as i32,
                        _ => content.x,
                    };
                    let raw_y = frame.cursor + i64::from(m.top);
                    #[allow(unused_mut)]
                    let mut final_y = raw_y;
                    #[cfg(feature = "layout-plus")]
                    if tree.layout_extras.is_sticky(ch as usize) && raw_y < i64::from(content.y) {
                        let mut scan_cursor = frame.cursor
                            + child_outer_size(tree, ch).height as i64
                            + vertical_gap_after(tree, ch, gap.max(0) as u32) as i64;
                        let mut next_sticky_y = i64::MAX;
                        let mut sib = next_visible_sibling(tree, ch);
                        while let Some(sib_idx) = sib {
                            let sm = tree.layout_extras.get(sib_idx as usize).margin;
                            if tree.layout_extras.is_sticky(sib_idx as usize) {
                                next_sticky_y = scan_cursor + i64::from(sm.top);
                                break;
                            }
                            scan_cursor += child_outer_size(tree, sib_idx).height as i64
                                + vertical_gap_after(tree, sib_idx, gap.max(0) as u32) as i64;
                            sib = next_visible_sibling(tree, sib_idx);
                        }
                        let max_pinned_y = next_sticky_y.saturating_sub(i64::from(ch_h));
                        final_y = i64::from(content.y).min(max_pinned_y).max(raw_y);
                    }
                    let rect = Rect::new(
                        cx.saturating_add(i32::from(m.left)),
                        final_y.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
                        cw,
                        ch_h,
                    );
                    let step_h = child_outer_size(tree, ch).height as i64;
                    let step_gap = vertical_gap_after(tree, ch, gap.max(0) as u32) as i64;
                    stack[top].cursor += step_h + step_gap;
                    rect
                }
                NodeKind::ScrollX if HAS_SCROLL => {
                    let cn = &tree.nodes[ch as usize];
                    let m = tree.layout_extras.get(ch as usize).margin;
                    let outer_h = if align_cross == Align::Stretch
                        || matches!(cn.props.height_len(), Length::Fill(_))
                    {
                        content.h
                    } else {
                        cn.measured_size
                            .height
                            .saturating_add(m.vertical())
                            .min(content.h)
                    };
                    let ch_h = outer_h.saturating_sub(m.vertical());
                    let cw = cn.measured_size.width;
                    let outer_w = cw.saturating_add(m.horizontal());
                    let cy = match align_cross {
                        Align::Center => {
                            content.y + ((content.h.saturating_sub(outer_h)) / 2) as i32
                        }
                        Align::End => content.y + content.h.saturating_sub(outer_h) as i32,
                        _ => content.y,
                    };
                    let rx = if rtl {
                        frame.cursor - outer_w as i64 + i64::from(m.left)
                    } else {
                        frame.cursor + i64::from(m.left)
                    };
                    let rect = Rect::new(
                        rx.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
                        cy.saturating_add(i32::from(m.top)),
                        cw,
                        ch_h,
                    );
                    let step = outer_w as i64 + gap;
                    if rtl {
                        stack[top].cursor -= step;
                    } else {
                        stack[top].cursor += step;
                    }
                    rect
                }
                #[cfg(feature = "grid-tracks")]
                NodeKind::Grid if HAS_GRID && tree.layout_extras.grid(slot as usize).is_some() => {
                    tree.nodes[ch as usize].ink_rect
                }
                NodeKind::Grid if HAS_GRID => {
                    let cn = &tree.nodes[ch as usize];
                    let m = tree.layout_extras.get(ch as usize).margin;
                    let cols = u32::from(frame.grid_cols.max(1));
                    let col = u32::from(frame.grid_col);
                    let col_gap = gap.max(0) as u32;
                    let row_gap = if tree.nodes[slot as usize].props.line_spacing > 0 {
                        tree.nodes[slot as usize].props.line_spacing as i64
                    } else {
                        col_gap as i64
                    };
                    let avail = content.w.saturating_sub(col_gap.saturating_mul(cols - 1));
                    let base_w = avail / cols;
                    let rem = avail % cols;
                    let track_w = base_w + u32::from(col < rem);
                    let col_x = content
                        .x
                        .saturating_add((col * (base_w + col_gap) + col.min(rem)) as i32);

                    let avail_box_w = track_w.saturating_sub(m.horizontal());
                    let cw = if align_cross == Align::Stretch
                        || matches!(cn.props.width_len(), Length::Fill(_))
                    {
                        avail_box_w
                    } else {
                        cn.measured_size.width.min(avail_box_w)
                    };
                    let align_x = match align_cross {
                        Align::Center => (avail_box_w.saturating_sub(cw) / 2) as i32,
                        Align::End => avail_box_w.saturating_sub(cw) as i32,
                        _ => 0,
                    };
                    let ch_h = cn.measured_size.height;
                    let raw_x = col_x
                        .saturating_add(i32::from(m.left))
                        .saturating_add(align_x);
                    let x = if rtl {
                        content.x + (content.w as i32 - (raw_x - content.x) - cw as i32)
                    } else {
                        raw_x
                    };
                    let rect = Rect::new(
                        x,
                        (content.y as i64 + frame.cursor + i64::from(m.top))
                            .clamp(i32::MIN as i64, i32::MAX as i64) as i32,
                        cw,
                        ch_h,
                    );
                    let outer_h = ch_h.saturating_add(m.vertical());
                    let next_row_h = u32::from(frame.grid_row_h).max(outer_h);
                    if col + 1 >= cols {
                        stack[top].cursor += next_row_h as i64 + row_gap;
                        stack[top].grid_col = 0;
                        stack[top].grid_row_h = 0;
                    } else {
                        stack[top].grid_col += 1;
                        stack[top].grid_row_h = next_row_h.min(u32::from(u16::MAX)) as u16;
                    }
                    rect
                }
                NodeKind::Wrap if HAS_WRAP => {
                    let cn = &tree.nodes[ch as usize];
                    let m = tree.layout_extras.get(ch as usize).margin;
                    let cw = cn.measured_size.width;
                    let ch_h = cn.measured_size.height;
                    let outer_w = cw.saturating_add(m.horizontal());
                    let outer_h = ch_h.saturating_add(m.vertical());
                    let gap_h = gap.max(0) as u32;
                    let row_gap = if tree.nodes[slot as usize].props.line_spacing > 0 {
                        tree.nodes[slot as usize].props.line_spacing as i64
                    } else {
                        gap.max(0)
                    };
                    let mut rx = frame.remaining;
                    let mut ry = frame.cursor;
                    let mut rh = frame.w_total;
                    if rx > 0 && rx.saturating_add(gap_h).saturating_add(outer_w) > content.w {
                        ry += rh as i64 + row_gap;
                        rx = 0;
                        rh = 0;
                    }
                    let x_off = if rx > 0 { rx.saturating_add(gap_h) } else { 0 };
                    let raw_x = content
                        .x
                        .saturating_add(x_off as i32)
                        .saturating_add(i32::from(m.left));
                    let x = if rtl {
                        content.x + (content.w as i32 - (raw_x - content.x) - cw as i32)
                    } else {
                        raw_x
                    };
                    let rect = Rect::new(
                        x,
                        (content.y as i64 + ry + i64::from(m.top))
                            .clamp(i32::MIN as i64, i32::MAX as i64) as i32,
                        cw,
                        ch_h,
                    );
                    stack[top].remaining = x_off.saturating_add(outer_w);
                    stack[top].cursor = ry;
                    stack[top].w_total = rh.max(outer_h);
                    rect
                }
                NodeKind::CustomContainer | NodeKind::TabBar
                    if HAS_CUSTOM_CONTAINER || HAS_TAB_BAR =>
                {
                    tree.nodes[ch as usize].ink_rect
                }
                _ => {
                    let cn = &tree.nodes[ch as usize];
                    let m = tree.layout_extras.get(ch as usize).margin;
                    let outer_w = if matches!(cn.props.width_len(), Length::Fill(_)) {
                        content.w
                    } else {
                        cn.measured_size.width.saturating_add(m.horizontal())
                    };
                    let outer_h = if matches!(cn.props.height_len(), Length::Fill(_)) {
                        content.h
                    } else {
                        cn.measured_size.height.saturating_add(m.vertical())
                    };
                    let cw = outer_w.saturating_sub(m.horizontal());
                    let ch_h = outer_h.saturating_sub(m.vertical());
                    let child_align = if cn.props.stack_align() != StackAlign::TopStart {
                        cn.props.stack_align()
                    } else if frame.is_modal {
                        tree.nodes[slot as usize].props.stack_align()
                    } else {
                        StackAlign::TopStart
                    };
                    let (cx, cy) = stack_child_origin(
                        content,
                        outer_w,
                        outer_h,
                        frame.is_modal,
                        align_cross,
                        child_align,
                        rtl,
                    );
                    Rect::new(
                        cx.saturating_add(i32::from(m.left)),
                        cy.saturating_add(i32::from(m.top)),
                        cw,
                        ch_h,
                    )
                }
            };

            let child_extra = tree.layout_extras.get(ch as usize);
            let child_rect = if frame.custom_shifted {
                child_rect
            } else {
                let arranged = child_extra
                    .motion
                    .arrange(child_extra.fit_slot(child_rect), content);
                if !arranged.is_empty() && (child_extra.offset_x != 0 || child_extra.offset_y != 0)
                {
                    arranged.translate(
                        i32::from(child_extra.offset_x),
                        i32::from(child_extra.offset_y),
                    )
                } else {
                    arranged
                }
            };

            if sp < stack.len() {
                let eff_clip = if kind == NodeKind::TabBar {
                    tree.nodes[ch as usize].clip_rect
                } else if matches!(kind, NodeKind::Column | NodeKind::ScrollY)
                    && flow_scale_y_permille(tree, ch) < 1000
                {
                    let slot_h = child_outer_size(tree, ch)
                        .height
                        .saturating_sub(child_extra.margin.vertical());
                    child_clip.intersect(Rect::new(
                        child_clip.x,
                        child_rect.y,
                        child_clip.w,
                        slot_h,
                    ))
                } else {
                    child_clip
                };
                let eff_hard_clip = if kind == NodeKind::TabBar {
                    eff_clip
                } else {
                    frame.hard_clip
                };
                stack[sp] = ArrangeDepthFrame {
                    slot: ch,
                    phase: 0,
                    rect_or_content: child_rect,
                    clip: eff_clip,
                    hard_clip: eff_hard_clip,
                    ..ArrangeDepthFrame::EMPTY
                };
                sp += 1;
            }
        }
    }
}

const SCROLL_LOG_CAP: usize = MAX_DEPTH * (crate::capacity::SCROLL as usize);

/// Bounded journal of the first offset recorded for each viewport touched by an input.
pub struct ScrollDeltaLog {
    slots: [crate::capacity::RawSlot; SCROLL_LOG_CAP],
    prev_y: [i32; SCROLL_LOG_CAP],
    len: [u8; crate::capacity::SCROLL as usize],
}

impl ScrollDeltaLog {
    pub const fn new() -> Self {
        Self {
            slots: [0; SCROLL_LOG_CAP],
            prev_y: [0; SCROLL_LOG_CAP],
            len: [0; crate::capacity::SCROLL as usize],
        }
    }

    #[inline]
    pub fn record(&mut self, slot: u16, prev: i32) {
        if SCROLL_LOG_CAP == 0 {
            return;
        }
        let raw = slot as crate::capacity::RawSlot;
        let used = usize::from(self.len[0]);
        if self.slots[..used].contains(&raw) {
            return;
        }
        if used < SCROLL_LOG_CAP {
            self.slots[used] = raw;
            self.prev_y[used] = prev;
            self.len[0] = (used + 1) as u8;
        }
    }

    #[inline]
    pub fn entries(&self) -> (&[crate::capacity::RawSlot], &[i32]) {
        let used = self.len.first().copied().unwrap_or(0) as usize;
        (&self.slots[..used], &self.prev_y[..used])
    }

    #[inline]
    pub fn prev_of(&self, slot: usize) -> Option<i32> {
        let (slots, prevs) = self.entries();
        let raw = slot as crate::capacity::RawSlot;
        slots.iter().position(|&s| s == raw).map(|i| prevs[i])
    }
}

impl Default for ScrollDeltaLog {
    fn default() -> Self {
        Self::new()
    }
}

pub fn ensure_visible(tree: &mut RetainedTree, target_slot: u16, screen: Rect) -> Option<u16> {
    let mut log = ScrollDeltaLog::new();
    ensure_visible_logged_inner(tree, target_slot, screen, None, &mut log)
}

pub fn ensure_visible_damaged(
    tree: &mut RetainedTree,
    target_slot: u16,
    screen: Rect,
    damage: &mut crate::damage::DamageSet,
) -> Option<u16> {
    let mut log = ScrollDeltaLog::new();
    ensure_visible_logged_inner(tree, target_slot, screen, Some(damage), &mut log)
}

pub fn ensure_visible_logged(
    tree: &mut RetainedTree,
    target_slot: u16,
    screen: Rect,
    scroll_log: &mut ScrollDeltaLog,
) -> Option<u16> {
    ensure_visible_logged_inner(tree, target_slot, screen, None, scroll_log)
}

pub fn ensure_visible_logged_damaged(
    tree: &mut RetainedTree,
    target_slot: u16,
    screen: Rect,
    damage: &mut crate::damage::DamageSet,
    scroll_log: &mut ScrollDeltaLog,
) -> Option<u16> {
    ensure_visible_logged_inner(tree, target_slot, screen, Some(damage), scroll_log)
}

fn ensure_visible_logged_inner(
    tree: &mut RetainedTree,
    target_slot: u16,
    screen: Rect,
    mut damage: Option<&mut crate::damage::DamageSet>,
    scroll_log: &mut ScrollDeltaLog,
) -> Option<u16> {
    if !crate::capacity::SCROLL || !tree.nodes[target_slot as usize].occupied {
        return None;
    }

    let mut ancestor = tree.visual_parent_slot(target_slot);
    let n = &tree.nodes[usize::from(target_slot)];
    let mut body = n.layout_rect;
    let mut target = n.ink_rect;
    if n.props.focusable() && n.props.focus_ring().enabled {
        // Reveal the space the ring will occupy after scrolling. Its current clipped
        // footprint can be smaller while the control is entering the viewport.
        let available = n.layout_rect.expand(u32::from(n.props.focus_ring().offset));
        target = target.union(
            n.focus_outline(
                tree.part_styles.get(usize::from(target_slot)),
                &tree.effects.get(usize::from(target_slot)),
                available,
            )
            .bounds,
        );
    }
    let mut outermost_changed = None;
    while let Some(slot) = ancestor {
        let sv = &tree.nodes[slot as usize];
        ancestor = tree.visual_parent_slot(slot);
        let Some(limit) = sv.scroll_limit() else {
            continue;
        };
        let viewport = sv.layout_rect;
        let is_x = sv.kind.scrolls_x();
        let rtl = sv.props.is_rtl();
        let offset = sv.scroll_y;
        let next = offset
            .saturating_add(if sv.kind == NodeKind::TabBar {
                tabs::reveal_tab_in_bar(tree, slot, target_slot, target)
            } else {
                reveal_delta(sv, target, body)
            })
            .clamp(0, limit);
        if next != offset {
            scroll_log.record(slot, offset);
            tree.nodes[slot as usize].scroll_y = next;
            if let Some(dmg) = damage.as_deref_mut() {
                relayout_scroll_subtree_with_damage(tree, slot, screen, dmg);
            } else {
                relayout_scroll_subtree(tree, slot, screen);
            }
            let movement = offset - next;
            let (dx, dy) = if is_x {
                (if rtl { -movement } else { movement }, 0)
            } else {
                (0, movement)
            };
            target = target.translate(dx, dy);
            body = body.translate(dx, dy);
            outermost_changed = Some(slot);
        }
        target = target.intersect(viewport);
        body = body.intersect(viewport);
        if target.is_empty() {
            break;
        }
    }
    outermost_changed
}

fn reveal_delta(sv: &crate::node::RetainedNode, ink: Rect, body: Rect) -> i32 {
    let is_x = sv.kind.scrolls_x();
    let rtl = sv.props.is_rtl();
    let vp = sv.layout_rect.inset(
        sv.props.padding.left as u32,
        sv.props.padding.top as u32,
        sv.props.padding.right as u32,
        sv.props.padding.bottom as u32,
    );
    // When an outline or shadow cannot fit, prioritize a fully visible control.
    // The complete ink bounds still drive scrolling whenever space allows.
    let extent = |r: Rect| if is_x { r.w } else { r.h };
    let target_rect = if !body.is_empty() && extent(ink) > extent(vp) && extent(body) <= extent(vp)
    {
        body
    } else {
        ink
    };
    let mut delta = 0i32;

    if is_x {
        if rtl {
            if target_rect.w >= vp.w || target_rect.right64() > vp.right64() {
                delta = (vp.right64() - target_rect.right64()) as i32;
            } else if i64::from(target_rect.x) < i64::from(vp.x) {
                delta = vp.x - target_rect.x;
            }
        } else if target_rect.w >= vp.w || i64::from(target_rect.x) < i64::from(vp.x) {
            delta = target_rect.x - vp.x;
        } else if target_rect.right64() > vp.right64() {
            delta = (target_rect.right64() - vp.right64()) as i32;
        }
    } else if target_rect.h >= vp.h {
        delta = target_rect.y - vp.y;
    } else if target_rect.top64() < vp.top64() {
        delta = (target_rect.top64() - vp.top64()) as i32;
    } else if target_rect.bottom64() > vp.bottom64() {
        delta = (target_rect.bottom64() - vp.bottom64()) as i32;
    }

    delta
}

/// Return the painted text origin of a mounted label, including its resolved icon style.
pub fn compute_text_origin(tree: &RetainedTree, key: crate::view::Key) -> Option<Point> {
    let slot = usize::from(tree.find_slot_by_key(key)?);
    let node = &tree.nodes[slot];
    if node.kind != NodeKind::Label {
        return None;
    }
    let (_, text) = label_boxes(node, tree.part_styles.get(slot), node.layout_rect);
    Some(label_text_origin(node, tree.text_cache(slot), text))
}

pub(crate) fn label_boxes(
    node: &RetainedNode,
    part: &crate::part_style::WidgetPartStyle,
    outer: Rect,
) -> (Option<Rect>, Rect) {
    let pad = node.props.padding;
    let inner = outer.inset(
        u32::from(pad.left),
        u32::from(pad.top),
        u32::from(pad.right),
        u32::from(pad.bottom),
    );
    if crate::capacity::LABEL_ICONS
        && let Some(icon) =
            ContentIcon::resolve(node.props.icon, part, outer.w, node.props.is_rtl())
    {
        let has_text = match node.props.text() {
            crate::view::TextRef::Static(s) => !s.is_empty(),
            crate::view::TextRef::Dynamic(r) => r.len != 0,
        };
        let (glyph, text) = icon.split_label(inner, has_text);
        (Some(glyph), text)
    } else {
        (None, inner)
    }
}

/// The font's logical lines and its rasterized accents or descenders can have different extents.
pub(crate) fn label_vertical_bounds(height: Length, logical: u32, ink: Rect) -> (i32, u32) {
    if height != Length::Content || ink.is_empty() {
        return (0, logical);
    }
    let above = ink.y.min(0).saturating_neg();
    let bottom = i64::from(logical).max(ink.bottom64());
    (
        above,
        (i64::from(above) + bottom).min(i64::from(u32::MAX)) as u32,
    )
}

pub(crate) fn label_text_origin(node: &RetainedNode, cache: &TextCache, inner: Rect) -> Point {
    if !cache.valid() {
        return Point::new(inner.x, inner.y);
    }
    let ink = cache.rel_ink();
    let align = node.props.effective_text_align();
    // A first or last glyph can extend past its advance. When the ink fits, find the
    // smallest shift that keeps both edges in the label. A content-width label can
    // have been measured with more space than it ultimately occupies.
    let origin_x = if !ink.is_empty()
        && ink.w <= inner.w
        && cache.align() == align
        && (cache.wrap_width() == inner.w || (align == TextAlign::Start && ink.x <= 0))
    {
        let dx = 0i64.clamp(-i64::from(ink.x), i64::from(inner.w) - ink.right64());
        (i64::from(inner.x) + dx).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    } else {
        inner.x
    };
    let (above, height) = label_vertical_bounds(node.props.height_len(), cache.size().height, ink);
    let remaining = inner.h.saturating_sub(height);
    let offset = match node.props.align_cross() {
        Align::Center => remaining / 2,
        Align::End => remaining,
        _ => 0,
    };
    Point::new(
        origin_x,
        inner
            .y
            .saturating_add(above)
            .saturating_add(offset.min(i32::MAX as u32) as i32),
    )
}

pub fn refresh_node_ink_rect(node: &mut RetainedNode, cache: &TextCache) {
    refresh_node_ink_rect_with(
        node,
        cache,
        &crate::part_style::WidgetPartStyle::ZERO,
        &crate::effects::SurfaceStyle::FLAT,
        0,
    );
}
pub(crate) fn refresh_node_ink_rect_with(
    node: &mut RetainedNode,
    cache: &TextCache,
    part: &crate::part_style::WidgetPartStyle,
    style: &crate::effects::SurfaceStyle,
    paint_overflow: u8,
) {
    let mut ink = node.layout_rect;
    if node.kind == NodeKind::Label && cache.valid() {
        let (glyph, text) = label_boxes(node, part, node.layout_rect);
        // An icon-bearing label clips each part to its allocated area.
        if glyph.is_none() {
            let origin = label_text_origin(node, cache, text);
            ink = ink.union(cache.rel_ink().translate(origin.x, origin.y));
        }
    }
    if node.props.focusable() {
        let ring = node.props.focus_ring();
        if ring.enabled {
            ink = ink.union(node.focus_outline(part, style, node.clip_rect).bounds);
        }
    }
    #[cfg(feature = "interactions")]
    if paint_overflow > 0 {
        ink = ink.expand(u32::from(paint_overflow));
    }
    #[cfg(any(feature = "overlays", feature = "surfaces", feature = "interactions"))]
    if node.props.unbounded_clip() {
        ink = ink.union(node.clip_rect);
    }
    #[cfg(not(feature = "interactions"))]
    let _ = paint_overflow;
    node.ink_rect = ink;
    node.visible_rect = ink.intersect(node.clip_rect);
}
