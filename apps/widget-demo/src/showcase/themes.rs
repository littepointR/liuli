use super::{ControlField, DemoTheme, i18n};
use liuli::prelude::*;
#[cfg(feature = "enhanced")]
use liuli_themes::fluent;
use liuli_themes::{ios, md1, md2, md3, mono};
use liuli_widgets::{ButtonVariant, Theme, rgb8, with_ink_ripple};

#[cfg(test)]
#[test]
fn stage_actions_rebuild_only_when_the_current_skin_displays_the_state() {
    use super::{DisplayProfile, ShowcaseApp, ShowcaseModel, ShowcaseMsg, ShowcaseTab};
    let mut model = ShowcaseModel::new();
    model.tab = ShowcaseTab::Themes;
    for profile in [DisplayProfile::FullColor, DisplayProfile::Mono1BitDark] {
        model.display_profile = profile;
        for system in DemoTheme::ALL {
            model.theme_style = system;
            let mono = model.is_mono_profile();
            let hits = model.theme_stage_hits;
            let checked = model.theme_stage_checked;
            let press = |model: &mut ShowcaseModel, key| {
                ShowcaseApp::update(
                    model,
                    ShowcaseMsg::Action(UiAction {
                        key: Key(key),
                        kind: ActionKind::Activate,
                    }),
                    InstantMs(0),
                )
            };
            let displays_hits = mono || matches!(system, DemoTheme::Liuli | DemoTheme::Md1);
            let displays_checked = displays_hits || system == DemoTheme::Md3;
            assert_eq!(
                matches!(press(&mut model, 262), Change::Sources(_)),
                displays_hits
            );
            assert_eq!(
                press(&mut model, 263) != Change::Unchanged,
                displays_checked
            );
            assert_eq!(model.theme_stage_hits, hits + 1);
            assert_ne!(model.theme_stage_checked, checked);
        }
    }
}

macro_rules! stage_press_count {
    ($zh:literal, $en:literal) => {
        output!(
            widget(NodeKind::Button),
            [
                locale = ControlField::Locale.source(),
                count = super::ThemeField::StageHits.source()
            ],
            LeafUpdate::new().text(format_args!(
                "{} #{}",
                if locale.0 == 1 { $zh } else { $en },
                count
            ))
        )
    };
}
const MONO_HITS: Output = stage_press_count!("按动块", "XOR Press");
const MD1_HITS: Output = stage_press_count!("动态按钮", "Ink Tap");
const LIULI_HITS: Output = stage_press_count!("操作", "Action");

pub fn build(
    model: &super::ShowcaseView<'_, '_>,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let values = model.outputs;
    let zh = model.is_zh();
    let c = i18n::copy(model.locale);
    let variant = model.variant();

    // 6 Theme Selector Grid
    ui.grid(
        Key(207),
        if model.viewport.width < 420 { 3 } else { 6 },
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Content)
            .gap(6),
        |g| {
            for (i, &style) in DemoTheme::ALL.iter().enumerate() {
                let active = model.theme_style == style;
                let bv = if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                };
                let label = if zh {
                    i18n::THEME_ZH_NAMES[i]
                } else {
                    i18n::THEME_EN_NAMES[i]
                };
                let k = Key(201 + i as u32);
                g.button(
                    k,
                    model
                        .styled_button(bv, theme)
                        .width(Length::Fill(1))
                        .height(Length::Px(32))
                        .padding(EdgeInsets::symmetric(2, 0))
                        .font(FontId::Small12)
                        .text(TextRef::Static(label)),
                )?;
                if model.theme_style == DemoTheme::Fluent {
                    g.set_proximity_hover(k, 72)?;
                }
            }
            Ok(())
        },
    )?;

    // Polarity, Reveal FX & MD3 Seed Swatches
    ui.row(
        Key(209),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Content)
            .gap(6)
            .align_cross(Align::Center),
        |row| {
            row.toggle(Key(210), theme.toggle(model.dark))?;
            row.button(
                Key(211),
                model
                    .styled_button(ButtonVariant::Outline, theme)
                    .width(Length::Content)
                    .height(Length::Px(28))
                    .padding(EdgeInsets::symmetric(
                        if model.is_narrow() { 6 } else { 10 },
                        0,
                    ))
                    .font(FontId::Small12)
                    .text(TextRef::Static(c.reveal_btn)),
            )?;
            let seeds = &crate::theme_showcase::SEED_PRESETS;
            for (i, &(en_name, seed_col)) in seeds.iter().enumerate() {
                let active =
                    model.theme_style == DemoTheme::Md3 && (model.md3_seed_idx % seeds.len()) == i;
                let label = if model.viewport.width < 460 {
                    &en_name[..1]
                } else if zh {
                    i18n::SEED_ZH_NAMES[i]
                } else {
                    en_name
                };
                let mono_swatch = model.display_profile != super::DisplayProfile::FullColor;
                let swatch_bg = if mono_swatch {
                    if active {
                        theme.accent
                    } else if model.display_profile == super::DisplayProfile::Grayscale {
                        model.adapt_color(theme, seed_col)
                    } else {
                        theme.surface_alt
                    }
                } else {
                    seed_col
                };
                let swatch_fg =
                    if mono_swatch && model.display_profile != super::DisplayProfile::Grayscale {
                        if active { theme.on_accent } else { theme.text }
                    } else {
                        rgb8(255, 255, 255)
                    };
                row.leaf(
                    Key(212 + i as u32),
                    NodeKind::Button,
                    NodeProps {
                        width: Length::Fill(1),
                        height: Length::Px(28),
                        padding: EdgeInsets::symmetric(2, 0),
                        bg: Some(swatch_bg),
                        fg: swatch_fg,
                        border_color: if active || mono_swatch {
                            Some(theme.text)
                        } else {
                            None
                        },
                        border_width: if active { 2 } else { u8::from(mono_swatch) },
                        radius: theme.shape.radius_md.min(12),
                        font: FontId::Small12,
                        text: TextRef::Static(label),
                        checked: active,
                        clickable: true,
                        focusable: true,
                        ..NodeProps::new()
                    },
                )?;
            }
            Ok(())
        },
    )?;

    // Signature Design-System Stage (`ui.variant_with` across all 6 design systems)
    let active_design = ui.variant_with(model.theme_style, DemoTheme::ALL.len(), |i| {
        DemoTheme::ALL[i]
    });
    let mono_mode = model.is_mono_profile();
    let stage_pad = if mono_mode {
        model.pad()
    } else if model.is_narrow() || model.viewport.height < 400 {
        10
    } else {
        14
    };
    let stage_props = Props::new()
        .width(Length::Fill(1))
        .height(model.card_height())
        .padding(EdgeInsets::all(stage_pad))
        .gap(if mono_mode { 6 } else { 10 })
        .bg(theme.colors.surface_raised)
        .border(theme.border, theme.shape.border_width.max(1))
        .radius(if mono_mode {
            theme.shape.radius_md
        } else {
            theme.shape.radius_lg
        })
        .smooth_corners(active_design == DemoTheme::Ios && !mono_mode);

    ui.column(Key(260), stage_props, |st| {
        let header_str = if mono_mode {
            if zh {
                "单色高亮 · 深浅色块 · 滑块按动"
            } else {
                "Monochrome · U545 Spring & XOR Highlight"
            }
        } else {
            match (zh, active_design) {
                (true, DemoTheme::Liuli) => "琉璃默认 · 明亮色盘 · 实时操作",
                (false, DemoTheme::Liuli) => "Liuli Native · Flat crisp controls & zero-alloc",
                (true, DemoTheme::Md1) => "MD1 · 深浅色块 · 按钮动效",
                (false, DemoTheme::Md1) => "Material 1 · Quantum paper shadows & ink ripple",
                (true, DemoTheme::Md2) => "MD2 · 切块图形 · 文本输入",
                (false, DemoTheme::Md2) => "Material 2 · Chamfer cut corners & notched outline",
                (true, DemoTheme::Md3) => "MD3 · 动态调色 · 色样切换",
                (false, DemoTheme::Md3) => "Material 3 · Seed tonal palette & shape morphing",
                (true, DemoTheme::Ios) => "iOS · 透亮色块 · 滑动列表",
                (false, DemoTheme::Ios) => "iOS · Continuous squircle corners & spring physics",
                (true, DemoTheme::Fluent) => "Fluent · 透明浅色 · 近点高亮",
                (false, DemoTheme::Fluent) => "Fluent · Acrylic backdrop grain & proximity reveal",
            }
        };
        st.label(
            Key(261),
            Props::new()
                .wrap(WrapMode::Word)
                .width(Length::Fill(1))
                .height(Length::Content)
                .fg(theme.text)
                .font(model.body_font())
                .text(TextRef::Static(header_str)),
        )?;

        if mono_mode {
            st.row(
                Key(268),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .gap(6),
                |r| {
                    r.output(
                        Key(262),
                        theme.button(ButtonVariant::Primary).into(),
                        values,
                        &MONO_HITS,
                    )?;
                    r.button(
                        Key(263),
                        theme
                            .button(if model.theme_stage_checked {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Secondary
                            })
                            .checked(model.theme_stage_checked)
                            .text(TextRef::Static(if zh {
                                "切换状态"
                            } else {
                                "Toggle State"
                            })),
                    )
                },
            )?;
        } else {
            match active_design {
                DemoTheme::Liuli | DemoTheme::Md1 => {
                    let ink = theme.on_accent;
                    let p1 = if active_design == DemoTheme::Md1 {
                        with_ink_ripple(theme.button(ButtonVariant::Primary).into(), ink, 260)
                    } else {
                        theme.button(ButtonVariant::Primary).into()
                    };
                    let p2 = if active_design == DemoTheme::Md1 {
                        with_ink_ripple(
                            theme.button(ButtonVariant::Secondary).into(),
                            theme.accent,
                            260,
                        )
                    } else {
                        theme.button(ButtonVariant::Secondary).into()
                    };
                    st.row(
                        Key(268),
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Content)
                            .gap(10),
                        |r| {
                            const CHECK: Output = output!(
                                widget(NodeKind::Button),
                                [v = super::ThemeField::StageChecked.source()],
                                LeafUpdate::new().checked(v)
                            );
                            let hits = if active_design == DemoTheme::Md1 {
                                &MD1_HITS
                            } else {
                                &LIULI_HITS
                            };
                            r.output(Key(262), p1, values, hits)?;
                            r.output(
                                Key(263),
                                p2.text(TextRef::Static(if zh {
                                    "切换状态"
                                } else {
                                    "Toggle State"
                                })),
                                values,
                                &CHECK,
                            )
                        },
                    )?;
                }
                DemoTheme::Md2 => {
                    st.row(
                        Key(268),
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Content)
                            .gap(10),
                        |r| {
                            r.leaf(
                                Key(262),
                                NodeKind::Button,
                                with_ink_ripple(
                                    theme.button(ButtonVariant::Primary).into(),
                                    theme.on_accent,
                                    240,
                                )
                                .text(TextRef::Static(if zh {
                                    "切块按钮"
                                } else {
                                    "Cut Button"
                                })),
                            )?;
                            r.decorate(Key(262), md2::cut_button_surface(variant))?;
                            r.leaf(
                                Key(263),
                                NodeKind::Button,
                                theme
                                    .control()
                                    .border(theme.border, 0)
                                    .with_parts(md2::outlined_input_parts())
                                    .text(TextRef::Static(if zh {
                                        "文本输入"
                                    } else {
                                        "Outlined Field"
                                    })),
                            )
                        },
                    )?;
                }
                DemoTheme::Md3 => {
                    let pill = theme.button(ButtonVariant::Primary).radius(18);
                    let chip = NodeProps::from(theme.button(ButtonVariant::Secondary))
                        .radius(12)
                        .state_motion_channels(
                            StateMotionMask::PRESSED.union(StateMotionMask::CHECKED),
                            200,
                            Easing::EaseOutCubic,
                        )
                        .with_parts(md3::morph_chip_parts());
                    st.row(
                        Key(268),
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Content)
                            .gap(10),
                        |r| {
                            r.button(
                                Key(262),
                                pill.text(TextRef::Static(if zh {
                                    "动态按钮"
                                } else {
                                    "Morph Pill"
                                })),
                            )?;
                            const CHIP: Output = output!(
                                widget(NodeKind::Button),
                                [
                                    v = super::ThemeField::StageChecked.source(),
                                    locale = ControlField::Locale.source()
                                ],
                                LeafUpdate::new().checked(v).text(format_args!(
                                    "{}",
                                    match (v, locale.0 == 1) {
                                        (true, true) => "已选",
                                        (true, false) => "Checked",
                                        (false, true) => "选择色样",
                                        (false, false) => "Toggle Morph",
                                    }
                                ))
                            );
                            r.output(Key(263), chip, values, &CHIP)
                        },
                    )?;
                }
                DemoTheme::Ios => {
                    st.row(
                        Key(268),
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Content)
                            .gap(10)
                            .align_cross(Align::Center),
                        |r| {
                            r.button(
                                Key(262),
                                theme.button(ButtonVariant::Primary).radius(14).text(
                                    TextRef::Static(if zh {
                                        "高亮色块"
                                    } else {
                                        "Squircle Action"
                                    }),
                                ),
                            )?;
                            r.button(
                                Key(263),
                                theme.button(ButtonVariant::Secondary).radius(14).text(
                                    TextRef::Static(if zh { "透明状态" } else { "Vibrancy" }),
                                ),
                            )
                        },
                    )?;
                }
                DemoTheme::Fluent => {
                    st.row(
                        Key(268),
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Content)
                            .padding(EdgeInsets::all(8))
                            .gap(10)
                            .radius(theme.shape.radius_md)
                            .bg(theme.colors.surface_floating)
                            .border(theme.border, 1),
                        |r| {
                            r.button(
                                Key(262),
                                theme
                                    .button(ButtonVariant::Surface)
                                    .text(TextRef::Static(if zh {
                                        "近点高亮"
                                    } else {
                                        "Reveal Border"
                                    })),
                            )?;
                            r.set_proximity_hover(Key(262), 72)?;
                            r.button(
                                Key(263),
                                theme.button(ButtonVariant::Secondary).text(TextRef::Static(
                                    if zh { "明亮色块" } else { "Top-Lit Rim" },
                                )),
                            )?;
                            r.set_proximity_hover(Key(263), 72)
                        },
                    )?;
                    #[cfg(feature = "enhanced")]
                    if !model.reveal_anim.running()
                        && model.rendered_modal() == super::ModalKind::None
                        && model.display_profile == super::DisplayProfile::FullColor
                    {
                        st.decorate(Key(268), fluent::acrylic_surface(variant))?;
                    }
                }
            }
        }

        // Display profile switcher (FullColor / Grayscale / Monochrome 1-bit Dark & Light)
        st.row(
            Key(281),
            NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Content)
                .gap(4),
            |r| {
                const PROFILES_ZH: [&str; 4] = ["实色", "淡色", "单深", "单浅"];
                const PROFILES_EN: [&str; 4] = ["RGB", "Gray", "1b-D", "1b-L"];
                for (i, &p) in super::DisplayProfile::ALL.iter().enumerate() {
                    let active = model.display_profile == p;
                    let bv = if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    };
                    let lbl = if zh { PROFILES_ZH[i] } else { PROFILES_EN[i] };
                    r.button(
                        Key(282 + i as u32),
                        model
                            .styled_button(bv, theme)
                            .width(Length::Fill(1))
                            .height(Length::Px(26))
                            .padding(EdgeInsets::symmetric(2, 0))
                            .font(FontId::Small12)
                            .text(TextRef::Static(lbl)),
                    )?;
                }
                Ok(())
            },
        )?;

        // Bottom Sheet launcher shared across all theme stages
        st.button(
            Key(280),
            model
                .styled_button(ButtonVariant::Outline, theme)
                .width(Length::Content)
                .height(Length::Px(34))
                .padding(EdgeInsets::symmetric(12, 0))
                .icon(IconKind::ChevronRight)
                .text(TextRef::Static(c.bottom_sheet_btn)),
        )
    })?;

    // Surface decoration + optional circular reveal clip animation
    let mut stage_surface = if mono_mode {
        let mv = if model.display_profile == super::DisplayProfile::Mono1BitDark {
            liuli_themes::ThemeVariant::Dark
        } else {
            liuli_themes::ThemeVariant::Light
        };
        mono::card_surface(mv)
    } else {
        match active_design {
            DemoTheme::Liuli | DemoTheme::Md3 => SurfaceStyle::FLAT,
            DemoTheme::Md1 => md1::card_surface(variant),
            DemoTheme::Md2 => md2::cut_card_surface(variant),
            DemoTheme::Ios => ios::squircle_surface(variant),
            DemoTheme::Fluent => SurfaceStyle::FLAT,
        }
    };
    if !model.effective_reduced() && model.reveal_anim.running() {
        let p = model
            .curve_easing()
            .apply(i64::from(model.reveal_anim.progress()));
        let hw = (model.viewport.width / 2).max(1) as u64;
        let hh = (model.viewport.height / 2).max(1) as u64;
        let d2 = hw.saturating_mul(hw).saturating_add(hh.saturating_mul(hh));
        let mut x = 1u64 << (64 - d2.leading_zeros()).div_ceil(2);
        while {
            let next = (x + d2 / x) / 2;
            if next < x {
                x = next;
                true
            } else {
                false
            }
        } {}
        let max_r = (x as i64 + 12).clamp(240, i64::from(u16::MAX));
        let r = ((max_r * p) / 1000).clamp(16, max_r) as u16;
        stage_surface = stage_surface.reveal(500, 500, r);
    }
    if stage_surface != SurfaceStyle::FLAT {
        ui.decorate(Key(260), stage_surface)?;
    }
    Ok(())
}
