#![no_std]
#![forbid(unsafe_code)]
use liuli::prelude::Key;
#[cfg(feature = "output-routing")]
use liuli::prelude::{BuildError, Children, Output, OutputValues};
use liuli_widgets::{
    Menu, MenuItem, MenuState,
    flow::{Control, FlowItem, FlowLayout, FlowValues},
};

pub const MENU: Key = Key(10000);
const TITLE: Key = Key(803);
const GAUGE: Key = Key(804);
const HELP: Key = Key(805);
pub const PAGE: FlowLayout<6> = FlowLayout::new([
    FlowItem::new(0, Key(801), Control::Column),
    FlowItem::new(0, Key(802), Control::Row),
    FlowItem::new(1, TITLE, Control::Title),
    FlowItem::new(1, GAUGE, Control::ProgressBar),
    FlowItem::new(0, MENU, Control::Menu),
    FlowItem::new(0, HELP, Control::Label),
]);

/// The deepest menu contains preset rows whose check icons also depend on level.
pub fn level_changes_only_header<const D: usize, T>(state: &MenuState<D, T>) -> bool {
    state.depth() < 2
}

/// Include preset rows when their panel is visible in the direct framebuffer.
pub fn level_readers<const D: usize, T>(state: &MenuState<D, T>) -> &'static [Key] {
    if level_changes_only_header(state) {
        &[TITLE, GAUGE]
    } else {
        &[TITLE, GAUGE, MENU]
    }
}

/// Bind the two retained header leaves in the shared layout.
#[cfg(feature = "output-routing")]
pub fn bind_level_header(
    ui: &mut Children<'_, '_>,
    values: OutputValues<'_>,
    title: &'static Output,
    gauge: &'static Output,
) -> Result<(), BuildError> {
    ui.bind_output(TITLE, values, title)?;
    ui.bind_output(GAUGE, values, gauge)
}

#[derive(Clone, Copy)]
pub enum Setting {
    Level(u8),
    Invert(bool),
}
pub type Settings<'a, const H: u16, const R: u16 = 16> = Menu<'a, Setting, 4, H, R>;

/// Per-product copy is a value binding. Geometry and control roles are shared.
pub struct Values<'a> {
    title: [u8; 32],
    length: usize,
    help: &'a str,
    level: u8,
}
impl<'a> Values<'a> {
    pub fn new(prefix: &str, help: &'a str, level: u8) -> Self {
        let mut title = [0u8; 32];
        let digits = [
            b'0' + level / 100,
            b'0' + level / 10 % 10,
            b'0' + level % 10,
            b'%',
        ];
        let suffix = &digits[if level >= 100 {
            0
        } else if level >= 10 {
            1
        } else {
            2
        }..];
        let mut n = prefix.len().min(title.len() - suffix.len());
        while !prefix.is_char_boundary(n) {
            n -= 1;
        }
        title[..n].copy_from_slice(&prefix.as_bytes()[..n]);
        title[n..n + suffix.len()].copy_from_slice(suffix);
        Self {
            title,
            length: n + suffix.len(),
            help,
            level,
        }
    }
}
impl FlowValues for Values<'_> {
    fn text(&self, key: Key) -> &str {
        if key == TITLE {
            core::str::from_utf8(&self.title[..self.length]).unwrap()
        } else {
            self.help
        }
    }
    fn elevation(&self, key: Key) -> liuli_widgets::Elevation {
        if key == GAUGE {
            liuli_widgets::Elevation::Raised
        } else {
            liuli_widgets::Elevation::Flat
        }
    }
    fn percent(&self, _: Key) -> u8 {
        self.level
    }
}

pub fn with_menu<const H: u16, const R: u16, T>(
    zh: bool,
    level: u8,
    inverted: bool,
    f: impl FnOnce(Settings<'_, H, R>) -> T,
) -> T {
    let presets =
        [(25, "25%"), (50, "50%"), (75, "75%"), (100, "100%")].map(|(v, label)| MenuItem {
            checked: level == v,
            ..MenuItem::action(10 + u16::from(v), label, Setting::Level(v))
        });
    let levels = [
        MenuItem::branch(3, if zh { "预设" } else { "Presets" }, &presets),
        MenuItem::action(4, if zh { "0%" } else { "Reset to 0%" }, Setting::Level(0)),
    ];
    let modes = [
        (false, if zh { "默认" } else { "Normal" }),
        (true, if zh { "换色" } else { "Inverse" }),
    ]
    .map(|(v, label)| MenuItem {
        checked: inverted == v,
        ..MenuItem::action(5 + u16::from(v), label, Setting::Invert(v))
    });
    let root = [
        MenuItem::branch(1, if zh { "数值" } else { "Level" }, &levels),
        MenuItem::branch(2, if zh { "色调" } else { "Display" }, &modes),
    ];
    f(Menu::new(MENU, &root, "<"))
}
