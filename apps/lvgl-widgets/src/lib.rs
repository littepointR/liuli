#![no_std]
#![forbid(unsafe_code)]
mod analytics;
mod locale;
#[cfg(feature = "international")]
extern crate alloc;
#[cfg(feature = "international")]
mod international;
pub use locale::{Locale, Presentation};
mod pages;
pub mod products;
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
    pub presentation: Presentation,
    pub products: &'static [products::Product],
    #[cfg(feature = "international")]
    international: Option<alloc::boxed::Box<international::International>>,
    pub birthday: DateField,
    pub revenue: ChartNavigation,
    visitors: ChartNavigation,
    pub name: ImeController<48>,
    password: ImeController<48>,
    editing: Option<Key>,
    return_to_editor: Option<Key>,
    pub experience: i16,
    team_player: bool,
    hard_working: bool,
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
    revenue_rev: u32,
    visitors_rev: u32,
}
impl Model {
    pub const fn page_index(&self) -> u8 {
        self.page as u8
    }
    pub fn new(size: Size) -> Self {
        Self::with_presentation(size, Presentation::default())
    }
    pub fn with_presentation(size: Size, presentation: Presentation) -> Self {
        let locale = presentation.locale;
        let mut calendar = CalendarState::new(CalendarDate::new(1995, 6, 18)).with_today(None);
        if locale != Locale::English {
            calendar = calendar
                .with_weekday_labels(*locale.weekdays())
                .with_rtl(locale.direction() == LayoutDir::Rtl);
        }
        let controller = |editor| {
            let ime = liuli_widgets::ImeState::new(InputMode::EnLower);
            #[cfg(feature = "international")]
            let ime = ime.with_labels(locale.keyboard_labels());
            ImeController { editor, ime }
        };
        Self {
            page: Page::Profile,
            presentation,
            products: &products::CATALOG,
            #[cfg(feature = "international")]
            international: presentation
                .uses_shaping()
                .then(|| alloc::boxed::Box::new(international::International::new(presentation))),
            birthday: DateField::new(BIRTHDAY, calendar).with_period_picker(Key(1200)),
            name: controller(FixedTextEditor::from_text(locale.text("Elena Smith"))),
            password: controller(
                FixedTextEditor::new()
                    .with_password(true)
                    .with_password_preedit(liuli_widgets::PasswordPreedit::Masked),
            ),
            revenue: ChartNavigation::default(),
            visitors: ChartNavigation::default(),
            editing: None,
            return_to_editor: None,
            experience: 42,
            team_player: true,
            hard_working: false,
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
            revenue_rev: 0,
            visitors_rev: 0,
        }
    }
    pub fn start_slideshow(&mut self, now: InstantMs) {
        self.tour = Some(slideshow::Slideshow::new(now));
    }
    pub fn slideshow_running(&self) -> bool {
        self.tour.is_some()
    }
    fn theme(&self) -> Theme {
        let base = if self.presentation.dark {
            Theme::DARK
        } else {
            Theme::LIGHT
        };
        let base = if self.presentation.large_text {
            base.with_density(liuli_widgets::Density {
                control_height: 44,
                ..base.density
            })
        } else {
            base
        };
        base.with_accent(pages::COLORS[self.palette])
    }
    fn measurer(&self) -> &dyn liuli::core::layout::TextMeasurer {
        #[cfg(feature = "international")]
        if let Some(advanced) = &self.international {
            return &advanced.fonts;
        }
        const BASE: FontSet<'static> = fonts();
        &BASE
    }
    fn editor(&mut self, key: Key) -> &mut ImeController<48> {
        if key == PROFILE_NAME {
            &mut self.name
        } else {
            &mut self.password
        }
    }
    fn field_change(&self, key: Key) -> Change {
        #[cfg(feature = "international")]
        if key == PROFILE_NAME && self.international.is_some() {
            return Change::Sources(ProfileInputs::Name.source().mask() | SHAPED_REV.mask());
        }
        Change::Sources(if key == PROFILE_NAME {
            ProfileInputs::Name.source().mask()
        } else {
            ProfileInputs::Password.source().mask()
        })
    }

    fn cancel_editor(&mut self, key: Key) -> bool {
        #[cfg(feature = "international")]
        if key == PROFILE_NAME
            && let Some(state) = &mut self.international
            && state.name.editor().preedit().is_some()
        {
            return state.input(TextInput::Cancel, &mut self.name.editor);
        }
        self.editor(key).cancel_preedit()
    }

    fn keyboard_input(&mut self, event: Message) -> (bool, bool) {
        let Some(key) = self.editing else {
            return (false, false);
        };
        #[cfg(feature = "international")]
        if key == PROFILE_NAME
            && let Some(state) = &mut self.international
        {
            return state.keyboard(&mut self.name, event);
        }
        let editor = self.editor(key);
        match event {
            Message::Pointer(_, ev) => editor.on_keyboard_pointer(&AsciiImeDict, ev),
            Message::Action(UiAction {
                kind: ActionKind::Nav(dir),
                ..
            }) => (editor.on_keyboard_nav(&AsciiImeDict, dir), false),
            Message::Action(a) => editor.on_keyboard_action(&AsciiImeDict, a.kind),
        }
    }

    fn field_pointer(&mut self, key: Key, ev: PointerEvent) -> bool {
        #[cfg(feature = "international")]
        if let Some(state) = &mut self.international {
            if key == PROFILE_NAME {
                if ev.phase != PointerPhase::Down {
                    return false;
                }
                let changed = state.name.place_caret_at_x(ev.local.x - 8);
                state.sync(&mut self.name.editor);
                return changed;
            }
            return self
                .password
                .on_textbox_pointer_measured(ev, FontId::Body16, &state.fonts);
        }
        self.editor(key)
            .on_textbox_pointer_measured(ev, FontId::Body16, &fonts())
    }

    fn close_keyboard(&mut self) -> bool {
        if let Some(key) = self.editing.take() {
            self.cancel_editor(key);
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
    fn chart_input(&mut self, key: Key, event: Message) -> Change {
        let accent = self.theme().accent;
        let index = usize::from(key == VISITORS);
        let nav = if index == 0 {
            &mut self.revenue
        } else {
            &mut self.visitors
        };
        let changed = with_chart(key, accent, self.presentation.locale, self.tick, |chart| {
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
        if !changed {
            return Change::Unchanged;
        }
        if key == REVENUE {
            ProfileInputs::Revenue.set(self, self.revenue_rev.wrapping_add(1))
        } else {
            ProfileInputs::Visitors.set(self, self.visitors_rev.wrapping_add(1))
        }
    }
}

pub struct WidgetsApp;
output_sources! {
    struct ProfileInputs for Model {
        TeamPlayer: bool => team_player,
        HardWorking: bool => hard_working,
        Experience: i16 => experience,
        Revenue: u32 => revenue_rev,
        Visitors: u32 => visitors_rev,
        Clock: u32 => tick,
        Presentation: [Presentation] => presentation,
        Name: [ImeController<48>] => name,
        Password: [ImeController<48>] => password,
        Birthday: [DateField] => birthday,
    }
}
const fn notice_source(index: usize) -> Source<bool> {
    Source::new(ProfileInputs::END + index as u8)
}
#[cfg(feature = "international")]
const SHAPED_REV: Source<u16> = Source::new(ProfileInputs::END + 6);
const BIRTH_PERIOD: Source<DateField> = Source::new(ProfileInputs::END + 7);
fn birthday_month(model: &Model) -> Option<(u16, u8)> {
    model
        .birthday
        .open_calendar()
        .map(|state| (state.view_year, state.view_month))
}
fn birthday_change(model: &Model, previous: Option<(u16, u8)>) -> Change {
    match (previous, birthday_month(model)) {
        (Some(before), Some(after)) => Change::Sources(
            ProfileInputs::Birthday.source().mask()
                | if before != after {
                    BIRTH_PERIOD.mask()
                } else {
                    0
                },
        ),
        _ => Change::View,
    }
}
fn read_output(m: &Model, source: Source) -> Option<SourceValue<'_>> {
    #[cfg(feature = "international")]
    if source.index() == SHAPED_REV.index() {
        return m
            .international
            .as_ref()
            .map(|state| SourceValue::scalar(state.name.revision_ref()));
    }
    if source.index() == BIRTH_PERIOD.index() {
        return Some(SourceValue::borrowed(&m.birthday));
    }
    if let Some(i) = source.index().checked_sub(usize::from(ProfileInputs::END)) {
        return m.notices.get(i).map(SourceValue::scalar);
    }
    ProfileInputs::read(m, source)
}
#[derive(Clone, Copy)]
pub enum Message {
    Action(UiAction),
    Pointer(Key, PointerEvent),
}
impl App for WidgetsApp {
    type Model = Model;
    type ViewState = ();
    type Msg = Message;
    const ADAPTIVE_LAYOUT: bool = true;
    fn resolve_layout(m: &mut Model, ctx: &mut LayoutContext<'_>) -> bool {
        let size = ctx.current_rect(Key(1)).map_or(m.size, |r| r.size());
        #[allow(unused_mut)]
        let mut changed = size != m.size;
        #[cfg(feature = "international")]
        if let Some(advanced) = &mut m.international
            && let Some(r) = ctx.current_rect(PROFILE_NAME)
            && advanced.resize(r.size())
        {
            changed = true;
        }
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
    const OUTPUT_VIEW: Option<OutputView<Model, ()>> =
        Some(OutputView::model(read_output, pages::view));
    fn custom_view_sources(_model: &Self::Model, _: Key) -> u32 {
        // Chart and dial readers subscribe on their own leaves. Editing and
        // changes to page structure are committed through the full view.
        0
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
            m.cancel_editor(key)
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
            #[cfg(feature = "international")]
            if k == PROFILE_NAME
                && let Some(state) = &mut m.international
            {
                return if state.input(input, &mut m.name.editor) {
                    m.field_change(k)
                } else {
                    Change::Unchanged
                };
            }
            if m.editor(k).editor.apply(input) {
                m.field_change(k)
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
                let previous = birthday_month(m);
                if m.birthday.on_pointer(k, ev) && !stopped {
                    return birthday_change(m, previous);
                }
                stopped
            }
            Message::Pointer(k, ev) if matches!(k, PROFILE_NAME | PROFILE_PASSWORD) => {
                let changed = m.field_pointer(k, ev);
                if ev.phase == PointerPhase::Down && m.open_keyboard(k) {
                    true
                } else if !stopped && changed {
                    return m.field_change(k);
                } else {
                    changed
                }
            }
            Message::Pointer(pages::KEYBOARD, _) if m.editing.is_some() => {
                let key = m.editing.unwrap();
                let rev = m.editor(key).ime.revision();
                let (changed, done) = m.keyboard_input(message);
                if done && m.finish_keyboard() {
                    true
                } else if !stopped && (changed || rev != m.editor(key).ime.revision()) {
                    return m.field_change(key);
                } else {
                    changed
                }
            }
            Message::Pointer(k, _) if matches!(k, REVENUE | VISITORS) => {
                let change = m.chart_input(k, message);
                return if stopped { Change::View } else { change };
            }
            Message::Pointer(_, _) => false,
            Message::Action(a) => {
                if m.page == Page::Profile {
                    let previous = birthday_month(m);
                    if m.birthday.on_action(a) != DateFieldEvent::Unhandled {
                        let closed = m.close_keyboard();
                        return if stopped || closed {
                            Change::View
                        } else {
                            birthday_change(m, previous)
                        };
                    }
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
                    (pages::KEYBOARD, _) if m.editing.is_some() => {
                        let key = m.editing.unwrap();
                        let rev = m.editor(key).ime.revision();
                        let (changed, done) = m.keyboard_input(message);
                        if done && m.finish_keyboard() {
                            true
                        } else if !stopped && (changed || rev != m.editor(key).ime.revision()) {
                            return m.field_change(key);
                        } else {
                            changed
                        }
                    }
                    (Key(67), ActionKind::SetValue(v)) => {
                        let change = ProfileInputs::Experience.set(m, v);
                        return if stopped { Change::View } else { change };
                    }
                    (Key(k @ 68..=69), ActionKind::Toggle | ActionKind::Activate) => {
                        let change = if k == 68 {
                            ProfileInputs::TeamPlayer.set(m, !m.team_player)
                        } else {
                            ProfileInputs::HardWorking.set(m, !m.hard_working)
                        };
                        return if stopped { Change::View } else { change };
                    }
                    (Key(k @ (400..=402 | 405)), ActionKind::Activate | ActionKind::Toggle) => {
                        let i = (k - 400) as usize;
                        m.notices[i] ^= true;
                        return if stopped {
                            Change::View
                        } else {
                            Change::Sources(notice_source(i).mask())
                        };
                    }
                    (k @ (REVENUE | VISITORS), _) => {
                        let change = m.chart_input(k, message);
                        return if stopped { Change::View } else { change };
                    }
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
        let visitors_changed = m.tick / 10 != tick / 10;
        let tick_change = ProfileInputs::Clock.set(m, tick);
        if visitors_changed {
            m.visitors_rev = m.visitors_rev.wrapping_add(1);
        }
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
        if moved {
            Change::View
        } else if animated && visitors_changed {
            tick_change.merge(Change::Sources(ProfileInputs::Visitors.source().mask()))
        } else if animated {
            tick_change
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
            #[cfg(feature = "international")]
            PROFILE_NAME if m.international.is_some() => {
                m.international
                    .as_ref()
                    .unwrap()
                    .paint(props, c, m.editing == Some(PROFILE_NAME))
            }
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
            REVENUE | VISITORS | SUMMARY => with_chart(
                key,
                m.theme().accent,
                m.presentation.locale,
                m.tick,
                |chart| {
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
                },
            ),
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
