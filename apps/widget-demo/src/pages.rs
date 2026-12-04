use super::*;
use core::num::NonZeroU16;
use liuli_widgets::{ButtonVariant, SurfaceSpec, ThemedUi, virtual_list_with_policy};

pub(super) const LIST: Key = Key(12);
pub(super) const ICONS: &[(IconKind, &str)] = &[
    (IconKind::ChevronRight, "Start"),
    (IconKind::Check, "Keep"),
    (IconKind::Warning, "Noise"),
    (IconKind::Sliders, "Mix"),
    (IconKind::Bell, "Chime"),
    (IconKind::Moon, "Night"),
    (IconKind::Thermometer, "Warm"),
    (IconKind::Reset, "Retake"),
    (IconKind::Gauge, "Peak"),
    (IconKind::Waveform, "Room"),
    (IconKind::Diagnostics, "Click"),
];
fn wide(height: Length) -> NodeProps {
    NodeProps {
        width: Length::Fill(1),
        height,
        ..NodeProps::new()
    }
}
pub(super) fn build(
    m: &Model,
    values: OutputValues<'_>,
    out: &mut ViewBuilder<'_>,
) -> Result<(), BuildError> {
    #[cfg(all(test, feature = "desktop"))]
    crate::output_tests::count_build();
    let t = m.theme();
    let padding = EdgeInsets::all(10);
    let gap = t.spacing();
    layout(
        Key(1),
        Props::new()
            .size(Length::Fill(1), Length::Fill(1))
            .bg(t.background),
        move |root| {
            let page = root.variant_with(m.page, PAGES.len() + 1, |i| {
                if i == 0 { Page::Home } else { PAGES[i - 1].0 }
            });
            let tabs_height = if !m.landscape && page.is_tab() {
                t.control_height() + 8
            } else {
                0
            };
            let viewport = m.height.saturating_sub(68 + tabs_height);
            let mut ui = ThemedUi::new(root, t);
            ui.column(
                Key(2),
                Props::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .padding(padding)
                    .gap(8)
                    .align_cross(Align::Stretch),
                |ui| {
                    ui.row(
                        Key(7),
                        NodeProps {
                            align_cross: Align::Center,
                            gap: 6,
                            ..wide(Length::Px(40))
                        },
                        |bar| {
                            let title = PAGES.iter().find(|p| p.0 == page).map_or(
                                if m.landscape {
                                    "Spool    /    Field recorder"
                                } else {
                                    "Spool"
                                },
                                |p| p.1,
                            );
                            bar.title(Key(8), TextRef::Static(title))?;
                            if m.landscape && page.is_tab() {
                                bar.column(
                                    Key(95),
                                    Props::new().width(Length::Px(280)).height(Length::Content),
                                    |nav| navigation(nav, page),
                                )?;
                            }
                            let home = page == Page::Home;
                            bar.button_props(
                                if home { Key(5) } else { Key(3) },
                                t.secondary_button()
                                    .size(Length::Px(if home { 86 } else { 64 }), Length::Px(34))
                                    .text(TextRef::Static(if home {
                                        if m.dark { "Day" } else { "Night" }
                                    } else {
                                        "Back"
                                    }))
                                    .icon(if home { IconKind::Moon } else { IconKind::None })
                                    .padding(EdgeInsets::symmetric(8, 3)),
                            )
                        },
                    )?;
                    if !m.landscape && page.is_tab() {
                        navigation(ui, page)?;
                    }
                    if page == Page::List {
                        return if m.landscape {
                            ui.row(Key(470), studio::group(), |columns| {
                                columns.container(
                                    Key(471),
                                    NodeKind::Column,
                                    NodeProps {
                                        width: Length::Fill(3),
                                        gap: 8,
                                        ..studio::group()
                                    },
                                    |left| tape_rows(left, m, viewport),
                                )?;
                                columns.container(
                                    Key(472),
                                    NodeKind::Column,
                                    NodeProps {
                                        width: Length::Fill(2),
                                        ..t.card()
                                    },
                                    |right| studio::loaded(right, m, values),
                                )
                            })
                        } else {
                            tape_rows(ui, m, viewport)
                        };
                    }
                    ui.scroll_y(
                        Key(9),
                        NodeProps {
                            accent: t.accent,
                            ..wide(Length::Px(viewport.into()))
                        },
                        |scroll| {
                            scroll.column(
                                Key(10),
                                Props::new()
                                    .size(Length::Fill(1), Length::Content)
                                    .gap(gap)
                                    .align_cross(Align::Stretch),
                                |body| {
                                    if m.landscape
                                        && !matches!(page, Page::Home | Page::Inputs | Page::Depth)
                                    {
                                        body.row(Key(470), studio::group(), |columns| {
                                            columns.container(
                                                Key(471),
                                                NodeKind::Column,
                                                NodeProps {
                                                    width: Length::Fill(3),
                                                    ..t.card()
                                                },
                                                |left| contents(left, m, page, values),
                                            )?;
                                            columns.container(
                                                Key(472),
                                                NodeKind::Column,
                                                NodeProps {
                                                    width: Length::Fill(2),
                                                    ..t.card()
                                                },
                                                |right| studio::loaded(right, m, values),
                                            )
                                        })
                                    } else {
                                        contents(body, m, page, values)
                                    }
                                },
                            )
                        },
                    )
                },
            )?;
            if ui.raw().optional(m.confirm.is_some()) {
                ui.dialog(
                    liuli_widgets::DialogKeys::new([Key(61), Key(62), Key(63), Key(64)]),
                    liuli_widgets::DialogSpec::confirm("Save take", "Discard"),
                )?;
            }
            Ok(())
        },
    )
    .build(out)
}
fn navigation(ui: &mut ThemedUi<'_, '_, '_>, page: Page) -> Result<(), BuildError> {
    ui.tabs(
        Key(96),
        &[
            (Page::Home.route_key(), TextRef::Static("Deck")),
            (Page::List.route_key(), TextRef::Static("Tapes")),
            (Page::Inputs.route_key(), TextRef::Static("Mixer")),
        ],
        page.route_key(),
    )
}
fn tape_rows(ui: &mut ThemedUi<'_, '_, '_>, m: &Model, viewport: u16) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.row(Key(97), studio::row_props(t), |r| {
        studio::link(r, Page::Icons, "Cue stamps", ButtonVariant::Secondary)?;
        #[cfg(feature = "enhanced")]
        studio::link(r, Page::Text, "Notebook", ButtonVariant::Secondary)?;
        Ok(())
    })?;
    virtual_list_with_policy(
        ui.raw(),
        [LIST, Key(13), Key(14)],
        m.deck.count(),
        NonZeroU16::new(t.control_height()).unwrap(),
        m.offset,
        viewport.saturating_sub(t.control_height() + 8),
        t.scroll_policy(ScrollPolicy::FREE),
        |rows, id| {
            let take = m.deck.row(id);
            let key = take.key;
            let selected = m.selected == Some(key);
            let text = rows.text_fmt(format_args!("{:02}   {}", take.number, take))?;
            let base = if selected {
                t.secondary_button().into()
            } else {
                t.control()
            };
            rows.row(
                key,
                NodeProps {
                    clickable: true,
                    focusable: true,
                    checked: selected,
                    padding: EdgeInsets::symmetric(8, 0),
                    align_cross: Align::Center,
                    bg: Some(if selected {
                        t.surface_alt
                    } else if id % 2 == 0 {
                        t.surface
                    } else {
                        t.background
                    }),
                    border_width: 0,
                    border_color: None,
                    ..base
                },
                |line| {
                    line.leaf(
                        Key(3000 + 2 * key.0),
                        NodeKind::Label,
                        NodeProps {
                            text,
                            fg: if selected { t.accent } else { t.text },
                            ellipsis: EllipsisMode::End,
                            ..t.caption()
                        },
                    )?;
                    let duration = line.text_fmt(format_args!(
                        "{}:{:02}",
                        take.seconds / 60,
                        take.seconds % 60
                    ))?;
                    line.leaf(
                        Key(3001 + 2 * key.0),
                        NodeKind::Label,
                        NodeProps {
                            text: duration,
                            text_align: TextAlign::End,
                            width: Length::Px(43),
                            ..t.caption()
                        },
                    )
                },
            )
        },
    )
}
fn contents(
    ui: &mut ThemedUi<'_, '_, '_>,
    m: &Model,
    page: Page,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    let t = ui.theme();
    match page {
        Page::Home => return studio::deck(ui, m, values),
        Page::Depth => return depth::page(ui, m),
        Page::Motion => return m.motion.page(ui),
        Page::Inputs => return studio::mixer(ui, m, values),
        Page::Data => {
            let level = ui.text_fmt(format_args!("Input level   /   {}%", m.level))?;
            ui.caption(Key(20), level)?;
            ui.progress_bar(Key(41), m.level)?;
            ui.caption(Key(21), TextRef::Static("Signal history"))?;
            ui.sparkline_ring(Key(42), &m.samples)?;
            ui.caption(Key(22), TextRef::Static("Peak level"))?;
            ui.custom(
                Key(43),
                NodeProps {
                    value: m.level,
                    bg: Some(t.surface_alt),
                    accent: t.accent,
                    fg: t.text,
                    ..wide(Length::Px(14))
                },
            )?;
            ui.button(
                Key(44),
                "Send test tone",
                IconKind::Waveform,
                ButtonVariant::Primary,
            )?;
        }
        Page::Choices => {
            ui.tabs(
                Key(49),
                &[
                    (Key(50), TextRef::Static("Source")),
                    (Key(51), TextRef::Static("Trim")),
                ],
                m.tab,
            )?;
            if ui.raw().variant(m.tab == Key(50), &[true, false]) {
                ui.caption(Key(21), TextRef::Static("Select an input"))?;
                ui.selector(
                    Key(52),
                    &[
                        (Key(53), TextRef::Static("Mic")),
                        (Key(54), TextRef::Static("Line")),
                        (Key(55), TextRef::Static("Aux")),
                    ],
                    m.choice,
                )?;
            } else {
                const GAIN: Output = text_output!(
                    [gain = StudioField::Gain.source()],
                    "Input gain   /   {}%",
                    gain
                );
                ui.raw().output(Key(21), t.caption(), values, &GAIN)?;
                ui.number_editor(
                    Key(57),
                    0..=100,
                    liuli_widgets::bind!(values, StudioField::Gain),
                    5,
                )?;
            }
        }
        Page::Feedback => return studio::capture(ui, m, values),
        Page::List => {}
        Page::Icons => {
            let selected = ui.text_fmt(format_args!("Current stamp   /   {}", ICONS[m.icon].1))?;
            ui.caption(Key(20), selected)?;
            for (row, pair) in ICONS.chunks(2).enumerate() {
                ui.row(
                    Key(220 + row as u32),
                    NodeProps {
                        gap: t.spacing(),
                        ..wide(Length::Px(t.control_height().into()))
                    },
                    |r| {
                        for (col, &(icon, name)) in pair.iter().enumerate() {
                            let i = 2 * row + col;
                            let active = i == m.icon;
                            let variant = if active {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Surface
                            };
                            r.button_props(
                                Key(200 + i as u32),
                                t.button(variant)
                                    .icon(icon)
                                    .text(TextRef::Static(name))
                                    .padding(EdgeInsets::symmetric(6, 4)),
                            )?;
                        }
                        Ok(())
                    },
                )?;
            }
        }
        Page::Image => {
            ui.surface_stack(
                Key(70),
                SurfaceSpec::CARD,
                NodeProps {
                    padding: EdgeInsets::all(8),
                    ..wide(Length::Px(160))
                },
                |layers| {
                    layers.custom(
                        Key(71),
                        NodeProps {
                            ..wide(Length::Fill(1))
                        },
                    )?;
                    layers.raw().bind_output(Key(71), values, &studio::ARTWORK)
                },
            )?;
            ui.button(Key(72), "Rotate", IconKind::Reset, ButtonVariant::Primary)?;
            const SCALE_LABEL: Output = text_output!(
                [scale = StudioField::Scale.source()],
                "Scale   /   {}%",
                scale
            );
            const OPACITY_LABEL: Output = text_output!(
                [alpha = StudioField::Alpha.source()],
                "Opacity   /   {} of 15",
                alpha
            );
            ui.raw()
                .output(Key(21), t.caption(), values, &SCALE_LABEL)?;
            ui.slider_range(
                Key(74),
                20,
                100,
                1,
                liuli_widgets::bind!(values, StudioField::Scale),
            )?;
            ui.raw()
                .output(Key(20), t.caption(), values, &OPACITY_LABEL)?;
            ui.slider_range(
                Key(73),
                0,
                15,
                1,
                liuli_widgets::bind!(values, StudioField::Alpha),
            )?;
        }
        #[cfg(feature = "enhanced")]
        Page::Text => {
            ui.surface_column(
                Key(79),
                SurfaceSpec::CARD,
                NodeProps {
                    padding: EdgeInsets::all(4),
                    ..t.card()
                },
                |box_ui| {
                    box_ui.custom(
                        Key(80),
                        NodeProps {
                            focusable: true,
                            clickable: true,
                            ..wide(Length::Px(44))
                        },
                    )?;
                    const EDITOR: Output = output!(
                        widget(NodeKind::Custom), [ref field = super::StudioText::Editor.source()],
                        LeafUpdate::new().revision(u32::from(field.revision()))
                    );
                    box_ui.raw().bind_output(Key(80), values, &EDITOR)
                },
            )?;
            ui.row(Key(76), studio::row_props(t), |r| {
                r.button(Key(81), "Draft tag", IconKind::None, ButtonVariant::Surface)?;
                r.button(Key(82), "Add tag", IconKind::None, ButtonVariant::Secondary)
            })?;
            ui.row(Key(77), studio::row_props(t), |r| {
                r.button(
                    Key(83),
                    "Clear draft",
                    IconKind::None,
                    ButtonVariant::Surface,
                )?;
                r.button(Key(84), "Backspace", IconKind::None, ButtonVariant::Surface)
            })?;
            let gamma_label = if m.text_gamma == TextGamma::Perceptual {
                "Ink / Soft"
            } else {
                "Ink / Crisp"
            };
            ui.button(
                Key(85),
                gamma_label,
                IconKind::Sliders,
                ButtonVariant::Outline,
            )?;
            ui.surface_column(
                Key(86),
                SurfaceSpec::CARD,
                NodeProps {
                    padding: EdgeInsets::all(8),
                    gap: 4,
                    ..t.card()
                },
                |card| {
                    card.toggle_row(
                        Key(861),
                        Key(862),
                        Key(863),
                        TextRef::Static("Tone logged"),
                        m.room_tone_logged,
                    )?;
                    card.raw().leaf(
                        Key(87),
                        NodeKind::Label,
                        NodeProps {
                            text: TextRef::Static("Capture thirty seconds before the next take."),
                            line_spacing: 2,
                            max_lines: 3,
                            ..t.paragraph()
                        },
                    )?;
                    card.raw().leaf(
                        Key(89),
                        NodeKind::Label,
                        NodeProps {
                            text: TextRef::Static("Log the room tone"),
                            underline: !m.room_tone_logged,
                            strikethrough: m.room_tone_logged,
                            height: Length::Content,
                            ..t.caption()
                        },
                    )
                },
            )?;
        }
    }
    Ok(())
}

pub(super) fn paint_image(m: &Model, c: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    let size = c.size();
    let width = size.width.min(size.height * 240 / 136) * m.scale as u32 / 100;
    let height = width * 136 / 240;
    c.bitmap(
        Rect::new(
            ((size.width - width) / 2) as i32,
            ((size.height - height) / 2) as i32,
            width,
            height,
        ),
        &studio::CASSETTE,
        m.angle,
        m.alpha as u8,
    )
}

#[cfg(feature = "enhanced")]
pub(super) fn text_field(t: Theme) -> liuli::enhanced::field::TextField<'static> {
    shaped_field(t, "Pier A / سلام कि")
}

#[cfg(feature = "enhanced")]
pub(super) fn shaped_field(t: Theme, text: &str) -> liuli::enhanced::field::TextField<'static> {
    use liuli::enhanced::{
        ShapingFont,
        field::{FieldStyle, TextField},
    };
    let faces = [
        &include_bytes!("../assets/example.ttf")[..],
        &include_bytes!("../assets/Arabic.ttf")[..],
        &include_bytes!("../assets/Devanagari.ttf")[..],
    ]
    .into_iter()
    .map(|bytes| ShapingFont::from_bytes(bytes, 0).expect("bundled demo typeface"))
    .collect();
    TextField::new(
        text.into(),
        faces,
        FieldStyle {
            width: 200,
            height: 44,
            px: 20,
            foreground: t.text,
        },
        256,
    )
    .expect("valid initial text")
}
