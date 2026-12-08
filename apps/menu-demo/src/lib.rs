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
            pub page $name {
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

/// Content provided by a parent that embeds the menu in its themed scene.
#[cfg(feature = "output-routing")]
pub struct MenuSlot<'u, 'b, 't, 'm, 's, 'v, const H: u16, const R: u16, const D: usize> {
    pub ui: &'u mut liuli::prelude::Children<'b, 't>,
    pub menu: Settings<'m, H, R>,
    pub state: &'s MenuState<D>,
    pub theme: &'s liuli_widgets::Theme,
    pub values: OutputValues<'v>,
    pub help: Option<&'v str>,
    pub level_sources: u32,
}

#[cfg(feature = "output-routing")]
impl<const H: u16, const R: u16, const D: usize, const N: usize, const B: usize, const W: usize, const Q: usize>
    liuli::core::view::fixed_page::PageTarget<liuli::core::view::FixedPage<N, B, W, Q>>
    for MenuSlot<'_, '_, '_, '_, '_, '_, H, R, D>
{
    type Mounted = Result<(), liuli::prelude::BuildError>;
    const INK_BYTES: usize = 0;
    fn ink_budget(&self) -> Option<usize> { None }
    fn mount_ink(self, _: &'static PageBody) -> Self::Mounted { Err(liuli::prelude::BuildError::InvalidKind) }
    fn mount_retained(self, page: &'static liuli::core::view::FixedPage<N, B, W, Q>) -> Self::Mounted {
        let Self { ui, menu, state, theme, values, help, level_sources } = self;
        let component = || menu.component_with_sources(state, theme, |fields| {
            if fields & ReadoutFields::Level.source().mask() != 0 { level_sources } else { 0 }
        });
        if let Some(help) = help {
            use liuli::core::layout::flow::{Axis, FlowNode};
            use liuli::prelude::{Align, EdgeInsets, Length, NodeKind, NodeProps};

            let fill = Length::Fill(1);
            page.mount_children(ui, values, theme, |ui, site, props| {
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
}

#[derive(Clone, Copy)]
pub enum Setting {
    Level(u8),
    Invert(bool),
}
pub type Settings<'a, const H: u16, const R: u16 = 16> = Menu<'a, Setting, 4, H, R>;

pub type Prefix = InlineText<32>;
pub struct Readout {
    prefix: Prefix,
    pub level: u8,
    pub inverted: bool,
}
impl Readout {
    pub const fn new(prefix: &str, level: u8) -> Self {
        Self { prefix: Prefix::new(prefix), level, inverted: false }
    }
}
output_sources! {
    pub struct ReadoutFields for Readout {
        Prefix: [Prefix] => prefix,
        Level: u8 => level,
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
    use super::{PublishedReadout, Readout, PAGE, ReadoutFields, Setting, LEAVES, HELP, GAUGE, LeafValue, LeafValues, with_menu};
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
    pub struct ButtonHelp(super::Prefix);

    impl ButtonHelp {
        pub const fn new(button: SingleButtonConfig) -> Self {
            let mut text = Self(super::Prefix::new(""));
            text.0.push_str("Tap ");
            text.input(button.short_input);
            text.0.push_str("  Hold ");
            text.input(button.mid_input);
            text.0.push_str("  ");
            let ms = button.mid_max_ms;
            if ms >= 1000 && ms.is_multiple_of(100) {
                text.number(ms / 1000);
                if !ms.is_multiple_of(1000) {
                    text.0.push_str(".");
                    text.number(ms / 100 % 10);
                }
                text.0.push_str("s");
            } else {
                text.number(ms);
                text.0.push_str("ms");
            }
            text.0.push_str(" ");
            text.input(button.long_input);
            text
        }

        const fn input(&mut self, input: RawInput) {
            self.0.push_str(match input {
                RawInput::Nav(NavDir::Next) => ">",
                RawInput::Nav(NavDir::Prev) | RawInput::Back => "<",
                RawInput::Activate => "OK",
                _ => "?",
            });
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
            if let Ok(decimal) = core::str::from_utf8(digits.split_at(start).1) { self.0.push_str(decimal); }
        }

        pub fn as_str(&self) -> &str {
            self.0.as_str()
        }
    }

    pub(super) type MenuPage = PageState<'static, { PAGE.node_count() }, 3, { PAGE.count(NodeKind::ProgressBar) }>;

    /// Board-agnostic mono settings application built on the shared [`PAGE`] layout.
    pub struct MenuDemo<const H: u16> {
        page: MenuPage,
        pub values: Readout,
        published: PublishedReadout,
        help: ButtonHelp,
    }

    impl<const H: u16> MenuDemo<H> {
        #[inline(never)]
        pub fn new(screen: Rect, prefix: &str, button: SingleButtonConfig) -> Self {
            Self::with_help(screen, prefix, ButtonHelp::new(button), usize::MAX)
        }

        pub fn with_help(screen: Rect, prefix: &str, help: ButtonHelp, state_bytes: usize) -> Self {
            let page = super::MENU_DEFINITION.mount_in(liuli_widgets::page::InkDisplay {
                bounds: screen, style: MONO_STYLE, state_bytes,
            }).expect("menu fits the display");
            Self::mounted(page, prefix, help)
        }

        fn mounted(page: MenuPage, prefix: &str, help: ButtonHelp) -> Self {
            let prefix = &prefix[..prefix.floor_char_boundary(16)];
            Self {
                page,
                values: Readout::new(prefix, 25),
                published: PublishedReadout::EMPTY,
                help,
            }
        }

        pub fn needs_frame(&self) -> bool {
            self.values.level.min(100) != self.published.percent(0) || self.page.is_inverted() != self.values.inverted || self.page.needs_frame()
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
            let outcome = with_menu::<H, { MONO_STYLE.row_height }, _>(false, self.values.level, self.values.inverted,
                |menu| self.page.input(menu, input, now));
            self.apply(outcome);
        }

        fn apply(&mut self, outcome: MenuOutcome<Setting>) {
            match outcome {
                MenuOutcome::Action(Setting::Level(level)) => self.values.level = level,
                MenuOutcome::Action(Setting::Invert(value)) => self.values.inverted = value,
                _ => {}
            }
        }

        #[cfg(feature = "motion")]
        fn entrance<const W: usize, const P: usize>(&mut self, frame: &mut MonoFrame<W, P>) {
            let now = InstantMs(0);
            self.page.set_reduced_motion(true);
            self.values.level = 0;
            self.frame(frame, now);
            self.input(RawInput::Nav(NavDir::Next), now);
            self.frame(frame, now);
            self.page.set_reduced_motion(false);
            self.values.level = 25;
            self.input(RawInput::Nav(NavDir::Prev), now);
            self.frame(frame, now);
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
            let change = if self.values.level != self.published.percent(0) {
                Change::Sources(ReadoutFields::Level.source().mask())
            } else { Change::Unchanged };
            self.draw_change(frame, now, change)
        }

        pub(super) fn draw_change<const W: usize, const P: usize>(
            &mut self, frame: &mut MonoFrame<W, P>, now: InstantMs, change: Change,
        ) -> bool {
            self.page.invert(self.values.inverted);
            let extras = LeafValues { values: [(HELP, LeafValue::Text(self.help.as_str()))], raised: &[GAUGE] };
            with_menu::<H, { MONO_STYLE.row_height }, _>(false, self.values.level, self.values.inverted, |menu|
                self.page.draw_model(frame, &LEAVES, &mut self.published,
                    OutputValues::new(&|s| ReadoutFields::read(&self.values, s)), change, extras, &[menu], now)
                    .expect("menu outputs match the page declaration"))
        }
    }

    impl<const H: u16, const W: usize, const P: usize> liuli::render::mono::FramePage<W, P> for MenuDemo<H> {
        type Options = (&'static str, ButtonHelp);
        fn open((prefix, help): Self::Options, body: &'static super::PageBody, pixels: &mut MonoFrame<W, P>) -> Self {
            let page = MenuPage::new(body, MONO_STYLE, pixels.bounds());
            #[allow(unused_mut)]
            let mut app = Self::mounted(page, prefix, help);
            #[cfg(feature = "motion")]
            app.entrance(pixels);
            app
        }
        fn needs_frame(&self) -> bool { self.needs_frame() }
        fn pressed(&mut self, down: bool, now: InstantMs) { self.pressed(down, now); }
        fn input(&mut self, input: RawInput, now: InstantMs) {
            self.input(input, now);
        }
        fn frame(&mut self, pixels: &mut MonoFrame<W, P>, now: InstantMs) -> bool { self.frame(pixels, now) }
    }

}

#[cfg(feature = "mono")]
pub use mono::{ButtonHelp, MONO_STYLE, MenuDemo};

#[cfg(test)]
mod values_tests {
    use super::*;

    #[test]
    fn values_formats_level_and_truncates_utf8_cleanly() {
        fn mounted(prefix: &str, level: u8) -> PublishedReadout {
            let values = Readout::new(prefix, level);
            let mut published = PublishedReadout::EMPTY;
            LEAVES.commit(&mut published, OutputValues::new(&|s| ReadoutFields::read(&values, s)),
                liuli::prelude::Change::Unchanged, |_, _| ()).unwrap();
            published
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
    use super::MenuDemo;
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
            let mut demo = MenuDemo::<64>::new(frame.bounds(), "OLED ", SingleButtonConfig::DEFAULT);
            demo.values.level = from;
            demo.frame(&mut frame, InstantMs(0));
            if presets {
                for ms in [100, 1000] {
                    demo.input(RawInput::Activate, InstantMs(ms));
                    demo.frame(&mut frame, InstantMs(ms + 800));
                }
                assert_eq!(demo.menu_state().selected(), Some(35));
            }
            let before = frame.0;
            std::eprintln!("PAGE_CASE {name}");
            let level = ReadoutFields::Level.set(&mut demo.values, to);
            let changed = if rename {
                demo.values.prefix = Prefix::new("LCD: ");
                demo.draw_change(&mut frame, InstantMs(3000), level.merge(Change::Sources(ReadoutFields::Prefix.source().mask())))
            } else {
                demo.frame(&mut frame, InstantMs(3000))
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
        let demo = MenuDemo::<64>::new(
            Rect::new(0, 0, 128, 64),
            "TEST ",
            SingleButtonConfig::DEFAULT,
        );
        assert_eq!(demo.values.level, 25);
        assert!(!demo.values.inverted);
        assert_eq!(demo.help(), "Tap >  Hold OK  2s <");

        let custom = MenuDemo::<64>::new(
            Rect::new(0, 0, 128, 64),
            "ALT ",
            SingleButtonConfig::DEFAULT
                .with_mid_max_ms(1500)
                .with_short_input(RawInput::Nav(NavDir::Prev)),
        );
        assert_eq!(custom.help(), "Tap <  Hold OK  1.5s <");
    }
}
