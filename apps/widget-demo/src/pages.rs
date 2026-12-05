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
    page! { scene(Key(1)) {
        values: values; bg: t.background;
        let page = ui.variant_with(m.page, PAGES.len() + 1, |i| {
            if i == 0 { Page::Home } else { PAGES[i - 1].0 }
        });
        Column(Key(2)) {
            width: Fill; height: Fill; padding: 10; gap: 8;
            align_cross: Align::Stretch; monochrome: t.is_monochrome();
            Row(Key(7)) {
                width: Fill; height: Px(40); gap: 6; align_cross: Align::Center; monochrome: t.is_monochrome();
                let title = PAGES.iter().find(|p| p.0 == page).map_or(
                    if m.landscape { "Spool    /    Field recorder" } else { "Spool" }, |p| p.1);
                Label(Key(8)) { props: t.title(); text: TextRef::Static(title); }
                HeaderNavigation { landscape: m.landscape; page: page; theme: t; }
                let home = page == Page::Home;
                Button(if home { Key(5) } else { Key(3) }) {
                    props: t.secondary_button()
                        .size(Length::Px(if home { 86 } else { 64 }), Length::Px(34))
                        .icon(if home { IconKind::Moon } else { IconKind::None })
                        .padding(EdgeInsets::symmetric(8, 3)).into();
                    text: TextRef::Static(if home { if m.dark { "Day" } else { "Night" } } else { "Back" });
                    apply: t.apply_button_hover();
                }
            }
            StudioBody { m: m; page: page; values: values; theme: t; }
        }
        if m.confirm.is_some() {
            liuli_widgets::dsl::Dialog {
                keys: liuli_widgets::DialogKeys::new([Key(61), Key(62), Key(63), Key(64)]);
                spec: liuli_widgets::DialogSpec::confirm("Save take", "Discard");
                theme: t;
            }
        }
    }}.build(out)
}

#[liuli::page_widget(::liuli_widgets::ThemedUi, name = StudioBody)]
fn studio_body(
    ui: &mut ThemedUi<'_, '_, '_>,
    m: &Model,
    page: Page,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    let t = ui.theme();
    let tabs_height = if !m.landscape && page.is_tab() {
        t.control_height() + 8
    } else {
        0
    };
    let viewport = m.height.saturating_sub(68 + tabs_height);
    if !m.landscape && page.is_tab() {
        navigation(ui, page)?;
    }
    if page == Page::List {
        return if m.landscape {
            page! { children(ui.raw()) {
                Row(Key(470)) {
                    props: studio::group(); monochrome: t.is_monochrome();
                    Column(Key(471)) {
                        props: NodeProps {
                            width: Length::Fill(3),
                            gap: 8,
                            ..studio::group()
                        };
                        monochrome: t.is_monochrome();
                        TapeRows { m: m; viewport: viewport; theme: t; }
                    }
                    Column(Key(472)) {
                        props: NodeProps {
                            width: Length::Fill(2),
                            ..t.card()
                        };
                        monochrome: t.is_monochrome();
                        studio::Loaded { m: m; values: values; theme: t; }
                    }
                }
            }}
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
                    .gap(t.spacing())
                    .align_cross(Align::Stretch),
                |body| {
                    if m.landscape && !matches!(page, Page::Home | Page::Inputs | Page::Depth) {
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
}

#[liuli::page_widget(::liuli_widgets::ThemedUi, name = HeaderNavigation)]
fn header_navigation(
    ui: &mut ThemedUi<'_, '_, '_>,
    landscape: bool,
    page: Page,
) -> Result<(), BuildError> {
    // The same keyed tabs live in the body in portrait. Both placements use
    // the selected layout, including when planning other pages.
    if landscape && page.is_tab() {
        ui.column(
            Key(95),
            Props::new().width(Length::Px(280)).height(Length::Content),
            |nav| navigation(nav, page),
        )?;
    }
    Ok(())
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
#[liuli::page_widget(::liuli_widgets::ThemedUi, name = TapeRows)]
fn tape_rows(ui: &mut ThemedUi<'_, '_, '_>, m: &Model, viewport: u16) -> Result<(), BuildError> {
    let t = ui.theme();
    ui.row(Key(97), studio::row_props(t), |r| {
        studio::page_link(r, Page::Icons, "Cue stamps", ButtonVariant::Secondary)?;
        #[cfg(feature = "enhanced")]
        studio::page_link(r, Page::Text, "Notebook", ButtonVariant::Secondary)?;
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
            page! { children(ui.raw()) {
                let level = ui.text_fmt(format_args!("Input level   /   {}%", m.level))?;
                Label(Key(20)) { props: t.caption(); text: level; }
                ProgressBar(Key(41)) { props: t.progress_bar(m.level); }
                Label(Key(21)) { props: t.caption(); text: "Signal history"; }
                let history = &m.samples;
                Sparkline(Key(42)) { props: t.sparkline(); samples: history; }
                Label(Key(22)) { props: t.caption(); text: "Peak level"; }
                Custom(Key(43)) { width: Fill; height: Px(14); value: m.level; bg: t.surface_alt; accent: t.accent; fg: t.text; monochrome: t.is_monochrome(); }
                Button(Key(44)) {
                    props: t.button(ButtonVariant::Primary).into(); text: TextRef::from("Send test tone"); icon: IconKind::Waveform;
                    apply: t.apply_button_hover();
                }
            }}?;
        }
        Page::Choices => {
            const GAIN: Output = text_output!(
                [gain = StudioField::Gain.source()],
                "Input gain   /   {}%",
                gain
            );
            let tabs = [(Key(50), "Source".into()), (Key(51), "Trim".into())];
            let sources = [
                (Key(53), "Mic".into()),
                (Key(54), "Line".into()),
                (Key(55), "Aux".into()),
            ];
            page! { children(ui.raw()) {
                values: values;
                liuli_widgets::dsl::Tabs(Key(49)) { items: &tabs; selected: m.tab; theme: t; }
                if m.tab == Key(50) {
                    Label(Key(21)) { props: t.caption(); text: "Select an input"; }
                    liuli_widgets::dsl::Selector(Key(52)) { items: &sources; selected: m.choice; theme: t; }
                } else {
                    Label(Key(21)) { props: t.caption(); output: &GAIN; }
                    liuli_widgets::dsl::NumberEditor(Key(57)) {
                        range: 0..=100;
                        value: liuli_widgets::bind!(values, StudioField::Gain);
                        step: 5;
                        theme: t;
                    }
                }
            }}?;
        }
        Page::Feedback => return studio::capture(ui, m, values),
        Page::List => {}
        Page::Icons => {
            page! { children(ui.raw()) {
                let selected = ui.text_fmt(format_args!("Current stamp   /   {}", ICONS[m.icon].1))?;
                Label(Key(20)) { props: t.caption(); text: selected; }
                for row in 0..ICONS.len().div_ceil(2) {
                    Row(Key(220 + row as u32)) {
                        width: Fill; height: Px(t.control_height().into()); gap: t.spacing(); monochrome: t.is_monochrome();
                        for col in 0..2 {
                            let i = 2 * row + col;
                            let Some(&(icon, name)) = ICONS.get(i) else { continue; };
                            let variant = if i == m.icon { ButtonVariant::Primary } else { ButtonVariant::Surface };
                            Button(Key(200 + i as u32)) { props: t.button(variant).icon(icon).padding(EdgeInsets::symmetric(6, 4)).into(); text: TextRef::Static(name); apply: t.apply_button_hover(); }
                        }
                    }
                }
            }}?;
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
            page! { children(ui.raw()) {
                values: values;
                Label(Key(21)) { props: t.caption(); output: &SCALE_LABEL; }
                liuli_widgets::dsl::NumberEditor(Key(74)) {
                    range: 20..=100;
                    value: liuli_widgets::bind!(values, StudioField::Scale);
                    step: 1;
                    theme: t;
                }
                Label(Key(20)) { props: t.caption(); output: &OPACITY_LABEL; }
                liuli_widgets::dsl::NumberEditor(Key(73)) {
                    range: 0..=15;
                    value: liuli_widgets::bind!(values, StudioField::Alpha);
                    step: 1;
                    theme: t;
                }
            }}?;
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
            page! { children(ui.raw()) {
                Row(Key(76)) {
                    props: studio::row_props(t); monochrome: t.is_monochrome();
                    Button(Key(81)) {
                        props: t.button(ButtonVariant::Surface).into(); text: TextRef::from("Draft tag"); icon: IconKind::None;
                        apply: t.apply_button_hover();
                    }
                    Button(Key(82)) {
                        props: t.button(ButtonVariant::Secondary).into(); text: TextRef::from("Add tag"); icon: IconKind::None;
                        apply: t.apply_button_hover();
                    }
                }
            }}?;
            page! { children(ui.raw()) {
                Row(Key(77)) {
                    props: studio::row_props(t); monochrome: t.is_monochrome();
                    Button(Key(83)) {
                        props: t.button(ButtonVariant::Surface).into(); text: TextRef::from("Clear draft"); icon: IconKind::None;
                        apply: t.apply_button_hover();
                    }
                    Button(Key(84)) {
                        props: t.button(ButtonVariant::Surface).into(); text: TextRef::from("Backspace"); icon: IconKind::None;
                        apply: t.apply_button_hover();
                    }
                }
            }}?;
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
    studio::paint_cassette(m, c, false)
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
