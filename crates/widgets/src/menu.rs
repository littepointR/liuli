//! A virtualized, controlled hierarchy for touch, keys and encoders.
//! Every item has a stable, menu-wide ID. Only the open path is stored in RAM.
use crate::{ButtonVariant, Theme};
#[cfg(feature = "mono")]
mod viewport;
#[cfg(feature = "mono")]
pub use viewport::MenuViewport;
#[cfg(feature = "menu-motion")]
use crate::{PageTransition, TransitionRole, TransitionStyle};
use core::borrow::Borrow;
use core::num::NonZeroU16;
use liuli::component::{AuxDemand, Component, Demand, FullDemand};
use liuli::prelude::*;

#[derive(Clone, Copy)]
pub enum MenuTarget<'a, A> {
    Branch(&'a [MenuItem<'a, A>]),
    Action(A),
}

#[derive(Clone, Copy)]
pub struct MenuItem<'a, A> {
    pub id: u16,
    pub title: &'a str,
    pub target: MenuTarget<'a, A>,
    pub icon: IconKind,
    pub value: Option<&'a str>,
    pub checked: bool,
    /// Source fields read by the row's dynamic check mark.
    pub checked_sources: u32,
    pub enabled: bool,
}

impl<'a, A> MenuItem<'a, A> {
    pub const fn action(id: u16, title: &'a str, action: A) -> Self {
        Self::new(id, title, MenuTarget::Action(action))
    }
    pub const fn checked_from(mut self, mask: u32) -> Self {
        self.checked_sources = mask;
        self
    }
    pub const fn branch(id: u16, title: &'a str, children: &'a [Self]) -> Self {
        Self::new(id, title, MenuTarget::Branch(children))
    }
    const fn new(id: u16, title: &'a str, target: MenuTarget<'a, A>) -> Self {
        Self {
            id,
            title,
            target,
            icon: IconKind::None,
            value: None,
            checked: false,
            checked_sources: u32::MAX,
            enabled: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuPresentation {
    #[default]
    Auto,
    SinglePane,
    SplitPane,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuOutcome<A> {
    Ignored,
    Navigated,
    Action(A),
    DepthLimit,
}

#[derive(Clone, Copy, Default)]
struct Level {
    selected: Option<u16>,
    index: usize,
    offset: i32,
    anchor: Option<u16>,
}

#[cfg(feature = "menu-motion")]
pub type RetainedTransition = Option<PageTransition>;
#[cfg(not(feature = "menu-motion"))]
pub type RetainedTransition = ();

#[derive(Clone)]
pub struct MenuPath<const DEPTH: usize> {
    levels: [Level; DEPTH],
    depth: usize,
    viewport: u16,
    row: u16,
    split: bool,
    pending_focus: Option<Key>,
}

impl<const D: usize> Default for MenuPath<D> {
    fn default() -> Self {
        assert!(D > 0, "menu depth includes the root level");
        Self {
            levels: [Level::default(); D],
            depth: 0,
            viewport: 0,
            row: 1,
            split: false,
            pending_focus: None,
        }
    }
}

impl<const D: usize> MenuPath<D> {
    /// Stable identity of the selected item on this level.
    pub fn selected(&self) -> Option<u16> {
        self.levels[self.depth].selected
    }
    /// Number of open branches. The root is depth zero.
    pub fn depth(&self) -> usize {
        self.depth
    }
    pub fn is_split(&self) -> bool {
        self.split && self.depth > 0
    }
    pub fn offset(&self) -> i32 {
        self.levels[self.depth].offset
    }
    pub fn layout_committed(&mut self) {
        self.pending_focus = None;
    }
}

/// Stable navigation and optional presentation state. A page only owns the
/// presentation state its theme actually uses.
#[derive(Clone, Default)]
pub struct MenuState<const D: usize, T = RetainedTransition> {
    path: MenuPath<D>,
    presentation: T,
}

impl<const D: usize, T> MenuState<D, T> {
    pub fn path(&self) -> &MenuPath<D> { &self.path }
}

impl<const D: usize, T> core::ops::Deref for MenuState<D, T> {
    type Target = MenuPath<D>;
    fn deref(&self) -> &Self::Target { &self.path }
}
impl<const D: usize, T> core::ops::DerefMut for MenuState<D, T> {
    fn deref_mut(&mut self) -> &mut Self::Target { &mut self.path }
}

#[cfg(feature = "menu-motion")]
impl<const D: usize> MenuState<D> {
    /// Optional App::animations adapter. Without a clock binding navigation is immediate.
    #[cfg(feature = "menu-motion")]
    pub fn bind_animation(&mut self, key: Key, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
        bind(key, self.presentation.get_or_insert_with(PageTransition::new));
    }
}

/// ITEMS bounds siblings per level. HEIGHT and MIN_ROW bound materialized rows on
/// large datasets. The default height covers every representable viewport. Set a
/// product-specific maximum to tighten the static pool budget. A menu reserves eight keys per item ID, starting at base + 8.
#[derive(Clone, Copy)]
pub struct Menu<
    'a,
    A,
    const ITEMS: usize,
    const HEIGHT: u16 = { u16::MAX },
    const MIN_ROW: u16 = 16,
> {
    pub key: Key,
    pub items: &'a [MenuItem<'a, A>],
    pub back_label: &'a str,
    /// Optional checked-state binding, evaluated when a visible row is painted or mounted.
    pub checked: Option<&'a dyn Fn(&MenuItem<'a, A>) -> bool>,
    pub presentation: MenuPresentation,
    pub pane_width: Option<u16>,
    #[cfg(feature = "menu-motion")]
    pub motion: Option<TransitionStyle>,
}

/// One allocation of a menu level. The scrolling viewport, hit targets and
/// painted row interval all use the same origin and row height.
struct MenuPane<'a, A> {
    key: Key,
    items: &'a [MenuItem<'a, A>],
    header: Rect,
    body: Rect,
    row: NonZeroU16,
    offset: i32,
    selected: Option<u16>,
    active: bool,
}

/// An active back button and an ancestor caption share the same header slot.
struct MenuHeader<'a> {
    bounds: Rect,
    key: Key,
    title: &'a str,
    back: Option<&'a str>,
}

impl<A> MenuPane<'_, A> {
    fn origin(&self) -> i32 { self.body.y.saturating_sub(self.offset) }

    fn visible(&self, clip: Rect) -> core::ops::Range<usize> {
        let clip = self.body.intersect(clip);
        if clip.is_empty() { return 0..0; }
        let relative = |y: i64| (y - i64::from(self.origin())).clamp(0, i64::from(u32::MAX)) as u32;
        liuli::core::layout::visible_rows(self.items.len(), self.row.into(),
            relative(clip.top64())..relative(clip.bottom64()))
    }

    fn row_rect(&self, i: usize) -> Rect {
        let y = (i64::from(self.origin()) + i as i64 * i64::from(self.row.get()))
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        Rect::new(self.body.x, y, self.body.w, self.row.get().into())
    }
}

/// The row's identity, model value, selection and navigation intent are resolved
/// before the theme supplies its text and icon appearance.
struct MenuRow<'a, A> {
    key: Key,
    bounds: Rect,
    item: &'a MenuItem<'a, A>,
    checked: bool,
    branch: bool,
    ancestor_selected: bool,
    visible: bool,
}

const fn row_key(menu: Key, id: u16) -> Key {
    Key(menu.0 + (id as u32 + 1) * 8)
}

impl<A> MenuRow<'_, A> {
    fn icon(&self, rtl: bool) -> IconKind {
        if self.checked { return IconKind::Check; }
        if self.branch && self.item.icon == IconKind::None {
            return if rtl { IconKind::ChevronLeft } else { IconKind::ChevronRight };
        }
        self.item.icon
    }
}

impl<'a, A> MenuPane<'a, A> {
    fn visit_rows<E>(
        &self, rows: core::ops::Range<usize>, visible: core::ops::Range<usize>,
        mut check: impl FnMut(&MenuItem<'a, A>) -> bool,
        mut emit: impl FnMut(usize, MenuRow<'a, A>) -> Result<(), E>,
    ) -> Result<(), E> {
        for index in rows {
            let item = &self.items[index];
            // Overscan retains geometry and stable keys. Model bindings run when
            // the row intersects the viewport, including a partial first/last row.
            let visible = visible.contains(&index);
            let checked = if visible { check(item) } else { item.checked };
            emit(index, MenuRow {
                key: row_key(self.key, item.id), bounds: self.row_rect(index), item, checked, visible, branch: matches!(item.target, MenuTarget::Branch(_)),
                ancestor_selected: !self.active && self.selected == Some(item.id),
            })?;
        }
        Ok(())
    }
}

impl<'a, A: Copy, const N: usize, const H: u16, const R: u16> Menu<'a, A, N, H, R> {
    pub const fn new(key: Key, items: &'a [MenuItem<'a, A>], back_label: &'a str) -> Self {
        assert!(R > 0 && H > 0 && key.0 <= u32::MAX - (65536 * 8 + 7));
        Self {
            key,
            items,
            back_label,
            checked: None,
            presentation: MenuPresentation::Auto,
            pane_width: None,
            #[cfg(feature = "menu-motion")]
            motion: None,
        }
    }

    pub(crate) fn item_checked(&self, item: &MenuItem<'a, A>) -> bool {
        if item.checked_sources == 0 {
            return item.checked;
        }
        self.checked.map_or(item.checked, |read| {
            page_trace!("PAGE_CHECK {}", item.id);
            read(item)
        })
    }

    pub const fn item_key(&self, id: u16) -> Key {
        row_key(self.key, id)
    }
    pub const fn back_key(&self) -> Key {
        Key(self.key.0 + 1)
    }

    /// Return `true` when `key` belongs to this menu subtree (root, back button, panes, or items).
    pub const fn contains_key(&self, key: Key) -> bool {
        let end = self.key.0 + (65536 * 8 + 7);
        key.0 >= self.key.0 && key.0 <= end
    }

    /// Return `true` when `key` is an active scroll viewport owned by `self`.
    pub fn owns_scroll_key<const D: usize>(&self, state: &MenuPath<D>, key: Key) -> bool {
        self.displayed(state)
            .any(|d| self.scroll_key(state, d) == key)
    }

    fn pane<const D: usize>(
        &self, state: &MenuPath<D>, depth: usize, bounds: Rect, offset: i32,
    ) -> MenuPane<'a, A> {
        let header_height = if depth == 0 { 0 } else { self.header_height(state) };
        let header = Rect { h: u32::from(header_height).min(bounds.h), ..bounds };
        let body = bounds.inset(0, header.h, 0, 0);
        MenuPane {
            key: self.key, items: self.level(state, depth).unwrap_or(&[]),
            header, body, row: NonZeroU16::new(state.row.max(R)).unwrap(), offset: offset.max(0),
            selected: state.levels[depth].selected, active: depth == state.depth,
        }
    }

    fn header<const D: usize>(
        &self, state: &MenuPath<D>, depth: usize, bounds: Rect,
    ) -> Option<MenuHeader<'a>> {
        let parent = depth.checked_sub(1)?;
        let items = self.level(state, parent)?;
        let title = items[Self::find(items, state.levels[parent])?].title;
        let active = depth == state.depth;
        Some(MenuHeader {
            bounds,
            key: if active { self.back_key() } else { Key(self.scroll_key(state, depth).0 + 4) },
            title,
            back: active.then_some(self.back_label),
        })
    }

    fn find(items: &[MenuItem<'a, A>], level: Level) -> Option<usize> {
        let id = level.selected?;
        if items.get(level.index).is_some_and(|item| item.id == id) {
            return Some(level.index);
        }
        items.iter().position(|item| item.id == id)
    }
    fn level<const D: usize>(
        &self,
        state: &MenuPath<D>,
        depth: usize,
    ) -> Option<&'a [MenuItem<'a, A>]> {
        let mut items = self.items;
        for level in &state.levels[..depth] {
            let item = &items[Self::find(items, *level)?];
            let MenuTarget::Branch(children) = item.target else {
                return None;
            };
            if !item.enabled {
                return None;
            }
            items = children;
        }
        Some(items)
    }
    fn scroll_key<const D: usize>(&self, state: &MenuPath<D>, depth: usize) -> Key {
        let base = depth
            .checked_sub(1)
            .and_then(|d| state.levels[d].selected)
            .map_or(self.key, |id| self.item_key(id));
        Key(base.0 + 2)
    }
    fn body_height<const D: usize>(&self, state: &MenuPath<D>, depth: usize) -> u16 {
        state.viewport.saturating_sub(if depth > 0 {
            self.header_height(state)
        } else {
            0
        })
    }
    fn header_height<const D: usize>(&self, state: &MenuPath<D>) -> u16 {
        state.row.min(state.viewport / 2)
    }

    /// Observe the actual menu allocation and current font, independently of display resolution.
    pub fn resolve_layout<const D: usize>(
        &self,
        state: &mut MenuState<D>,
        t: impl Borrow<Theme>,
        cx: &mut LayoutContext<'_>,
    ) -> bool {
        let t = t.borrow();
        let Some(node) = cx.tree.node_by_key(self.key) else {
            return false;
        };
        let size = node.layout_rect.size();
        let line = cx.fonts.line_height(t.typography.body);
        let row = u32::from(t.density.control_height)
            .max(line + 2 * u32::from(t.density.pad_y))
            .clamp(R.into(), u16::MAX.into()) as u16;
        let screen_height = cx
            .tree
            .root
            .get()
            .map_or(size.height, |root| cx.tree.nodes[root].layout_rect.h);
        let height = size.height.min(screen_height).min(u16::MAX.into()) as u16;
        let min_width = self
            .pane_width
            .map(u32::from)
            .unwrap_or(10 * line + 2 * u32::from(t.density.pad_x));
        let split = match self.presentation {
            MenuPresentation::Auto => size.width >= 2 * min_width + u32::from(t.spacing()),
            MenuPresentation::SinglePane => false,
            MenuPresentation::SplitPane => true,
        };
        let old_row = state.path.row;
        let (items, mut changed) = self.reconcile_levels(state, height, row, split);
        #[cfg(feature = "menu-motion")]
        if t.motion.reduced
            && let Some(animation) = &mut state.presentation
        {
            let previous = animation.frame();
            animation.apply_motion(t.motion, cx.now);
            changed |= previous != animation.frame();
        }
        // Keep MenuState::selected() synchronized when focus moves via keyboard/encoder navigation,
        // and retain an edited list's focus by identity.
        if state.path.pending_focus.is_none()
            && let Some(key) = cx.focus
        {
            if let Some((idx, item)) = items
                    .iter()
                    .enumerate()
                    .find(|(_, item)| item.enabled && self.item_key(item.id) == key)
            {
                let level = &mut state.path.levels[state.path.depth];
                if level.selected != Some(item.id) || level.index != idx {
                    level.selected = Some(item.id);
                    level.index = idx;
                }
            }
            if !cx
                .tree
                .node_by_key(key)
                .is_some_and(|node| node.props.enabled())
                && let Some(old) = cx.previous_tree.node_by_key(key)
                && old.kind == NodeKind::Button
                && let Some(parent) = old.parent.get().map(|i| &cx.previous_tree.nodes[i])
                && parent.key == self.scroll_key(state, state.path.depth)
            {
                let old_index = ((old.layout_rect.y - parent.layout_rect.y + parent.scroll_y)
                    .max(0)
                    / i32::from(old_row)) as usize;
                let current = items
                    .iter()
                    .position(|item| self.item_key(item.id) == key && item.enabled);
                if current != Some(old_index) {
                    let previous_offset = state.offset();
                    state.path.levels[state.path.depth].index = current.unwrap_or(old_index);
                    self.restore(state, items);
                    changed |= previous_offset != state.offset();
                }
            }
        }
        if let Some(k) = state.path.pending_focus {
            cx.requested_focus = Some(k);
            // Auto-clear once the target node exists in this committed layout pass so callers
            // that omit `App::layout_committed` cannot stay locked on stale `pending_focus`.
            if !changed && cx.tree.node_by_key(k).is_some() {
                state.path.pending_focus = None;
            }
        }
        changed
    }

    /// Reconcile the open path and scroll anchors by business ID. Both display
    /// presenters use the same result when rows move, vanish, or change height.
    fn reconcile_levels<const D: usize>(
        &self, state: &mut MenuPath<D>, height: u16, row: u16, split: bool,
    ) -> (&'a [MenuItem<'a, A>], bool) {
        let old_row = state.row;
        let mut changed = (height, row, split) != (state.viewport, state.row, state.split);
        state.viewport = height;
        state.row = row;
        state.split = split;
        let mut items = self.items;
        for d in 0..=state.depth {
            let h = i32::from(self.body_height(state, d));
            let level = &mut state.levels[d];
            let index = Self::find(items, *level);
            if let Some(i) = index {
                changed |= level.index != i;
                level.index = i;
            }
            let old_index = (level.offset / i32::from(old_row)) as usize;
            let anchor = level
                .anchor
                .and_then(|id| {
                    if items.get(old_index).is_some_and(|item| item.id == id) {
                        Some(old_index)
                    } else {
                        items.iter().position(|item| item.id == id)
                    }
                })
                .unwrap_or(old_index);
            let extent = (items.len() as i64 * i64::from(row)).min(i64::from(i32::MAX)) as i32;
            let y = (anchor as i64 * i64::from(row) + i64::from(level.offset % i32::from(old_row)))
                .clamp(0, i64::from(extent.saturating_sub(h).max(0))) as i32;
            changed |= y != level.offset;
            level.offset = y;
            level.anchor = items.get((y / i32::from(row)) as usize).map(|i| i.id);
            if d == state.depth {
                break;
            }
            if let Some(item) = index.and_then(|i| items.get(i))
                && item.enabled
                && let MenuTarget::Branch(children) = item.target
            {
                items = children;
                continue;
            }
            state.depth = d;
            self.restore(state, items);
            changed = true;
            break;
        }
        (items, changed)
    }

    fn restore<const D: usize>(&self, state: &mut MenuPath<D>, items: &[MenuItem<'_, A>]) {
        let h = i32::from(self.body_height(state, state.depth));
        let row = i32::from(state.row);
        let level = &mut state.levels[state.depth];
        let start = level.index.min(items.len().saturating_sub(1));
        let nearest = (0..items.len()).find_map(|distance| {
            [start.checked_sub(distance), start.checked_add(distance)]
                .into_iter()
                .flatten()
                .find(|&i| items.get(i).is_some_and(|item| item.enabled))
        });
        if let Some(i) = nearest {
            level.index = i;
            level.selected = Some(items[i].id);
            let top = (i as i64 * i64::from(row)).min(i64::from(i32::MAX - row)) as i32;
            level.offset = level.offset.clamp((top + row - h).max(0).min(top), top);
            level.anchor = items.get((level.offset / row) as usize).map(|i| i.id);
            state.pending_focus = Some(self.item_key(items[i].id));
        } else {
            level.selected = None;
            state.pending_focus = (state.depth > 0).then(|| self.back_key());
        }
    }

    fn displayed<const D: usize>(
        &self,
        state: &MenuPath<D>,
    ) -> core::ops::RangeInclusive<usize> {
        (state.depth - usize::from(state.is_split()))..=state.depth
    }

    pub fn scroll<const D: usize>(
        &self,
        state: &mut MenuPath<D>,
        key: Key,
        y: i32,
    ) -> Change {
        for d in self.displayed(state) {
            if key == self.scroll_key(state, d)
                && let Some(items) = self.level(state, d)
            {
                let level = &mut state.levels[d];
                if y == level.offset {
                    return Change::Unchanged;
                }
                level.offset = y.max(0);
                level.anchor = items
                    .get((level.offset / i32::from(state.row)) as usize)
                    .map(|i| i.id);
                return Change::View;
            }
        }
        Change::Unchanged
    }
    pub fn can_back<const D: usize>(&self, state: &MenuPath<D>, focus: Option<Key>) -> bool {
        if state.depth == 0 {
            return false;
        }
        let Some(key) = focus else {
            return true;
        };
        key == self.back_key()
            || self.displayed(state).any(|d| {
                self.level(state, d)
                    .is_some_and(|items| items.iter().any(|i| self.item_key(i.id) == key))
            })
    }

    pub fn handle<const D: usize>(
        &self,
        state: &mut MenuState<D>,
        event: UiAction,
        t: impl Borrow<Theme>,
        now: InstantMs,
    ) -> MenuOutcome<A> {
        let t = t.borrow();
        let old_depth = state.path.depth;
        let result = self.navigate(state, event);
        #[cfg(feature = "menu-motion")]
        if matches!(result, MenuOutcome::Navigated)
            && state.path.depth != old_depth
            && let Some(animation) = &mut state.presentation
        {
            let override_motion = if state.path.depth < old_depth {
                Some(
                    self.motion
                        .unwrap_or(t.motion.page)
                        .with_kind(crate::TransitionKind::SlideRight),
                )
            } else {
                self.motion
            };
            animation.play_styled(t.motion, TransitionRole::Page, override_motion, now);
        }
        #[cfg(not(feature = "menu-motion"))]
        let _ = (t, now, old_depth);
        result
    }

    /// Select an enabled sibling or dispatch an action using the same stable keys as pointer hits.
    pub fn input<const D: usize>(
        &self,
        state: &mut MenuPath<D>,
        input: RawInput,
    ) -> MenuOutcome<A> {
        let steps = match input {
            RawInput::Adjust(steps) => steps,
            RawInput::Nav(NavDir::Next | NavDir::Down) => 1,
            RawInput::Nav(NavDir::Prev | NavDir::Up) => -1,
            _ => 0,
        };
        if steps != 0 {
            let depth = state.depth;
            let items = self.level(state, depth).unwrap_or(&[]);
            if items.is_empty() { return MenuOutcome::Ignored; }
            let mut index = state.levels[depth].index.min(items.len() - 1);
            for _ in 0..steps.unsigned_abs() {
                let found = (0..items.len()).any(|_| {
                    index = if steps > 0 {
                        if index + 1 == items.len() { 0 } else { index + 1 }
                    } else if index == 0 { items.len() - 1 } else { index - 1 };
                    items[index].enabled
                });
                if !found { return MenuOutcome::Ignored; }
            }
            state.levels[depth].index = index;
            self.restore(state, items);
            return MenuOutcome::Navigated;
        }
        let event = match input {
            RawInput::Activate => match state.selected() {
                Some(id) => UiAction {
                    key: self.item_key(id),
                    kind: ActionKind::Activate,
                },
                None => return MenuOutcome::Ignored,
            },
            RawInput::Back => UiAction {
                key: self.back_key(),
                kind: ActionKind::Dismiss,
            },
            _ => return MenuOutcome::Ignored,
        };
        self.navigate(state, event)
    }

    /// Set a single-pane allocation and reconcile a stable selection after data changes.
    pub fn arrange<const D: usize>(&self, state: &mut MenuPath<D>, viewport: u16, row: u16) {
        let (items, _) = self.reconcile_levels(state, viewport, row.max(R), false);
        self.restore(state, items);
    }

    /// Select an enabled item by its stable `id` on the currently open level.
    /// Returns `true` when `id` exists and is enabled on the current level.
    pub fn select_item_by_id<const D: usize>(
        &self,
        state: &mut MenuPath<D>,
        id: u16,
    ) -> bool {
        let depth = state.depth;
        let Some(items) = self.level(state, depth) else {
            return false;
        };
        let Some(idx) = items.iter().position(|item| item.id == id && item.enabled) else {
            return false;
        };
        state.levels[depth].index = idx;
        self.restore(state, items);
        true
    }

    fn navigate<const D: usize>(
        &self,
        state: &mut MenuPath<D>,
        event: UiAction,
    ) -> MenuOutcome<A> {
        if event.key == self.back_key()
            && matches!(event.kind, ActionKind::Activate | ActionKind::Dismiss)
            && state.depth > 0
        {
            state.depth -= 1;
            if let Some(items) = self.level(state, state.depth) {
                self.restore(state, items);
            }
        } else {
            if event.kind != ActionKind::Activate {
                return MenuOutcome::Ignored;
            }
            let Some((d, i, item)) = self.displayed(state).find_map(|d| {
                self.level(state, d)?
                    .iter()
                    .enumerate()
                    .find(|(_, item)| self.item_key(item.id) == event.key && item.enabled)
                    .map(|(i, item)| (d, i, item))
            }) else {
                return MenuOutcome::Ignored;
            };
            match item.target {
                MenuTarget::Action(a) => return MenuOutcome::Action(a),
                MenuTarget::Branch(children) => {
                    if d + 1 >= D {
                        return MenuOutcome::DepthLimit;
                    }
                    state.levels[d].selected = Some(item.id);
                    state.levels[d].index = i;
                    state.depth = d + 1;
                    state.levels[state.depth] = Level::default();
                    self.restore(state, children);
                }
            }
        }
        MenuOutcome::Navigated
    }

    pub fn component<'s, const D: usize, T: Borrow<Theme> + 's>(
        self,
        state: &'s MenuState<D>,
        theme: T,
    ) -> impl Component + 's
    where
        'a: 's,
        A: 's,
    {
        self.component_with_sources(state, theme, |sources| sources)
    }

    /// Mount a reusable menu whose row dependencies are mapped into the host page's fields.
    pub fn component_with_sources<'s, const D: usize, T: Borrow<Theme> + 's>(
        self, state: &'s MenuState<D>, theme: T, sources: impl Fn(u32) -> u32 + 's,
    ) -> impl Component + 's
    where
        'a: 's,
        A: 's,
    {
        MenuView { menu: self, state, theme, sources }
    }
}

/// High-cohesion controller bundling [`MenuState`] with action/scroll/layout/back/animation forwarding.
#[derive(Clone, Default)]
pub struct MenuController<const DEPTH: usize> {
    pub state: MenuState<DEPTH>,
}

impl<const DEPTH: usize> MenuController<DEPTH> {
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub fn selected(&self) -> Option<u16> {
        self.state.selected()
    }

    #[inline]
    pub fn depth(&self) -> usize {
        self.state.depth()
    }

    #[inline]
    pub fn is_split(&self) -> bool {
        self.state.is_split()
    }

    #[inline]
    pub fn offset(&self) -> i32 {
        self.state.offset()
    }

    #[inline]
    pub fn view<
        's,
        'a,
        A: Copy + 's,
        T: Borrow<Theme> + 's,
        const N: usize,
        const H: u16,
        const R: u16,
    >(
        &'s self,
        menu: Menu<'a, A, N, H, R>,
        theme: T,
    ) -> impl Component + 's
    where
        'a: 's,
    {
        menu.component(&self.state, theme)
    }

    #[inline]
    pub fn resolve_layout<A: Copy, const N: usize, const H: u16, const R: u16>(
        &mut self,
        menu: &Menu<'_, A, N, H, R>,
        theme: impl Borrow<Theme>,
        cx: &mut LayoutContext<'_>,
    ) -> bool {
        menu.resolve_layout(&mut self.state, theme, cx)
    }

    #[inline]
    pub fn layout_committed(&mut self) {
        self.state.layout_committed();
    }

    #[inline]
    pub fn on_action<A: Copy, const N: usize, const H: u16, const R: u16>(
        &mut self,
        menu: &Menu<'_, A, N, H, R>,
        event: UiAction,
        theme: impl Borrow<Theme>,
        now: InstantMs,
    ) -> MenuOutcome<A> {
        menu.handle(&mut self.state, event, theme, now)
    }

    #[inline]
    pub fn on_scroll<A: Copy, const N: usize, const H: u16, const R: u16>(
        &mut self,
        menu: &Menu<'_, A, N, H, R>,
        key: Key,
        y: i32,
    ) -> Change {
        menu.scroll(&mut self.state, key, y)
    }

    #[inline]
    pub fn local_back<A: Copy, const N: usize, const H: u16, const R: u16>(
        &self,
        menu: &Menu<'_, A, N, H, R>,
        focus: Option<Key>,
    ) -> Option<UiAction> {
        menu.can_back(&self.state, focus).then_some(UiAction {
            key: menu.back_key(),
            kind: ActionKind::Dismiss,
        })
    }

    #[cfg(feature = "menu-motion")]
    #[inline]
    pub fn bind_animation(&mut self, key: Key, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
        self.state.bind_animation(key, bind);
    }
}

struct MenuView<'s, 'a, A, T, F, const N: usize, const H: u16, const R: u16, const D: usize> {
    menu: Menu<'a, A, N, H, R>,
    state: &'s MenuState<D>,
    theme: T,
    sources: F,
}

/// Include both overscan rows and the worst sub-row alignment during a drag.
const fn window_bound(viewport: u16, row: u16) -> usize {
    (viewport as usize + row as usize - 1).div_ceil(row as usize) + 2
}

fn virtual_window_rows(count: usize, viewport: u16, row: u16) -> usize {
    let rh = u32::from(row.max(1));
    let worst_offset = (2 * rh - 1).min(i32::MAX as u32) as i32;
    let c = (count as u64).min(u64::from(i32::MAX as u32 / rh)) as u32;
    compute_virtual_range(c, rh, worst_offset, u32::from(viewport), 1)
        .map_or(count, |r| (r.end - r.first) as usize)
        .max(1)
}

const fn menu_demand(items: usize, height: u16, row: u16, depth: usize) -> FullDemand {
    let visible = window_bound(height, row);
    let rows = if visible < items { visible } else { items };
    let list = Demand::LEAF.repeated(rows + 2).enclosed();
    let pane = list.siblings(Demand::LEAF).enclosed();
    let panes = if depth > 1 { 2 } else { 1 };
    let mut aux = AuxDemand::EMPTY
        .with_text_bytes(usize::MAX)
        .with_part_styles(3);
    aux.node_kinds_mask = (1 << NodeKind::Row as u8)
        | (1 << NodeKind::Column as u8)
        | (1 << NodeKind::ScrollY as u8)
        | (1 << NodeKind::Label as u8)
        | (1 << NodeKind::Button as u8);
    aux.content_icon_kinds = 1 << NodeKind::Button as u8;
    if cfg!(feature = "menu-motion") {
        aux = aux.with_layout_extras(1).with_effects(1);
    }
    FullDemand {
        tree: pane.repeated(panes).enclosed(),
        aux,
    }
}

fn item_text_bytes<A>(item: &MenuItem<'_, A>) -> usize {
    item.title.len().saturating_add(
        item.value
            .map_or(0, |value| 2usize.saturating_add(value.len())),
    )
}

/// Check all contiguous virtual windows and reachable levels. A split view
/// retains its parent's window and its title alongside the current back button.
fn menu_text_bytes<A>(
    items: &[MenuItem<'_, A>],
    rows: usize,
    levels: usize,
    back_label: &str,
    title: Option<&str>,
    parent_bytes: usize,
    split: bool,
) -> usize {
    let mut window = 0usize;
    let mut peak_rows = 0usize;
    for (i, item) in items.iter().enumerate() {
        if i >= rows {
            window -= item_text_bytes(&items[i - rows]);
        }
        window = window.saturating_add(item_text_bytes(item));
        if window > usize::from(u16::MAX) {
            return window;
        }
        peak_rows = peak_rows.max(window);
    }
    let header = title.map_or(0, |title| {
        back_label
            .len()
            .saturating_add(1)
            .saturating_add(title.len())
    });
    let mut peak = parent_bytes
        .saturating_add(peak_rows)
        .saturating_add(header);
    if levels > 1 {
        let parent = if split {
            peak_rows.saturating_add(title.map_or(0, str::len))
        } else {
            0
        };
        for item in items {
            if let MenuTarget::Branch(children) = item.target {
                peak = peak.max(menu_text_bytes(
                    children,
                    rows,
                    levels - 1,
                    back_label,
                    Some(item.title),
                    parent,
                    split,
                ));
            }
        }
    }
    peak
}

impl<A: Copy, T: Borrow<Theme>, F: Fn(u32) -> u32, const N: usize, const H: u16, const R: u16, const D: usize>
    Component for MenuView<'_, '_, A, T, F, N, H, R, D>
{
    const DEMAND: Demand = menu_demand(N, H, R, D).tree;
    const AUX_DEMAND: AuxDemand = menu_demand(N, H, R, D).aux;
    const DEMAND_USES_VIEWPORT: bool = N > window_bound(0, R);
    fn demand_for_viewport(viewport: Size) -> FullDemand {
        menu_demand(N, viewport.height.min(u32::from(H)) as u16, R, D)
    }
    fn planned_text_bytes(&self, viewport: Size) -> Result<usize, BuildError> {
        let height = if Self::DEMAND_USES_VIEWPORT {
            viewport.height.min(u32::from(H)) as u16
        } else {
            H
        };
        let rows = N.min(virtual_window_rows(N, height, R)).max(1);
        let bytes = menu_text_bytes(
            self.menu.items,
            rows,
            D,
            self.menu.back_label,
            None,
            0,
            self.menu.presentation != MenuPresentation::SinglePane,
        );
        if bytes > u16::MAX.into() {
            return Err(BuildError::TextBytes);
        }
        Ok(bytes)
    }
    fn render(self, ui: &mut Children<'_, '_>) -> Result<(), BuildError> {
        let Self { menu, state, theme, sources } = self;
        let t = theme.borrow();
        let fill = NodeProps::new().size(Length::Fill(1), Length::Fill(1));
        let screen_h = if Self::DEMAND_USES_VIEWPORT {
            ui.viewport_size().height.min(u16::MAX.into()) as u16
        } else {
            u16::MAX
        };
        let viewport_width = ui.viewport_size().width;
        ui.row(menu.key, fill.gap(t.spacing()), |panes| {
            for d in menu.displayed(state) {
                let level = state.levels[d];
                let layout = menu.pane(state, d, Rect::new(0, 0, viewport_width, u32::from(state.viewport)), level.offset);
                let items = layout.items;
                if items.len() > N {
                    return Err(panes.business_limit(menu.key));
                }
                let mounted_bound = virtual_window_rows(items.len().max(N), H, R);
                let viewport = (layout.body.h as u16).min(screen_h);
                if viewport > H
                    && items.len() > mounted_bound
                    && virtual_window_rows(items.len(), viewport, state.row) > mounted_bound
                {
                    return Err(panes.business_limit(menu.key));
                }
                let scroll = menu.scroll_key(state, d);
                let panel = Key(scroll.0 + 3);
                panes.container(panel, NodeKind::Column, fill, |pane| {
                    if let Some(header) = menu.header(state, d, layout.header) {
                        let height = Length::Px(header.bounds.h);
                        if let Some(back) = header.back {
                            let text = pane.text_fmt(format_args!("{} {}", back, header.title))?;
                            pane.button(header.key, t.secondary_button().height(height).text(text))?;
                            pane.style_parts(header.key, t.parts.resolve(crate::WidgetClass::MENU_BACK))?;
                        } else {
                            let text = pane.text_dyn(header.title)?;
                            pane.leaf(header.key, NodeKind::Label, t.caption().height(height).text(text))?;
                        }
                    }
                    let count = u32::try_from(items.len()).map_err(|_| BuildError::InvalidRange)?;
                    let height = u32::from(layout.row.get());
                    let offset = pane.for_capacity(layout.offset, (2 * height - 1) as i32);
                    let range = compute_virtual_range(count, height, offset, viewport.into(), 1)?;
                    let window = MenuPane { offset: range.clamped_offset, ..layout };
                    let visible = window.visible(Rect { h: u32::from(viewport), ..window.body });
                    crate::virtual_window_with_range(
                        pane, [scroll, Key(scroll.0 + 1), Key(scroll.0 + 2)],
                        Length::Px(viewport.into()), range,
                        t.scroll_policy(ScrollPolicy::FREE),
                        |p, y| NodeProps {
                            accent: t.accent,
                            parts: t.parts.resolve(crate::WidgetClass::SCROLLBAR),
                            ..p.scroll_offset(y)
                        },
                        |list, rows| window.visit_rows(rows.start as usize..rows.end as usize, visible,
                            |item| menu.item_checked(item), |_, row| {
                            let item = row.item;
                            let text = if let Some(value) = item.value {
                                list.text_fmt(format_args!("{}  {}", item.title, value))?
                            } else {
                                list.text_dyn(item.title)?
                            };
                            let selected = row.ancestor_selected;
                            let style = t.button_state(
                                if selected {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Ghost
                                },
                                item.enabled,
                            );
                            if row.visible && menu.checked.is_some() && item.checked_sources != 0 {
                                list.track_structure(sources(item.checked_sources));
                            }
                            list.button(
                                row.key,
                                style
                                    .height(Length::Px(row.bounds.h))
                                    .text(text)
                                    .icon(row.icon(list.is_rtl()))
                                    .checked(selected || row.checked)
                                    .enabled(item.enabled)
                                    .max_lines(1)
                                    .ellipsis(if item.value.is_some() {
                                        EllipsisMode::Middle
                                    } else {
                                        EllipsisMode::End
                                    })
                                    .text_align(TextAlign::Start),
                            )?;
                            list.style_parts(
                                row.key,
                                t.parts.resolve(crate::WidgetClass::MENU_ITEM),
                            )
                        }),
                    )
                })?;
                #[cfg(feature = "menu-motion")]
                if d == state.depth
                    && let Some(animation) = &state.presentation
                {
                    animation.frame().apply(panes, panel)?;
                }
            }
            Ok(())
        })
    }
}
