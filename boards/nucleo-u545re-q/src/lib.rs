#![no_std]
#![forbid(unsafe_code)]

use liuli::prelude::*;
use liuli_widgets::{ColorScheme, Density, Menu, MenuItem, MenuOutcome, MenuState, Motion, Theme};

pub mod panel;
pub const WIDTH: usize = 128;
pub const HEIGHT: usize = 64;
pub const SCREEN: Rect = Rect::new(0, 0, WIDTH as u32, HEIGHT as u32);
pub struct OledDemo;

#[derive(Clone, Copy)]
pub enum Setting {
    Level(u8),
    Invert(bool),
}

pub struct Model {
    pub level: u8,
    pub inverted: bool,
    pub menu: MenuState<3>,
}
impl Default for Model {
    fn default() -> Self {
        Self {
            level: 25,
            inverted: false,
            menu: MenuState::default(),
        }
    }
}

pub enum Msg {
    Action(UiAction),
    Scroll(Key, i32),
}

const MENU: Key = Key(32);
type Settings<'a> = Menu<'a, Setting, 5, 64, 12>;
/// Stable row key exposed to board inspection and the independent host replay.
pub const fn item_key(id: u16) -> Key {
    Settings::new(MENU, &[], "<").item_key(id)
}

impl Model {
    fn settings<T>(&self, f: impl FnOnce(Settings<'_>) -> T) -> T {
        settings(self.level, self.inverted, f)
    }

    fn theme(&self) -> Theme {
        let black = u16_to_rgb565(0);
        let white = u16_to_rgb565(0xffff);
        let (paper, ink) = if self.inverted {
            (white, black)
        } else {
            (black, white)
        };
        let base = Theme::DARK;
        base.with_colors(ColorScheme {
            background: paper,
            surface: paper,
            surface_alt: paper,
            border: ink,
            text: ink,
            text_muted: ink,
            accent: ink,
            on_accent: paper,
            focus: ink,
            ..base.colors
        })
        .with_density(Density {
            control_height: 13,
            pad_x: 2,
            pad_y: 0,
            spacing: 0,
            ..Density::COMPACT
        })
        .with_shape(liuli_widgets::Shape {
            radius_sm: 0,
            radius_md: 0,
            border_width: 0,
            ..base.shape
        })
        .with_interaction(base.interaction.with_focus(FocusRingStyle {
            enabled: true,
            width: 1,
            offset: 0,
            rounded: false,
        }))
        .with_motion(Motion::REDUCED)
    }
}

fn settings<T>(level: u8, inverted: bool, f: impl FnOnce(Settings<'_>) -> T) -> T {
    let presets =
        [(25, "25%"), (50, "50%"), (75, "75%"), (100, "100%")].map(|(v, label)| MenuItem {
            checked: level == v,
            ..MenuItem::action(10 + u16::from(v), label, Setting::Level(v))
        });
    let levels = [
        MenuItem::branch(3, "Presets", &presets),
        MenuItem::action(4, "Reset to 0%", Setting::Level(0)),
    ];
    let modes = [(false, "Normal"), (true, "Inverse")].map(|(v, label)| MenuItem {
        checked: inverted == v,
        ..MenuItem::action(5 + u16::from(v), label, Setting::Invert(v))
    });
    let root = [
        MenuItem::branch(1, "Level", &levels),
        MenuItem::branch(2, "Display", &modes),
    ];
    f(Menu::new(MENU, &root, "<"))
}

impl App for OledDemo {
    type Model = Model;
    type Msg = Msg;
    const ADAPTIVE_LAYOUT: bool = true;

    fn view(m: &Model) -> impl Scene {
        let t = m.theme();
        let fill = Length::Fill(1);
        layout(Key(1), NodeProps::new().bg(t.background), move |root| {
            root.column(
                Key(2),
                NodeProps::new()
                    .size(fill, fill)
                    .padding(EdgeInsets::symmetric(2, 0)),
                |col| {
                    col.row(
                        Key(3),
                        NodeProps::new()
                            .size(fill, Length::Px(14))
                            .gap(3)
                            .align_cross(Align::Center),
                        |line| {
                            let text = line.text_fmt(format_args!("U545 {}%", m.level))?;
                            line.label(
                                Key(4),
                                NodeProps::new().fg(t.text).font(FontId::Title20).text(text),
                            )?;
                            line.progress_bar(
                                Key(5),
                                NodeProps::new()
                                    .size(fill, Length::Px(6))
                                    .bg(t.background)
                                    .border(t.text, 1)
                                    .accent(t.text)
                                    .range(0, 100, 1)
                                    .value(i16::from(m.level)),
                            )
                        },
                    )?;
                    m.settings(|menu| col.show(menu.component(&m.menu, t)))?;
                    col.label(
                        Key(6),
                        NodeProps::new()
                            .size(fill, Length::Px(10))
                            .fg(t.text)
                            .text(TextRef::Static("Tap >  Hold OK  2s <")),
                    )
                },
            )
        })
    }
    fn resolve_layout(m: &mut Model, cx: &mut LayoutContext<'_>) -> bool {
        let t = m.theme();
        settings(m.level, m.inverted, |menu| {
            menu.resolve_layout(&mut m.menu, t, cx)
        })
    }
    fn layout_committed(m: &mut Model) {
        m.menu.layout_committed();
    }
    fn local_back(m: &Model, focus: Option<Key>) -> Option<Msg> {
        m.settings(|menu| {
            menu.can_back(&m.menu, focus)
                .then_some(Msg::Action(UiAction {
                    key: menu.back_key(),
                    kind: ActionKind::Dismiss,
                }))
        })
    }
    fn on_action(_: &Model, event: UiAction) -> Option<Msg> {
        Some(Msg::Action(event))
    }
    fn on_scroll(_: &Model, key: Key, y: i32) -> Option<Msg> {
        Some(Msg::Scroll(key, y))
    }
    fn update(m: &mut Model, msg: Msg, now: InstantMs) -> Change {
        let t = m.theme();
        settings(m.level, m.inverted, |menu| match msg {
            Msg::Scroll(k, y) => menu.scroll(&mut m.menu, k, y),
            Msg::Action(e) => match menu.handle(&mut m.menu, e, t, now) {
                MenuOutcome::Action(Setting::Level(v)) => {
                    m.level = v;
                    Change::View
                }
                MenuOutcome::Action(Setting::Invert(v)) => {
                    m.inverted = v;
                    Change::View
                }
                MenuOutcome::Navigated => Change::View,
                _ => Change::Unchanged,
            },
        })
    }
}

pub fn fonts() -> FontSet<'static> {
    use liuli::text::misc_fixed::{bold_8x13, medium_6x10};
    FontSet::single(medium_6x10()).with_title(bold_8x13())
}

/// B1 is active high. Classify exactly once on the debounced release so a
/// two-second Back never sends an earlier Activate into a different level.
#[derive(Default)]
pub struct Button {
    sample: bool,
    held: bool,
    changed_at: u64,
    pressed_at: u64,
}
impl Button {
    pub fn sample(&mut self, pressed: bool, now: InstantMs) -> Option<RawInput> {
        if pressed != self.sample {
            self.sample = pressed;
            self.changed_at = now.0;
        }
        if self.held == self.sample || now.0.saturating_sub(self.changed_at) < 30 {
            return None;
        }
        self.held = self.sample;
        if self.held {
            self.pressed_at = self.changed_at;
            return None;
        }
        Some(match self.changed_at.saturating_sub(self.pressed_at) {
            0..600 => RawInput::Nav(NavDir::Next),
            600..2000 => RawInput::Activate,
            _ => RawInput::Back,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn b1_debounces_both_edges_and_classifies_once_on_release() {
        for (duration, expected) in [
            (20, None),
            (599, Some(RawInput::Nav(NavDir::Next))),
            (600, Some(RawInput::Activate)),
            (1999, Some(RawInput::Activate)),
            (2000, Some(RawInput::Back)),
        ] {
            let mut b = Button::default();
            for t in 0..duration + 100 {
                let bouncing =
                    matches!(t, 0 | 2 | 4) || (t >= duration && matches!(t - duration, 0 | 2 | 4));
                let pressed = (t < duration) ^ bouncing;
                let event = b.sample(pressed, InstantMs(t));
                if t == duration + 35 {
                    assert_eq!(event, expected, "{duration}");
                } else {
                    assert_eq!(event, None, "{duration}, {t}");
                }
            }
        }
    }
}
