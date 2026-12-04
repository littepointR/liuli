//! Interactive multi-theme showcase `App` demonstrating MD1, MD2, MD3, iOS, Fluent,
//! and Monochrome across Light/Dark polarity, narrow (`240x536`) and wide (`800x480`) viewports, and
//! touch, hover proximity, left-edge swipe-back, keyboard `Nav`, and rotary `Adjust`.

use liuli::prelude::*;
use liuli_themes::{DesignSystem, ThemeVariant, build_theme, fluent, ios, md1, md2, md3, mono};
use liuli_widgets::apply_modal_backdrop_scale;
use liuli_widgets::{
    FixedTextEditor, SwipeBack, TabLayout, Theme, paint_text_box, rgb8, tab_strip,
    text_box_on_pointer,
};

/// Preset Material You seeds showcase users can cycle at runtime.
pub(crate) const SEED_PRESETS: [(&str, Rgb565); 4] = [
    ("Violet", rgb8(103, 80, 164)),
    ("Emerald", rgb8(0, 110, 70)),
    ("Coral", rgb8(216, 67, 21)),
    ("Ocean", rgb8(0, 97, 164)),
];

pub const KEY_ROOT: Key = Key(1);
pub const KEY_OUTER_STACK: Key = Key(2);
pub const KEY_MAIN_SHELL: Key = Key(3);
pub const KEY_HEADER: Key = Key(10);
pub const KEY_POLARITY_BTN: Key = Key(11);
pub const KEY_SEED_BTN: Key = Key(12);
pub const KEY_SUB_BAR: Key = Key(13);

pub const KEY_PAGE_TABS: Key = Key(20);
pub const KEY_TAB_OVERVIEW: Key = Key(21);
pub const KEY_TAB_FORMS: Key = Key(22);
pub const KEY_TAB_DETAIL: Key = Key(23);

pub const KEY_BODY_ROW: Key = Key(30);
pub const KEY_SIDE_RAIL: Key = Key(31);
pub const KEY_CONTENT_WRAP: Key = Key(32);
pub const KEY_SCROLL_BODY: Key = Key(40);

pub const KEY_OVERVIEW_CARD: Key = Key(50);
pub const KEY_BTN_ROW: Key = Key(51);
pub const KEY_PRIMARY_BTN: Key = Key(52);
pub const KEY_SECONDARY_BTN: Key = Key(53);
pub const KEY_CTRL_ROW: Key = Key(54);
pub const KEY_OPEN_SHEET_BTN: Key = Key(55);
pub const KEY_OPEN_DETAIL_BTN: Key = Key(56);
pub const KEY_SNACKBAR_BTN: Key = Key(57);

pub const KEY_TEXT_FIELD: Key = Key(60);
pub const KEY_SLIDER: Key = Key(61);
pub const KEY_TOGGLE: Key = Key(62);
pub const KEY_CHIP_CHECK: Key = Key(63);

pub const KEY_DETAIL_CONTAINER: Key = Key(70);
pub const KEY_DETAIL_INNER_BTN: Key = Key(71);
pub const KEY_DETAIL_BACK_BTN: Key = Key(72);
pub const KEY_DETAIL_EXIT_CONTAINER: Key = Key(73);
pub const KEY_DETAIL_EXIT_INNER_BTN: Key = Key(74);
pub const KEY_DETAIL_EXIT_BACK_BTN: Key = Key(75);

pub const KEY_BOTTOM_BAR: Key = Key(80);
pub const KEY_BOTTOM_STATUS: Key = Key(81);
pub const KEY_FAB_OVERLAY: Key = Key(82);
pub const KEY_FAB: Key = Key(83);
pub const KEY_SNACKBAR_OVERLAY: Key = Key(84);
pub const KEY_SNACKBAR_BOX: Key = Key(85);
pub const KEY_SNACKBAR_CLOSE: Key = Key(86);

pub const KEY_SHEET_MODAL: Key = Key(90);
pub const KEY_SHEET_CARD: Key = Key(91);
pub const KEY_SHEET_DONE: Key = Key(92);

/// Header system pill button keys (`100..=105`).
pub const SYS_BTN_BASE: u32 = 100;
/// Wide navigation rail system button keys (`300..=305`).
pub const RAIL_BTN_BASE: u32 = 300;

const PAGE_TABS: &[(Key, TextRef)] = &[
    (KEY_TAB_OVERVIEW, TextRef::Static("Overview")),
    (KEY_TAB_FORMS, TextRef::Static("Forms")),
    (KEY_TAB_DETAIL, TextRef::Static("Detail")),
];

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
#[repr(u8)]
pub enum ShowcasePage {
    #[default]
    Overview = 0,
    Forms = 1,
    Detail = 2,
}

impl ShowcasePage {
    pub const fn key(self) -> Key {
        match self {
            Self::Overview => KEY_TAB_OVERVIEW,
            Self::Forms => KEY_TAB_FORMS,
            Self::Detail => KEY_TAB_DETAIL,
        }
    }
}

#[derive(Clone, Copy)]
pub struct ShowcaseModel {
    pub system: DesignSystem,
    pub variant: ThemeVariant,
    pub page: ShowcasePage,
    pub md3_seed_idx: usize,
    pub viewport: Size,
    pub font: FontId,
    pub primary_clicks: u16,
    pub secondary_clicks: u16,
    pub chip_checked: bool,
    pub toggle_on: bool,
    pub slider_value: i16,
    pub snackbar_open: bool,
    pub ios_sheet_open: bool,
    pub form_focused: bool,
    pub editor: FixedTextEditor<32>,
    pub detail_inner_taps: u16,
    pub detail_drag_x: i16,
    pub detail_edge_pops: u16,
    pub swipe_back: SwipeBack,
}

impl ShowcaseModel {
    pub fn new(viewport: Size, font: FontId) -> Self {
        Self {
            system: DesignSystem::Md1,
            variant: ThemeVariant::Light,
            page: ShowcasePage::Overview,
            md3_seed_idx: 0,
            viewport,
            font,
            primary_clicks: 0,
            secondary_clicks: 0,
            chip_checked: false,
            toggle_on: true,
            slider_value: 60,
            snackbar_open: false,
            ios_sheet_open: false,
            form_focused: false,
            editor: FixedTextEditor::from_text("Quantum"),
            detail_inner_taps: 0,
            detail_drag_x: 0,
            detail_edge_pops: 0,
            swipe_back: SwipeBack::new(),
        }
    }

    #[inline]
    pub fn md3_seed(&self) -> Rgb565 {
        SEED_PRESETS[self.md3_seed_idx % SEED_PRESETS.len()].1
    }

    #[inline]
    pub fn active_theme(&self) -> Theme {
        build_theme(self.system, self.variant, self.md3_seed(), self.font)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum ShowcaseMsg {
    Action(UiAction),
    Pointer(Key, PointerEvent),
    SelectSystem(DesignSystem),
    SetVariant(ThemeVariant),
    CycleSeed,
}

pub struct ThemeShowcaseApp;
output_sources! {
    struct FormInputs for ShowcaseModel {
        Slider: i16 => slider_value,
        Toggle: bool => toggle_on,
        Focus: bool => form_focused,
        Editor: [FixedTextEditor<32>] => editor,
        Chip: bool => chip_checked,
        System: [DesignSystem] => system,
        Variant: [ThemeVariant] => variant,
        Seed: usize => md3_seed_idx,
        Font: [FontId] => font,
    }
}
const EDITOR: Output = output!(
    widget(NodeKind::Custom),
    [ref field = FormInputs::Editor.source(), focused = FormInputs::Focus.source()],
    LeafUpdate::new()
        .revision(field.revision())
        .checked(focused)
        .text(format_args!("{}", field.display_or("Theme label")))
);
const CHIP: Output = output!(
    widget(NodeKind::Button),
    [on = FormInputs::Chip.source()],
    LeafUpdate::new().checked(on)
);
fn chip_colors(theme: &Theme, on: bool) -> (Palette, Rgb565) {
    (
        Palette {
            background: Some(if on { theme.accent } else { theme.surface_alt }),
            foreground: if on { theme.on_accent } else { theme.text },
            accent: theme.accent,
        },
        if on {
            theme.on_accent
        } else {
            theme.interaction.ink_color.unwrap_or(theme.text)
        },
    )
}
const FORM_CHIP: Output = output!(
    widget(NodeKind::Button),
    [on = FormInputs::Chip.source(), ref system = FormInputs::System.source(), ref variant = FormInputs::Variant.source(), seed = FormInputs::Seed.source(), ref font = FormInputs::Font.source()],
    {
        let color = SEED_PRESETS[seed % SEED_PRESETS.len()].1;
        let theme = build_theme(*system, *variant, color, *font);
        let (colors, ink) = chip_colors(&theme, on);
        LeafUpdate::new().checked(on).palette(colors).overlay(ink)
    }
);
const SLIDER: Output = Output::slider(FormInputs::Slider.source());
const PAINTED_SLIDER: Output = output!(
    value(NodeKind::Slider),
    [v = FormInputs::Slider.source()],
    v
);
const TOGGLE: Output = Output::toggle(FormInputs::Toggle.source());
const PAINTED_TOGGLE: Output = output!(
    checked(NodeKind::Toggle),
    [on = FormInputs::Toggle.source()],
    on
);

impl App for ThemeShowcaseApp {
    type Model = ShowcaseModel;
    type ViewState = ();
    type Msg = ShowcaseMsg;

    const ADAPTIVE_LAYOUT: bool = true;

    fn resolve_layout(model: &mut Self::Model, layout: &mut LayoutContext<'_>) -> bool {
        if let Some(r) = layout.current_rect(KEY_ROOT) {
            let next = r.size();
            if next != model.viewport {
                model.viewport = next;
                return true;
            }
        }
        false
    }

    fn animations(model: &mut Self::Model, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
        if model.page == ShowcasePage::Detail || model.swipe_back.is_settling() {
            bind(KEY_DETAIL_CONTAINER, &mut model.swipe_back);
        }
    }

    fn update(model: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
        match msg {
            ShowcaseMsg::SelectSystem(sys) => {
                if model.system != sys {
                    model.system = sys;
                    model.ios_sheet_open = false;
                    return Change::View;
                }
                Change::Unchanged
            }
            ShowcaseMsg::SetVariant(v) => {
                model.variant = v;
                Change::View
            }
            ShowcaseMsg::CycleSeed => {
                model.md3_seed_idx = (model.md3_seed_idx + 1) % SEED_PRESETS.len();
                Change::View
            }
            ShowcaseMsg::Pointer(KEY_DETAIL_CONTAINER, ev) => {
                let (popped, ch) = model.swipe_back.handle_pointer(ev, now);
                model.detail_drag_x = model.swipe_back.drag_px();
                if popped {
                    model.page = ShowcasePage::Overview;
                    model.detail_edge_pops += 1;
                }
                ch
            }
            ShowcaseMsg::Pointer(KEY_TEXT_FIELD, ev) => {
                let change =
                    FormInputs::Editor.edit(model, |editor| text_box_on_pointer(editor, ev, None));
                if ev.phase == PointerPhase::Down {
                    change.merge(FormInputs::Focus.set(model, true))
                } else {
                    change
                }
            }
            ShowcaseMsg::Pointer(..) => Change::Unchanged,
            ShowcaseMsg::Action(act) => handle_action(model, act),
        }
    }

    fn accepts_text(model: &Self::Model, key: Key) -> bool {
        model.page == ShowcasePage::Forms && key == KEY_TEXT_FIELD
    }

    fn update_text(
        model: &mut Self::Model,
        key: Key,
        input: TextInput<'_>,
        _: InstantMs,
    ) -> Option<Change> {
        if key == KEY_TEXT_FIELD {
            let focus = FormInputs::Focus.set(model, true);
            return Some(focus.merge(FormInputs::Editor.edit(model, |editor| editor.apply(input))));
        }
        None
    }

    fn on_action(_model: &Self::Model, event: UiAction) -> Option<Self::Msg> {
        Some(ShowcaseMsg::Action(event))
    }

    fn on_pointer(_model: &Self::Model, key: Key, ev: PointerEvent) -> Option<Self::Msg> {
        if key == KEY_DETAIL_CONTAINER || key == KEY_TEXT_FIELD {
            Some(ShowcaseMsg::Pointer(key, ev))
        } else {
            None
        }
    }

    fn paint_model(
        model: &Self::Model,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if key == KEY_TEXT_FIELD {
            let mut state = canvas.state;
            state.focused |= model.form_focused;
            return paint_text_box(&model.editor, props, state, canvas);
        }
        Ok(())
    }

    const OUTPUT_VIEW: Option<OutputView<ShowcaseModel, ()>> =
        Some(OutputView::model(FormInputs::read, Self::build_view));

    fn custom_view_sources(_model: &Self::Model, _: Key) -> u32 {
        // The text editor reads its editor and focus state. Form controls
        // supply the slider value and switch state in their retained props.
        0
    }
}

impl ThemeShowcaseApp {
    fn build_view(
        model: &ShowcaseModel,
        values: OutputValues<'_>,
        out: &mut ViewBuilder<'_>,
    ) -> Result<(), BuildError> {
        let theme = model.active_theme();
        let vw = model.viewport.width.max(96);
        let vh = model.viewport.height.max(64);
        let wide = vw >= 520;
        let snapshot = model;

        let outer_bg = if snapshot.system == DesignSystem::Ios && snapshot.ios_sheet_open {
            Rgb565::new(0, 0, 0)
        } else {
            theme.background
        };

        layout(
            KEY_ROOT,
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(outer_bg),
            move |root| {
                root.stack(
                    KEY_OUTER_STACK,
                    NodeProps {
                        width: Length::Fill(1),
                        height: Length::Fill(1),
                        ..NodeProps::new()
                    },
                    move |st| {
                        // Layer 0: main application shell (scales to 920‰ when iOS modal sheet opens).
                        st.column(
                            KEY_MAIN_SHELL,
                            Props::new()
                                .width(Length::Fill(1))
                                .height(Length::Fill(1))
                                .bg(theme.background),
                            move |shell| {
                                build_header(shell, snapshot, theme, wide)?;
                                build_sub_bar(shell, snapshot, theme, vw as u16)?;
                                build_body(shell, snapshot, theme, wide, values)?;
                                build_bottom_bar(shell, snapshot, theme)
                            },
                        )?;
                        if snapshot.system == DesignSystem::Ios {
                            apply_modal_backdrop_scale(
                                st,
                                KEY_MAIN_SHELL,
                                if snapshot.ios_sheet_open { 1000 } else { 0 },
                                920,
                            )?;
                        }

                        // Layer 1 (Modeless): bottom Snackbar banner.
                        if st.optional(snapshot.snackbar_open) {
                            let sb_w = vw.saturating_sub(24).max(120);
                            let sb_h = liuli_widgets::font_min_line_height(snapshot.font)
                                .saturating_add(10)
                                .max(36);
                            let sb_y = (vh as i32 - 50 - i32::from(sb_h)).max(60) as i16;
                            st.overlay(
                                KEY_SNACKBAR_OVERLAY,
                                OverlayPolicy::Modeless,
                                NodeProps {
                                    width: Length::Px(sb_w),
                                    height: Length::Px(u32::from(sb_h)),
                                    ..NodeProps::new()
                                },
                                |ov| {
                                    ov.row(
                                        KEY_SNACKBAR_BOX,
                                        NodeProps {
                                            width: Length::Fill(1),
                                            height: Length::Fill(1),
                                            padding: EdgeInsets::symmetric(10, 4),
                                            gap: 6,
                                            radius: 4,
                                            bg: Some(rgb8(50, 50, 52)),
                                            fg: rgb8(255, 255, 255),
                                            font: snapshot.font,
                                            align_cross: Align::Center,
                                            ..NodeProps::new()
                                        },
                                        |row| {
                                            row.label(
                                                Key(87),
                                                Props::new()
                                                    .width(Length::Fill(1))
                                                    .text(TextRef::Static("Action saved"))
                                                    .fg(rgb8(255, 255, 255))
                                                    .font(snapshot.font),
                                            )?;
                                            row.button(
                                                KEY_SNACKBAR_CLOSE,
                                                Props::new()
                                                    .width(Length::Px(48))
                                                    .height(Length::Px(u32::from(
                                                        sb_h.saturating_sub(8).max(26),
                                                    )))
                                                    .text(TextRef::Static("OK"))
                                                    .fg(if theme.is_monochrome() {
                                                        rgb8(255, 255, 255)
                                                    } else {
                                                        md1::PINK_A100
                                                    })
                                                    .font(snapshot.font)
                                                    .clickable(true)
                                                    .focusable(true),
                                            )
                                        },
                                    )
                                },
                            )?;
                            st.set_offset(KEY_SNACKBAR_OVERLAY, 12, sb_y)?;
                        }

                        // Layer 2 (Modeless): MD1 / MD2 Floating Action Button with snackbar dodge.
                        let show_fab =
                            matches!(snapshot.system, DesignSystem::Md1 | DesignSystem::Md2)
                                && snapshot.page == ShowcasePage::Overview;
                        if st.optional(show_fab) {
                            let is_md2 = snapshot.system == DesignSystem::Md2;
                            let fab_x = if is_md2 {
                                ((vw as i32 - 56) / 2).max(8) as i16
                            } else if st.is_rtl() {
                                16
                            } else {
                                (vw as i32 - 72).max(8) as i16
                            };
                            let base_y = if is_md2 {
                                (vh as i32 - 66).max(60)
                            } else {
                                (vh as i32 - 104).max(60)
                            };
                            let dodge = if snapshot.snackbar_open { 44 } else { 0 };
                            let fab_y = (base_y - dodge).max(40) as i16;

                            st.overlay(
                                KEY_FAB_OVERLAY,
                                OverlayPolicy::Modeless,
                                NodeProps {
                                    width: Length::Px(56),
                                    height: Length::Px(56),
                                    ..NodeProps::new()
                                },
                                |ov| {
                                    let mut props = md1::fab_props(snapshot.variant, snapshot.font);
                                    if is_md2 {
                                        props.bg = Some(md2::TEAL_200);
                                        props.fg = rgb8(18, 18, 18);
                                        props.accent = md2::TEAL_200;
                                    }
                                    ov.leaf(KEY_FAB, NodeKind::Button, props)?;
                                    ov.decorate(KEY_FAB, md1::fab_surface(snapshot.variant))?;
                                    ov.style_parts(KEY_FAB, md1::raised_button_parts())
                                },
                            )?;
                            st.set_offset(KEY_FAB_OVERLAY, fab_x, fab_y)?;
                        }

                        // Layer 3 (Modal LightDismiss): bottom/center sheet card.
                        if st.optional(snapshot.ios_sheet_open) {
                            let modal_w = vw.saturating_sub(if wide { 220 } else { 16 }).max(180);
                            let modal_h = vh.saturating_sub(if wide { 140 } else { 220 }).max(150);
                            let mx = ((vw as i32 - modal_w as i32) / 2).max(0) as i16;
                            let my = (vh as i32 - modal_h as i32).max(40) as i16;

                            st.overlay(
                                KEY_SHEET_MODAL,
                                OverlayPolicy::LightDismiss,
                                NodeProps {
                                    width: Length::Fill(1),
                                    height: Length::Fill(1),
                                    padding: EdgeInsets::all(0),
                                    ..NodeProps::new()
                                },
                                |ov| {
                                    let sheet_parts = WidgetPartStyle::new()
                                        .with_corner_radii(CornerRadii::top(18));
                                    ov.container(
                                        KEY_SHEET_CARD,
                                        NodeKind::Column,
                                        NodeProps {
                                            width: Length::Px(modal_w),
                                            height: Length::Px(modal_h),
                                            padding: EdgeInsets::all(14),
                                            gap: 10,
                                            radius: 18,
                                            smooth_corners: true,
                                            parts: sheet_parts,
                                            bg: Some(theme.colors.surface_floating),
                                            border_color: Some(theme.border),
                                            border_width: 1,
                                            ..NodeProps::new()
                                        },
                                        |card| {
                                            card.label(
                                                Key(93),
                                                Props::new()
                                                    .text(TextRef::Static("Detent Sheet"))
                                                    .fg(theme.text)
                                                    .font(snapshot.font),
                                            )?;
                                            card.label(
                                                Key(94),
                                                Props::new()
                                                    .text(if snapshot.system == DesignSystem::Ios {
                                                        TextRef::Static("Background scaled 920‰")
                                                    } else {
                                                        TextRef::Static("LightDismiss modal sheet")
                                                    })
                                                    .fg(theme.text_muted)
                                                    .font(snapshot.font),
                                            )?;
                                            card.button(
                                                KEY_SHEET_DONE,
                                                theme
                                                    .primary_button()
                                                    .width(Length::Px(112))
                                                    .height(Length::Px(36))
                                                    .text(TextRef::Static("Done")),
                                            )
                                        },
                                    )?;
                                    ov.set_offset(KEY_SHEET_CARD, mx, my)
                                },
                            )?;
                        }
                        Ok(())
                    },
                )
            },
        )
        .build(out)
    }
}

fn handle_action(model: &mut ShowcaseModel, act: UiAction) -> Change {
    match act.kind {
        ActionKind::Dismiss => {
            if model.ios_sheet_open {
                model.ios_sheet_open = false;
                return Change::View;
            }
            if model.page == ShowcasePage::Detail {
                model.page = ShowcasePage::Overview;
                return Change::View;
            }
            Change::Unchanged
        }
        ActionKind::SetValue(v) if act.key == KEY_SLIDER => {
            FormInputs::Slider.set(model, v.clamp(0, 100))
        }
        ActionKind::Adjust(delta) if delta != 0 => {
            if act.key == KEY_SLIDER {
                return FormInputs::Slider
                    .set(model, (model.slider_value + delta * 5).clamp(0, 100));
            }
            if act.key == KEY_TEXT_FIELD || model.form_focused {
                return Change::Unchanged;
            }
            model.system = if delta > 0 {
                model.system.next()
            } else {
                model.system.prev()
            };
            model.ios_sheet_open = false;
            Change::View
        }
        ActionKind::Activate | ActionKind::Toggle => {
            let k = act.key.0;
            let clear_editor = act.key != KEY_TEXT_FIELD && model.form_focused;
            let focus = if clear_editor {
                FormInputs::Focus.set(model, false)
            } else {
                Change::Unchanged
            };
            if (SYS_BTN_BASE..SYS_BTN_BASE + DesignSystem::ALL.len() as u32).contains(&k) {
                model.system = DesignSystem::ALL[(k - SYS_BTN_BASE) as usize];
                model.ios_sheet_open = false;
                return Change::View;
            }
            if (RAIL_BTN_BASE..RAIL_BTN_BASE + DesignSystem::ALL.len() as u32).contains(&k) {
                model.system = DesignSystem::ALL[(k - RAIL_BTN_BASE) as usize];
                model.ios_sheet_open = false;
                return Change::View;
            }
            match act.key {
                KEY_POLARITY_BTN => {
                    model.variant = model.variant.toggle();
                    Change::View
                }
                KEY_SEED_BTN => {
                    model.md3_seed_idx = (model.md3_seed_idx + 1) % SEED_PRESETS.len();
                    Change::View
                }
                KEY_TAB_OVERVIEW => {
                    model.page = ShowcasePage::Overview;
                    Change::View
                }
                KEY_TAB_FORMS => {
                    model.page = ShowcasePage::Forms;
                    Change::View
                }
                KEY_TAB_DETAIL | KEY_OPEN_DETAIL_BTN => {
                    model.page = ShowcasePage::Detail;
                    model.detail_drag_x = 0;
                    model.swipe_back.reset(InstantMs(0));
                    Change::View
                }
                KEY_PRIMARY_BTN => {
                    model.primary_clicks += 1;
                    focus
                }
                KEY_SECONDARY_BTN => {
                    model.secondary_clicks += 1;
                    focus.merge(FormInputs::Chip.set(model, !model.chip_checked))
                }
                KEY_OPEN_SHEET_BTN => {
                    model.ios_sheet_open = true;
                    Change::View
                }
                KEY_SNACKBAR_BTN | KEY_FAB => {
                    model.snackbar_open = !model.snackbar_open;
                    Change::View
                }
                KEY_SNACKBAR_CLOSE => {
                    model.snackbar_open = false;
                    Change::View
                }
                KEY_SHEET_DONE => {
                    model.ios_sheet_open = false;
                    Change::View
                }
                KEY_TOGGLE => {
                    let change = FormInputs::Toggle.set(model, !model.toggle_on);
                    focus.merge(change)
                }
                KEY_CHIP_CHECK => focus.merge(FormInputs::Chip.set(model, !model.chip_checked)),
                KEY_TEXT_FIELD => FormInputs::Focus.set(model, !model.form_focused),
                KEY_DETAIL_INNER_BTN => {
                    model.detail_inner_taps += 1;
                    focus
                }
                KEY_DETAIL_BACK_BTN => {
                    model.page = ShowcasePage::Overview;
                    Change::View
                }
                _ => focus,
            }
        }
        _ => Change::Unchanged,
    }
}

fn build_header(
    shell: &mut Children<'_, '_>,
    model: &ShowcaseModel,
    theme: Theme,
    wide: bool,
) -> Result<(), BuildError> {
    let hdr_bg = match model.system {
        DesignSystem::Md1 => {
            if model.variant.is_dark() {
                rgb8(40, 44, 58)
            } else {
                md1::INDIGO_700
            }
        }
        DesignSystem::Md2 => {
            if model.variant.is_dark() {
                md2::dark_elevation_surface(4)
            } else {
                md2::PURPLE_600
            }
        }
        DesignSystem::Md3 => {
            md3::Md3Scheme::from_seed(model.md3_seed(), model.variant).surface_container_high
        }
        DesignSystem::Ios | DesignSystem::Fluent | DesignSystem::Mono => theme.surface,
    };
    let on_hdr = match model.system {
        DesignSystem::Md1 | DesignSystem::Md2 if !model.variant.is_dark() => rgb8(255, 255, 255),
        _ => theme.text,
    };
    let mono_mode = model.system == DesignSystem::Mono;
    let wide_btn_h = if wide {
        26u16.max(liuli_widgets::font_min_line_height(model.font).saturating_add(6))
    } else if mono_mode {
        22
    } else {
        26
    };
    let hdr_h = wide_btn_h.saturating_add(if mono_mode { 6 } else { 8 });
    let btn_ink = theme.interaction.ink_color.unwrap_or(theme.text);
    shell.row(
        KEY_HEADER,
        NodeProps {
            width: Length::Fill(1),
            height: Length::Px(u32::from(hdr_h)),
            padding: EdgeInsets::symmetric(4, if mono_mode { 2 } else { 3 }),
            gap: if wide { 6 } else { 2 },
            bg: Some(hdr_bg),
            border_color: Some(theme.border),
            border_width: if mono_mode { 1 } else { 0 },
            align_cross: Align::Center,
            ..NodeProps::new()
        },
        |row| {
            for (idx, &sys) in DesignSystem::ALL.iter().enumerate() {
                let sel = sys == model.system;
                let bw = if wide {
                    Length::Px(76)
                } else {
                    Length::Fill(1)
                };
                row.leaf(
                    Key(SYS_BTN_BASE + idx as u32),
                    NodeKind::Button,
                    NodeProps {
                        width: bw,
                        height: Length::Px(u32::from(wide_btn_h)),
                        padding: EdgeInsets::symmetric(if wide { 6 } else { 2 }, 2),
                        radius: theme.shape.radius_sm,
                        bg: Some(if sel { theme.accent } else { theme.surface_alt }),
                        fg: if sel { theme.on_accent } else { theme.text },
                        accent: theme.accent,
                        overlay_color: if sel { theme.on_accent } else { btn_ink },
                        border_color: Some(theme.border),
                        border_width: if mono_mode { 1 } else { 0 },
                        parts: theme.parts.resolve(liuli_widgets::WidgetClass::BUTTON),
                        font: if wide { model.font } else { FontId::Small12 },
                        text: TextRef::Static(if wide {
                            crate::design_system_name(sys)
                        } else {
                            crate::design_system_short_name(sys)
                        }),
                        checked: sel,
                        focusable: true,
                        clickable: true,
                        ..NodeProps::new()
                    },
                )?;
            }
            if wide {
                row.label(
                    Key(14),
                    Props::new()
                        .width(Length::Fill(1))
                        .text(TextRef::Static(crate::design_system_name(model.system)))
                        .fg(on_hdr)
                        .font(model.font)
                        .text_align(TextAlign::Center),
                )?;
            }
            row.leaf(
                KEY_POLARITY_BTN,
                NodeKind::Button,
                NodeProps {
                    width: Length::Px(if wide { 56 } else { 24 }),
                    height: Length::Px(u32::from(wide_btn_h)),
                    padding: EdgeInsets::symmetric(if wide { 6 } else { 2 }, 2),
                    radius: theme.shape.radius_sm,
                    bg: Some(theme.surface),
                    fg: theme.text,
                    accent: theme.accent,
                    overlay_color: btn_ink,
                    border_color: Some(theme.border),
                    border_width: if mono_mode { 1 } else { 0 },
                    parts: theme.parts.resolve(liuli_widgets::WidgetClass::BUTTON),
                    font: if wide { model.font } else { FontId::Small12 },
                    text: TextRef::Static(if model.variant.is_dark() {
                        if wide { "Dark" } else { "D" }
                    } else if wide {
                        "Light"
                    } else {
                        "L"
                    }),
                    focusable: true,
                    clickable: true,
                    ..NodeProps::new()
                },
            )
        },
    )?;
    if model.system == DesignSystem::Ios {
        shell.decorate(KEY_HEADER, ios::vibrant_bar_surface(model.variant))?;
        shell.style_parts(KEY_HEADER, ios::vibrant_bar_parts())?;
    }
    Ok(())
}

fn build_sub_bar(
    shell: &mut Children<'_, '_>,
    model: &ShowcaseModel,
    theme: Theme,
    vw: u16,
) -> Result<(), BuildError> {
    let tab_h = 28u16.max(liuli_widgets::font_min_line_height(model.font).saturating_add(6));
    let sub_h = tab_h.saturating_add(4);
    shell.row(
        KEY_SUB_BAR,
        NodeProps {
            width: Length::Fill(1),
            height: Length::Px(u32::from(sub_h)),
            padding: EdgeInsets::symmetric(6, 2),
            gap: 6,
            bg: Some(theme.surface),
            align_cross: Align::Center,
            ..NodeProps::new()
        },
        |row| {
            let tab_w = vw.saturating_sub(if model.system == DesignSystem::Md3 {
                72
            } else {
                12
            });
            row.row(
                Key(19),
                NodeProps {
                    width: Length::Px(u32::from(tab_w.max(120))),
                    height: Length::Px(u32::from(tab_h)),
                    ..NodeProps::new()
                },
                |wrap| {
                    tab_strip(
                        wrap,
                        KEY_PAGE_TABS,
                        PAGE_TABS,
                        model.page.key(),
                        TabLayout::Columns(3),
                        theme,
                    )
                },
            )?;
            if model.system == DesignSystem::Md3 {
                let (seed_name, seed_col) = SEED_PRESETS[model.md3_seed_idx % SEED_PRESETS.len()];
                let seed_fg = if liuli_widgets::contrast_ratio_x10(seed_col, rgb8(255, 255, 255))
                    >= liuli_widgets::contrast_ratio_x10(seed_col, rgb8(16, 16, 20))
                {
                    rgb8(255, 255, 255)
                } else {
                    rgb8(16, 16, 20)
                };
                row.button(
                    KEY_SEED_BTN,
                    Props::new()
                        .width(Length::Px(56))
                        .height(Length::Px(u32::from(tab_h)))
                        .radius(12)
                        .fg(seed_fg)
                        .font(model.font)
                        .text(TextRef::Static(seed_name))
                        .focusable(true)
                        .clickable(true)
                        .bg(seed_col),
                )?;
            }
            Ok(())
        },
    )
}

fn build_body(
    shell: &mut Children<'_, '_>,
    model: &ShowcaseModel,
    theme: Theme,
    wide: bool,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    shell.row(
        KEY_BODY_ROW,
        NodeProps {
            width: Length::Fill(1),
            height: Length::Fill(1),
            ..NodeProps::new()
        },
        |row| {
            if wide {
                build_side_rail(row, model, theme)?;
            }
            row.stack(
                KEY_CONTENT_WRAP,
                NodeProps {
                    width: Length::Fill(1),
                    height: Length::Fill(1),
                    ..NodeProps::new()
                },
                |wrap| {
                    match model.page {
                        ShowcasePage::Overview => wrap.scroll_y(
                            KEY_SCROLL_BODY,
                            NodeProps {
                                width: Length::Fill(1),
                                height: Length::Fill(1),
                                padding: EdgeInsets::all(8),
                                gap: 8,
                                ..NodeProps::new()
                            },
                            |sc| build_overview_page(sc, model, theme, values),
                        )?,
                        ShowcasePage::Forms => wrap.scroll_y(
                            KEY_SCROLL_BODY,
                            NodeProps {
                                width: Length::Fill(1),
                                height: Length::Fill(1),
                                padding: EdgeInsets::all(8),
                                gap: 8,
                                ..NodeProps::new()
                            },
                            |sc| build_forms_page(sc, model, theme, values),
                        )?,
                        ShowcasePage::Detail => build_detail_page(wrap, model, theme, true)?,
                    }
                    let detail_exiting = model.page != ShowcasePage::Detail
                        && model.swipe_back.is_settling()
                        && model.swipe_back.spring.active_detent() == 1;
                    if wrap.optional(detail_exiting) {
                        build_detail_page(wrap, model, theme, false)?;
                    }
                    Ok(())
                },
            )
        },
    )
}

fn build_side_rail(
    row: &mut Children<'_, '_>,
    model: &ShowcaseModel,
    theme: Theme,
) -> Result<(), BuildError> {
    let rail_is_acrylic =
        model.system == DesignSystem::Fluent && SurfaceStyle::has_layers_support();
    let min_item_h = liuli_widgets::font_min_line_height(model.font).saturating_add(6);
    let rail_bg = match model.system {
        DesignSystem::Md3 => {
            md3::Md3Scheme::from_seed(model.md3_seed(), model.variant).surface_container
        }
        DesignSystem::Md2 if model.variant.is_dark() => md2::dark_elevation_surface(3),
        _ => theme.surface,
    };
    row.container(
        KEY_SIDE_RAIL,
        NodeKind::Column,
        NodeProps {
            width: Length::Px(148),
            height: Length::Fill(1),
            padding: EdgeInsets::all(8),
            gap: 6,
            bg: if rail_is_acrylic { None } else { Some(rail_bg) },
            border_color: Some(theme.border),
            border_width: 1,
            ..NodeProps::new()
        },
        |rail| {
            let is_mono = model.system == DesignSystem::Mono;
            for (idx, &sys) in DesignSystem::ALL.iter().enumerate() {
                let sel = sys == model.system;
                let k = Key(RAIL_BTN_BASE + idx as u32);
                rail.leaf(
                    k,
                    NodeKind::Button,
                    NodeProps {
                        width: Length::Fill(1),
                        height: Length::Px(u32::from(
                            if is_mono { 28 } else { 34 }.max(min_item_h),
                        )),
                        padding: EdgeInsets::symmetric(10, if is_mono { 2 } else { 4 }),
                        radius: theme.shape.radius_md,
                        bg: if is_mono {
                            Some(if sel { theme.accent } else { theme.surface })
                        } else if sel {
                            Some(theme.surface_alt)
                        } else if rail_is_acrylic {
                            None
                        } else {
                            Some(rail_bg)
                        },
                        fg: if is_mono && sel {
                            theme.on_accent
                        } else if sel {
                            theme.accent
                        } else {
                            theme.text
                        },
                        accent: theme.accent,
                        border_color: Some(theme.border),
                        border_width: if is_mono { 1 } else { 0 },
                        parts: if is_mono {
                            theme.parts.resolve(liuli_widgets::WidgetClass::BUTTON)
                        } else {
                            WidgetPartStyle::ZERO
                        },
                        font: model.font,
                        text: TextRef::Static(crate::design_system_name(sys)),
                        text_align: TextAlign::Start,
                        checked: sel,
                        focusable: true,
                        clickable: true,
                        ..NodeProps::new()
                    },
                )?;
                if model.system == DesignSystem::Fluent {
                    rail.style_parts(k, theme.parts.resolve(liuli_widgets::WidgetClass::NAV_ITEM))?;
                    rail.set_proximity_hover(k, 72)?;
                }
            }
            Ok(())
        },
    )?;
    if model.system == DesignSystem::Fluent {
        row.decorate(KEY_SIDE_RAIL, fluent::acrylic_surface(model.variant))?;
    }
    Ok(())
}

fn build_overview_page(
    sc: &mut Children<'_, '_>,
    model: &ShowcaseModel,
    theme: Theme,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    let card_bg = match model.system {
        DesignSystem::Md3 => {
            md3::Md3Scheme::from_seed(model.md3_seed(), model.variant).surface_container_high
        }
        _ => theme.colors.surface_raised,
    };
    let is_mono = model.system == DesignSystem::Mono;
    sc.column(
        KEY_OVERVIEW_CARD,
        Props::new()
            .width(Length::Fill(1))
            .padding(EdgeInsets::all(if is_mono { 8 } else { 12 }))
            .gap(if is_mono { 6 } else { 8 })
            .radius(theme.shape.radius_lg)
            .smooth_corners(theme.shape.smooth_corners)
            .border(
                theme.border,
                if matches!(model.system, DesignSystem::Fluent | DesignSystem::Mono) {
                    1
                } else {
                    0
                },
            )
            .bg(card_bg),
        |card| {
            card.label(
                Key(58),
                Props::new()
                    .text(TextRef::Static(crate::design_system_name(model.system)))
                    .fg(theme.text)
                    .font(model.font),
            )?;
            card.row(
                KEY_BTN_ROW,
                NodeProps {
                    width: Length::Fill(1),
                    gap: if is_mono { 6 } else { 12 },
                    ..NodeProps::new()
                },
                |brow| {
                    let btn_parts = if is_mono {
                        theme.parts.resolve(liuli_widgets::WidgetClass::BUTTON)
                    } else {
                        WidgetPartStyle::ZERO
                    };
                    let min_btn_h =
                        liuli_widgets::font_min_line_height(model.font).saturating_add(6);
                    let mut p_props = NodeProps {
                        width: Length::Fill(1),
                        height: Length::Px(u32::from(if is_mono { 28 } else { 38 }.max(min_btn_h))),
                        radius: theme.shape.radius_md,
                        smooth_corners: theme.shape.smooth_corners,
                        bg: Some(theme.accent),
                        fg: theme.on_accent,
                        accent: theme.accent,
                        border_color: Some(theme.colors.border_strong),
                        border_width: if matches!(
                            model.system,
                            DesignSystem::Fluent | DesignSystem::Mono
                        ) {
                            1
                        } else {
                            0
                        },
                        parts: btn_parts,
                        overlay_color: theme.on_accent,
                        font: model.font,
                        text: TextRef::Static("Primary"),
                        focusable: true,
                        clickable: true,
                        ..NodeProps::new()
                    };
                    if model.system == DesignSystem::Md3 {
                        p_props.radius = 20;
                    }
                    let p_props = p_props.state_motion_channels(
                        StateMotionMask::PRESSED,
                        160,
                        Easing::EaseOutCubic,
                    );
                    brow.leaf(KEY_PRIMARY_BTN, NodeKind::Button, p_props)?;

                    let mut s_props = NodeProps {
                        width: Length::Fill(1),
                        height: Length::Px(u32::from(if is_mono { 28 } else { 38 }.max(min_btn_h))),
                        radius: if model.system == DesignSystem::Md3 {
                            12
                        } else {
                            theme.shape.radius_md
                        },
                        smooth_corners: theme.shape.smooth_corners,
                        bg: Some(theme.surface_alt),
                        fg: theme.text,
                        accent: theme.accent,
                        border_color: Some(theme.colors.border_strong),
                        border_width: if matches!(
                            model.system,
                            DesignSystem::Fluent | DesignSystem::Mono
                        ) {
                            1
                        } else {
                            0
                        },
                        parts: btn_parts,
                        overlay_color: theme.interaction.ink_color.unwrap_or(theme.text),
                        font: model.font,
                        text: TextRef::Static(if model.system == DesignSystem::Ios {
                            "Sheet"
                        } else if model.system == DesignSystem::Md3 {
                            "Morph Chip"
                        } else {
                            "Action"
                        }),
                        checked: model.chip_checked,
                        focusable: true,
                        clickable: true,
                        ..NodeProps::new()
                    };
                    s_props = s_props.state_motion_channels(
                        StateMotionMask::PRESSED.union(StateMotionMask::CHECKED),
                        160,
                        Easing::EaseOutCubic,
                    );
                    brow.leaf(KEY_SECONDARY_BTN, NodeKind::Button, s_props)?;
                    brow.bind_output(KEY_SECONDARY_BTN, values, &CHIP)?;

                    match model.system {
                        DesignSystem::Md1 => {
                            brow.decorate(KEY_PRIMARY_BTN, md1::raised_surface(model.variant))?;
                            brow.style_parts(KEY_PRIMARY_BTN, md1::raised_button_parts())?;
                            brow.style_parts(KEY_SECONDARY_BTN, md1::raised_button_parts())?;
                        }
                        DesignSystem::Md2 => {
                            brow.decorate(KEY_PRIMARY_BTN, md2::cut_button_surface(model.variant))?;
                            brow.decorate(
                                KEY_SECONDARY_BTN,
                                md2::cut_button_surface(model.variant),
                            )?;
                            brow.style_parts(KEY_PRIMARY_BTN, md2::ripple_button_parts())?;
                            brow.style_parts(KEY_SECONDARY_BTN, md2::ripple_button_parts())?;
                        }
                        DesignSystem::Md3 => {
                            brow.style_parts(KEY_PRIMARY_BTN, md3::pill_button_parts())?;
                            brow.style_parts(KEY_SECONDARY_BTN, md3::morph_chip_parts())?;
                        }
                        DesignSystem::Fluent => {
                            brow.style_parts(
                                KEY_PRIMARY_BTN,
                                fluent::reveal_button_parts_for(model.variant),
                            )?;
                            brow.style_parts(
                                KEY_SECONDARY_BTN,
                                fluent::reveal_button_parts_for(model.variant),
                            )?;
                            brow.set_proximity_hover(KEY_PRIMARY_BTN, 72)?;
                            brow.set_proximity_hover(KEY_SECONDARY_BTN, 72)?;
                        }
                        DesignSystem::Ios | DesignSystem::Mono => {}
                    }
                    Ok(())
                },
            )
        },
    )?;

    match model.system {
        DesignSystem::Md1 => sc.decorate(KEY_OVERVIEW_CARD, md1::card_surface(model.variant))?,
        DesignSystem::Md2 => {
            sc.decorate(KEY_OVERVIEW_CARD, md2::cut_card_surface(model.variant))?
        }
        DesignSystem::Ios => {
            sc.decorate(KEY_OVERVIEW_CARD, ios::squircle_surface(model.variant))?
        }
        DesignSystem::Fluent => sc.style_parts(
            KEY_OVERVIEW_CARD,
            fluent::top_lit_control_parts_for(model.variant),
        )?,
        DesignSystem::Mono => sc.decorate(KEY_OVERVIEW_CARD, mono::card_surface(model.variant))?,
        DesignSystem::Md3 => {}
    }

    let ctrl_btn_h =
        u32::from(34u16.max(liuli_widgets::font_min_line_height(model.font).saturating_add(10)));
    sc.row(
        KEY_CTRL_ROW,
        NodeProps {
            width: Length::Fill(1),
            gap: 8,
            ..NodeProps::new()
        },
        |row| {
            row.button(
                KEY_OPEN_SHEET_BTN,
                theme
                    .secondary_button()
                    .width(Length::Fill(1))
                    .height(Length::Px(ctrl_btn_h))
                    .text(TextRef::Static("Open Sheet")),
            )?;
            row.button(
                KEY_OPEN_DETAIL_BTN,
                theme
                    .secondary_button()
                    .width(Length::Fill(1))
                    .height(Length::Px(ctrl_btn_h))
                    .text(TextRef::Static("Swipe Detail")),
            )?;
            row.button(
                KEY_SNACKBAR_BTN,
                theme
                    .secondary_button()
                    .width(Length::Fill(1))
                    .height(Length::Px(ctrl_btn_h))
                    .text(TextRef::Static("Snack")),
            )
        },
    )
}

fn build_forms_page(
    sc: &mut Children<'_, '_>,
    model: &ShowcaseModel,
    theme: Theme,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    sc.output(
        KEY_TEXT_FIELD,
        liuli_widgets::ime::text_box_props(&theme),
        values,
        &EDITOR,
    )?;

    let mut slider = theme.slider(0).range(0, 100, 5);
    if model.system != DesignSystem::Mono {
        slider.height = Length::Px(32);
    }
    let output = if slider.parts.has_painter() {
        &PAINTED_SLIDER
    } else {
        &SLIDER
    };
    sc.output(KEY_SLIDER, slider, values, output)?;

    sc.row(
        Key(64),
        NodeProps {
            width: Length::Fill(1),
            gap: if model.system == DesignSystem::Mono {
                6
            } else {
                10
            },
            ..NodeProps::new()
        },
        |row| {
            let mut toggle = theme.toggle(false);
            if model.system != DesignSystem::Mono {
                let min_tgl_h = liuli_widgets::font_min_line_height(model.font).saturating_add(6);
                toggle = toggle
                    .width(Length::Px(56))
                    .height(Length::Px(u32::from(30u16.max(min_tgl_h))));
            }
            let output = if toggle.parts.has_painter() {
                &PAINTED_TOGGLE
            } else {
                &TOGGLE
            };
            row.output(KEY_TOGGLE, toggle, values, output)?;
            let min_chip_h = liuli_widgets::font_min_line_height(model.font).saturating_add(6);
            let chip_props = NodeProps {
                width: Length::Fill(1),
                height: Length::Px(u32::from(
                    if model.system == DesignSystem::Mono {
                        24
                    } else {
                        32
                    }
                    .max(min_chip_h),
                )),
                radius: if model.system == DesignSystem::Md3 {
                    10
                } else {
                    theme.shape.radius_md
                },
                border_color: Some(theme.border),
                border_width: if model.system == DesignSystem::Mono {
                    1
                } else {
                    0
                },
                parts: if model.system == DesignSystem::Mono {
                    theme.parts.resolve(liuli_widgets::WidgetClass::BUTTON)
                } else {
                    WidgetPartStyle::ZERO
                },
                font: model.font,
                text: TextRef::Static("Morph Check"),
                focusable: true,
                clickable: true,
                ..NodeProps::new()
            }
            .state_motion_channels(
                StateMotionMask::PRESSED.union(StateMotionMask::CHECKED),
                160,
                Easing::EaseOutCubic,
            );
            row.leaf(KEY_CHIP_CHECK, NodeKind::Button, chip_props)?;
            row.bind_output(KEY_CHIP_CHECK, values, &FORM_CHIP)?;
            if model.system == DesignSystem::Md3 {
                row.style_parts(KEY_CHIP_CHECK, md3::morph_chip_parts())?;
            }
            Ok(())
        },
    )
}

fn build_detail_page(
    wrap: &mut Children<'_, '_>,
    model: &ShowcaseModel,
    theme: Theme,
    interactive: bool,
) -> Result<(), BuildError> {
    let (container_key, inner_key, back_key) = if interactive {
        (
            KEY_DETAIL_CONTAINER,
            KEY_DETAIL_INNER_BTN,
            KEY_DETAIL_BACK_BTN,
        )
    } else {
        (
            KEY_DETAIL_EXIT_CONTAINER,
            KEY_DETAIL_EXIT_INNER_BTN,
            KEY_DETAIL_EXIT_BACK_BTN,
        )
    };
    let min_h = liuli_widgets::font_min_line_height(model.font).saturating_add(10);
    let container_props = NodeProps {
        width: Length::Fill(1),
        height: Length::Fill(1),
        padding: EdgeInsets::all(10),
        gap: 10,
        bg: Some(theme.surface),
        enabled: interactive,
        smooth_corners: theme.shape.smooth_corners,
        ..NodeProps::new()
    };
    let container_props = if interactive {
        container_props.pointer_capture(PointerCaptureMode::LockX)
    } else {
        container_props
    };
    wrap.container(container_key, NodeKind::Column, container_props, |detail| {
        detail.button(
            inner_key,
            Props::new()
                .width(Length::Px(148))
                .height(Length::Px(u32::from(38u16.max(min_h))))
                .radius(theme.shape.radius_md)
                .smooth_corners(theme.shape.smooth_corners)
                .fg(theme.on_accent)
                .font(model.font)
                .text(TextRef::Static("Edge Zone Tap"))
                .enabled(interactive)
                .focusable(interactive)
                .clickable(interactive)
                .bg(theme.accent),
        )?;
        detail.button(
            back_key,
            theme
                .secondary_button()
                .width(Length::Px(120))
                .height(Length::Px(u32::from(34u16.max(min_h))))
                .text(TextRef::Static("Back Overview"))
                .enabled(interactive)
                .focusable(interactive)
                .clickable(interactive),
        )
    })?;
    model.swipe_back.attach(wrap, container_key, interactive)
}

fn build_bottom_bar(
    shell: &mut Children<'_, '_>,
    model: &ShowcaseModel,
    theme: Theme,
) -> Result<(), BuildError> {
    let bar_bg = match model.system {
        DesignSystem::Md2 => {
            if model.variant.is_dark() {
                md2::dark_elevation_surface(6)
            } else {
                md2::PURPLE_600
            }
        }
        DesignSystem::Md3 => {
            md3::Md3Scheme::from_seed(model.md3_seed(), model.variant).surface_container
        }
        _ => theme.surface,
    };
    let label_col = if model.system == DesignSystem::Md2 && !model.variant.is_dark() {
        rgb8(255, 255, 255)
    } else {
        theme.text_muted
    };
    let bar_h = liuli_widgets::font_min_line_height(model.font)
        .saturating_add(10)
        .max(40);
    shell.row(
        KEY_BOTTOM_BAR,
        NodeProps {
            width: Length::Fill(1),
            height: Length::Px(u32::from(bar_h)),
            padding: EdgeInsets::symmetric(10, 4),
            bg: Some(bar_bg),
            align_cross: Align::Center,
            ..NodeProps::new()
        },
        |row| {
            row.label(
                KEY_BOTTOM_STATUS,
                Props::new()
                    .text(TextRef::Static(crate::design_system_name(model.system)))
                    .fg(label_col)
                    .font(model.font),
            )
        },
    )?;
    match model.system {
        DesignSystem::Md2 => {
            shell.decorate(KEY_BOTTOM_BAR, md2::notched_bar_surface(model.variant))?
        }
        DesignSystem::Ios => {
            shell.decorate(KEY_BOTTOM_BAR, ios::vibrant_bar_surface(model.variant))?;
            shell.style_parts(KEY_BOTTOM_BAR, ios::vibrant_bar_parts())?;
        }
        _ => {}
    }
    Ok(())
}
