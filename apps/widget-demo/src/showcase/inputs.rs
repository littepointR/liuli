use super::{ShowcaseModel, i18n};
use liuli::prelude::*;
use liuli_widgets::{
    ButtonVariant, InputMode, TabLayout, TabPage, Tabs, Theme, color_temp_slider, date_picker,
    dropdown_with_presence, ipv4_input, multi_line_editor, paint_date_picker, paint_ipv4_input,
    paint_multi_line_editor, paint_range_slider, paint_roller, paint_soft_keyboard, paint_spin_box,
    paint_text_box, paint_time_picker, paint_weekday_repeat, range_slider, roller, soft_keyboard,
    spin_box, text_box_with_focus, time_picker, weekday_repeat,
};

#[derive(Clone, Copy, Eq, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum InputSub {
    #[default]
    Keyboard = 0,
    Pickers = 1,
    Structured = 2,
}

impl InputSub {
    pub const ALL: [Self; 3] = [Self::Keyboard, Self::Pickers, Self::Structured];
}

pub fn sub_pages<'m, 'a>(
    model: &ShowcaseModel,
) -> [TabPage<InputSub, super::ShowcaseView<'m, 'a>>; 3] {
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
        TabPage::new(
            InputSub::Structured,
            Key(703),
            TextRef::Static(c.input_tabs[2]),
            build_structured,
        ),
    ]
}

pub fn build(
    model: &super::ShowcaseView<'_, '_>,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let pages = sub_pages(model);
    let tabs = Tabs::new(&pages, model.input_sub)?;
    tabs.header(ui, Key(700), TabLayout::Scroll, super::subtab_theme(theme))?;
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
    model: &super::ShowcaseView<'_, '_>,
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
                .accent(theme.accent)
                .scroll_policy(theme.scroll_policy(ScrollPolicy::FREE)),
            |inner| build_keyboard_inner(model, theme, inner),
        );
    }
    build_keyboard_inner(model, theme, ui)
}

fn build_keyboard_inner(
    model: &super::ShowcaseView<'_, '_>,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    let c = i18n::copy(model.locale);
    let btn_px = if model.is_narrow() { 8 } else { 12 };
    text_box_with_focus(
        ui,
        Key(740),
        &model.ime_ctrl.editor,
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
            let mode_str = match model.ime_ctrl.ime.mode() {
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
                .bg(theme.surface)
                .radius(theme.shape.radius_sm)
                .border(theme.border, 1)
                .focusable(true)
                .clickable(true)
                .pointer_capture(PointerCaptureMode::Free),
        )?;
        let field_rev = model
            .shaped
            .as_ref()
            .map_or(0u32, |f| u32::from(f.revision()));
        ui.set_custom_rev(
            Key(745),
            (u32::from(model.shaped_generation) << 16) | field_rev,
        )?;
    }

    let kb_pct = if cfg!(feature = "enhanced") { 35 } else { 44 };
    let kb_h = (model.viewport.height * kb_pct / 100).clamp(124, 240) as u16;
    soft_keyboard(ui, Key(741), &model.ime_ctrl.ime, kb_h, theme)
}

fn build_pickers(
    model: &super::ShowcaseView<'_, '_>,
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
                .accent(theme.accent)
                .scroll_policy(theme.scroll_policy(ScrollPolicy::FREE)),
            |inner| build_pickers_inner(model, theme, inner),
        );
    }
    build_pickers_inner(model, theme, ui)
}

fn build_pickers_inner(
    model: &super::ShowcaseView<'_, '_>,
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
                Props::new()
                    .width(Length::Fill(1))
                    .height(Length::Content)
                    .gap(6),
                |col| {
                    dropdown_with_presence(
                        col,
                        [Key(750), Key(751), Key(752)],
                        755,
                        &baud_refs,
                        model.dropdown,
                        &model.dropdown_presence,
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
                        model.roller,
                        theme,
                    )?;
                    roll.column(
                        Key(763),
                        Props::new()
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

fn build_structured(
    model: &super::ShowcaseView<'_, '_>,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    if model.scrollable() || model.viewport.height < 420 {
        return ui.scroll_y(
            Key(770),
            NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Fill(1))
                .gap(6)
                .accent(theme.accent)
                .scroll_policy(theme.scroll_policy(ScrollPolicy::FREE)),
            |inner| build_structured_inner(model, theme, inner),
        );
    }
    build_structured_inner(model, theme, ui)
}

fn build_structured_inner(
    model: &super::ShowcaseView<'_, '_>,
    theme: Theme,
    ui: &mut Children<'_, '_>,
) -> Result<(), BuildError> {
    const SPIN: Output = output!(
        widget(NodeKind::Custom), [ref s = super::EditorField::Spin.source()],
        LeafUpdate::new().revision(s.revision()).segment(s.active_segment())
    );
    const IPV4: Output = output!(
        widget(NodeKind::Custom), [ref s = super::EditorField::Ipv4.source()],
        LeafUpdate::new().revision(s.revision()).segment(Some(s.active_segment()))
    );
    const DAYS: Output = output!(
        widget(NodeKind::Custom), [ref s = super::EditorField::Weekdays.source()],
        LeafUpdate::new().revision(s.revision()).segment(Some(s.active_segment()))
    );
    const RANGE: Output = output!(
        widget(NodeKind::Custom), [ref s = super::EditorField::Range.source()],
        LeafUpdate::new().revision(s.revision()).segment(Some(s.active_segment()))
    );
    let values = model.outputs;
    let picker_h = if model.viewport.height < 340 { 42 } else { 78 };
    super::sections(
        model,
        ui,
        Key(771),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Content)
            .gap(8),
        |r| {
            spin_box(r, Key(772), model.spin_box, Length::Fill(1), theme)?;
            r.bind_output(Key(772), values, &SPIN)?;
            ipv4_input(r, Key(773), model.ipv4_input, Length::Fill(1), theme)?;
            r.bind_output(Key(773), values, &IPV4)
        },
    )?;

    super::sections(
        model,
        ui,
        Key(774),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Content)
            .gap(8),
        |r| {
            date_picker(
                r,
                Key(775),
                model.date_picker,
                Length::Fill(1),
                picker_h,
                theme,
            )?;
            time_picker(
                r,
                Key(776),
                model.time_picker,
                Length::Fill(1),
                picker_h,
                theme,
            )
        },
    )?;

    weekday_repeat(ui, Key(777), model.weekday_repeat, Length::Fill(1), theme)?;
    ui.bind_output(Key(777), values, &DAYS)?;

    super::sections(
        model,
        ui,
        Key(778),
        NodeProps::new()
            .width(Length::Fill(1))
            .height(Length::Content)
            .gap(8),
        |r| {
            range_slider(r, Key(779), model.range_slider, Length::Fill(1), theme)?;
            r.bind_output(Key(779), values, &RANGE)?;
            const KELVIN: Output = output!(
                value(NodeKind::Custom),
                [v = super::EditorField::Kelvin.source()],
                v
            );
            color_temp_slider(r, Key(780), 2700, 2700, 6500, theme)?;
            r.bind_output(Key(780), values, &KELVIN)
        },
    )
}

pub fn paint(
    model: &ShowcaseModel,
    key: Key,
    props: &StoredProps,
    canvas: &mut WidgetCanvas<'_>,
) -> Result<(), BuildError> {
    match key.0 {
        740 => paint_text_box(&model.ime_ctrl.editor, props, canvas.state, canvas),
        741 => paint_soft_keyboard(&model.ime_ctrl.ime, &i18n::DICT, props, canvas),
        760 => paint_roller(model.roller, props, canvas.state, canvas),
        240 => paint_multi_line_editor(&model.editor, props, canvas.state, canvas),
        772 => paint_spin_box(model.spin_box, props, canvas.state, canvas),
        773 => paint_ipv4_input(model.ipv4_input, props, canvas.state, canvas),
        775 => paint_date_picker(model.date_picker, props, canvas.state, canvas),
        776 => paint_time_picker(model.time_picker, props, canvas.state, canvas),
        777 => paint_weekday_repeat(
            model.weekday_repeat,
            Some(["M", "T", "W", "T", "F", "S", "S"]),
            props,
            canvas.state,
            canvas,
        ),
        779 => paint_range_slider(model.range_slider, props, canvas.state, canvas),
        #[cfg(feature = "enhanced")]
        745 => {
            if let Some(f) = &model.shaped {
                f.paint_with(
                    canvas,
                    model.theme().text,
                    canvas.has_input_focus() && f.cursor_visible(),
                )
            } else {
                Ok(())
            }
        }
        _ => Ok(()),
    }
}
