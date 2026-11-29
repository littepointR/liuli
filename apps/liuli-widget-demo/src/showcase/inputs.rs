use super::{ShowcaseModel, i18n};
use liuli::prelude::*;
use liuli_widgets::{
    ButtonVariant, InputMode, TabLayout, TabPage, Tabs, Theme, anchored_dropdown_with_presence,
    multi_line_editor, paint_multi_line_editor, paint_roller, paint_soft_keyboard, paint_text_box,
    roller, soft_keyboard, text_box_with_focus,
};

#[derive(Clone, Copy, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum InputSub {
    #[default]
    Keyboard = 0,
    Pickers = 1,
}

impl InputSub {
    pub const ALL: [Self; 2] = [Self::Keyboard, Self::Pickers];
}

pub fn sub_pages(model: &ShowcaseModel) -> [TabPage<InputSub, ShowcaseModel>; 2] {
    let c = i18n::copy(model.locale);
    [
        TabPage::new(
            InputSub::Keyboard,
            Key(701),
            TextRef::Static(c.input_tabs[0]),
            build_keyboard,
        ),
        TabPage::new(
            InputSub::Pickers,
            Key(702),
            TextRef::Static(c.input_tabs[1]),
            build_pickers,
        ),
    ]
}

pub fn build(
    model: &ShowcaseModel,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let pages = sub_pages(model);
    let tabs = Tabs::new(&pages, model.input_sub)?;
    tabs.header(
        ui,
        Key(700),
        if model.viewport.width < 320 {
            TabLayout::Wrap { max_rows: 1 }
        } else {
            TabLayout::Scroll
        },
        super::subtab_theme(theme),
    )?;
    tabs.panel(
        ui,
        Key(705),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Fill(1))
            .gap(6),
        model,
        theme,
    )?;
    model.sub_transition.frame().apply(ui, Key(705))
}

fn build_keyboard(
    model: &ShowcaseModel,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    if model.viewport.height < 380 {
        return ui.scroll_y(
            Key(739),
            NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Fill(1))
                .gap(6)
                .scroll_policy(theme.scroll_policy(ScrollPolicy::FREE)),
            |inner| build_keyboard_inner(model, theme, inner),
        );
    }
    build_keyboard_inner(model, theme, ui)
}

fn build_keyboard_inner(
    model: &ShowcaseModel,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let c = i18n::copy(model.locale);
    let btn_px = if model.is_narrow() { 8 } else { 12 };
    text_box_with_focus(
        ui,
        Key(740),
        &model.text_editor,
        c.ime_placeholder,
        true,
        theme,
    )?;

    ui.row(
        Key(746),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Content)
            .gap(6),
        |r| {
            let mode_str = match model.ime.mode() {
                InputMode::ZhPinyin | InputMode::ZhT9 => "拼音 / EN",
                _ => "EN / 拼音",
            };
            r.button(
                Key(742),
                model
                    .styled_button(ButtonVariant::Secondary, theme)
                    .width(Length::Fill(1))
                    .height(Length::Px(28))
                    .padding(EdgeInsets::ZERO)
                    .font(FontId::Small12)
                    .text(TextRef::Static(mode_str)),
            )?;
            r.button(
                Key(743),
                model
                    .styled_button(ButtonVariant::Outline, theme)
                    .width(Length::Content)
                    .height(Length::Px(28))
                    .padding(EdgeInsets::symmetric(btn_px, 0))
                    .font(FontId::Small12)
                    .text(TextRef::Static(c.ime_clear)),
            )?;
            #[cfg(feature = "enhanced")]
            if r.optional(model.shaped.is_some()) {
                r.button(
                    Key(744),
                    model
                        .styled_button(ButtonVariant::Surface, theme)
                        .width(Length::Content)
                        .height(Length::Px(28))
                        .padding(EdgeInsets::symmetric(btn_px, 0))
                        .font(FontId::Small12)
                        .text(TextRef::Static(c.script_next)),
                )?;
            }
            Ok(())
        },
    )?;

    #[cfg(feature = "enhanced")]
    if ui.optional(model.shaped.is_some()) {
        ui.custom(
            Key(745),
            NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Px(42))
                .bg(theme.surface),
        )?;
        ui.set_custom_rev(Key(745), model.script as u32)?;
    }

    let kb_pct = if cfg!(feature = "enhanced") { 35 } else { 44 };
    let kb_h = (model.viewport.height * kb_pct / 100).clamp(124, 240) as u16;
    soft_keyboard(ui, Key(741), &model.ime, kb_h, theme)
}

fn build_pickers(
    model: &ShowcaseModel,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    if model.viewport.height < 380 {
        return ui.scroll_y(
            Key(748),
            NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Fill(1))
                .gap(6)
                .scroll_policy(theme.scroll_policy(ScrollPolicy::FREE)),
            |inner| build_pickers_inner(model, theme, inner),
        );
    }
    build_pickers_inner(model, theme, ui)
}

fn build_pickers_inner(
    model: &ShowcaseModel,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let c = i18n::copy(model.locale);
    let baud_refs = [
        TextRef::Static(i18n::BAUD_OPTIONS[0]),
        TextRef::Static(i18n::BAUD_OPTIONS[1]),
        TextRef::Static(i18n::BAUD_OPTIONS[2]),
        TextRef::Static(i18n::BAUD_OPTIONS[3]),
    ];
    let viewport_w = model.content_width().max(180) as u16;
    let roller_h = (model.viewport.height / 5).clamp(72, 112) as u16;
    let editor_h = (model.viewport.height * 28 / 100).clamp(84, 180) as u16;
    super::sections(
        model,
        ui,
        Key(749),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Content)
            .gap(8),
        |r| {
            r.column(
                Key(753),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .gap(6),
                |col| {
                    anchored_dropdown_with_presence(
                        col,
                        [Key(750), Key(751), Key(752)],
                        755,
                        &baud_refs,
                        model.dropdown,
                        &model.dropdown_presence,
                        viewport_w,
                        theme,
                    )
                },
            )?;
            r.row(
                Key(759),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .gap(6)
                    .align_cross(Align::Center),
                |roll| {
                    roller(
                        roll,
                        Key(760),
                        Length::Fill(1),
                        roller_h,
                        &i18n::REFRESH_MODES,
                        model.roller,
                        theme,
                    )?;
                    roll.column(
                        Key(763),
                        NodeProps::new()
                            .width(Length::Px(58))
                            .height(Length::Content)
                            .gap(6),
                        |btns| {
                            btns.button(
                                Key(761),
                                model
                                    .styled_button(ButtonVariant::Secondary, theme)
                                    .height(Length::Px(28))
                                    .padding(EdgeInsets::ZERO)
                                    .text(TextRef::Static("-")),
                            )?;
                            btns.button(
                                Key(762),
                                model
                                    .styled_button(ButtonVariant::Primary, theme)
                                    .height(Length::Px(28))
                                    .padding(EdgeInsets::ZERO)
                                    .text(TextRef::Static("+")),
                            )
                        },
                    )
                },
            )
        },
    )?;

    multi_line_editor(
        ui,
        Key(240),
        Length::Fill(1),
        editor_h,
        &model.editor,
        theme,
    )?;

    ui.row(
        Key(247),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Content)
            .gap(6),
        |r| {
            for (k, lbl, v) in [
                (241u32, c.editor_actions[0], ButtonVariant::Primary),
                (242, c.editor_actions[1], ButtonVariant::Secondary),
                (246, c.editor_actions[2], ButtonVariant::Outline),
            ] {
                r.button(
                    Key(k),
                    model
                        .styled_button(v, theme)
                        .width(Length::Fill(1))
                        .height(Length::Px(28))
                        .padding(EdgeInsets::ZERO)
                        .font(FontId::Small12)
                        .text(TextRef::Static(lbl)),
                )?;
            }
            Ok(())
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
        740 => paint_text_box(
            &model.text_editor,
            "",
            props,
            canvas.state,
            Some(&model.body_font),
            canvas,
        ),
        741 => paint_soft_keyboard(&model.ime, &i18n::DICT, props, theme, canvas),
        760 => paint_roller(
            &i18n::REFRESH_MODES,
            model.roller,
            props,
            canvas.state,
            canvas,
        ),
        240 => paint_multi_line_editor(&model.editor, props, canvas.state, canvas),
        #[cfg(feature = "enhanced")]
        745 => {
            if let Some(f) = &model.shaped {
                f.paint(canvas)
            } else {
                Ok(())
            }
        }
        _ => Ok(()),
    }
}
