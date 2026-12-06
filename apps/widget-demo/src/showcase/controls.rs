use super::{ControlField, i18n, sections};
use liuli::prelude::*;
use liuli_widgets::{
    ButtonVariant, SliderTrack, Theme, badge_button, checkbox, number_editor, radio, rgb8,
    selector, ticked_slider,
};

const VARIANTS: [(ButtonVariant, IconKind, &str); 6] = [
    (ButtonVariant::Primary, IconKind::Check, "Primary"),
    (ButtonVariant::Secondary, IconKind::Waveform, "Secondary"),
    (ButtonVariant::Surface, IconKind::Sliders, "Surface"),
    (ButtonVariant::Outline, IconKind::Gauge, "Outline"),
    (ButtonVariant::Ghost, IconKind::Moon, "Ghost"),
    (ButtonVariant::Danger, IconKind::Warning, "Danger"),
];

pub fn build(
    model: &super::ShowcaseView<'_, '_>,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let values = model.outputs;
    let c = i18n::copy(model.locale);
    let card_h = model.card_height();
    let pad = model.pad();
    let card_props = Props::new()
        .width(Length::Fill(1))
        .height(card_h)
        .padding(EdgeInsets::all(pad))
        .gap(model.gap())
        .bg(theme.colors.surface_raised)
        .border(
            if model.high_contrast {
                theme.accent
            } else {
                theme.border
            },
            if model.high_contrast {
                2
            } else {
                theme.shape.border_width.max(1)
            },
        )
        .radius(theme.shape.radius_md.min(12));

    sections(
        model,
        ui,
        Key(300),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(card_h)
            .gap(10),
        |cols| {
            // Left/Top Card: All ButtonVariants, Disabled, IconKind cycle, Badge -> Confirm -> Toast
            cols.column(Key(301), card_props, |left| {
                const STATUS: Output = text_output!(
                    [
                        locale = ControlField::Locale.source(),
                        last = super::ButtonField::LastButton.source(),
                        hits = super::ButtonField::Hits.source()
                    ],
                    "{}: {} (#{})",
                    if locale.0 == 1 {
                        "最近操作"
                    } else {
                        "Button"
                    },
                    last.map_or("-", |i| VARIANTS[i].2),
                    hits
                );
                left.output(Key(302), theme.caption(), values, &STATUS)?;
                page! { children(left) {
                    Wrap(Key(303)) {
                        width: Fill; height: Content; gap: 6;
                        let card_w = if model.is_narrow() { model.content_width() } else { model.content_width().saturating_sub(10) / 2 };
                        let inner_w = card_w.saturating_sub(u32::from(pad) * 2);
                        let cols = if inner_w < 280 { 2 } else if inner_w < 460 { 3 } else { 4 };
                        let bw = (inner_w.saturating_sub(6 * (cols - 1)) / cols).max(72);
                        for i in 0..VARIANTS.len() {
                            let (variant, icon, name) = VARIANTS[i];
                            Button(Key(304 + i as u32)) {
                                props: model.styled_button(variant, theme).into(); width: Px(bw); height: Px(30);
                                padding: EdgeInsets::symmetric(4, 0); font: FontId::Small12; icon: icon; text: TextRef::Static(name);
                            }
                        }
                        Button(Key(310)) {
                            props: theme.disabled_button().into();
                            width: Px(bw); height: Px(30); padding: EdgeInsets::symmetric(4, 0);
                            font: FontId::Small12; icon: IconKind::Bell;
                            text: TextRef::Static(c.disabled_btn);
                        }
                        let active_icon = i18n::DEMO_ICONS[model.icon_idx % i18n::DEMO_ICONS.len()];
                        Button(Key(312)) {
                            props: model.styled_button(ButtonVariant::Secondary, theme).into();
                            width: Px(bw); height: Px(30); padding: EdgeInsets::symmetric(4, 0);
                            font: FontId::Small12; icon: active_icon; text: TextRef::Static(c.icon_btn);
                        }
                    }
                }}?;

                let badge_num = left.text_fmt(format_args!("{}", model.badge_count))?;
                badge_button(
                    left,
                    [Key(315), Key(316), Key(317)],
                    TextRef::Static(c.badge_btn),
                    badge_num,
                    theme.danger,
                    theme,
                )
            })?;

            // Right/bottom card: arc and linear sliders, number editor and selectors.
            cols.column(Key(320), card_props, |right| {
                // Keep Key(710) immediately preceding Key(712) in focus order (`demo_dial_replay`).
                right.row(
                    Key(321),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .gap(8)
                        .align_cross(Align::Center),
                    |r| {
                        const DIAL: Output = output!(
                            reading(NodeKind::Slider),
                            [v = ControlField::Level.source()],
                            v,
                            "{}",
                            v
                        );
                        let knob_d = (model.viewport.width.min(model.viewport.height) / 8)
                            .clamp(48, 68) as u16;
                        page! { children(r) {
                            values: values;
                            Slider(Key(710)) {
                                props: theme.slider(0);
                                track: SliderTrack::ARC;
                                parts: Slider::parts()
                                    .track(PartStyle::new().fill(&PartFill::SPECTRUM))
                                    .indicator(PartStyle::new().fill(&PartFill::Transparent))
                                    .knob(PartStyle::new().diameter(10).on(VisualState::PRESSED,
                                        PartStyle::new().solid(rgb8(255, 190, 56))));
                                size: (Px(u32::from(knob_d)), Px(u32::from(knob_d)));
                                fg: theme.text; font: theme.font();
                                range: 0..=100; step: 5; output: &DIAL;
                            }
                        }}?;
                        r.column(
                            Key(322),
                            Props::new()
                                .width(Length::Fill(1))
                                .height(Length::Content)
                                .gap(4),
                            |sliders| {
                                const TICKS: Output = output!(
                                    value(NodeKind::Slider),
                                    [v = ControlField::Level.source()],
                                    v
                                );
                                ticked_slider(sliders, Key(712), 0..=100, 0, 5, 5, theme)?;
                                sliders.bind_output(Key(712), values, &TICKS)?;
                                number_editor(
                                    sliders,
                                    Key(713),
                                    0..=100,
                                    liuli_widgets::bind!(values, ControlField::Level),
                                    5,
                                    theme,
                                )
                            },
                        )
                    },
                )?;

                let seg_items = [
                    (Key(326), TextRef::Static(c.segments[0])),
                    (Key(327), TextRef::Static(c.segments[1])),
                    (Key(328), TextRef::Static(c.segments[2])),
                ];
                let compact_t = theme.with_control_height(28);
                selector(right, Key(325), &seg_items, model.choice_key, compact_t)?;

                right.grid(
                    Key(329),
                    2,
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .gap(6)
                        .align_cross(Align::Center),
                    |choices| {
                        choices.toggle(Key(330), compact_t.toggle(model.high_contrast))?;
                        checkbox(
                            choices,
                            Key(331),
                            TextRef::Static(c.high_contrast),
                            model.high_contrast,
                            compact_t,
                        )?;
                        const FIRST: Output = output!(
                            checked(NodeKind::Custom),
                            [index = super::ButtonField::Radio.source()],
                            index == 0
                        );
                        const SECOND: Output = output!(
                            checked(NodeKind::Custom),
                            [index = super::ButtonField::Radio.source()],
                            index == 1
                        );
                        for (key, label, output) in [
                            (Key(332), c.radio_labels[0], &FIRST),
                            (Key(333), c.radio_labels[1], &SECOND),
                        ] {
                            radio(choices, key, TextRef::Static(label), false, compact_t)?;
                            choices.bind_output(key, values, output)?;
                        }
                        Ok(())
                    },
                )?;

                const LEVEL: Output = Output::progress(ControlField::Level.source());
                right.output(
                    Key(319),
                    NodeProps {
                        width: Length::Fill(1),
                        height: Length::Px(8),
                        ..theme.progress_bar(0)
                    },
                    values,
                    &LEVEL,
                )
            })
        },
    )
}
