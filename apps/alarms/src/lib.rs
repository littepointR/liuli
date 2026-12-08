#![no_std]
#![forbid(unsafe_code)]
use liuli::component::{Component, text_leaf};
use liuli::prelude::*;
use liuli_widgets::{DialogKeys, DialogOutcome, Navigator, Theme, VirtualRows};
pub const LIST: Key = Key(10);
const METER: Key = Key(20);
const CONFIRM_KEYS: DialogKeys = DialogKeys::new([Key(30), Key(31), Key(32), Key(33)]);
const FIRST: u32 = 100;
const COUNT: u32 = 1000;
const ROW: u16 = 32;
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Page {
    List,
    Detail(u32),
    Edit(u32),
}
pub struct Model {
    pub routes: Navigator<Page, 2>,
    pub threshold: i16,
    pub draft: i16,
    pub offset: i32,
    pub focus: Option<Key>,
    thresholds: [u8; COUNT as usize],
    viewport: u16,
    pub confirm: bool,
    pub light: bool,
}
impl Model {
    pub fn new(height: u16) -> Self {
        Self {
            routes: Navigator::new(Page::List),
            thresholds: [50; COUNT as usize],
            threshold: 50,
            draft: 50,
            offset: 0,
            focus: None,
            viewport: viewport_for(height),
            confirm: false,
            light: false,
        }
    }
}
#[derive(Copy, Clone, Debug)]
pub enum Msg {
    Open(u32),
    Edit,
    Adjust(i16),
    Ask,
    Save,
    Back,
    Scroll(i32),
    Theme,
}
/// Select a viewport bound when building an automatically sized firmware.
pub struct AlarmApp<const MAX_VIEWPORT: u16>;
/// Maximum list viewport height for a panel of `height` pixels.
pub const fn viewport_for(height: u16) -> u16 {
    height.saturating_sub(32)
}

/// Body font used by the alarm application on firmware and preview hosts.
pub const BODY_FONT: Lf4Font<'static> =
    match Lf4Font::from_bytes(include_bytes!("../assets/body.lf4")) {
        Ok(font) => font,
        Err(_) => panic!("invalid bundled alarm font"),
    };

output_sources! { struct Fields for Model {
    Draft: i16 => draft,
    Routes: [Navigator<Page, 2>] => routes,
    Threshold: i16 => threshold,
    Offset: i32 => offset,
    Viewport: u16 => viewport,
    Confirm: bool => confirm,
    Light: bool => light,
} }
const METER_VALUE: Output = output!(
    value(NodeKind::Custom),
    [value = Fields::Draft.source()],
    value
);
const EDIT_VALUE: Output = Output::slider(Fields::Draft.source());

fn alarm_theme(light: bool) -> &'static Theme {
    #[cfg(test)]
    tests::BUILDS.set(tests::BUILDS.get() + 1);
    if light { &Theme::LIGHT } else { &Theme::DARK }
}

#[liuli::page_widget(component, name = AlarmRows)]
fn alarm_rows<const MAX_VIEWPORT: u16>(offset: i32, viewport: u16, t: &Theme) -> impl Component {
    VirtualRows::<COUNT, ROW, MAX_VIEWPORT>::rows(
        [LIST, Key(11), Key(12)],
        COUNT,
        offset,
        viewport.min(MAX_VIEWPORT),
        t.scroll_policy(ScrollPolicy::FREE),
        move |id| {
            #[cfg(test)]
            tests::ROWS.set(tests::ROWS.get() + 1);
            text_leaf(Key(FIRST + id), NodeKind::Button, move |buf| {
                Ok(t.control()
                    .text(buf.format(format_args!("告警 {:04}", id + 1))?)
                    .input(InputSpec {
                        long_press: true,
                        swipeable: true,
                        ..InputSpec::TRIGGER
                    }))
            })
        },
    )
}

fn row_action(event: UiAction) -> Option<Msg> {
    let id = event.key.0.checked_sub(FIRST)?;
    (id < COUNT
        && matches!(
            event.kind,
            ActionKind::Activate
                | ActionKind::LongPress
                | ActionKind::SwipeLeft
                | ActionKind::SwipeRight
        ))
    .then_some(Msg::Open(id))
}

fn alarm_detail(id: u32, editing: bool, threshold: i16) -> impl Fragment<Msg, Theme> {
    page! { fragment::<Theme>(Key(2)) {
        Label(Key(4)) {
            props: NodeProps::new(); fg: theme.text; height: Px(32);
            text: ui.text_fmt(format_args!("告警 {:04}", id + 1))?;
        }
        if editing {
            liuli_widgets::dsl::Meter(METER) { range: 0..=100; value: 0; output: &METER_VALUE; }
            Slider(Key(5)) {
                props: theme.slider(0); range: 0..=100; output: &EDIT_VALUE;
                changed(v) => Msg::Adjust(v);
            }
            Button(Key(6)) { props: theme.control(); text: "保存"; activated => Msg::Ask; }
        } else {
            liuli_widgets::dsl::Meter(METER) { range: 0..=100; value: threshold; }
            Button(Key(7)) { props: theme.control(); text: "编辑阈值"; activated => Msg::Edit; }
        }
        Button(Key(8)) { props: theme.control(); text: "Back"; activated => Msg::Back; }
    }}
}

page! { page ALARMS(Key(1)) {
    inputs: Fields;
    theme: *alarm_theme(light);
    on_action: |_, event: UiAction| (event.kind == ActionKind::Dismiss).then_some(Msg::Back);
    Column(Key(2)) {
        width: Fill; height: Fill; bg: theme.background; align_cross: Align::Stretch;
        match routes.current() variants([Page::List, Page::Detail(COUNT - 1), Page::Edit(COUNT - 1)]) {
            Page::List => {
                Button(Key(3)) { props: theme.control(); text: "告警 / 主题"; activated => Msg::Theme; }
                AlarmRows::<MAX_VIEWPORT> { offset: offset; viewport: viewport; theme: theme; } => row_action;
            }
            Page::Detail(id) => { include alarm_detail(id, false, threshold); }
            Page::Edit(id) => { include alarm_detail(id, true, 0); }
        }
    }
    if confirm {
        liuli_widgets::dsl::Dialog { keys: CONFIRM_KEYS; confirm: "确认"; cancel: "取消"; }
            => |event| CONFIRM_KEYS.resolve(event).map(|outcome| match outcome {
                DialogOutcome::Confirm => Msg::Save, DialogOutcome::Cancel => Msg::Back,
            });
    }
}}
impl<const MAX_VIEWPORT: u16> App for AlarmApp<MAX_VIEWPORT> {
    type Model = Model;
    ALARMS!();
    type Msg = Msg;
    fn update(m: &mut Model, msg: Msg, _: InstantMs) -> Change {
        match msg {
            Msg::Open(id) if m.routes.current() == Page::List && id < COUNT => {
                m.threshold = m.thresholds[id as usize].into();
                let _ = m.routes.push(Page::Detail(id));
            }
            Msg::Edit => {
                if let Page::Detail(id) = m.routes.current() {
                    m.draft = m.threshold;
                    let _ = m.routes.push(Page::Edit(id));
                }
            }
            Msg::Adjust(v) => return Fields::Draft.set(m, v.clamp(0, 100)),
            Msg::Ask => m.confirm = true,
            Msg::Save if m.confirm => {
                if let Ok(result) = m.routes.pop_with(m.draft)
                    && let Page::Edit(id) = result.from
                {
                    m.thresholds[id as usize] = result.value as u8;
                    m.threshold = result.value;
                }
                m.confirm = false;
            }
            Msg::Back => {
                if m.confirm {
                    m.confirm = false
                } else if m.routes.pop().is_none() {
                    return Change::Unchanged;
                }
            }
            Msg::Scroll(y) => m.offset = y,
            Msg::Theme => m.light = !m.light,
            _ => return Change::Unchanged,
        }
        Change::View
    }
    const ADAPTIVE_LAYOUT: bool = true;
    fn custom_view_sources(_model: &Self::Model, key: Key) -> u32 {
        // The meter's behavior draws only its retained value, size and theme.
        if key == METER { 0 } else { u32::MAX }
    }

    fn resolve_layout(m: &mut Model, layout: &mut LayoutContext<'_>) -> bool {
        #[cfg(test)]
        tests::LAYOUTS.set(tests::LAYOUTS.get() + 1);
        let (Some(page), Some(header)) = (layout.current_rect(Key(2)), layout.current_rect(Key(3)))
        else {
            return false;
        };
        let viewport =
            (page.bottom64() - header.bottom64()).clamp(0, i64::from(MAX_VIEWPORT)) as u16;
        let changed = m.viewport != viewport;
        m.viewport = viewport;
        changed
    }

    page! { interactions(model) {
        scroll(LIST, y) => Some(Msg::Scroll(y));
    }}
    fn page_id(m: &Model) -> u8 {
        match m.routes.current() {
            Page::List => 0,
            Page::Detail(_) => 1,
            Page::Edit(_) => 2,
        }
    }
    fn page_restore(m: &Model, page: u8) -> PageRestore {
        if page == 0 {
            PageRestore {
                scroll_key: Some(LIST),
                scroll_y: m.offset,
                focus_key: m.focus,
            }
        } else {
            PageRestore::default()
        }
    }
    fn on_page_committed(
        m: &mut Model,
        old: u8,
        focus: Option<Key>,
        key: Option<Key>,
        offset: i32,
    ) {
        if old == 0 && key == Some(LIST) {
            m.offset = offset;
            m.focus = focus;
        }
    }
}

#[cfg(test)]
mod tests;
