#![no_std]
#![forbid(unsafe_code)]
use liuli::prelude::{Key, output_sources};
#[cfg(any(feature = "mono", test))]
use liuli::prelude::NodeKind;
#[cfg(any(feature = "output-routing", test))]
use liuli::prelude::OutputValues;
#[doc(hidden)]
pub use liuli;
use liuli_widgets::{
    Menu, MenuItem,
    page::{PageBody, InlineText},
};

#[cfg(feature = "output-routing")]
use liuli_widgets::MenuState;
#[cfg(any(feature = "mono", test))]
use liuli_widgets::page::{LeafPlan, LeafStorage};
#[cfg(feature = "mono")]
use liuli_widgets::page::{LeafValue, LeafValues};

pub const MENU: Key = Key(10000);
pub const HEADER: Key = Key(802);
pub const TITLE: Key = Key(803);
pub const GAUGE: Key = Key(804);
pub const HELP: Key = Key(805);
/// Bind a product's level field and its localized prefix to the shared readout.
/// The prefix expression may borrow additional fields. The gauge only reads level.
#[macro_export]
macro_rules! menu_readout {
    ($level:expr, [$($fields:tt)*] => $prefix:expr) => {{
        $crate::menu_readout!(@page DEFINITION, $level, [$($fields)*] => $prefix);
        (&DEFINITION, $level.mask())
    }};
    (@page $name:ident, $level:expr, [$($fields:tt)*] => $prefix:expr) => {
        const TITLE_PROGRAM: $crate::liuli::prelude::Output =
            $crate::liuli::prelude::text_output!([value = $level, $($fields)*], "{}{}%", $prefix, value);
        const GAUGE_PROGRAM: $crate::liuli::prelude::Output =
            $crate::liuli::prelude::output!(progress, [value = $level], i16::from(value));
        $crate::liuli::prelude::page! {
            page $name {
                Column($crate::liuli::prelude::Key(801)) {
                    Row($crate::HEADER) {
                        Label($crate::TITLE) { variant: Title; output: &TITLE_PROGRAM; }
                        ProgressBar($crate::GAUGE) { output: &GAUGE_PROGRAM; }
                    }
                    Custom($crate::MENU) {}
                    Label($crate::HELP) { variant: Caption; }
                }
            }
        }
    };
}

/// Mount the shared menu, optionally including its header and help text in the available space.
#[cfg(feature = "output-routing")]
pub fn mount_menu<'a, const H: u16, const R: u16, const D: usize, const N: usize, const B: usize, const W: usize, const Q: usize>(
    ui: &mut liuli::prelude::Children<'_, '_>, menu: Settings<'_, H, R>, state: &MenuState<D>,
    theme: &liuli_widgets::Theme, values: OutputValues<'a>,
    readout: (&'static liuli::core::view::FixedPage<N, B, W, Q>, u32), help: Option<&'a str>,
) -> Result<(), liuli::prelude::BuildError> {
    let component = || menu.component_with_sources(state, theme, |fields| {
        if fields & ReadoutFields::Level.source().mask() != 0 { readout.1 } else { 0 }
    });
    if let Some(help) = help {
        use liuli::core::layout::flow::{Axis, FlowNode};
        use liuli::prelude::{Align, EdgeInsets, Length, NodeKind, NodeProps};

        let fill = Length::Fill(1);
        readout.0.mount_children(ui, values, theme, |ui, site, props| {
            match site.kind {
                NodeKind::Custom => {
                    ui.show(component())?;
                    return Ok(true);
                }
                NodeKind::Row | NodeKind::Column => {
                    props.parts = NodeProps::new().parts;
                    if site.grows(Axis::Horizontal) { *props = props.width(fill); }
                    if site.grows(Axis::Vertical) { *props = props.height(fill); }
                    if site.is_content_root() {
                        *props = props.size(fill, fill).bg(theme.background)
                            .padding(EdgeInsets::symmetric(theme.density.pad_x, 0));
                    } else if site.kind == NodeKind::Row {
                        *props = props.gap(theme.spacing()).align_cross(Align::Center);
                    }
                }
                NodeKind::Label if site.key == HELP => props.text = ui.text_dyn(help)?,
                NodeKind::ProgressBar => *props = props.width(fill),
                _ => {}
            }
            Ok(false)
        })?;
        #[cfg(feature = "elevation")]
        ui.decorate(GAUGE, theme.elevation(liuli_widgets::Elevation::Raised))?;
        Ok(())
    } else {
        ui.show(component())
    }
}

#[derive(Clone, Copy)]
pub enum Setting {
    Level(u8),
    Invert(bool),
}
pub type Settings<'a, const H: u16, const R: u16 = 16> = Menu<'a, Setting, 4, H, R>;

type Prefix = InlineText<32>;
struct Readout {
    prefix: Prefix,
    level: i16,
    inverted: bool,
}
output_sources! {
    struct ReadoutFields for Readout {
        Prefix: [Prefix] => prefix,
        Level: i16 => level,
        Inverted: bool => inverted,
    }
}
menu_readout!(@page MENU_DEFINITION, ReadoutFields::Level.source(),
    [ref prefix = ReadoutFields::Prefix.source()] => prefix);
pub const PAGE: PageBody = MENU_DEFINITION.body();

#[cfg(any(feature = "mono", test))]
const MENU_OUTPUTS: &liuli::core::view::fixed_page::PageOutputs<{ MENU_DEFINITION.outputs().len() }> =
    MENU_DEFINITION.outputs();
#[cfg(any(feature = "mono", test))]
const TITLES: usize = MENU_OUTPUTS.target_count(NodeKind::Label);
#[cfg(any(feature = "mono", test))]
const METERS: usize = MENU_OUTPUTS.target_count(NodeKind::ProgressBar);
#[cfg(any(feature = "mono", test))]
type PublishedReadout = LeafStorage<TITLES, METERS, 32>;
#[cfg(any(feature = "mono", test))]
const LEAVES: LeafPlan<{ MENU_OUTPUTS.len() }, TITLES, METERS> = LeafPlan::new(MENU_OUTPUTS);

#[cfg(any(feature = "mono", test))]
pub struct MenuReadout {
    model: Readout,
    published: PublishedReadout,
}

#[cfg(any(feature = "mono", test))]
impl MenuReadout {
    pub const fn new(prefix: &str, level: u8) -> Self {
        Self {
            model: Readout { prefix: Prefix::new(prefix), level: level as i16, inverted: false },
            published: PublishedReadout::EMPTY,
        }
    }

    pub fn level(&self) -> u8 {
        self.model.level as u8
    }
}

fn checked(item: &MenuItem<'_, Setting>, level: u8, inverted: bool) -> bool {
    match item.target {
        liuli_widgets::menu::MenuTarget::Action(Setting::Level(v)) => item.id != 4 && v == level,
        liuli_widgets::menu::MenuTarget::Action(Setting::Invert(v)) => v == inverted,
        _ => false,
    }
}

pub fn with_menu<const H: u16, const R: u16, T>(
    zh: bool,
    level: u8,
    inverted: bool,
    f: impl FnOnce(Settings<'_, H, R>) -> T,
) -> T {
    type Item = MenuItem<'static, Setting>;
    const PRESETS: &[Item] = &[
        Item::action(35, "25%", Setting::Level(25)).checked_from(ReadoutFields::Level.source().mask()),
        Item::action(60, "50%", Setting::Level(50)).checked_from(ReadoutFields::Level.source().mask()),
        Item::action(85, "75%", Setting::Level(75)).checked_from(ReadoutFields::Level.source().mask()),
        Item::action(110, "100%", Setting::Level(100)).checked_from(ReadoutFields::Level.source().mask()),
    ];
    const fn items<const ZH: bool>() -> [Item; 2] {
        let levels = const { &[
            Item::branch(3, if ZH { "预设" } else { "Presets" }, PRESETS).checked_from(0),
            Item::action(4, if ZH { "0%" } else { "Reset to 0%" }, Setting::Level(0)).checked_from(0),
        ] };
        let modes = const { &[
            Item::action(5, if ZH { "默认" } else { "Normal" }, Setting::Invert(false)).checked_from(ReadoutFields::Inverted.source().mask()),
            Item::action(6, if ZH { "换色" } else { "Inverse" }, Setting::Invert(true)).checked_from(ReadoutFields::Inverted.source().mask()),
        ] };
        [
            Item::branch(1, if ZH { "数值" } else { "Level" }, levels).checked_from(0),
            Item::branch(2, if ZH { "色调" } else { "Display" }, modes).checked_from(0),
        ]
    }
    const EN: [Item; 2] = items::<false>();
    const ZH: [Item; 2] = items::<true>();
    let row_checked = |item: &MenuItem<'_, Setting>| checked(item, level, inverted);
    f(Menu { checked: Some(&row_checked), ..Menu::new(MENU, if zh { &ZH } else { &EN }, "<") })
}

#[cfg(feature = "mono")]
mod mono {
    use super::{MenuReadout, PAGE, ReadoutFields, Setting, Settings, LEAVES, HELP, GAUGE, LeafValue, LeafValues, with_menu};
    use liuli::prelude::*;
    use liuli::render::mono::{MonoFont, MonoFrame};
    use liuli::text::misc_fixed::{BOLD_8X13, MEDIUM_6X10};
    use liuli_widgets::{
        MenuOutcome, menu::MenuPath,
        page::{PageState, InkStyle},
    };

    pub const MONO_STYLE: &InkStyle<'static> = &InkStyle {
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

    /// Button legend derived from the board's input mapping. A board with a
    /// fixed mapping can place the finished legend in its firmware image.
    pub struct ButtonHelp {
        bytes: [u8; 32],
        len: usize,
    }

    impl ButtonHelp {
        pub const fn new(button: SingleButtonConfig) -> Self {
            let mut text = Self { bytes: [0; 32], len: 0 };
            text.push(b"Tap ");
            text.input(button.short_input);
            text.push(b"  Hold ");
            text.input(button.mid_input);
            text.push(b"  ");
            let ms = button.mid_max_ms;
            if ms >= 1000 && ms.is_multiple_of(100) {
                text.number(ms / 1000);
                if !ms.is_multiple_of(1000) {
                    text.push(b".");
                    text.number(ms / 100 % 10);
                }
                text.push(b"s");
            } else {
                text.number(ms);
                text.push(b"ms");
            }
            text.push(b" ");
            text.input(button.long_input);
            text
        }

        const fn input(&mut self, input: RawInput) {
            self.push(match input {
                RawInput::Nav(NavDir::Next) => b">",
                RawInput::Nav(NavDir::Prev) | RawInput::Back => b"<",
                RawInput::Activate => b"OK",
                _ => b"?",
            });
        }

        const fn push(&mut self, bytes: &[u8]) {
            let mut i = 0;
            while i < bytes.len() && self.len < self.bytes.len() {
                self.bytes[self.len] = bytes[i];
                self.len += 1;
                i += 1;
            }
        }

        const fn number(&mut self, mut value: u16) {
            let mut digits = [0; 5];
            let mut start = digits.len();
            loop {
                start -= 1;
                digits[start] = b'0' + (value % 10) as u8;
                value /= 10;
                if value == 0 { break; }
            }
            self.push(digits.split_at(start).1);
        }

        pub fn as_str(&self) -> &str {
            core::str::from_utf8(self.bytes.split_at(self.len).0).unwrap()
        }
    }

    pub type MenuPage = PageState<'static, { PAGE.node_count() }, 3, { PAGE.count(NodeKind::ProgressBar) }>;

    impl MenuReadout {
        pub fn draw<const H: u16, const R: u16, const W: usize, const P: usize>(
            &mut self,
            page: &mut MenuPage,
            frame: &mut MonoFrame<W, P>,
            menu: Settings<'_, H, R>,
            help: &str,
            level: u8,
            now: InstantMs,
        ) -> bool {
            let change = ReadoutFields::Level.set(&mut self.model, level.into());
            self.draw_change(page, frame, menu, help, change, now)
        }

        pub(super) fn draw_change<const H: u16, const R: u16, const W: usize, const P: usize>(
            &mut self, page: &mut MenuPage, frame: &mut MonoFrame<W, P>, menu: Settings<'_, H, R>,
            help: &str, change: Change, now: InstantMs,
        ) -> bool {
            let extras = LeafValues { values: [(HELP, LeafValue::Text(help))], raised: &[GAUGE] };
            page.draw_model(frame, &LEAVES, &mut self.published,
                OutputValues::new(&|s| ReadoutFields::read(&self.model, s)), change, extras, &[menu], now,
            ).expect("menu outputs match the page declaration")
        }
    }

    /// Board-agnostic mono settings application built on the shared [`PAGE`] layout.
    pub struct MonoMenuDemo<const H: u16> {
        page: MenuPage,
        pub level: u8,
        published: MenuReadout,
        pub inverted: bool,
        help: ButtonHelp,
    }

    impl<const H: u16> MonoMenuDemo<H> {
        #[inline(never)]
        pub fn new(screen: Rect, prefix: &str, button: SingleButtonConfig) -> Self {
            Self::with_help(screen, prefix, ButtonHelp::new(button))
        }

        pub fn with_help(screen: Rect, prefix: &str, help: ButtonHelp) -> Self {
            let prefix = &prefix[..prefix.floor_char_boundary(16)];
            Self {
                page: PageState::new(&PAGE, MONO_STYLE, screen),
                level: 25,
                published: MenuReadout::new(prefix, 25),
                inverted: false,
                help,
            }
        }

        pub fn needs_frame(&self) -> bool {
            self.level != self.published.level() || self.page.needs_frame()
        }

        pub fn help(&self) -> &str {
            self.help.as_str()
        }

        pub fn menu_state(&self) -> &MenuPath<3> {
            self.page.menu_state()
        }

        pub fn pressed(&mut self, pressed: bool, now: InstantMs) {
            self.page.pressed(pressed, now);
        }

        pub fn invalidate_values(&mut self) {
            self.page.invalidate_values();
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
            let help = self.help.as_str();
            with_menu::<H, { MONO_STYLE.row_height }, _>(false, self.level, self.inverted, |menu| {
                self.published.draw(&mut self.page, frame, menu, help, self.level, now)
            })
        }
    }
}

#[cfg(feature = "mono")]
pub use mono::{ButtonHelp, MONO_STYLE, MenuPage, MonoMenuDemo};

#[cfg(test)]
mod values_tests {
    use super::*;

    #[test]
    fn values_formats_level_and_truncates_utf8_cleanly() {
        fn mounted(prefix: &str, level: u8) -> PublishedReadout {
            let mut readout = MenuReadout::new(prefix, level);
            LEAVES.commit(&mut readout.published,
                OutputValues::new(&|source| ReadoutFields::read(&readout.model, source)),
                liuli::prelude::Change::Unchanged, |_, _| ()).unwrap();
            readout.published
        }
        for (level, expected) in [(0, "OLED 0%"), (25, "OLED 25%"), (100, "OLED 100%")] {
            assert_eq!(mounted("OLED ", level).text(0), expected);
        }
        let published = mounted("设备亮度设置测试长度超限测试", 75);
        let text = published.text(0);
        assert!(text.len() <= 32 && text.starts_with("设备亮度"));
    }
}

#[cfg(all(test, feature = "mono"))]
mod tests {
    use super::MonoMenuDemo;
    use liuli::prelude::*;

    #[test]
    fn menu_work_checkpoints() {
        extern crate std;
        use super::*;
        use liuli::render::mono::{MonoFrame, changed_columns};

        for (name, from, to, presets, rename) in [
            ("same-width", 40, 45, false, false),
            ("wider-title", 99, 100, false, false),
            ("hidden-presets", 25, 50, false, false),
            ("visible-presets", 25, 50, true, false),
            ("two-fields", 40, 45, false, true),
            ("idle", 40, 40, false, false),
        ] {
            let mut frame = MonoFrame::<128, 8>::new();
            let mut page = MenuPage::new(&PAGE, MONO_STYLE, frame.bounds());
            let mut readout = MenuReadout::new("OLED ", from);
            let draw = |page: &mut MenuPage, readout: &mut MenuReadout, frame: &mut _, level, now| {
                with_menu::<64, 13, _>(false, level, false, |menu| {
                    readout.draw(page, frame, menu, "Tap >  Hold OK", level, now)
                })
            };
            draw(&mut page, &mut readout, &mut frame, from, InstantMs(0));
            if presets {
                for ms in [100, 1000] {
                    with_menu::<64, 13, _>(false, from, false, |menu| page.input(menu, RawInput::Activate, InstantMs(ms)));
                    draw(&mut page, &mut readout, &mut frame, from, InstantMs(ms + 800));
                }
                assert_eq!(page.menu_state().selected(), Some(35));
            }
            let before = frame.0;
            std::eprintln!("PAGE_CASE {name}");
            let changed = if rename {
                let level = ReadoutFields::Level.set(&mut readout.model, to.into());
                let prefix = ReadoutFields::Prefix.edit(&mut readout.model, |prefix| {
                    *prefix = Prefix::new("LCD: ");
                    true
                });
                with_menu::<64, 13, _>(false, to, false, |menu| {
                    readout.draw_change(&mut page, &mut frame, menu, "Tap >  Hold OK",
                        level.merge(prefix), InstantMs(3000))
                })
            } else {
                draw(&mut page, &mut readout, &mut frame, to, InstantMs(3000))
            };
            let bytes: usize = before.iter().zip(&frame.0)
                .filter_map(|(old, new)| changed_columns(old, new)).map(|range| range.len()).sum();
            std::eprintln!("PAGE_BYTES {bytes}");
            assert_eq!(changed, name != "idle");
            assert_eq!(bytes == 0, name == "idle");
        }
    }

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
