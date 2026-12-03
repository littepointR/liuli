use super::*;
use liuli_widgets::{ButtonVariant, TabLayout, ThemedUi, date_field::DateFieldLabels};

pub const BIRTHDAY: Key = Key(90);
pub const PROFILE_NAME: Key = Key(50);
pub const PROFILE_PASSWORD: Key = Key(52);
pub(super) const KEYBOARD: Key = Key(70);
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
fn card(theme: Theme) -> NodeProps {
    NodeProps {
        padding: EdgeInsets::all(8),
        gap: 4,
        bg: Some(theme.surface),
        radius: theme.shape.radius_md,
        ..full(Length::Content)
    }
}
pub(super) fn view(m: &Model) -> impl Scene {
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
        NodeProps {
            bg: Some(theme.background),
            layout_dir: Some(locale.direction()),
            ..full(Length::Fill(1))
        },
        move |root| {
            let page = root.variant(m.page, &[Page::Profile, Page::Analytics, Page::Shop]);
            let mut ui = ThemedUi::new(root, theme);
            ui.column(Key(2), full(Length::Fill(1)), |ui| {
                let control = u32::from(theme.control_height());
                let keyboard_header = m.size.height >= 3 * control;
                if ui.raw().optional(m.editing.is_none() || keyboard_header) {
                    ui.row(Key(3), full(Length::Content), |ui| {
                        ui.column(Key(4), full(Length::Content), |ui| {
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
                        })?;
                        ui.raw().button(
                            Key(13),
                            NodeProps {
                                width: Length::Content,
                                text: locale.text("Color").into(),
                                ..theme.button(ButtonVariant::Outline)
                            },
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
                        NodeProps {
                            gap: 8,
                            padding: EdgeInsets::all(8),
                            ..full(Length::Content)
                        },
                        |ui| match page {
                            Page::Profile => profile(m, ui),
                            Page::Analytics => analytics(m, ui),
                            Page::Shop => shop(m, ui),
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
                }
                Ok(())
            })?;
            m.birthday.overlay(ui.raw(), theme, &date_labels)
        },
    )
}

fn profile(m: &Model, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let locale = m.presentation.locale;
    let wide = ui.raw().variant(m.size.width >= 720, &[false, true]);
    ui.grid_tracks(
        Key(24),
        if wide { &WIDE_CARD } else { &NARROW_CARD },
        card(t),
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
        liuli_widgets::text_box_with_focus(
            ui.raw(),
            PROFILE_NAME,
            &m.name.editor,
            locale.text("Your name"),
            m.editing == Some(PROFILE_NAME),
            t,
        )?;
        #[cfg(feature = "international")]
        if let Some(state) = &m.international {
            ui.set_custom_rev(PROFILE_NAME, u32::from(state.name.revision()))?;
        }
        ui.caption(Key(51), locale.text("Password").into())?;
        liuli_widgets::text_box_with_focus(
            ui.raw(),
            PROFILE_PASSWORD,
            &m.password.editor,
            locale.text("Min. 8 chars."),
            m.editing == Some(PROFILE_PASSWORD),
            t,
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
        let reading = ui.raw().text_fmt(format_args!("{}%", m.experience))?;
        liuli_widgets::slider_readout(
            ui,
            Key(67),
            0..=100,
            1,
            m.experience,
            reading,
            m.measurer(),
        )?;
        ui.toggle_row(
            Key(71),
            Key(72),
            Key(68),
            locale.text("Team player").into(),
            m.skills[0],
        )?;
        ui.toggle_row(
            Key(73),
            Key(74),
            Key(69),
            locale.text("Hard-working").into(),
            m.skills[1],
        )
    })
}

fn chart(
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
        ui.set_custom_rev(
            key,
            m.chart_rev
                .wrapping_add(if key == VISITORS { m.tick / 10 } else { 0 }),
        )
    })
}
fn analytics(m: &Model, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let locale = m.presentation.locale;
    let columns = if m.size.width >= 720 { 2 } else { 1 };
    ui.grid(Key(200), columns, full(Length::Content), |ui| {
        chart(m, ui, REVENUE, "Revenue")?;
        chart(m, ui, VISITORS, "Unique visitors")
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
                    ui.set_custom_rev(key, m.tick)?;
                    let label = match key {
                        SPEED => ui.raw().text_fmt(format_args!(
                            "{} {}",
                            speed(m.tick),
                            locale.text("Mbps")
                        ))?,
                        TARGET => ui.raw().text_fmt(format_args!(
                            "{} {}%  {} {}%  {} {}%",
                            locale.text("Sales"),
                            target_value(m.tick, 37),
                            locale.text("Orders"),
                            target_value(m.tick, 47),
                            locale.text("Visits"),
                            target_value(m.tick, 59)
                        ))?,
                        _ => {
                            let [d, t, p] = sessions(m.tick);
                            ui.raw().text_fmt(format_args!(
                                "{} {d}%  {} {t}%  {} {p}%",
                                locale.text("Desktop"),
                                locale.text("Tablet"),
                                locale.text("Mobile")
                            ))?
                        }
                    };
                    ui.label(
                        key.sub(1300),
                        t.caption()
                            .text(label)
                            .width(Length::Fill(1))
                            .height(Length::Content)
                            .wrap(WrapMode::Word)
                            .max_lines(3)
                            .ellipsis(EllipsisMode::None),
                    )
                })?;
            }
            Ok(())
        },
    )
}

fn shop(m: &Model, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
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
            ui.label(key, style.text(locale.text(label).into()))?;
        }
        ui.caption(Key(284), locale.text("17% growth this week").into())
    })?;
    chart(m, ui, SUMMARY, "Sales by category")?;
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
            liuli_widgets::inputs::checkbox_enabled(
                ui.raw(),
                Key(400 + i as u32),
                locale.text(label).into(),
                m.notices[i],
                !matches!(i, 3 | 4),
                t,
            )?;
        }
        Ok(())
    })
}
