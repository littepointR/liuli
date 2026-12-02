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
const DATE_LABELS: DateFieldLabels<'static> = DateFieldLabels {
    previous_year: "-1 yr",
    next_year: "+1 yr",
    cancel: "Cancel",
    confirm: "Apply",
};
const TABS: [(Key, TextRef); 3] = [
    (Key(10), TextRef::Static("Profile")),
    (Key(11), TextRef::Static("Analytics")),
    (Key(12), TextRef::Static("Shop")),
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
    layout(
        Key(1),
        NodeProps {
            bg: Some(theme.background),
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
                                &TABS,
                                TABS[page as usize].0,
                                TabLayout::Columns(3),
                            )
                        })?;
                        ui.raw().button(
                            Key(13),
                            NodeProps {
                                width: Length::Content,
                                text: "Color".into(),
                                ..theme.button(ButtonVariant::Outline)
                            },
                        )
                    })?;
                    if ui.raw().optional(m.palette_open) {
                        ui.row(Key(80), full(Length::Content), |ui| {
                            for (i, text) in ["Ocean", "Leaf", "Plum"].into_iter().enumerate() {
                                ui.button(
                                    Key(81 + i as u32),
                                    text,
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
                        &fonts(),
                        theme,
                    )?;
                }
                Ok(())
            })?;
            m.birthday.overlay(ui.raw(), theme, &DATE_LABELS)
        },
    )
}

fn profile(m: &Model, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    let wide = ui.raw().variant(m.size.width >= 540, &[false, true]);
    ui.grid_tracks(
        Key(24),
        if wide { &WIDE_CARD } else { &NARROW_CARD },
        card(t),
        |ui| {
            ui.custom(Key(25), full(Length::Px(if wide { 96 } else { 64 })))?;
            ui.title(Key(26), "Elena Smith".into())?;
            ui.paragraph(Key(27), "Embedded systems designer".into())?;
            ui.caption(Key(28), "elena@smith.com".into())?;
            ui.caption(Key(29), "+79 246 123 4567".into())?;
            ui.button(Key(30), "Log out", IconKind::None, ButtonVariant::Secondary)?;
            ui.button_enabled(
                Key(31),
                "Invite",
                IconKind::None,
                ButtonVariant::Secondary,
                false,
            )
        },
    )?;
    ui.column(Key(40), card(t), |ui| {
        ui.title(Key(41), "Your profile".into())?;
        ui.caption(Key(49), "User name".into())?;
        liuli_widgets::text_box_with_focus(
            ui.raw(),
            PROFILE_NAME,
            &m.name.editor,
            "Your name",
            m.editing == Some(PROFILE_NAME),
            t,
        )?;
        ui.caption(Key(51), "Password".into())?;
        liuli_widgets::text_box_with_focus(
            ui.raw(),
            PROFILE_PASSWORD,
            &m.password.editor,
            "Min. 8 chars.",
            m.editing == Some(PROFILE_PASSWORD),
            t,
        )?;
        ui.caption(Key(53), "Gender".into())?;
        ui.dropdown(
            [Key(54), Key(55), Key(56)],
            59,
            &["Male", "Female", "Other"],
            m.gender,
        )?;
        ui.caption(Key(63), "Birthday".into())?;
        m.birthday.field(ui)
    })?;
    ui.column(Key(64), card(t), |ui| {
        ui.title(Key(65), "Your skills".into())?;
        let label = ui
            .raw()
            .text_fmt(format_args!("Experience   {}%", m.experience))?;
        ui.caption(Key(66), label)?;
        ui.slider_range(Key(67), 0, 100, 1, m.experience)?;
        ui.toggle_row(Key(71), Key(72), Key(68), "Team player".into(), m.skills[0])?;
        ui.toggle_row(
            Key(73),
            Key(74),
            Key(69),
            "Hard-working".into(),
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
    ui.column(key.sub(1500), card(t), |ui| {
        ui.title(key.sub(1700), title.into())?;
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
        ui.set_custom_rev(key, m.chart_rev)
    })
}
fn analytics(m: &Model, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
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
                    ui.title(key.sub(1200), title.into())?;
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
                        SPEED => ui.raw().text_fmt(format_args!("{} Mbps", speed(m.tick)))?,
                        TARGET => ui.raw().text_fmt(format_args!(
                            "Sales {}%  Orders {}%  Visits {}%",
                            target_value(m.tick, 37),
                            target_value(m.tick, 47),
                            target_value(m.tick, 59)
                        ))?,
                        _ => {
                            let [d, t, p] = sessions(m.tick);
                            ui.raw()
                                .text_fmt(format_args!("Desktop {d}%  Tablet {t}%  Mobile {p}%"))?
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

const SHOP_ROW: GridTemplate = GridTemplate {
    columns: &[GridTrack::Px(44), GridTrack::Fr(1), GridTrack::Content],
    rows: &[GridTrack::Content; 2],
    cells: &[
        GridCell::new(0, 0, 1, 2),
        GridCell::new(1, 0, 1, 1),
        GridCell::new(1, 1, 1, 1),
        GridCell::new(2, 0, 1, 2),
    ],
};
fn shop(m: &Model, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.column(Key(280), card(t), |ui| {
        ui.title(Key(281), "Monthly summary".into())?;
        ui.caption(Key(282), "8-15 July, 2021".into())?;
        ui.display(Key(283), "$27,123.25".into())?;
        ui.caption(Key(284), "17% growth this week".into())
    })?;
    chart(m, ui, SUMMARY, "Sales by category")?;
    ui.column(Key(290), card(t), |ui| {
        ui.title(Key(291), "Top products".into())?;
        for (i, price) in ["$722", "$411", "$917", "$64", "$805"]
            .into_iter()
            .enumerate()
        {
            let n = i as u32;
            ui.grid_tracks(
                Key(300 + n),
                &SHOP_ROW,
                NodeProps {
                    gap: 6,
                    ..full(Length::Content)
                },
                |ui| {
                    ui.custom(Key(310 + n), full(Length::Px(38)))?;
                    ui.paragraph(Key(320 + n), "Blue T-shirt".into())?;
                    ui.caption(Key(330 + n), "Clothes".into())?;
                    ui.paragraph(Key(340 + n), price.into())
                },
            )?;
        }
        Ok(())
    })?;
    ui.column(Key(390), card(t), |ui| {
        ui.title(Key(391), "Notifications".into())?;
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
                label.into(),
                m.notices[i],
                !matches!(i, 3 | 4),
                t,
            )?;
        }
        Ok(())
    })
}
