use super::*;
use liuli_widgets::{ButtonVariant, TabLayout, ThemedUi, date_field::DateFieldLabels};

pub const BIRTHDAY: Key = Key(90);
pub const PROFILE_NAME: Key = Key(50);
pub const PROFILE_PASSWORD: Key = Key(52);
pub(super) const KEYBOARD: Key = Key(70);
const NAME_TEXT: Output = output!(
    widget(NodeKind::Custom),
    [ref field = ProfileInputs::Name.source(), ref p = ProfileInputs::Presentation.source()],
    LeafUpdate::new()
        .revision(field.editor.revision())
        .text(format_args!("{}", field.editor.display_or(p.locale.text("Your name"))))
);
#[cfg(feature = "international")]
const SHAPED_NAME_TEXT: Output = output!(
    widget(NodeKind::Custom),
    [rev = SHAPED_REV, ref field = ProfileInputs::Name.source(), ref p = ProfileInputs::Presentation.source()],
    LeafUpdate::new()
        .revision(u32::from(rev))
        .text(format_args!("{}", field.editor.display_or(p.locale.text("Your name"))))
);
const PASSWORD_TEXT: Output = output!(
    widget(NodeKind::Custom),
    [ref field = ProfileInputs::Password.source(), ref p = ProfileInputs::Presentation.source()],
    LeafUpdate::new()
        .revision(field.editor.revision())
        .text(format_args!("{}", field.editor.display_or(p.locale.text("Min. 8 chars."))))
);
const NAME_KEYS: Output = output!(
    widget(NodeKind::Custom),
    [ref field = ProfileInputs::Name.source()],
    LeafUpdate::new().revision(field.ime.revision())
);
const PASSWORD_KEYS: Output = output!(
    widget(NodeKind::Custom),
    [ref field = ProfileInputs::Password.source()],
    LeafUpdate::new().revision(field.ime.revision())
);
const REVENUE_OUTPUT: Output = output!(
    widget(NodeKind::Custom),
    [rev = ProfileInputs::Revenue.source()],
    LeafUpdate::new().revision(rev)
);
const VISITORS_OUTPUT: Output = output!(
    widget(NodeKind::Custom),
    [rev = ProfileInputs::Visitors.source()],
    LeafUpdate::new().revision(rev)
);
const BIRTH_GRID: Output = output!(
    widget(NodeKind::Custom),
    [ref field = ProfileInputs::Birthday.source()],
    LeafUpdate::new()
        .revision(field.calendar().revision())
);
const BIRTH_MONTH: Output = output!(
    widget(NodeKind::Button),
    [ref field = BIRTH_PERIOD],
    LeafUpdate::new()
        .text(format_args!("{:04}-{:02}",field.calendar().view_year,field.calendar().view_month))
);
const DIAL_OUTPUT: Output = output!(
    widget(NodeKind::Custom),
    [tick = ProfileInputs::Clock.source()],
    LeafUpdate::new().revision(tick)
);
const SPEED_LABEL: Output = text_output!([tick = ProfileInputs::Clock.source(), ref p = ProfileInputs::Presentation.source()], "{} {}", speed(tick), p.locale.text("Mbps"));
const TARGET_LABEL: Output = text_output!([tick = ProfileInputs::Clock.source(), ref p = ProfileInputs::Presentation.source()], "{} {}%  {} {}%  {} {}%", p.locale.text("Sales"), target_value(tick, 37), p.locale.text("Orders"), target_value(tick, 47), p.locale.text("Visits"), target_value(tick, 59));
const SESSIONS_LABEL: Output = text_output!([tick = ProfileInputs::Clock.source(), ref p = ProfileInputs::Presentation.source()], "{} {}%  {} {}%  {} {}%", p.locale.text("Desktop"), sessions(tick)[0], p.locale.text("Tablet"), sessions(tick)[1], p.locale.text("Mobile"), sessions(tick)[2]);
const fn notice<const I: usize>() -> Output {
    output!(checked(NodeKind::Custom), [on = notice_source(I)], on)
}
// The disabled rows never subscribe.
const NOTICE_OUTPUTS: [Option<&Output>; 6] = [
    Some(&notice::<0>()),
    Some(&notice::<1>()),
    Some(&notice::<2>()),
    None,
    None,
    Some(&notice::<5>()),
];
pub(super) const COLORS: [Rgb565; 3] = [
    Rgb565::new(3, 27, 23),
    Rgb565::new(4, 35, 9),
    Rgb565::new(18, 16, 26),
];
const WIDE_CARD: GridTemplate = GridTemplate {
    columns: &[
        GridTrack::Px(96),
        GridTrack::Fr(1),
        GridTrack::Fr(1),
        GridTrack::Fr(1),
        GridTrack::Fr(1),
    ],
    rows: &[GridTrack::Content; 5],
    cells: &[
        GridCell::new(0, 0, 1, 5),
        GridCell::new(1, 0, 4, 1),
        GridCell::new(1, 1, 4, 1),
        GridCell::new(1, 2, 4, 1),
        GridCell::new(1, 3, 4, 1),
        GridCell::new(1, 4, 2, 1),
        GridCell::new(3, 4, 2, 1),
    ],
};
const NARROW_CARD: GridTemplate = GridTemplate {
    columns: &[GridTrack::Px(64), GridTrack::Fr(1)],
    rows: &[GridTrack::Content; 6],
    cells: &[
        GridCell::new(0, 0, 1, 2),
        GridCell::new(1, 0, 1, 1),
        GridCell::new(1, 1, 1, 1),
        GridCell::new(0, 2, 2, 1),
        GridCell::new(0, 3, 2, 1),
        GridCell::new(0, 4, 2, 1),
        GridCell::new(0, 5, 2, 1),
    ],
};
fn full(height: Length) -> NodeProps {
    NodeProps {
        width: Length::Fill(1),
        height,
        align_cross: Align::Stretch,
        ..NodeProps::new()
    }
}
fn card(theme: Theme) -> Props<Column> {
    Props::new()
        .size(Length::Fill(1), Length::Content)
        .align_cross(Align::Stretch)
        .padding(EdgeInsets::all(8))
        .gap(4)
        .bg(theme.surface)
        .radius(theme.shape.radius_md)
}
pub(super) fn view(
    m: &Model,
    values: OutputValues<'_>,
    out: &mut ViewBuilder<'_>,
) -> Result<(), BuildError> {
    let theme = m.theme();
    let locale = m.presentation.locale;
    let tabs = ["Profile", "Analytics", "Shop"].map(|name| locale.text(name));
    let tabs = [
        (Key(10), tabs[0].into()),
        (Key(11), tabs[1].into()),
        (Key(12), tabs[2].into()),
    ];
    let date_labels = DateFieldLabels {
        previous_year: locale.text("-1 yr"),
        next_year: locale.text("+1 yr"),
        cancel: locale.text("Cancel"),
        confirm: locale.text("Apply"),
    };
    let control = u32::from(theme.control_height());
    let keyboard_header = m.size.height >= 3 * control;
    page! { scene(Key(1)) {
        values: values;
        bg: theme.background; dir: locale.direction(); align_cross: Align::Stretch;
        let page = ui.variant(m.page, &[Page::Profile, Page::Analytics, Page::Shop]);
        Column(Key(2)) {
            width: Fill; height: Fill; align_cross: Align::Stretch; monochrome: theme.is_monochrome();
            if m.editing.is_none() || keyboard_header {
                Row(Key(3)) {
                    props: full(Length::Content); monochrome: theme.is_monochrome();
                    Column(Key(4)) {
                        width: Fill; height: Content; align_cross: Align::Stretch; monochrome: theme.is_monochrome();
                        liuli_widgets::dsl::TabStrip(Key(5)) {
                            items: &tabs;
                            selected: tabs[page as usize].0;
                            layout: if locale == Locale::English && !m.presentation.large_text { TabLayout::Columns(3) } else { TabLayout::Scroll };
                            theme: theme;
                        }
                    }
                    Button(Key(13)) {
                        props: theme.button(ButtonVariant::Outline).into(); width: Content;
                        text: TextRef::Static(locale.text("Color"));
                    }
                }
                if m.palette_open {
                    Row(Key(80)) {
                        props: full(Length::Content); monochrome: theme.is_monochrome();
                        for i in 0..3 {
                            Button(Key(81 + i as u32)) {
                                props: theme.button(ButtonVariant::Secondary).into(); text: TextRef::from(locale.text(["Ocean", "Leaf", "Plum"][i])); icon: IconKind::None;
                                apply: theme.apply_button_hover();
                            }
                        }
                    }
                }
            }
            PageViewport { m: m; values: values; page: page; theme: theme; }
            if m.editing.is_some() && page == Page::Profile {
                Keyboard {
                    m: m;
                    values: values;
                    keyboard_header: keyboard_header;
                    control: control;
                    theme: theme;
                }
            }
        }
        liuli_widgets::dsl::DateFieldOverlay {
            controller: &m.birthday; theme: theme; labels: &date_labels;
            day_fields: slot! { |_, key|
                bind key => if key == m.birthday.calendar_key() { &BIRTH_GRID } else { &BIRTH_MONTH };
            };
        }
    }}
    .build(out)
}

#[liuli::page_widget(name = Keyboard)]
fn build_keyboard(
    ui: &mut Children<'_, '_>,
    m: &Model,
    values: OutputValues<'_>,
    keyboard_header: bool,
    control: u32,
    theme: Theme,
) -> Result<(), BuildError> {
    let editor = if m.editing == Some(PROFILE_PASSWORD) {
        &m.password
    } else {
        &m.name
    };
    let header_rows = if keyboard_header {
        1 + u32::from(m.palette_open)
    } else {
        0
    };
    let available = m.size.height.saturating_sub(control * (1 + header_rows));
    liuli_widgets::soft_keyboard_measured(
        ui,
        KEYBOARD,
        &editor.ime,
        available.min(u32::from(u16::MAX)) as u16,
        m.measurer(),
        theme,
    )?;
    let output = if m.editing == Some(PROFILE_PASSWORD) {
        &PASSWORD_KEYS
    } else {
        &NAME_KEYS
    };
    ui.bind_output(KEYBOARD, values, output)
}

fn profile(
    m: &Model,
    ui: &mut ThemedUi<'_, '_, '_>,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    let t = ui.theme();
    let locale = m.presentation.locale;
    let wide = ui.raw().variant(m.size.width >= 720, &[false, true]);
    let name_output = &NAME_TEXT;
    #[cfg(feature = "international")]
    let name_output = if m.international.is_some() {
        &SHAPED_NAME_TEXT
    } else {
        name_output
    };
    let panel: NodeProps = card(t).into();
    page! { children(ui.raw()) {
        values: values;
        Grid(Key(24)) {
            tracks: if wide { &WIDE_CARD } else { &NARROW_CARD };
            props: panel; monochrome: t.is_monochrome();
            Custom(Key(25)) { props: full(Length::Px(if wide { 96 } else { 64 })); monochrome: t.is_monochrome(); }
            Label(Key(26)) { props: t.title(); text: locale.text("Elena Smith").into(); }
            Label(Key(27)) { props: t.paragraph(); text: locale.text("Embedded systems designer").into(); }
            Label(Key(28)) { props: t.caption(); text: locale.text("elena@smith.com").into(); }
            Label(Key(29)) { props: t.caption(); text: locale.text("+79 246 123 4567").into(); }
            Button(Key(30)) {
                props: t.button(ButtonVariant::Secondary).into(); text: TextRef::from(locale.text("Log out")); icon: IconKind::None;
                apply: t.apply_button_hover();
            }
            Button(Key(31)) {
                props: t.button_state(ButtonVariant::Secondary, false).into(); text: TextRef::from(locale.text("Invite")); icon: IconKind::None;
            }
        }
        Column(Key(40)) {
            props: panel; monochrome: t.is_monochrome();
            Label(Key(41)) { props: t.title(); text: locale.text("Your profile").into(); }
            Label(Key(49)) { props: t.caption(); text: locale.text("User name").into(); }
            Custom(PROFILE_NAME) { props: liuli_widgets::ime::text_box_props(&t); checked: m.editing == Some(PROFILE_NAME); output: name_output; }
            Label(Key(51)) { props: t.caption(); text: locale.text("Password").into(); }
            Custom(PROFILE_PASSWORD) { props: liuli_widgets::ime::text_box_props(&t); checked: m.editing == Some(PROFILE_PASSWORD); output: &PASSWORD_TEXT; }
            Label(Key(53)) { props: t.caption(); text: locale.text("Gender").into(); }
            liuli_widgets::dsl::Dropdown {
                keys: [Key(54), Key(55), Key(56)];
                item_base_key: 59;
                options: &["Male", "Female", "Other"].map(|s| locale.text(s));
                state: m.gender;
                theme: t;
            }
            Label(Key(63)) { props: t.caption(); text: locale.text("Birthday").into(); }
            liuli_widgets::dsl::DateField { controller: &m.birthday; theme: t; }
        }
        Column(Key(64)) {
            props: panel; monochrome: t.is_monochrome();
            Label(Key(65)) { props: t.title(); text: locale.text("Your skills").into(); }
            Label(Key(66)) { props: t.caption(); text: locale.text("Experience").into(); }
            liuli_widgets::dsl::SliderReadout(Key(67)) {
                range: 0..=100;
                step: 1;
                reading: liuli_widgets::bind!(values, ProfileInputs::Experience, "{}%");
                fonts: m.measurer();
                theme: t;
            }
            liuli_widgets::dsl::ToggleRow {
                row_key: Key(71);
                label_key: Key(72);
                toggle_key: Key(68);
                label: locale.text("Team player").into();
                checked: liuli_widgets::bind!(values, ProfileInputs::TeamPlayer);
                theme: t;
            }
            liuli_widgets::dsl::ToggleRow {
                row_key: Key(73);
                label_key: Key(74);
                toggle_key: Key(69);
                label: locale.text("Hard-working").into();
                checked: liuli_widgets::bind!(values, ProfileInputs::HardWorking);
                theme: t;
            }
        }
    }}
}

#[liuli::page_widget(::liuli_widgets::ThemedUi, name = ChartDemo)]
fn chart(
    values: OutputValues<'_>,
    m: &Model,
    ui: &mut ThemedUi<'_, '_, '_>,
    key: Key,
    title: &'static str,
) -> Result<(), BuildError> {
    let t = ui.theme();
    let locale = m.presentation.locale;
    ui.column(key.sub(1500), card(t), |ui| {
        ui.title(key.sub(1700), locale.text(title).into())?;
        let mut props = NodeProps {
            bg: Some(t.surface),
            fg: t.text,
            accent: t.accent,
            border_color: Some(t.border),
            font: FontId::Small12,
            ..full(Length::Px(172))
        };
        if key != SUMMARY {
            props = props.input(ChartNavigation::INPUT.with_nav_2d(true));
        }
        ui.custom(key, props)?;
        match key {
            REVENUE => ui.raw().bind_output(key, values, &REVENUE_OUTPUT),
            VISITORS => ui.raw().bind_output(key, values, &VISITORS_OUTPUT),
            _ => Ok(()),
        }
    })
}
fn analytics(
    m: &Model,
    ui: &mut ThemedUi<'_, '_, '_>,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    let t = ui.theme();
    let locale = m.presentation.locale;
    let columns = if m.size.width >= 720 { 2 } else { 1 };
    let dials = [
        (TARGET, "Monthly target", &TARGET_LABEL),
        (SESSIONS, "Sessions", &SESSIONS_LABEL),
        (SPEED, "Network speed", &SPEED_LABEL),
    ];
    page! { children(ui.raw()) {
        values: values;
        Grid(Key(200)) {
            grid_cols: columns; props: full(Length::Content); monochrome: t.is_monochrome();
            ChartDemo(REVENUE) { values: values; m: m; title: "Revenue"; theme: t; }
            ChartDemo(VISITORS) { values: values; m: m; title: "Unique visitors"; theme: t; }
        }
        Grid(Key(210)) {
            grid_cols: if columns == 2 { 3 } else { 1 }; props: full(Length::Content); monochrome: t.is_monochrome();
            for i in 0..3 {
                let (key, title, label) = dials[i];
                Column(key.sub(1000)) {
                    props: card(t).into(); monochrome: t.is_monochrome();
                    Label(key.sub(1200)) { props: t.title(); text: locale.text(title).into(); }
                    Custom(key) {
                        props: full(Length::Px(116)); monochrome: t.is_monochrome();
                        bg: t.surface; fg: t.text; accent: t.accent; border_color: Some(t.border); output: &DIAL_OUTPUT;
                    }
                    Label(key.sub(1300)) { props: t.caption(); width: Fill; height: Content; wrap: WrapMode::Word; max_lines: 3; ellipsis: EllipsisMode::None; output: label; }
                }
            }
        }
    }}
}

fn shop(
    m: &Model,
    ui: &mut ThemedUi<'_, '_, '_>,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    let t = ui.theme();
    let locale = m.presentation.locale;
    let summary = [
        (Key(282), t.caption(), "8-15 July, 2021"),
        (Key(283), t.display(), "$27,123.25"),
    ];
    let notifications = [
        "Item purchased",
        "New connection",
        "New subscriber",
        "New message",
        "Milestone reached",
        "Out of stock",
    ];
    page! { children(ui.raw()) {
        values: values;
        Column(Key(280)) {
            props: card(t).into(); monochrome: t.is_monochrome();
            Label(Key(281)) { props: t.title(); text: locale.text("Monthly summary").into(); }
            for i in 0..2 {
                let (key, base, label) = summary[i];
                Label(key) {
                    props: if locale != Locale::English || m.presentation.large_text {
                        base.height(Length::Content).wrap(WrapMode::Word).max_lines(0).ellipsis(EllipsisMode::None)
                    } else { base };
                    text: locale.text(label).into();
                }
            }
            Label(Key(284)) { props: t.caption(); text: locale.text("17% growth this week").into(); }
        }
        ChartDemo(SUMMARY) { values: values; m: m; title: "Sales by category"; theme: t; }
        Column(Key(290)) {
            props: card(t).into(); monochrome: t.is_monochrome();
            Label(Key(291)) { props: t.title(); text: locale.text("Top products").into(); }
            super::products::ProductRows { products: m.products; presentation: m.presentation; theme: t; }
        }
        Column(Key(390)) {
            props: card(t).into(); monochrome: t.is_monochrome();
            Label(Key(391)) { props: t.title(); text: locale.text("Notifications").into(); }
            for i in 0..NOTICE_OUTPUTS.len() {
                let key = Key(400 + i as u32);
                let program = NOTICE_OUTPUTS[i];
                liuli_widgets::dsl::CheckboxEnabled(key) {
                    label: locale.text(notifications[i]).into();
                    checked: program.is_none() && m.notices[i];
                    enabled: program.is_some();
                    theme: t;
                    output: program;
                }
            }
        }
    }}
}

#[liuli::page_widget(name = PageViewport)]
fn page_viewport(
    ui: &mut Children<'_, '_>,
    m: &Model,
    values: OutputValues<'_>,
    page: Page,
    theme: Theme,
) -> Result<(), BuildError> {
    let viewport = full(Length::Fill(1));
    let viewport = m
        .tour
        .as_ref()
        .map_or(viewport, |tour| viewport.scroll_offset(tour.offset));
    ThemedUi::new(ui, theme).scroll_y(Key(6 + page as u32), viewport, |ui| {
        ui.column(
            Key(20),
            Props::new()
                .size(Length::Fill(1), Length::Content)
                .align_cross(Align::Stretch)
                .gap(8)
                .padding(EdgeInsets::all(8)),
            |ui| match page {
                Page::Profile => profile(m, ui, values),
                Page::Analytics => analytics(m, ui, values),
                Page::Shop => shop(m, ui, values),
            },
        )
    })
}
