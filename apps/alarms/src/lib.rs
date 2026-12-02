#![no_std]
#![forbid(unsafe_code)]
use liuli::component::{Component, Either, container, leaf, text_leaf};
use liuli::prelude::*;
use liuli_widgets::{DialogKeys, DialogOutcome, Navigator, Theme, VirtualRows};
const LIST: Key = Key(10);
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
            viewport: height.saturating_sub(32),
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
/// Maximum list viewport on the official 240 × 536 product.
pub const LIST_VIEWPORT: u16 = 536 - 32;

fn controls<const MAX_VIEWPORT: u16>(
    m: &Model,
    t: &'static Theme,
) -> impl Component + use<MAX_VIEWPORT> {
    let button = move |key, text| {
        leaf(key, NodeKind::Button, move || NodeProps {
            text: TextRef::Static(text),
            ..t.control()
        })
    };
    let page = match m.routes.current() {
        Page::List => Either::First((
            button(Key(3), "告警 / 主题"),
            VirtualRows::<COUNT, ROW, MAX_VIEWPORT>::rows(
                [LIST, Key(11), Key(12)],
                COUNT,
                m.offset,
                m.viewport.min(MAX_VIEWPORT),
                t.scroll_policy(ScrollPolicy::FREE),
                move |id| {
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
            ),
        )),
        Page::Detail(id) | Page::Edit(id) => {
            let edit = matches!(m.routes.current(), Page::Edit(_));
            let value = if edit { m.draft } else { m.threshold };
            Either::Second((
                text_leaf(Key(4), NodeKind::Label, move |buf| {
                    Ok(NodeProps {
                        text: buf.format(format_args!("告警 {:04}", id + 1))?,
                        fg: t.text,
                        height: Length::Px(32),
                        ..NodeProps::new()
                    })
                }),
                liuli_widgets::meter_component(METER, 0..=100, value, t),
                if edit {
                    Either::First((
                        liuli_widgets::numeric_control(Key(5), 0..=100, value, 1, t),
                        button(Key(6), "保存"),
                    ))
                } else {
                    Either::Second(button(Key(7), "编辑阈值"))
                },
                button(Key(8), "Back"),
            ))
        }
    };
    (
        container(
            Key(2),
            NodeKind::Column,
            move || NodeProps {
                align_cross: Align::Stretch,
                ..fill(t)
            },
            page,
        ),
        m.confirm.then(|| {
            liuli_widgets::dialog_component(
                CONFIRM_KEYS,
                liuli_widgets::DialogSpec::confirm("确认", "取消"),
                t,
            )
        }),
    )
}
fn fill(t: &Theme) -> NodeProps {
    NodeProps {
        width: Length::Fill(1),
        height: Length::Fill(1),
        bg: Some(t.background),
        ..NodeProps::new()
    }
}
impl<const MAX_VIEWPORT: u16> App for AlarmApp<MAX_VIEWPORT> {
    type Model = Model;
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
            Msg::Adjust(v) => m.draft = v.clamp(0, 100),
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

    fn resolve_layout(m: &mut Model, layout: &mut LayoutContext<'_>) -> bool {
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

    fn view(m: &Model) -> impl Scene {
        let theme = if m.light { &Theme::LIGHT } else { &Theme::DARK };
        scene(Key(1), fill(theme), controls::<MAX_VIEWPORT>(m, theme))
    }
    fn on_action(_: &Model, a: UiAction) -> Option<Msg> {
        if let Some(out) = CONFIRM_KEYS.resolve(a) {
            return Some(match out {
                DialogOutcome::Confirm => Msg::Save,
                DialogOutcome::Cancel => Msg::Back,
            });
        }
        Some(match (a.key.0, a.kind) {
            (_, ActionKind::Dismiss) | (8, ActionKind::Activate) => Msg::Back,
            (5, ActionKind::SetValue(v)) => Msg::Adjust(v),
            (3, ActionKind::Activate) => Msg::Theme,
            (6, ActionKind::Activate) => Msg::Ask,
            (7, ActionKind::Activate) => Msg::Edit,
            (
                k,
                ActionKind::Activate
                | ActionKind::LongPress
                | ActionKind::SwipeLeft
                | ActionKind::SwipeRight,
            ) if (FIRST..FIRST + COUNT).contains(&k) => Msg::Open(k - FIRST),
            _ => return None,
        })
    }
    fn on_scroll(_: &Model, key: Key, y: i32) -> Option<Msg> {
        (key == LIST).then_some(Msg::Scroll(y))
    }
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
