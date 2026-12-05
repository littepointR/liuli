use super::{ShowcaseModel, i18n, sections};
use liuli::prelude::*;
use liuli_widgets::{
    ButtonVariant, Compositor, EffectsConfig, Elevation, Material, Style, SurfaceSpec, Theme,
    ThemedUi, TransitionKind, paint_meter,
};

pub const ART: Key = Key(8803);
pub const IMAGE: Key = Key(732);
pub(super) const IMAGE_OUTPUT: Output = output!(
    widget(NodeKind::Custom),
    [
        angle = super::GraphicsField::Angle.source(),
        scale = super::GraphicsField::Scale.source(),
        pan = super::GraphicsField::Pan.source()
    ],
    LeafUpdate::new().revision(
        u32::from(angle)
            | ((scale as u32 - 30) << 8)
            | (((pan.x + 60) as u32) << 19)
            | (((pan.y + 30) as u32) << 26)
    )
);

const CARD_COMPOSITION: SurfaceComposition = SurfaceComposition {
    clip_content: true,
    mask: Mask::FadeBottom(40),
    ..SurfaceComposition::DEFAULT
};

const HEART_CURVES: PreparedPath<64> = match PreparedPath::prepare(
    &[
        PathVerb::Move(512, 948),
        PathVerb::Cubic((450, 840), (34, 550), (46, 290)),
        PathVerb::Cubic((54, 42), (358, 0), (512, 242)),
        PathVerb::Cubic((666, 0), (970, 42), (978, 290)),
        PathVerb::Cubic((990, 550), (574, 840), (512, 948)),
        PathVerb::Close,
    ],
    12,
) {
    Ok(path) => path,
    Err(_) => panic!("heart path capacity"),
};
const HEART_PATH: Path<'static> = HEART_CURVES.path();

pub fn build(
    model: &super::ShowcaseView<'_, '_>,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let values = model.outputs;

    let zh = model.is_zh();
    let c = i18n::copy(model.locale);
    let w = model.viewport.width;
    let h = model.viewport.height;
    let hide_scroll = WidgetPartStyle::new().with_hide_scrollbar(true);

    ui.scroll_y(
        Key(8800),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Fill(1))
            .gap(10)
            .with_parts(hide_scroll)
            .scroll_policy(theme.scroll_policy(ScrollPolicy::FREE)),
        |scroll| {
            // Top Hero: 2.5D Projected Bitmap Card + 7-Mode PageTransition Stage
            sections(
                model,
                scroll,
                Key(8809),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(if model.scrollable() {
                        Length::Content
                    } else {
                        Length::Px((h * 638 / 1000).clamp(240, 440))
                    })
                    .gap(10),
                |hero| {
                    // Left: Retained Material::GLASS + Projection(12) RLE L565 Cassette Bitmap
                    page! { children(hero) {
                        Column(Key(730)) {
                            width: Fill;
                            height: if model.scrollable() { Length::Px((h * 42 / 100).clamp(156, 232)) } else { Length::Fill(1) };
                            padding: 8; gap: 6; bg: theme.colors.surface_raised; border: (theme.border, 1);
                            radius: theme.shape.radius_md.min(12); align_cross: Align::Center;
                            let spec = SurfaceSpec::CARD
                            .with_elevation(Elevation::Floating)
                            .with_material(if model.gfx_glass {
                                Material::GLASS
                            } else {
                                Material::Solid
                            })
                            .with_compositor(if model.gfx_glass {
                                Compositor::isolated(13, Projection(12))
                            } else {
                                Compositor::default()
                            });
                            mount |ui| ThemedUi::new(ui, theme.with_effects(EffectsConfig::GLASS))
                            .surface_column(
                                Key(731),
                                spec,
                                NodeProps::new()
                                    .width(Length::Fill(1))
                                    .height(Length::Fill(1))
                                    .padding(EdgeInsets::all(6)),
                                |inner| {
                                    inner.custom(
                                        IMAGE,
                                        NodeProps::new()
                                            .size(Length::Fill(1), Length::Fill(1))
                                            .clickable(true),
                                    )?;
                                    inner.raw().bind_output(IMAGE, values, &IMAGE_OUTPUT)
                                },
                            );
                            Row(Key(733)) {
                                width: Fill; height: Content; gap: 6;
                                Button(Key(734)) {
                                    props: model.styled_button(ButtonVariant::Outline, theme).into();
                                    width: Fill; height: Px(28); padding: EdgeInsets::ZERO; font: FontId::Small12;
                                    icon: IconKind::Reset; text: TextRef::Static(c.rotate_btn);
                                }
                                Button(Key(735)) {
                                    props: model.styled_button(ButtonVariant::Secondary, theme).into();
                                    width: Fill; height: Px(28); padding: EdgeInsets::ZERO; font: FontId::Small12;
                                    text: TextRef::Static(if model.gfx_glass { c.glass_label } else { c.solid_label });
                                }
                            }
                        }
                    }}?;

                    // Right: Single Unified PageTransition Stage (< / Replay / > across all 7 kinds)
                    page! { children(hero) {
                        Column(Key(470)) {
                            width: Fill;
                            height: if model.scrollable() { Length::Px((h * 30 / 100).clamp(124, 176)) } else { Length::Fill(1) };
                            padding: 8; gap: 8; bg: theme.colors.surface_raised; border: (theme.border, 1);
                            radius: theme.shape.radius_md.min(12);
                            Row(Key(469)) {
                                width: Fill; height: Content; gap: 6;
                                Button(Key(471)) {
                                    props: model.styled_button(ButtonVariant::Secondary, theme).into();
                                    width: Px(44); height: Px(28); padding: EdgeInsets::ZERO; font: FontId::Small12;
                                    text: "<";
                                }
                                Button(Key(472)) {
                                    props: model.styled_button(ButtonVariant::Primary, theme).into();
                                    width: Fill; height: Px(28); padding: EdgeInsets::ZERO; font: FontId::Small12;
                                    text: TextRef::Static(c.replay_btn);
                                }
                                Button(Key(473)) {
                                    props: model.styled_button(ButtonVariant::Secondary, theme).into();
                                    width: Px(44); height: Px(28); padding: EdgeInsets::ZERO; font: FontId::Small12;
                                    text: ">";
                                }
                            }
                            Stack(Key(474)) {
                                width: Fill; height: Fill; bg: theme.surface; border: (theme.border, 1);
                                radius: 8;
                                Label(Key(475)) {
                                    width: Px((w * 195 / 1000).clamp(112, 220)); height: Px(40);
                                    stack_align: StackAlign::Center; text_align: TextAlign::Center; bg: theme.accent;
                                    fg: model.accent_fg(theme); radius: 8; font: FontId::Body16;
                                    text: TextRef::Static(crate::transition_name( TransitionKind::ALL[model.preset_index], ));
                                }
                                mount |ui| model.preview.frame().apply(ui, Key(475));
                            }
                        }
                    }}
                },
            )?;

            // Bottom: Motion Presets + Local 480ms State Meter + Vector Path Mask::FadeBottom(40) Card (8802)
            sections(
                model,
                scroll,
                Key(8810),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(if model.scrollable() {
                        Length::Content
                    } else {
                        Length::Px((h * 55 / 100).clamp(220, 340))
                    })
                    .gap(10),
                |bot| {
                    bot.column(
                        Key(600),
                        Props::new()
                            .width(Length::Fill(1))
                            .height(model.card_height())
                            .padding(EdgeInsets::all(if model.is_narrow() { 7 } else { 10 }))
                            .gap(if model.is_narrow() { 4 } else { 8 })
                            .bg(theme.colors.surface_raised)
                            .border(theme.border, 1)
                            .radius(theme.shape.radius_md.min(12)),
                        |mcol| {
                            let btn_h = if model.is_narrow() { 24 } else { 28 };
                            let meter_h = if model.is_narrow() { 28 } else { 34 };
                            let speeds = if zh {
                                &i18n::MOTION_SPEED_ZH
                            } else {
                                &i18n::MOTION_SPEED_EN
                            };
                            mcol.row(
                                Key(609),
                                NodeProps::new()
                                    .width(Length::Fill(1))
                                    .height(Length::Content)
                                    .gap(6),
                                |r| {
                                    let speed0_lbl =
                                        if model.motion_preset == super::MotionPreset::Slow {
                                            speeds[2]
                                        } else {
                                            speeds[0]
                                        };
                                    for (k, active, lbl) in [
                                        (
                                            Key(601),
                                            matches!(
                                                model.motion_preset,
                                                super::MotionPreset::Standard
                                                    | super::MotionPreset::Slow
                                            ),
                                            speed0_lbl,
                                        ),
                                        (
                                            Key(602),
                                            model.motion_preset == super::MotionPreset::Snappy,
                                            speeds[1],
                                        ),
                                        (
                                            Key(603),
                                            model.motion_preset == super::MotionPreset::Reduced,
                                            speeds[3],
                                        ),
                                    ] {
                                        r.button(
                                            k,
                                            model
                                                .styled_button(
                                                    if active {
                                                        ButtonVariant::Primary
                                                    } else {
                                                        ButtonVariant::Secondary
                                                    },
                                                    theme,
                                                )
                                                .width(Length::Fill(1))
                                                .height(Length::Px(btn_h))
                                                .padding(EdgeInsets::ZERO)
                                                .font(FontId::Small12)
                                                .text(TextRef::Static(lbl)),
                                        )?;
                                    }
                                    Ok(())
                                },
                            )?;
                            mcol.row(
                                Key(608),
                                NodeProps::new()
                                    .width(Length::Fill(1))
                                    .height(Length::Content)
                                    .gap(8)
                                    .align_cross(Align::Center),
                                |r| {
                                    let mut scope = ThemedUi::new(r, theme);
                                    const ON: Output =
                                        Output::toggle(super::GraphicsField::Indicator.source());
                                    scope.raw().output(
                                        Key(605),
                                        theme.toggle(false),
                                        values,
                                        &ON,
                                    )?;
                                    let motion = model.local_slow.then_some(
                                        theme
                                            .motion
                                            .with_state_ms(480)
                                            .with_state_easing(Easing::Linear),
                                    );
                                    scope.with_style(
                                        Style {
                                            motion,
                                            ..Style::default()
                                        },
                                        |local| {
                                            let t = local.theme();
                                            local.raw().custom(
                                                Key(606),
                                                t.control()
                                                    .size(Length::Fill(1), Length::Px(meter_h))
                                                    .clickable(true)
                                                    .focusable(true)
                                                    .state_motion(
                                                        t.motion.state(MotionState::Checked, None),
                                                    ),
                                            )?;
                                            const METER: Output = output!(
                                                widget(NodeKind::Custom),
                                                [v = super::GraphicsField::Indicator.source()],
                                                LeafUpdate::new().checked(v)
                                            );
                                            local.raw().bind_output(Key(606), values, &METER)
                                        },
                                    )
                                },
                            )?;
                            let build_footer = |r: &mut Children<'_, '_>, tight: bool| {
                                let bw = if tight {
                                    Length::Content
                                } else {
                                    Length::Fill(1)
                                };
                                let px = if tight { 8 } else { 0 };
                                r.button(
                                    Key(604),
                                    model
                                        .styled_button(ButtonVariant::Outline, theme)
                                        .width(bw)
                                        .height(Length::Px(btn_h))
                                        .padding(EdgeInsets::symmetric(px, 0))
                                        .font(FontId::Small12)
                                        .text(TextRef::Static(if model.local_slow {
                                            c.motion_local_slow
                                        } else {
                                            c.motion_local_inherit
                                        })),
                                )?;
                                r.button(
                                    Key(611),
                                    model
                                        .styled_button(ButtonVariant::Outline, theme)
                                        .width(bw)
                                        .height(Length::Px(btn_h))
                                        .padding(EdgeInsets::symmetric(px, 0))
                                        .font(FontId::Small12)
                                        .text(TextRef::Static(
                                            i18n::CURVE_NAMES[model.curve_preset as usize],
                                        )),
                                )?;
                                const MOTION: Output = output!(
                                    widget(NodeKind::Button),
                                    [index = super::GraphicsField::PageMotion.source()],
                                    LeafUpdate::new().text(format_args!(
                                        "{}",
                                        i18n::PAGE_TRANS_NAMES
                                            [index % i18n::PAGE_TRANS_NAMES.len()]
                                    ))
                                );
                                r.output(
                                    Key(615),
                                    model
                                        .styled_button(ButtonVariant::Outline, theme)
                                        .width(bw)
                                        .height(Length::Px(btn_h))
                                        .padding(EdgeInsets::symmetric(px, 0))
                                        .font(FontId::Small12)
                                        .into(),
                                    values,
                                    &MOTION,
                                )
                            };
                            if model.is_narrow() {
                                page! { children(mcol) {
                                    Grid(Key(616)) {
                                        width: Fill; height: Content; gap: 4; grid_cols: 2;
                                        mount build_footer(false);
                                    }
                                }}
                            } else {
                                page! { children(mcol) {
                                    Row(Key(616)) {
                                        width: Fill; height: Content; gap: 6;
                                        mount build_footer(true);
                                    }
                                }}
                            }
                        },
                    )?;

                    let mask_w = if model.is_narrow() {
                        model.content_width().clamp(160, 240)
                    } else {
                        (w * 245 / 1000).clamp(180, 240)
                    };
                    let mask_h = if model.scrollable() {
                        (h * 28 / 100).clamp(112, 160)
                    } else {
                        144
                    };
                    ThemedUi::new(bot, theme).surface_column(
                        Key(8802),
                        SurfaceSpec::FLOATING.with_composition(&CARD_COMPOSITION),
                        NodeProps::new()
                            .size(Length::Px(mask_w), Length::Px(mask_h))
                            .padding(EdgeInsets::symmetric(6, 4))
                            .gap(2),
                        |card| {
                            card.custom(
                                ART,
                                NodeProps::new()
                                    .size(Length::Fill(1), Length::Fill(1))
                                    .accent(theme.accent),
                            )?;
                            card.raw().leaf(
                                Key(8804),
                                NodeKind::Label,
                                theme.caption().text_align(TextAlign::Center).text(
                                    TextRef::Static(if zh {
                                        "图形淡出"
                                    } else {
                                        "Cubic Path & Fade Mask"
                                    }),
                                ),
                            )
                        },
                    )
                },
            )
        },
    )
}

pub fn paint(
    model: &ShowcaseModel,
    key: Key,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
    theme: Theme,
) -> Result<(), BuildError> {
    match key.0 {
        732 => {
            let s = canvas.size();
            let bmp = &crate::studio::CASSETTE;
            let scale = model.gfx_scale.clamp(1, 200) as u32;
            let w = (s.width.min(u32::from(bmp.width())) * scale / 100).max(1);
            let h = (s.height.min(u32::from(bmp.height())) * scale / 100).max(1);
            canvas.bitmap_fit(
                Rect::new(
                    (s.width as i32 - w as i32) / 2 + model.gfx_pan.x,
                    (s.height as i32 - h as i32) / 2 + model.gfx_pan.y,
                    w,
                    h,
                ),
                bmp,
                liuli::core::bitmap::ImageFit::Contain,
                model.gfx_angle,
                15,
            )
        }
        8803 => {
            let size = canvas.size();
            let body = Rect::new(0, 0, size.width, size.height);
            canvas.gradient_rect(body, theme.surface_alt, theme.accent, GRADIENT_DIAGONAL, 0)?;
            let side = size.height.saturating_sub(12).min(size.width / 2);
            let rect = Rect::new(((size.width - side) / 2) as i32, 6, side, side);
            canvas.static_path(
                rect,
                &HEART_PATH,
                PathPaint::Fill(FillRule::NonZero),
                theme.surface,
            )?;
            canvas.static_path(rect, &HEART_PATH, PathPaint::Stroke(28), theme.accent)
        }
        606 => paint_meter(props, canvas),
        _ => Ok(()),
    }
}
