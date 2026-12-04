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
    layout(
        Key(1),
        Props::new()
            .size(Length::Fill(1), Length::Fill(1))
            .align_cross(Align::Stretch)
            .bg(theme.background)
            .dir(locale.direction()),
        move |root| {
            let page = root.variant(m.page, &[Page::Profile, Page::Analytics, Page::Shop]);
            let mut ui = ThemedUi::new(root, theme);
            ui.column(
                Key(2),
                Props::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .align_cross(Align::Stretch),
                |ui| {
                    let control = u32::from(theme.control_height());
                    let keyboard_header = m.size.height >= 3 * control;
                    if ui.raw().optional(m.editing.is_none() || keyboard_header) {
                        ui.row(Key(3), full(Length::Content), |ui| {
                            ui.column(
                                Key(4),
                                Props::new()
                                    .size(Length::Fill(1), Length::Content)
                                    .align_cross(Align::Stretch),
                                |ui| {
                                    ui.tab_strip(
                                        Key(5),
                                        &tabs,
                                        tabs[page as usize].0,
                                        if locale == Locale::English && !m.presentation.large_text {
                                            TabLayout::Columns(3)
                                        } else {
                                            TabLayout::Scroll
                                        },
                                    )
                                },
                            )?;
                            ui.raw().button(
                                Key(13),
                                theme
                                    .button(ButtonVariant::Outline)
                                    .width(Length::Content)
                                    .text(locale.text("Color")),
                            )
                        })?;
                        if ui.raw().optional(m.palette_open) {
                            ui.row(Key(80), full(Length::Content), |ui| {
                                for (i, text) in ["Ocean", "Leaf", "Plum"].into_iter().enumerate() {
                                    ui.button(
                                        Key(81 + i as u32),
                                        locale.text(text),
                                        IconKind::None,
                                        ButtonVariant::Secondary,
                                    )?;
                                }
                                Ok(())
                            })?;
                        }
                    }
                    let viewport = full(Length::Fill(1));
                    let viewport = m
                        .tour
                        .as_ref()
                        .map_or(viewport, |tour| viewport.scroll_offset(tour.offset));
                    ui.scroll_y(Key(6 + page as u32), viewport, |ui| {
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
                    })?;
                    if ui
                        .raw()
                        .optional(m.editing.is_some() && page == Page::Profile)
                    {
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
                            ui.raw(),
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
                        ui.raw().bind_output(KEYBOARD, values, output)?;
                    }
                    Ok(())
                },
            )?;
            m.birthday
                .overlay_with_day_fields(ui.raw(), theme, &date_labels, |ui, key| {
                    let program = if key == m.birthday.calendar_key() {
                        &BIRTH_GRID
                    } else {
                        &BIRTH_MONTH
                    };
                    ui.bind_output(key, values, program)
                })
        },
    )
    .build(out)
}

fn profile(
    m: &Model,
    ui: &mut ThemedUi<'_, '_, '_>,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    let t = ui.theme();
    let locale = m.presentation.locale;
    let wide = ui.raw().variant(m.size.width >= 720, &[false, true]);
    ui.grid_tracks(
        Key(24),
        if wide { &WIDE_CARD } else { &NARROW_CARD },
        card(t).into(),
        |ui| {
            ui.custom(Key(25), full(Length::Px(if wide { 96 } else { 64 })))?;
            ui.title(Key(26), locale.text("Elena Smith").into())?;
            ui.paragraph(Key(27), locale.text("Embedded systems designer").into())?;
            ui.caption(Key(28), locale.text("elena@smith.com").into())?;
            ui.caption(Key(29), locale.text("+79 246 123 4567").into())?;
            ui.button(
                Key(30),
                locale.text("Log out"),
                IconKind::None,
                ButtonVariant::Secondary,
            )?;
            ui.button_enabled(
                Key(31),
                locale.text("Invite"),
                IconKind::None,
                ButtonVariant::Secondary,
                false,
            )
        },
    )?;
    ui.column(Key(40), card(t), |ui| {
        ui.title(Key(41), locale.text("Your profile").into())?;
        ui.caption(Key(49), locale.text("User name").into())?;
        let name_output = &NAME_TEXT;
        #[cfg(feature = "international")]
        let name_output = if m.international.is_some() {
            &SHAPED_NAME_TEXT
        } else {
            name_output
        };
        ui.raw().output(
            PROFILE_NAME,
            liuli_widgets::ime::text_box_props(&t).checked(m.editing == Some(PROFILE_NAME)),
            values,
            name_output,
        )?;
        ui.caption(Key(51), locale.text("Password").into())?;
        ui.raw().output(
            PROFILE_PASSWORD,
            liuli_widgets::ime::text_box_props(&t).checked(m.editing == Some(PROFILE_PASSWORD)),
            values,
            &PASSWORD_TEXT,
        )?;
        ui.caption(Key(53), locale.text("Gender").into())?;
        ui.dropdown(
            [Key(54), Key(55), Key(56)],
            59,
            &["Male", "Female", "Other"].map(|s| locale.text(s)),
            m.gender,
        )?;
        ui.caption(Key(63), locale.text("Birthday").into())?;
        m.birthday.field(ui)
    })?;
    ui.column(Key(64), card(t), |ui| {
        ui.title(Key(65), locale.text("Your skills").into())?;
        ui.caption(Key(66), locale.text("Experience").into())?;
        liuli_widgets::slider_readout(
            ui,
            Key(67),
            0..=100,
            1,
            liuli_widgets::bind!(values, ProfileInputs::Experience, "{}%"),
            m.measurer(),
        )?;
        ui.toggle_row(
            Key(71),
            Key(72),
            Key(68),
            locale.text("Team player").into(),
            liuli_widgets::bind!(values, ProfileInputs::TeamPlayer),
        )?;
        ui.toggle_row(
            Key(73),
            Key(74),
            Key(69),
            locale.text("Hard-working").into(),
            liuli_widgets::bind!(values, ProfileInputs::HardWorking),
        )
    })
}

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
    ui.grid(Key(200), columns, full(Length::Content), |ui| {
        chart(values, m, ui, REVENUE, "Revenue")?;
        chart(values, m, ui, VISITORS, "Unique visitors")
    })?;
    ui.grid(
        Key(210),
        if columns == 2 { 3 } else { 1 },
        full(Length::Content),
        |ui| {
            for (key, title) in [
                (TARGET, "Monthly target"),
                (SESSIONS, "Sessions"),
                (SPEED, "Network speed"),
            ] {
                ui.column(key.sub(1000), card(t), |ui| {
                    ui.title(key.sub(1200), locale.text(title).into())?;
                    let props = NodeProps {
                        bg: Some(t.surface),
                        fg: t.text,
                        accent: t.accent,
                        border_color: Some(t.border),
                        ..full(Length::Px(116))
                    };
                    ui.custom(key, props)?;
                    ui.raw().bind_output(key, values, &DIAL_OUTPUT)?;
                    let label = match key {
                        TARGET => &TARGET_LABEL,
                        SESSIONS => &SESSIONS_LABEL,
                        _ => &SPEED_LABEL,
                    };
                    ui.raw().leaf(
                        key.sub(1300),
                        NodeKind::Label,
                        t.caption()
                            .text(TextRef::Static(""))
                            .width(Length::Fill(1))
                            .height(Length::Content)
                            .wrap(WrapMode::Word)
                            .max_lines(3)
                            .ellipsis(EllipsisMode::None),
                    )?;
                    ui.raw().bind_output(key.sub(1300), values, label)
                })?;
            }
            Ok(())
        },
    )
}

fn shop(
    m: &Model,
    ui: &mut ThemedUi<'_, '_, '_>,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    let t = ui.theme();
    let locale = m.presentation.locale;
    ui.column(Key(280), card(t), |ui| {
        ui.title(Key(281), locale.text("Monthly summary").into())?;
        for (key, style, label) in [
            (Key(282), t.caption(), "8-15 July, 2021"),
            (Key(283), t.display(), "$27,123.25"),
        ] {
            let style = if locale != Locale::English || m.presentation.large_text {
                style
                    .height(Length::Content)
                    .wrap(WrapMode::Word)
                    .max_lines(0)
                    .ellipsis(EllipsisMode::None)
            } else {
                style
            };
            ui.raw()
                .leaf(key, NodeKind::Label, style.text(locale.text(label).into()))?;
        }
        ui.caption(Key(284), locale.text("17% growth this week").into())
    })?;
    chart(values, m, ui, SUMMARY, "Sales by category")?;
    ui.column(Key(290), card(t), |ui| {
        ui.title(Key(291), locale.text("Top products").into())?;
        super::products::product_rows(ui, m.products, m.presentation)
    })?;
    ui.column(Key(390), card(t), |ui| {
        ui.title(Key(391), locale.text("Notifications").into())?;
        for (i, label) in [
            "Item purchased",
            "New connection",
            "New subscriber",
            "New message",
            "Milestone reached",
            "Out of stock",
        ]
        .into_iter()
        .enumerate()
        {
            let key = Key(400 + i as u32);
            let program = NOTICE_OUTPUTS[i];
            liuli_widgets::inputs::checkbox_enabled(
                ui.raw(),
                key,
                locale.text(label).into(),
                program.is_none() && m.notices[i],
                program.is_some(),
                t,
            )?;
            if let Some(program) = program {
                ui.raw().bind_output(key, values, program)?;
            }
        }
        Ok(())
    })
}
