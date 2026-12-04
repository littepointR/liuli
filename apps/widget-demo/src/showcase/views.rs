use super::{DemoTheme, ShowcaseModel, i18n};
use core::num::NonZeroU16;
use liuli::prelude::*;
use liuli_menu_demo::{PAGE, Values, with_menu};
use liuli_widgets::{
    BannerKind, ButtonVariant, TabLayout, TabPage, Tabs, Theme, TreeNodeSpec, banner,
    paint_overscroll_glow, paint_qr_code, qr_code, rgb8, softkey_bar, tree_row,
    virtual_list_with_policy, wizard_steps,
};

#[derive(Clone, Copy, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum ViewSub {
    #[default]
    ListSnap = 0,
    Menu = 1,
    CoordScroll = 2,
    TableFlex = 3,
}

impl ViewSub {
    pub const ALL: [Self; 4] = [
        Self::ListSnap,
        Self::Menu,
        Self::CoordScroll,
        Self::TableFlex,
    ];
}

pub fn sub_pages<'m, 'a>(
    model: &ShowcaseModel,
) -> [TabPage<ViewSub, super::ShowcaseView<'m, 'a>>; 4] {
    let c = i18n::copy(model.locale);
    [
        TabPage::new(
            ViewSub::ListSnap,
            Key(401),
            TextRef::Static(c.views_tabs[0]),
            build_list_snap,
        ),
        TabPage::new(
            ViewSub::Menu,
            Key(402),
            TextRef::Static(c.views_tabs[1]),
            build_menu,
        ),
        TabPage::new(
            ViewSub::CoordScroll,
            Key(403),
            TextRef::Static(c.views_tabs[2]),
            build_coord_scroll,
        ),
        TabPage::new(
            ViewSub::TableFlex,
            Key(404),
            TextRef::Static(c.views_tabs[3]),
            build_table_flex,
        ),
    ]
}

pub fn build(
    model: &super::ShowcaseView<'_, '_>,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let pages = sub_pages(model);
    let tabs = Tabs::new(&pages, model.view_sub)?;
    tabs.header(
        ui,
        Key(400),
        if model.viewport.width < 400 {
            TabLayout::Wrap { max_rows: 2 }
        } else {
            TabLayout::Scroll
        },
        super::subtab_theme(theme),
    )?;
    tabs.panel(
        ui,
        Key(405),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Fill(1))
            .gap(6),
        model,
        theme,
    )?;
    model.sub_transition.frame().apply(ui, Key(405))
}

fn build_list_snap(
    model: &super::ShowcaseView<'_, '_>,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    if model.viewport.height < 380 {
        return ui.scroll_y(
            Key(408),
            NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Fill(1))
                .gap(6)
                .accent(theme.accent)
                .scroll_policy(theme.scroll_policy(ScrollPolicy::FREE)),
            |inner| build_list_snap_inner(model, theme, inner),
        );
    }
    build_list_snap_inner(model, theme, ui)
}

fn build_list_snap_inner(
    model: &super::ShowcaseView<'_, '_>,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let zh = model.is_zh();
    let h = model.viewport.height;
    let vlist_h = if model.scrollable() {
        ((h * 26) / 100).clamp(84, 170) as u16
    } else {
        ((h.saturating_sub(224)) / 2).clamp(112, 240) as u16
    };
    let names = if zh {
        &i18n::VLIST_LABELS_ZH
    } else {
        &i18n::VLIST_LABELS_EN
    };

    ui.row(
        Key(409),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Px(28))
            .gap(6)
            .align_cross(Align::Center),
        |r| {
            let summary = r.text_fmt(format_args!(
                "{} {:04} / 1000",
                if zh { "已选" } else { "Row" },
                model.vlist_selected + 1
            ))?;
            r.label(
                Key(410),
                Props::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .fg(theme.text)
                    .font(FontId::Small12)
                    .text(summary),
            )?;
            r.button(
                Key(411),
                model
                    .styled_button(ButtonVariant::Surface, theme)
                    .width(Length::Content)
                    .height(Length::Px(24))
                    .padding(EdgeInsets::symmetric(10, 0))
                    .font(FontId::Small12)
                    .text(TextRef::Static(if model.vlist_selected < 250 {
                        "#500"
                    } else {
                        "#1"
                    })),
            )
        },
    )?;

    virtual_list_with_policy(
        ui,
        [Key(720), Key(721), Key(722)],
        1000,
        NonZeroU16::new(28).unwrap(),
        model.vlist_offset,
        vlist_h,
        theme.scroll_policy(ScrollPolicy::FREE),
        |rows, id| {
            let sel = id == model.vlist_selected;
            let lbl = rows.text_fmt(format_args!(
                "{:04}  {}",
                id + 1,
                names[id as usize % names.len()]
            ))?;
            rows.button(
                Key(2000 + id),
                model
                    .styled_button(
                        if sel {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Surface
                        },
                        theme,
                    )
                    .height(Length::Px(26))
                    .padding(EdgeInsets::symmetric(8, 0))
                    .font(FontId::Small12)
                    .text_align(TextAlign::Start)
                    .text(lbl)
                    .checked(sel),
            )
        },
    )?;
    model.vlist_jump.frame().apply(ui, Key(720))?;

    let w = model.viewport.width;
    let card_w = ((w * 1875) / 10000).clamp(112, 200) as u16;
    let arrow_w = if w < 360 { 36 } else { 44 };
    let gap = if w < 360 { 4 } else { 8 };
    let strip_h = if h < 360 { 64 } else { 74 };
    ui.row(
        Key(447),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Px(strip_h))
            .gap(gap)
            .align_cross(Align::Center),
        |strip| {
            strip.button(
                Key(448),
                model
                    .styled_button(ButtonVariant::Secondary, theme)
                    .width(Length::Px(arrow_w))
                    .height(Length::Px(32))
                    .padding(EdgeInsets::ZERO)
                    .font(FontId::Small12)
                    .text(TextRef::Static("<<")),
            )?;
            strip.scroll_x(
                Key(450),
                NodeProps::new()
                    .scroll_policy(theme.scroll_policy(ScrollPolicy::snap(card_w + 8)))
                    .width(Length::Fill(1))
                    .height(Length::Fill(1))
                    .padding(EdgeInsets::all(4))
                    .bg(theme.surface)
                    .accent(theme.accent)
                    .border(theme.border, 1)
                    .radius(theme.shape.radius_md.min(10)),
                |sx| {
                    sx.row(
                        Key(451),
                        NodeProps::new()
                            .width(Length::Content)
                            .height(Length::Fill(1))
                            .gap(8),
                        |cards| {
                            for (i, &(zh_lbl, en_lbl, col)) in i18n::SCROLL_CARDS.iter().enumerate()
                            {
                                let mono_card =
                                    model.display_profile != super::DisplayProfile::FullColor;
                                cards.label(
                                    Key(452 + i as u32),
                                    Props::new()
                                        .width(Length::Px(card_w.into()))
                                        .height(Length::Fill(1))
                                        .bg(model.adapt_color(theme, col))
                                        .fg(if mono_card {
                                            theme.text
                                        } else {
                                            rgb8(248, 250, 252)
                                        })
                                        .border(theme.border, u8::from(theme.is_monochrome()))
                                        .radius(6)
                                        .font(model.body_font())
                                        .text(TextRef::Static(if zh { zh_lbl } else { en_lbl }))
                                        .text_align(TextAlign::Center),
                                )?;
                            }
                            Ok(())
                        },
                    )
                },
            )?;
            strip.button(
                Key(449),
                model
                    .styled_button(ButtonVariant::Primary, theme)
                    .width(Length::Px(arrow_w))
                    .height(Length::Px(32))
                    .padding(EdgeInsets::ZERO)
                    .font(FontId::Small12)
                    .text(TextRef::Static(">>")),
            )
        },
    )
}

fn build_menu(
    model: &super::ShowcaseView<'_, '_>,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let zh = model.is_zh();
    let val = model.level.clamp(0, 100) as u8;
    let t = super::menu_theme(theme, model.menu_inverse);
    let values = Values::new(
        if zh { "数值 " } else { "Level " },
        if zh {
            "选择预设 · 切换深浅色调"
        } else {
            "Choose preset or toggle menu palette"
        },
        val,
    );
    with_menu::<{ u16::MAX }, 16, _>(zh, val, model.menu_inverse, |menu| {
        PAGE.mount(ui, &values, menu, &model.menu.state, t)
    })?;
    if liuli_menu_demo::level_changes_only_header(&model.menu.state) {
        use super::ControlField;
        const TITLE: Output = text_output!(
            [
                locale = ControlField::Locale.source(),
                v = ControlField::Level.source()
            ],
            "{} {}%",
            if locale.0 == 1 { "数值" } else { "Level" },
            v
        );
        const GAUGE: Output = Output::progress(ControlField::Level.source());
        liuli_menu_demo::bind_level_header(ui, model.outputs, &TITLE, &GAUGE)?;
    }
    Ok(())
}

fn build_coord_scroll(
    model: &super::ShowcaseView<'_, '_>,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let zh = model.is_zh();
    let c = i18n::copy(model.locale);
    model.collapsing.view(
        ui,
        Key(520),
        NodeProps::new()
            .width(Length::Fill(1))
            .padding(EdgeInsets::symmetric(10, 4))
            .gap(4)
            .bg(theme.colors.surface_alt)
            .border(theme.border, 1)
            .radius(theme.shape.radius_md.min(10))
            .align_cross(Align::Center),
        |hdr, p| {
            hdr.row(
                Key(521),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .justify(Justify::SpaceBetween)
                    .align_cross(Align::Center),
                |r| {
                    let lbl = r.text_fmt(format_args!(
                        "{} {}% | #{}",
                        if zh { "缩放" } else { "Header" },
                        p / 10,
                        model.refresh_count
                    ))?;
                    r.label(
                        Key(522),
                        Props::new()
                            .width(Length::Fill(1))
                            .height(Length::Content)
                            .fg(theme.text)
                            .font(FontId::Small12)
                            .text(lbl),
                    )?;
                    r.button(
                        Key(523),
                        model
                            .styled_button(ButtonVariant::Outline, theme)
                            .width(Length::Content)
                            .height(Length::Px(24))
                            .padding(EdgeInsets::symmetric(8, 0))
                            .font(FontId::Small12)
                            .text(TextRef::Static(c.restore_cards)),
                    )
                },
            )
        },
    )?;

    if ui.optional(model.scroll_anim.pull.pull_px() > 0 || model.scroll_anim.pull.is_refreshing()) {
        model.scroll_anim.pull.indicator_view(
            ui,
            Key(525),
            Key(526),
            TextRef::Static(c.pull_idle),
            TextRef::Static(c.pull_active),
            theme,
        )?;
    }

    ui.stack(
        Key(528),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Fill(1)),
        |st| {
            st.scroll_y(
                Key(530),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Fill(1))
                    .padding(EdgeInsets::all(4))
                    .gap(6)
                    .accent(theme.accent)
                    .scroll_policy(theme.scroll_policy(ScrollPolicy::FREE)),
                |list| {
                    for idx in 0..2usize {
                        let base = 531 + (idx as u32) * 3;
                        let swipe = &model.scroll_anim.swipes[idx];
                        swipe.view(
                            list,
                            Key(base),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(46))
                                .padding(EdgeInsets::symmetric(10, 6))
                                .bg(theme.colors.surface_raised)
                                .border(theme.accent, 1)
                                .radius(theme.shape.radius_md.min(10))
                                .clickable(true)
                                .focusable(true),
                            |card| {
                                card.label(
                                    Key(base + 1),
                                    Props::new()
                                        .width(Length::Fill(1))
                                        .height(Length::Content)
                                        .fg(theme.text)
                                        .font(FontId::Body16)
                                        .text(TextRef::Static(if zh {
                                            if idx == 0 {
                                                "左滑删除记录 A"
                                            } else {
                                                "左滑删除记录 B"
                                            }
                                        } else if idx == 0 {
                                            "Swipe left/right to dismiss A"
                                        } else {
                                            "Swipe left/right to dismiss B"
                                        })),
                                )
                            },
                        )?;
                    }
                    let titles = if zh {
                        &i18n::FEED_TITLES_ZH
                    } else {
                        &i18n::FEED_TITLES_EN
                    };
                    for (i, &title) in titles.iter().enumerate() {
                        list.label(
                            Key(537 + i as u32),
                            Props::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(44))
                                .padding(EdgeInsets::symmetric(10, 8))
                                .bg(theme.surface)
                                .border(theme.border, 1)
                                .radius(theme.shape.radius_md.min(8))
                                .fg(theme.text)
                                .font(FontId::Small12)
                                .text(TextRef::Static(title)),
                        )?;
                    }
                    Ok(())
                },
            )?;
            let (top_g, bot_g) = model.scroll_anim.glow.intensity();
            st.custom(
                Key(545),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Fill(1))
                    .accent(theme.accent),
            )?;
            st.set_custom_rev(Key(545), (u32::from(top_g) << 16) | u32::from(bot_g))
        },
    )
}

pub(super) const TABLE: liuli_widgets::SelectableTable = liuli_widgets::selectable_table!(
    560,
    i18n::TABLE_COLS_EN.len(),
    super::ViewsField::SelectedRow.source()
);

fn build_table_flex(
    model: &super::ShowcaseView<'_, '_>,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    if model.scrollable() || model.viewport.height < 420 {
        return ui.scroll_y(
            Key(559),
            NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Fill(1))
                .gap(6)
                .accent(theme.accent)
                .scroll_policy(theme.scroll_policy(ScrollPolicy::FREE)),
            |inner| build_table_flex_inner(model, theme, inner),
        );
    }
    build_table_flex_inner(model, theme, ui)
}

fn build_table_flex_inner(
    model: &super::ShowcaseView<'_, '_>,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let zh = model.is_zh();
    let hmi = ui.variant_with(model.hmi_stage, 2, |i| i == 1);
    if hmi {
        let steps: [&str; 3] = if zh {
            ["采样", "诊断", "输出"]
        } else {
            ["Sample", "Diag", "QR"]
        };
        wizard_steps(ui, Key(591), &steps, model.wizard_step, 28, theme)?;
        banner(
            ui,
            592,
            BannerKind::Info,
            TextRef::Static(if zh {
                "实时诊断已启用"
            } else {
                "Diagnostics active"
            }),
            Some(TextRef::Static(if zh { "切换" } else { "Step" })),
            theme,
        )?;
        let qr_side = if model.viewport.height < 320 { 68 } else { 84 };
        ui.row(
            Key(577),
            NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Content)
                .gap(8)
                .align_cross(Align::Center),
            |r| {
                let node_lbl = if zh {
                    "主节点 · 采样"
                } else {
                    "Node · Telemetry"
                };
                tree_row(
                    r,
                    Key(578),
                    TreeNodeSpec::new(TextRef::Static(node_lbl), 0)
                        .with_children(true, model.tree_expanded)
                        .with_selected(true),
                    theme,
                )?;
                qr_code(r, Key(579), &model.qr, qr_side, theme)
            },
        )?;
        let softkeys: [&'static str; 3] = if zh {
            ["左选", "启用", "切换表格"]
        } else {
            ["Prev", "Step", "Table"]
        };
        return softkey_bar(ui, 596, &softkeys, Some(model.wizard_step as usize), theme);
    }

    let cols = if zh {
        &i18n::TABLE_COLS_ZH
    } else {
        &i18n::TABLE_COLS_EN
    };
    let rows = if zh {
        &i18n::TABLE_ROWS_ZH
    } else {
        &i18n::TABLE_ROWS_EN
    };
    let row_h = if model.viewport.height < 380 { 26 } else { 32 };
    TABLE.show(ui, model.outputs, cols, rows, row_h, theme)?;

    ui.row(
        Key(580),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Content)
            .gap(6),
        |r| {
            for (i, &(j, zh_l, en_l)) in i18n::JUSTIFY_CHOICES.iter().enumerate() {
                let active = model.justify == j;
                r.button(
                    Key(581 + i as u32),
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
                        .height(Length::Px(28))
                        .padding(EdgeInsets::ZERO)
                        .font(FontId::Small12)
                        .text(TextRef::Static(if zh { zh_l } else { en_l })),
                )?;
            }
            Ok(())
        },
    )?;

    let pad_w = (model.viewport.width / 8).clamp(44, 120);
    ui.row(
        Key(586),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Px(46))
            .padding(EdgeInsets::all(6))
            .gap(4)
            .justify(model.justify)
            .align_cross(Align::Center)
            .bg(theme.surface)
            .border(theme.border, 1)
            .radius(theme.shape.radius_md.min(10)),
        |stage| {
            let pad_cols = [
                theme.accent,
                model.adapt_color(theme, rgb8(28, 138, 122)),
                model.adapt_color(theme, rgb8(178, 102, 46)),
            ];
            for (i, col) in pad_cols.into_iter().enumerate() {
                stage.label(
                    Key(587 + i as u32),
                    Props::new()
                        .width(Length::Px(pad_w))
                        .height(Length::Fill(1))
                        .bg(col)
                        .fg(if theme.is_monochrome() {
                            if i == 0 { theme.on_accent } else { theme.text }
                        } else {
                            rgb8(255, 255, 255)
                        })
                        .border(theme.border, u8::from(theme.is_monochrome()))
                        .radius(6)
                        .font(FontId::Small12)
                        .text(TextRef::Static(["A", "B", "C"][i]))
                        .text_align(TextAlign::Center)
                        .smooth_corners(model.theme_style == DemoTheme::Ios),
                )?;
            }
            model.flex_pads.apply(stage)
        },
    )?;

    ui.button(
        Key(590),
        model
            .styled_button(ButtonVariant::Outline, theme)
            .width(Length::Fill(1))
            .height(Length::Px(26))
            .padding(EdgeInsets::symmetric(8, 0))
            .font(FontId::Small12)
            .text(TextRef::Static(if zh {
                "诊断选单 · QR"
            } else {
                "HMI & QR"
            })),
    )
}

pub fn paint(
    model: &ShowcaseModel,
    key: Key,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    match key.0 {
        545 => {
            let (top_g, bot_g) = model.scroll_anim.glow.intensity();
            paint_overscroll_glow(canvas, canvas.size(), props.accent, top_g, bot_g)
        }
        579 => paint_qr_code(&model.qr, 2, props, canvas),
        _ => Ok(()),
    }
}
