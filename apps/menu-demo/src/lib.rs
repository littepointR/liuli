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
pub const HEADER: Key = Key(802);
const TITLE: Key = Key(803);
const GAUGE: Key = Key(804);
pub const HELP: Key = Key(805);
pub const PAGE: FlowLayout<6> = FlowLayout::new([
    FlowItem::new(0, Key(801), Control::Column),
    FlowItem::new(0, HEADER, Control::Row),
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

struct StackWriter<'a> {
    buf: &'a mut [u8],
    len: usize,
}

impl core::fmt::Write for StackWriter<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let mut n = s.len().min(self.buf.len().saturating_sub(self.len));
        while n > 0 && !s.is_char_boundary(n) {
            n -= 1;
        }
        self.buf[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
        self.len += n;
        Ok(())
    }
}

/// Per-product copy is a value binding. Geometry and control roles are shared.
pub struct Values<'a> {
    title: [u8; 32],
    length: usize,
    help: &'a str,
    level: u8,
}
impl<'a> Values<'a> {
    pub fn new(prefix: &str, help: &'a str, level: u8) -> Self {
        use core::fmt::Write;
        let mut title = [0u8; 32];
        let mut writer = StackWriter {
            buf: &mut title,
            len: 0,
        };
        let _ = write!(&mut writer, "{prefix}{level}%");
        let length = writer.len;
        Self {
            title,
            length,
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

#[cfg(feature = "mono")]
mod mono {
    use super::{PAGE, Setting, Values, level_readers, with_menu};
    use liuli::prelude::*;
    use liuli::render::mono::{MonoFont, MonoFrame};
    use liuli::text::misc_fixed::{BOLD_8X13, MEDIUM_6X10};
    use liuli_widgets::{
        MenuOutcome, MenuState,
        flow::mono::{MonoPage, MonoStyle},
    };

    pub const MONO_STYLE: MonoStyle<'static> = MonoStyle {
        title: match MonoFont::new(BOLD_8X13) {
            Some(f) => f,
            None => panic!("invalid 8x13B mono face"),
        },
        body: match MonoFont::new(MEDIUM_6X10) {
            Some(f) => f,
            None => panic!("invalid 6x10 mono face"),
        },
        inset: 2,
        gap: 3,
        row_height: 13,
        meter_height: 6,
        title_leading: 1,
    };

    fn raw_input_label(input: RawInput) -> &'static str {
        match input {
            RawInput::Nav(NavDir::Next) => ">",
            RawInput::Nav(NavDir::Prev) | RawInput::Back => "<",
            RawInput::Activate => "OK",
            _ => "?",
        }
    }

    fn push_str(buf: &mut [u8], len: &mut usize, s: &str) {
        let mut n = s.len().min(buf.len().saturating_sub(*len));
        while n > 0 && !s.is_char_boundary(n) {
            n -= 1;
        }
        buf[*len..*len + n].copy_from_slice(&s.as_bytes()[..n]);
        *len += n;
    }

    fn push_u16(buf: &mut [u8], len: &mut usize, mut value: u16) {
        let mut tmp = [0u8; 5];
        let mut i = tmp.len();
        loop {
            i -= 1;
            tmp[i] = b'0' + (value % 10) as u8;
            value /= 10;
            if value == 0 {
                break;
            }
        }
        let s = core::str::from_utf8(&tmp[i..]).unwrap();
        push_str(buf, len, s);
    }

    fn format_button_help(button: SingleButtonConfig, buf: &mut [u8; 32]) -> u8 {
        let mut len = 0;
        push_str(buf, &mut len, "Tap ");
        push_str(buf, &mut len, raw_input_label(button.short_input));
        push_str(buf, &mut len, "  Hold ");
        push_str(buf, &mut len, raw_input_label(button.mid_input));
        push_str(buf, &mut len, "  ");
        if button.mid_max_ms >= 1000 && button.mid_max_ms.is_multiple_of(1000) {
            push_u16(buf, &mut len, button.mid_max_ms / 1000);
            push_str(buf, &mut len, "s");
        } else if button.mid_max_ms >= 1000 && button.mid_max_ms.is_multiple_of(100) {
            push_u16(buf, &mut len, button.mid_max_ms / 1000);
            push_str(buf, &mut len, ".");
            push_u16(buf, &mut len, (button.mid_max_ms / 100) % 10);
            push_str(buf, &mut len, "s");
        } else {
            push_u16(buf, &mut len, button.mid_max_ms);
            push_str(buf, &mut len, "ms");
        }
        push_str(buf, &mut len, " ");
        push_str(buf, &mut len, raw_input_label(button.long_input));
        len as u8
    }

    /// Board-agnostic mono settings application built on the shared [`PAGE`] layout.
    pub struct MonoMenuDemo<const H: u16> {
        page: MonoPage<'static, { PAGE.node_count() }, 3, { PAGE.meters() }>,
        pub level: u8,
        published_level: u8,
        pub inverted: bool,
        prefix: [u8; 16],
        prefix_len: u8,
        help: [u8; 32],
        help_len: u8,
    }

    impl<const H: u16> MonoMenuDemo<H> {
        #[inline(never)]
        pub fn new(screen: Rect, prefix: &str, button: SingleButtonConfig) -> Self {
            let mut prefix_buf = [0u8; 16];
            let mut prefix_len = 0;
            push_str(&mut prefix_buf, &mut prefix_len, prefix);
            let mut help = [0u8; 32];
            let help_len = format_button_help(button, &mut help);
            Self {
                page: MonoPage::new(&PAGE, MONO_STYLE, screen),
                level: 25,
                published_level: 25,
                inverted: false,
                prefix: prefix_buf,
                prefix_len: prefix_len as u8,
                help,
                help_len,
            }
        }

        pub fn needs_frame(&self) -> bool {
            self.level != self.published_level || self.page.needs_frame()
        }

        pub fn help(&self) -> &str {
            core::str::from_utf8(&self.help[..usize::from(self.help_len)]).unwrap()
        }

        pub fn menu_state(&self) -> &MenuState<3, ()> {
            self.page.menu_state()
        }

        pub fn pressed(&mut self, pressed: bool, now: InstantMs) {
            self.page.pressed(pressed, now);
        }

        pub fn invalidate_values(&mut self) {
            self.page.invalidate_values();
            self.published_level = self.level;
        }

        pub fn input(&mut self, input: RawInput, now: InstantMs) {
            match with_menu::<H, { MONO_STYLE.row_height }, _>(
                false,
                self.level,
                self.inverted,
                |m| self.page.input(m, input, now),
            ) {
                MenuOutcome::Action(Setting::Level(v)) => {
                    self.level = v;
                }
                MenuOutcome::Action(Setting::Invert(v)) => {
                    self.inverted = v;
                    self.page.invert(v);
                }
                _ => (),
            }
        }

        #[inline(never)]
        pub fn frame<const W: usize, const P: usize>(
            &mut self,
            frame: &mut MonoFrame<W, P>,
            now: InstantMs,
        ) -> bool {
            if !self.needs_frame() {
                return false;
            }
            let prefix =
                core::str::from_utf8(&self.prefix[..usize::from(self.prefix_len)]).unwrap();
            let help = core::str::from_utf8(&self.help[..usize::from(self.help_len)]).unwrap();
            let values = |level| Values::new(prefix, help, level);
            let previous = self.published_level;
            self.published_level = self.level;
            with_menu::<H, { MONO_STYLE.row_height }, _>(false, self.level, self.inverted, |menu| {
                if previous == self.level {
                    self.page.draw(frame, &values(self.level), menu, now)
                } else {
                    self.page.draw_updated(
                        frame,
                        &values(previous),
                        &values(self.level),
                        level_readers(self.page.menu_state()),
                        menu,
                        now,
                    )
                }
            })
        }
    }
}

#[cfg(feature = "mono")]
pub use mono::{MONO_STYLE, MonoMenuDemo};

#[cfg(test)]
mod values_tests {
    use super::{TITLE, Values};
    use liuli_widgets::flow::FlowValues;

    #[test]
    fn values_formats_level_and_truncates_utf8_cleanly() {
        assert_eq!(Values::new("OLED ", "help", 0).text(TITLE), "OLED 0%");
        assert_eq!(Values::new("OLED ", "help", 25).text(TITLE), "OLED 25%");
        assert_eq!(Values::new("OLED ", "help", 100).text(TITLE), "OLED 100%");

        let long_zh = "设备亮度设置测试长度超限测试";
        let v = Values::new(long_zh, "help", 75);
        let s = v.text(TITLE);
        assert!(s.len() <= 32);
        assert!(s.starts_with("设备亮度"));
    }
}

#[cfg(all(test, feature = "mono"))]
mod tests {
    use super::MonoMenuDemo;
    use liuli::prelude::*;

    #[test]
    fn mono_demo_formats_button_help_from_config() {
        let demo = MonoMenuDemo::<64>::new(
            Rect::new(0, 0, 128, 64),
            "TEST ",
            SingleButtonConfig::DEFAULT,
        );
        assert_eq!(demo.level, 25);
        assert!(!demo.inverted);
        assert_eq!(demo.help(), "Tap >  Hold OK  2s <");

        let custom = MonoMenuDemo::<64>::new(
            Rect::new(0, 0, 128, 64),
            "ALT ",
            SingleButtonConfig::DEFAULT
                .with_mid_max_ms(1500)
                .with_short_input(RawInput::Nav(NavDir::Prev)),
        );
        assert_eq!(custom.help(), "Tap <  Hold OK  1.5s <");
    }
}
