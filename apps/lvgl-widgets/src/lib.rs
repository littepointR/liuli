#![no_std]
#![forbid(unsafe_code)]
mod analytics;
mod pages;
mod slideshow;

use analytics::*;
use liuli::{core::bitmap::Bitmap, prelude::*};
use liuli_widgets::{
    AsciiImeDict, CalendarDate, CalendarState, ChartNavigation, DropdownState, FixedTextEditor,
    ImeController, InputMode, Theme,
    date_field::{DateField, DateFieldEvent},
};
pub use pages::{BIRTHDAY, PROFILE_NAME, PROFILE_PASSWORD};

const BODY16: Lf4Font<'static> = match Lf4Font::from_bytes(include_bytes!("../assets/body.lf4")) {
    Ok(font) => font,
    Err(_) => panic!("invalid bundled primary font"),
};

pub const fn fonts() -> FontSet<'static> {
    let set = FontSet::single(BODY16);
    #[cfg(feature = "ime-zh-font")]
    let set = set.with_fallback(liuli_widgets::ime::ZH_BODY16);
    set
}
static AVATAR: Bitmap = Bitmap::from_asset(include_bytes!("../assets/avatar.l565")).unwrap();
static CLOTHES: Bitmap = Bitmap::from_asset(include_bytes!("../assets/clothes.l565")).unwrap();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Profile,
    Analytics,
    Shop,
}
pub struct Model {
    pub page: Page,
    pub birthday: DateField,
    pub revenue: ChartNavigation,
    visitors: ChartNavigation,
    pub name: ImeController<48>,
    password: ImeController<48>,
    editing: Option<Key>,
    return_to_editor: Option<Key>,
    pub experience: i16,
    skills: [bool; 2],
    gender: DropdownState,
    notices: [bool; 6],
    palette: usize,
    palette_open: bool,
    tour: Option<slideshow::Slideshow>,
    scroll_limit: i32,
    size: Size,
    chart_sizes: [Size; 2],
    caption_height: u32,
    tick: u32,
    chart_rev: u32,
}
impl Model {
    pub fn new(size: Size) -> Self {
        Self {
            page: Page::Profile,
            birthday: DateField::new(
                BIRTHDAY,
                CalendarState::new(CalendarDate::new(1995, 6, 18)).with_today(None),
            ),
            name: ImeController::with_editor(
                InputMode::EnLower,
                FixedTextEditor::from_text("Elena Smith"),
            ),
            password: ImeController::with_editor(
                InputMode::EnLower,
                FixedTextEditor::new()
                    .with_password(true)
                    .with_password_preedit(liuli_widgets::PasswordPreedit::Masked),
            ),
            revenue: ChartNavigation::default(),
            visitors: ChartNavigation::default(),
            editing: None,
            return_to_editor: None,
            experience: 42,
            skills: [true, false],
            gender: DropdownState::new(2),
            notices: [false, false, true, false, true, false],
            palette: 0,
            palette_open: false,
            tour: None,
            scroll_limit: 0,
            size,
            chart_sizes: [Size::zero(); 2],
            caption_height: 0,
            tick: 0,
            chart_rev: 0,
        }
    }
    pub fn start_slideshow(&mut self, now: InstantMs) {
        self.tour = Some(slideshow::Slideshow::new(now));
    }
    pub fn slideshow_running(&self) -> bool {
        self.tour.is_some()
    }
    fn theme(&self) -> Theme {
        Theme::LIGHT.with_accent(pages::COLORS[self.palette])
    }
    fn editor(&mut self, key: Key) -> &mut ImeController<48> {
        if key == PROFILE_NAME {
            &mut self.name
        } else {
            &mut self.password
        }
    }
    fn close_keyboard(&mut self) -> bool {
        if let Some(key) = self.editing.take() {
            self.editor(key).cancel_preedit();
            true
        } else {
            false
        }
    }
    fn finish_keyboard(&mut self) -> bool {
        self.return_to_editor = self.editing;
        self.close_keyboard()
    }
    fn open_keyboard(&mut self, key: Key) -> bool {
        if self.editing == Some(key) {
            return false;
        }
        self.close_keyboard();
        self.editing = Some(key);
        self.return_to_editor = None;
        true
    }
    fn chart_input(&mut self, key: Key, event: Message) -> bool {
        let accent = self.theme().accent;
        let index = usize::from(key == VISITORS);
        let nav = if index == 0 {
            &mut self.revenue
        } else {
            &mut self.visitors
        };
        let changed = with_chart(key, accent, |chart| {
            let size = match event {
                Message::Pointer(_, ev) => ev.size,
                _ => self.chart_sizes[index],
            };
            let geo = chart.geometry(size, self.caption_height, nav.scroll_x);
            match event {
                Message::Pointer(_, ev) => nav.pointer(geo, ev),
                Message::Action(UiAction {
                    kind: ActionKind::Adjust(n),
                    ..
                }) => nav.step(geo, i32::from(n)),
                Message::Action(UiAction {
                    kind: ActionKind::Nav(NavDir::Left),
                    ..
                }) => nav.step(geo, -1),
                Message::Action(UiAction {
                    kind: ActionKind::Nav(NavDir::Right),
                    ..
                }) => nav.step(geo, 1),
                _ => false,
            }
        });
        if changed {
            self.chart_rev = self.chart_rev.wrapping_add(1);
        }
        changed
    }
}

pub struct WidgetsApp;
#[derive(Clone, Copy)]
pub enum Message {
    Action(UiAction),
    Pointer(Key, PointerEvent),
}
impl App for WidgetsApp {
    type Model = Model;
    type Msg = Message;
    const ADAPTIVE_LAYOUT: bool = true;
    fn resolve_layout(m: &mut Model, ctx: &mut LayoutContext<'_>) -> bool {
        let size = ctx.current_rect(Key(1)).map_or(m.size, |r| r.size());
        let changed = size != m.size;
        m.size = size;
        for (i, k) in [REVENUE, VISITORS].into_iter().enumerate() {
            if let Some(r) = ctx.current_rect(k) {
                m.chart_sizes[i] = r.size();
            }
        }
        m.scroll_limit = ctx
            .tree
            .node_by_key(Key(6 + m.page as u32))
            .and_then(|n| n.scroll_limit())
            .unwrap_or(0);
        m.caption_height = ctx.fonts.line_height(FontId::Small12);
        if m.page == Page::Profile
            && ctx.focus == Some(pages::KEYBOARD)
            && ctx.previous_rect(pages::KEYBOARD).is_some()
            && ctx.current_rect(pages::KEYBOARD).is_none()
        {
            ctx.requested_focus = m.return_to_editor;
        }
        changed
    }
    const NESTED_SCROLL: bool = true;
    fn on_pre_scroll(
        m: &mut Model,
        _: Key,
        delta: i32,
        _: ScrollPhase,
        _: InstantMs,
    ) -> (i32, Change) {
        let stopped = delta != 0 && m.tour.take().is_some();
        (
            0,
            if stopped {
                Change::View
            } else {
                Change::Unchanged
            },
        )
    }
    fn view(m: &Model) -> impl Scene {
        pages::view(m)
    }
    fn page_id(m: &Model) -> u8 {
        m.page as u8
    }
    fn is_tab_key(key: Key) -> bool {
        (10..=12).contains(&key.0)
    }
    fn on_action(_: &Model, a: UiAction) -> Option<Message> {
        Some(Message::Action(a))
    }
    fn on_pointer(_: &Model, key: Key, ev: PointerEvent) -> Option<Message> {
        Some(Message::Pointer(key, ev))
    }
    fn on_focus_lost(
        m: &mut Model,
        page: u8,
        key: Key,
        next: Option<Key>,
        _: InstantMs,
    ) -> Option<Change> {
        if page == Page::Profile as u8
            && key == pages::KEYBOARD
            && let Some(editor) = m.editing
            && next != Some(editor)
        {
            return m.close_keyboard().then_some(Change::View);
        }
        if page != Page::Profile as u8
            || !matches!(key, PROFILE_NAME | PROFILE_PASSWORD)
            || next == Some(pages::KEYBOARD)
        {
            return None;
        }
        let changed = if m.editing == Some(key) {
            m.close_keyboard()
        } else {
            m.editor(key).cancel_preedit()
        };
        Some(if changed {
            Change::View
        } else {
            Change::Unchanged
        })
    }
    fn text_target_for_focus(m: &Model, focused: Key) -> Key {
        if focused == pages::KEYBOARD {
            m.editing.unwrap_or(focused)
        } else {
            focused
        }
    }
    fn accepts_text(m: &Model, k: Key) -> bool {
        m.page == Page::Profile && matches!(k, PROFILE_NAME | PROFILE_PASSWORD)
    }
    fn update_text(m: &mut Model, k: Key, input: TextInput<'_>, _: InstantMs) -> Option<Change> {
        Self::accepts_text(m, k).then(|| {
            if m.editor(k).editor.apply(input) {
                Change::View
            } else {
                Change::Unchanged
            }
        })
    }
    fn local_back(m: &Model, _: Option<Key>) -> Option<Message> {
        m.editing.map(|_| {
            Message::Action(UiAction {
                key: pages::KEYBOARD,
                kind: ActionKind::Dismiss,
            })
        })
    }
    fn update(m: &mut Model, message: Message, _: InstantMs) -> Change {
        let stopped = m.tour.take().is_some();
        let changed = match message {
            Message::Pointer(k, ev) if k == m.birthday.calendar_key() => {
                m.birthday.on_pointer(k, ev)
            }
            Message::Pointer(k, ev) if matches!(k, PROFILE_NAME | PROFILE_PASSWORD) => {
                let changed = m
                    .editor(k)
                    .on_textbox_pointer_measured(ev, FontId::Body16, &fonts());
                (ev.phase == PointerPhase::Down && m.open_keyboard(k)) || changed
            }
            Message::Pointer(pages::KEYBOARD, ev) if m.editing.is_some() => {
                let (changed, done) = m
                    .editor(m.editing.unwrap())
                    .on_keyboard_pointer(&AsciiImeDict, ev);
                (done && m.finish_keyboard()) || changed
            }
            Message::Pointer(k, _) if matches!(k, REVENUE | VISITORS) => m.chart_input(k, message),
            Message::Pointer(_, _) => false,
            Message::Action(a) => {
                if m.page == Page::Profile && m.birthday.on_action(a) != DateFieldEvent::Unhandled {
                    m.close_keyboard();
                    return Change::View;
                }
                if m.page == Page::Profile
                    && m.gender.on_action(a, Key(54), Key(55), 59, 3).0 == Change::View
                {
                    return Change::View;
                }
                match (a.key, a.kind) {
                    (Key(k @ 10..=12), ActionKind::Activate) => {
                        m.close_keyboard();
                        m.palette_open = false;
                        m.page = [Page::Profile, Page::Analytics, Page::Shop][(k - 10) as usize];
                        true
                    }
                    (Key(13), ActionKind::Activate) => {
                        m.palette_open = !m.palette_open;
                        true
                    }
                    (Key(k @ 81..=83), ActionKind::Activate) => {
                        m.palette = (k - 81) as usize;
                        m.palette_open = false;
                        true
                    }
                    (k @ (PROFILE_NAME | PROFILE_PASSWORD), ActionKind::Activate) => {
                        m.open_keyboard(k)
                    }
                    (pages::KEYBOARD, ActionKind::Dismiss) => m.finish_keyboard(),
                    (pages::KEYBOARD, kind) if m.editing.is_some() => {
                        let ctrl = m.editor(m.editing.unwrap());
                        if let ActionKind::Nav(dir) = kind {
                            ctrl.on_keyboard_nav(&AsciiImeDict, dir)
                        } else {
                            let (changed, done) = ctrl.on_keyboard_action(&AsciiImeDict, kind);
                            (done && m.finish_keyboard()) || changed
                        }
                    }
                    (Key(67), ActionKind::SetValue(v)) => {
                        m.experience = v;
                        true
                    }
                    (Key(k @ 68..=69), ActionKind::Toggle | ActionKind::Activate) => {
                        m.skills[(k - 68) as usize] ^= true;
                        true
                    }
                    (Key(k @ (400..=402 | 405)), ActionKind::Activate | ActionKind::Toggle) => {
                        m.notices[(k - 400) as usize] ^= true;
                        true
                    }
                    (k @ (REVENUE | VISITORS), _) => m.chart_input(k, message),
                    _ => false,
                }
            }
        };
        if changed || stopped {
            Change::View
        } else {
            Change::Unchanged
        }
    }
    fn next_deadline(m: &Model, now: InstantMs) -> Option<InstantMs> {
        let period = if m.tour.is_some() {
            32
        } else if m.page == Page::Analytics {
            100
        } else {
            return None;
        };
        Some(InstantMs(
            now.0.saturating_sub(now.0 % period).saturating_add(period),
        ))
    }
    fn on_timer(m: &mut Model, now: InstantMs) -> Change {
        let tick = (now.0 / 100) as u32;
        let animated = m.page == Page::Analytics && m.tick != tick;
        m.tick = tick;
        let mut moved = false;
        if let Some(tour) = &mut m.tour {
            let old = tour.offset;
            if tour.advance(now, m.scroll_limit) {
                m.page = match m.page {
                    Page::Profile => Page::Analytics,
                    Page::Analytics => Page::Shop,
                    Page::Shop => Page::Profile,
                };
                moved = true;
            } else {
                moved = old != tour.offset;
            }
        }
        if animated || moved {
            Change::View
        } else {
            Change::Unchanged
        }
    }
    fn paint_model(
        m: &Model,
        key: Key,
        props: &StoredProps,
        c: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        match key {
            k if k == m.birthday.calendar_key() => m.birthday.paint(props, c),
            PROFILE_NAME | PROFILE_PASSWORD => liuli_widgets::paint_text_box(
                if key == PROFILE_NAME {
                    &m.name.editor
                } else {
                    &m.password.editor
                },
                props,
                c.state,
                c,
            ),
            pages::KEYBOARD => {
                let ed = if m.editing == Some(PROFILE_NAME) {
                    &m.name
                } else {
                    &m.password
                };
                liuli_widgets::paint_soft_keyboard(&ed.ime, &AsciiImeDict, props, c)
            }
            REVENUE | VISITORS | SUMMARY => with_chart(key, m.theme().accent, |chart| {
                let nav = if key == VISITORS {
                    &m.visitors
                } else {
                    &m.revenue
                };
                let (offset, cursor) = if key == SUMMARY {
                    (0, liuli_widgets::ChartCursor::default())
                } else {
                    (nav.scroll_x, nav.display_cursor())
                };
                chart.paint(
                    chart.geometry(c.size(), c.line_height(FontId::Small12), offset),
                    cursor,
                    props,
                    c,
                )
            }),
            TARGET | SESSIONS | SPEED => dial(key, m.tick, props, c),
            Key(25) | Key(310..=314) => {
                let size = c.size();
                c.bitmap_fit(
                    Rect::new(0, 0, size.width, size.height),
                    if key == Key(25) { &AVATAR } else { &CLOTHES },
                    liuli::core::bitmap::ImageFit::Contain,
                    0,
                    15,
                )
            }
            Key(400..=405) => liuli_widgets::paint_checkbox(props, c.state, c),
            _ => Ok(()),
        }
    }
}
