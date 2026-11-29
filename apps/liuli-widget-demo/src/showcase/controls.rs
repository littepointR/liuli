use super::{ShowcaseModel, i18n, sections};
use liuli::prelude::*;
use liuli_widgets::{
    ButtonVariant, Theme, arc_knob, badge_button, checkbox, number_editor, paint_arc_knob,
    paint_checkbox, paint_radio, radio, selector,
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
    model: &ShowcaseModel,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let zh = model.is_zh();
    let c = i18n::copy(model.locale);
    let card_h = model.card_height();
    let pad = model.pad();
    let card_props = NodeProps::new()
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
                let status_str = left.text_fmt(format_args!(
                    "{}: {} (#{})",
                    if zh { "最近操作" } else { "Button" },
                    model.last_button.map_or("-", |i| VARIANTS[i].2),
                    model.button_hits
                ))?;
                left.label(Key(302), theme.caption().text(status_str))?;
                left.wrap(
                    Key(303),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Content)
                        .gap(6),
                    |wrap| {
                        let card_w = if model.is_narrow() {
                            model.content_width()
                        } else {
                            model.content_width().saturating_sub(10) / 2
                        };
                        let inner_w = card_w.saturating_sub(u32::from(pad) * 2);
                        let cols = if inner_w < 280 {
                            2
                        } else if inner_w < 460 {
                            3
                        } else {
                            4
                        };
                        let bw = (inner_w.saturating_sub(6 * (cols - 1)) / cols).max(72);
                        for (i, (v, icon, name)) in VARIANTS.into_iter().enumerate() {
                            wrap.button(
                                Key(304 + i as u32),
                                model
                                    .styled_button(v, theme)
                                    .width(Length::Px(bw))
                                    .height(Length::Px(30))
                                    .padding(EdgeInsets::symmetric(4, 0))
                                    .font(FontId::Small12)
                                    .icon(icon)
                                    .text(TextRef::Static(name)),
                            )?;
                        }
                        wrap.button(
                            Key(310),
                            theme
                                .disabled_button()
                                .width(Length::Px(bw))
                                .height(Length::Px(30))
                                .padding(EdgeInsets::symmetric(4, 0))
                                .font(FontId::Small12)
                                .icon(IconKind::Bell)
                                .text(TextRef::Static(c.disabled_btn)),
                        )?;
                        let active_icon = i18n::DEMO_ICONS[model.icon_idx % i18n::DEMO_ICONS.len()];
                        wrap.button(
                            Key(312),
                            model
                                .styled_button(ButtonVariant::Secondary, theme)
                                .width(Length::Px(bw))
                                .height(Length::Px(30))
                                .padding(EdgeInsets::symmetric(4, 0))
                                .font(FontId::Small12)
                                .icon(active_icon)
                                .text(TextRef::Static(c.icon_btn)),
                        )
                    },
                )?;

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

            // Right/Bottom Card: ArcKnob(710) + Slider(712) + NumberEditor(713) + Selector + Toggle/Check/Radio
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
                        let lvl = r.text_fmt(format_args!("{}", model.level))?;
                        let knob_d = (model.viewport.width.min(model.viewport.height) / 8)
                            .clamp(48, 68) as u16;
                        arc_knob(r, Key(710), knob_d, 0..=100, model.level, 5, lvl, theme)?;
                        r.column(
                            Key(322),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Content)
                                .gap(4),
                            |sliders| {
                                sliders.slider(
                                    Key(712),
                                    NodeProps {
                                        min: 0,
                                        max: 100,
                                        step: 5,
                                        paint_mode: PaintMode::Override,
                                        ..theme.slider(model.level)
                                    },
                                )?;
                                number_editor(sliders, Key(713), 0..=100, model.level, 5, theme)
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
                        radio(
                            choices,
                            Key(332),
                            TextRef::Static(c.radio_labels[0]),
                            model.radio_idx == 0,
                            compact_t,
                        )?;
                        radio(
                            choices,
                            Key(333),
                            TextRef::Static(c.radio_labels[1]),
                            model.radio_idx == 1,
                            compact_t,
                        )
                    },
                )?;

                right.progress_bar(
                    Key(319),
                    NodeProps {
                        width: Length::Fill(1),
                        height: Length::Px(8),
                        ..theme.progress_bar(model.level)
                    },
                )
            })
        },
    )
}

pub fn paint(
    key: Key,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    match key.0 {
        710 => paint_arc_knob(props, canvas.state, canvas),
        331 => paint_checkbox(props, canvas.state, canvas),
        332 | 333 => paint_radio(props, canvas.state, canvas),
        _ => Ok(()),
    }
}
