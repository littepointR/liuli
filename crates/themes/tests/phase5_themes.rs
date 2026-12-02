use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_themes::{DesignSystem, ThemeVariant, build_theme, fluent, ios, md1, md2, md3};
#[cfg(feature = "surfaces")]
use liuli_widgets::{BottomSheet, SwipeBack, apply_modal_backdrop_scale};
use liuli_widgets::{
    ButtonVariant, FixedTextEditor, Motion, Style, SurfaceSpec, Theme, WidgetClass, paint_text_box,
    rgb8, text_box_with_focus,
};

const SETTINGS_LF4: &[u8] = include_bytes!("../../../apps/settings/assets/settings.lf4");

fn font_set() -> FontSet<'static> {
    let f = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    FontSet::new(f, f)
}

#[test]
fn all_six_design_systems_define_parts_tokens_and_motion_gates() {
    for sys in DesignSystem::ALL {
        for variant in [ThemeVariant::Light, ThemeVariant::Dark] {
            let t = build_theme(sys, variant, md3::SEED_PRESETS[0].1, FontId::Body16);
            let tab = t.parts.resolve(WidgetClass::TAB);
            let input = t.parts.resolve(WidgetClass::TEXT_INPUT);
            assert!(
                !tab.is_empty(),
                "{sys:?} {variant:?} must configure non-empty WidgetClass::TAB parts"
            );
            assert!(
                !input.is_empty() && input.has_painter(),
                "{sys:?} {variant:?} must configure painter-backed WidgetClass::TEXT_INPUT parts"
            );
            if sys != DesignSystem::Ios {
                assert!(
                    t.parts.resolve(WidgetClass::BUTTON).has_painter(),
                    "{sys:?} {variant:?} must configure custom button painter"
                );
            }

            // High-contrast overlay ink on solid & outline/ghost buttons.
            let primary = t.button(ButtonVariant::Primary);
            let danger = t.button(ButtonVariant::Danger);
            let outline = t.button(ButtonVariant::Outline);
            let ghost = t.button(ButtonVariant::Ghost);
            assert_eq!(primary.overlay_color, t.on_accent);
            assert_eq!(danger.overlay_color, t.colors.on_danger);
            assert_ne!(outline.overlay_color, outline.bg.unwrap_or(t.surface));
            assert_ne!(ghost.overlay_color, t.surface);
        }
    }

    // Deref<Target = ColorScheme> + locked scalar metrics + preserved reduced motion.
    let base = md1::theme(ThemeVariant::Dark, FontId::Body16);
    assert_eq!(base.background, base.colors.background);
    assert_eq!(base.surface, base.colors.surface);
    assert_eq!(base.accent, base.colors.accent);
    assert_eq!(base.is_dark, base.colors.is_dark);

    let resized = base.with_radius(14).with_font(FontId::Small12);
    assert_eq!(resized.radius(), 14);
    assert_eq!(resized.shape.radius_md, 14);
    assert_eq!(resized.control().radius, 14);
    assert_eq!(resized.font(), FontId::Small12);

    let custom_via_style = Theme::DARK.with(Style {
        spacing: Some(9),
        control_height: Some(36),
        radius: Some(11),
        ..Style::default()
    });
    assert_eq!(custom_via_style.spacing(), 9);
    assert_eq!(custom_via_style.control_height(), 36);
    assert_eq!(custom_via_style.radius(), 11);

    let reduced = Theme::DARK.with_reduced_motion(true).with_motion(Motion {
        state_ms: 180,
        ..Motion::STANDARD
    });
    assert!(reduced.motion.reduced);
    assert!(!reduced.with_reduced_motion(false).motion.reduced);
}

#[test]
fn md1_dual_ambient_shadows_and_ios_smooth_corners() {
    let md1_dark = md1::theme(ThemeVariant::Dark, FontId::Body16);
    let raised = md1_dark.resolve_surface(SurfaceSpec::RAISED, md1_dark.card());
    assert!(raised.effect.shadow.is_some());
    assert!(
        raised.effect.ambient_shadow.is_some(),
        "md1 raised surface must emit both key and ambient shadows"
    );

    let ios_light = ios::theme(ThemeVariant::Light, FontId::Body16);
    assert!(ios_light.shape.smooth_corners);
    assert!(ios_light.control().smooth_corners);
    assert!(ios_light.card().smooth_corners);
}

struct FluentProbeApp;

impl App for FluentProbeApp {
    type Model = (Theme, bool);
    type Msg = bool;

    fn update(m: &mut Self::Model, msg: bool, _: InstantMs) -> Change {
        m.1 = msg;
        Change::View
    }

    fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
        None
    }

    fn view((theme, use_nav_class): &Self::Model) -> impl Scene {
        let theme = *theme;
        let use_nav_class = *use_nav_class;
        layout(
            Key(1),
            NodeProps::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(theme.background),
            move |ui| {
                ui.column(
                    Key(100),
                    NodeProps::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .gap(4),
                    |col| {
                        // Key(99): initial focus sink so Key(2) Ghost button paints without focus ring.
                        col.button(
                            Key(99),
                            NodeProps {
                                text: TextRef::Static("Focus"),
                                width: Length::Px(40),
                                height: Length::Px(16),
                                ..theme.button(ButtonVariant::Surface)
                            },
                        )?;
                        // Key(2): Ghost button (`bg == None`) in Dark mode must not draw white top bevel.
                        col.button(
                            Key(2),
                            NodeProps {
                                text: TextRef::Static("Ghost"),
                                width: Length::Px(120),
                                height: Length::Px(36),
                                ..theme.button(ButtonVariant::Ghost)
                            },
                        )?;
                        // Key(3): Checked start-aligned Secondary button (NOT a NAV_ITEM).
                        let mut item_props = NodeProps {
                            text: TextRef::Static("Option"),
                            width: Length::Px(140),
                            height: Length::Px(36),
                            text_align: TextAlign::Start,
                            checked: true,
                            ..theme.button(ButtonVariant::Secondary)
                        };
                        if use_nav_class {
                            item_props.parts = theme.parts.resolve(WidgetClass::NAV_ITEM);
                        }
                        col.button(Key(3), item_props)
                    },
                )
            },
        )
    }
}

#[test]
fn fluent_drops_bevel_on_ghost_and_requires_nav_item_class_for_pill() {
    let theme = fluent::theme(ThemeVariant::Dark, FontId::Body16);
    assert_eq!(theme.interaction.proximity_radius, 72);

    let mut storage = Storage::new();
    let mut app = AppSession::<FluentProbeApp>::new(
        &mut storage,
        (theme, false),
        font_set(),
        Size::new(200, 140),
        InstantMs(0),
        true,
    )
    .unwrap();

    let tree = app.engine().active_tree();
    let ghost_r = tree.node_by_key(Key(2)).unwrap().layout_rect;
    let sec_r = tree.node_by_key(Key(3)).unwrap().layout_rect;

    // Top border middle pixel of Dark Ghost button must match background (no white raised bevel).
    let bg_px = app.screen().pixel(190, 130);
    let ghost_top_px = app
        .screen()
        .pixel((ghost_r.x + ghost_r.w as i32 / 2) as u32, ghost_r.y as u32);
    assert_eq!(ghost_top_px, bg_px);

    // Checked start-aligned normal Secondary button must NOT draw the 3px Fluent nav pill.
    let pill_x = (sec_r.x + 3) as u32;
    let pill_y = (sec_r.y + sec_r.h as i32 / 2) as u32;
    let before_nav_class = app.screen().pixel(pill_x, pill_y);
    assert_ne!(before_nav_class, rgb565_to_u16(theme.accent));

    // Applying explicit WidgetClass::NAV_ITEM draws Fluent's vertical accent pill.
    app.message(InstantMs(10), true, true).unwrap();
    let after_nav_class = app.screen().pixel(pill_x, pill_y);
    assert_eq!(after_nav_class, rgb565_to_u16(theme.accent));
}

struct InputProbeApp;

impl App for InputProbeApp {
    type Model = (Theme, FixedTextEditor<32>, bool);
    type Msg = ();

    fn update(_: &mut Self::Model, _: (), _: InstantMs) -> Change {
        Change::Unchanged
    }

    fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
        None
    }

    fn accepts_text(_: &Self::Model, key: Key) -> bool {
        key == Key(10)
    }

    fn paint_model(
        (_, editor, focused): &Self::Model,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if key == Key(10) {
            let mut st = canvas.state;
            st.focused |= *focused;
            return paint_text_box(editor, props, st, canvas);
        }
        Ok(())
    }

    fn view((theme, editor, focused): &Self::Model) -> impl Scene {
        let theme = *theme;
        let focused = *focused;
        layout(
            Key(1),
            NodeProps::new()
                .size(Length::Fill(1), Length::Fill(1))
                .padding(EdgeInsets::all(8))
                .bg(theme.background),
            move |ui| text_box_with_focus(ui, Key(10), editor, "Label", focused, theme),
        )
    }
}

#[test]
fn md1_and_md2_text_boxes_paint_clean_without_fake_label_bars_or_double_borders() {
    // MD1 focused text_box: underline at bottom edge, NO fake 2px bar at top, NO left 4-sided stroke.
    let md1_light = md1::theme(ThemeVariant::Light, FontId::Body16);
    let mut storage = Storage::new();
    let app_md1 = AppSession::<InputProbeApp>::new(
        &mut storage,
        (md1_light, FixedTextEditor::from_text("Hi"), true),
        font_set(),
        Size::new(200, 80),
        InstantMs(0),
        true,
    )
    .unwrap();
    let r1 = app_md1
        .engine()
        .active_tree()
        .node_by_key(Key(10))
        .unwrap()
        .layout_rect;
    let mut app_md1 = app_md1;
    let cx = r1.x + r1.w as i32 / 2;
    let cy = r1.y + r1.h as i32 / 2;
    app_md1
        .step(
            InstantMs(5),
            Some(RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(cx, cy),
            }),
            true,
        )
        .unwrap();
    app_md1
        .step(
            InstantMs(10),
            Some(RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(cx, cy),
            }),
            true,
        )
        .unwrap();

    let fill_px = app_md1
        .screen()
        .pixel((r1.x + r1.w as i32 - 8) as u32, (r1.y + 8) as u32);
    // No fake 2px accent bar near top-left (y + 2)
    assert_eq!(
        app_md1
            .screen()
            .pixel((r1.x + 12) as u32, (r1.y + 2) as u32),
        fill_px
    );
    // No 4-sided border fighting MD1 underline along left edge
    assert_eq!(
        app_md1
            .screen()
            .pixel(r1.x as u32, (r1.y + r1.h as i32 / 2) as u32),
        fill_px
    );
    // Bottom underline IS painted in focus accent color
    assert_eq!(
        app_md1.screen().pixel(
            (r1.x + r1.w as i32 / 2) as u32,
            (r1.y + r1.h as i32 - 1) as u32
        ),
        rgb565_to_u16(md1_light.accent)
    );

    // MD2 focused text_box: clean rounded outline, NO carved top notch bar.
    let md2_light = md2::theme(ThemeVariant::Light, FontId::Body16);
    let mut storage2 = Storage::new();
    let mut app_md2 = AppSession::<InputProbeApp>::new(
        &mut storage2,
        (md2_light, FixedTextEditor::from_text("Outline"), true),
        font_set(),
        Size::new(200, 80),
        InstantMs(0),
        true,
    )
    .unwrap();
    let r2 = app_md2
        .engine()
        .active_tree()
        .node_by_key(Key(10))
        .unwrap()
        .layout_rect;
    let cx2 = r2.x + r2.w as i32 / 2;
    let cy2 = r2.y + r2.h as i32 / 2;
    app_md2
        .step(
            InstantMs(5),
            Some(RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(cx2, cy2),
            }),
            true,
        )
        .unwrap();
    app_md2
        .step(
            InstantMs(10),
            Some(RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(cx2, cy2),
            }),
            true,
        )
        .unwrap();
    let top_stroke = app_md2.screen().pixel((r2.x + 20) as u32, r2.y as u32);
    let top_mid_stroke = app_md2
        .screen()
        .pixel((r2.x + r2.w as i32 / 2) as u32, r2.y as u32);
    assert_eq!(top_stroke, rgb565_to_u16(md2_light.accent));
    assert_eq!(top_stroke, top_mid_stroke);
}

#[cfg(feature = "surfaces")]
#[derive(Clone, Copy)]
struct BackdropSwipeModel {
    sheet: BottomSheet<2>,
    swipe: SwipeBack,
    rtl: bool,
    popped: bool,
}

#[cfg(feature = "surfaces")]
#[derive(Debug)]
enum BackdropSwipeMsg {
    OpenSheet,
    SheetAction(UiAction),
    DetailPtr(PointerEvent),
}

#[cfg(feature = "surfaces")]
struct BackdropSwipeApp;

#[cfg(feature = "surfaces")]
impl App for BackdropSwipeApp {
    type Model = BackdropSwipeModel;
    type Msg = BackdropSwipeMsg;

    fn animations(model: &mut Self::Model, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
        bind(Key(10), &mut model.swipe);
        bind(Key(20), &mut model.sheet);
    }

    fn update(model: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
        match msg {
            BackdropSwipeMsg::OpenSheet => {
                model.sheet.open_detent(1, now);
                Change::View
            }
            BackdropSwipeMsg::SheetAction(act) => {
                model.sheet.handle_action_with_base(Key(20), act, now)
            }
            BackdropSwipeMsg::DetailPtr(ev) => {
                let (popped, ch) = model.swipe.handle_pointer(ev, now);
                if popped {
                    model.popped = true;
                }
                ch
            }
        }
    }

    fn on_action(_: &Self::Model, event: UiAction) -> Option<Self::Msg> {
        Some(BackdropSwipeMsg::SheetAction(event))
    }

    fn on_pointer(_: &Self::Model, key: Key, ev: PointerEvent) -> Option<Self::Msg> {
        (key == Key(10)).then_some(BackdropSwipeMsg::DetailPtr(ev))
    }

    fn view(model: &Self::Model) -> impl Scene {
        let theme = ios::theme(ThemeVariant::Light, FontId::Body16);
        let sheet = model.sheet;
        let swipe = model.swipe;
        layout(
            Key(1),
            NodeProps::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(rgb8(0, 0, 0)),
            move |root| {
                root.stack(
                    Key(2),
                    NodeProps::new().size(Length::Fill(1), Length::Fill(1)),
                    |st| {
                        st.column(
                            Key(3),
                            NodeProps::new()
                                .size(Length::Fill(1), Length::Fill(1))
                                .bg(theme.background),
                            |col| {
                                col.column(
                                    Key(10),
                                    NodeProps::new()
                                        .size(Length::Fill(1), Length::Fill(1))
                                        .pointer_capture(PointerCaptureMode::LockX),
                                    |detail| {
                                        detail.button(
                                            Key(11),
                                            theme.primary_button().text(TextRef::Static("Inner")),
                                        )
                                    },
                                )?;
                                swipe.attach(col, Key(10), true)
                            },
                        )?;
                        sheet.apply_backdrop_scale(st, Key(3))?;
                        let _ = apply_modal_backdrop_scale;
                        sheet.view_with_base(st, Key(20), 240, theme, |body| {
                            body.label(Key(25), NodeProps::new().text(TextRef::Static("Sheet")))
                        })
                    },
                )
            },
        )
    }
}

#[cfg(feature = "surfaces")]
#[test]
fn swipe_back_rtl_and_bottom_sheet_backdrop_scale() {
    let mut sheet = BottomSheet::new([0, 200], OverlayPolicy::Modal).with_backdrop_scale(920);
    assert_eq!(sheet.backdrop_scale_permille(), 1000);
    sheet.open_detent(1, InstantMs(0));
    sheet.apply_motion(
        Motion {
            reduced: true,
            ..Motion::STANDARD
        },
        InstantMs(1),
    );
    sheet.open_detent(1, InstantMs(2));
    assert_eq!(sheet.backdrop_scale_permille(), 920);

    let mut storage = Storage::new();
    let mut model = BackdropSwipeModel {
        sheet: BottomSheet::new([0, 200], OverlayPolicy::Modal).with_backdrop_scale(920),
        swipe: SwipeBack::new(),
        rtl: true,
        popped: false,
    };
    model.swipe.set_rtl(model.rtl);
    let mut app = AppSession::<BackdropSwipeApp>::new(
        &mut storage,
        model,
        font_set(),
        Size::new(240, 320),
        InstantMs(0),
        true,
    )
    .unwrap();
    app.engine_mut().set_layer_budget(1024 * 1024).unwrap();

    // Incomplete RTL right-edge swipe rebounds cleanly without popping.
    app.step(
        InstantMs(10),
        Some(RawInput::PointerDown {
            id: PointerId(1),
            pos: Point::new(236, 40),
        }),
        true,
    )
    .unwrap();
    app.step(
        InstantMs(20),
        Some(RawInput::PointerMove {
            id: PointerId(1),
            pos: Point::new(220, 40),
        }),
        true,
    )
    .unwrap();
    assert!(app.engine().model().swipe.offset_permille() < 0);
    app.step(
        InstantMs(30),
        Some(RawInput::PointerUp {
            id: PointerId(1),
            pos: Point::new(220, 40),
        }),
        true,
    )
    .unwrap();
    assert!(!app.engine().model().popped);
    assert!(app.engine().model().swipe.is_settling());
    for t in (40..=500).step_by(16) {
        app.step(InstantMs(t), None, true).unwrap();
    }

    // Sufficient RTL inward drag (`-76px` on 240px width > 180‰) pops cleanly.
    app.step(
        InstantMs(520),
        Some(RawInput::PointerDown {
            id: PointerId(2),
            pos: Point::new(236, 40),
        }),
        true,
    )
    .unwrap();
    app.step(
        InstantMs(536),
        Some(RawInput::PointerMove {
            id: PointerId(2),
            pos: Point::new(200, 40),
        }),
        true,
    )
    .unwrap();
    app.step(
        InstantMs(552),
        Some(RawInput::PointerUp {
            id: PointerId(2),
            pos: Point::new(160, 40),
        }),
        true,
    )
    .unwrap();
    assert!(app.engine().model().popped);

    // Open modal sheet with backdrop scale -> background root shrinks to 920‰ revealing black corners.
    app.message(InstantMs(570), BackdropSwipeMsg::OpenSheet, true)
        .unwrap();
    for t in [590, 650, 780, 950] {
        app.step(InstantMs(t), None, true).unwrap();
    }
    assert!(app.engine().model().sheet.open);
    assert_eq!(app.screen().pixel(1, 1), 0);
}

#[test]
fn r1_all_six_design_systems_scrim_toggle_contrast_ios_tab_and_rules_contracts() {
    fn rel_luminance(c: Rgb565) -> f64 {
        let (r8, g8, b8) = liuli_themes::rgb565_to_rgb8(c);
        fn chan(v: u8) -> f64 {
            let x = f64::from(v) / 255.0;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * chan(r8) + 0.7152 * chan(g8) + 0.0722 * chan(b8)
    }
    fn contrast_ratio(a: Rgb565, b: Rgb565) -> f64 {
        let la = rel_luminance(a);
        let lb = rel_luminance(b);
        let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    assert_eq!(md2::LIGHT_COLORS.focus, md2::TEAL_700);

    for sys in DesignSystem::ALL {
        for variant in [ThemeVariant::Light, ThemeVariant::Dark] {
            let t = build_theme(sys, variant, md3::SEED_PRESETS[0].1, FontId::Body16);

            // 1. ColorScheme.overlay is a true dark scrim/shadow on chromatic themes (not white washout).
            if sys != DesignSystem::Mono {
                assert!(
                    rel_luminance(t.overlay) < 0.05,
                    "{sys:?} {variant:?} overlay scrim must stay dark, got {:?} (L={:.3})",
                    t.overlay,
                    rel_luminance(t.overlay)
                );
                assert!(
                    t.interaction.ink_color.is_some(),
                    "{sys:?} {variant:?} must configure InteractionStyle.ink_color"
                );
            }

            // 2. Toggle achieves >= 3:1 knob-to-track contrast (or 1-bit border contrast in Mono) in both On and Off states.
            let t_off = t.toggle(false);
            let t_on = t.toggle(true);
            let knob = t_off.parts.knob_color().unwrap_or(t_off.fg);
            let track_off = t_off
                .parts
                .track_color()
                .or(t_off.bg)
                .unwrap_or(t.surface_alt);
            let track_on = t_on
                .parts
                .indicator_color()
                .or_else(|| t_on.parts.checked_bg())
                .unwrap_or(t_on.accent);
            let cr_off = if sys == DesignSystem::Mono {
                contrast_ratio(
                    knob,
                    t_off
                        .parts
                        .knob_border_color()
                        .or(t_off.border_color)
                        .unwrap_or(t.text),
                )
            } else {
                contrast_ratio(knob, track_off)
            };
            let cr_on = contrast_ratio(knob, track_on);
            assert!(
                cr_off >= 3.0 && cr_on >= 3.0,
                "{sys:?} {variant:?} Toggle contrast < 3:1 (off={cr_off:.2}, on={cr_on:.2})"
            );

            // 3. Outline button always has border_width >= 1.
            assert!(
                t.button(ButtonVariant::Outline).border_width >= 1,
                "{sys:?} {variant:?} outline_button missing border"
            );

            // 4. NAV_ITEM and MENU_ITEM rules present across all 6 systems.
            assert!(
                !t.parts.resolve(WidgetClass::NAV_ITEM).is_empty(),
                "{sys:?} {variant:?} missing NAV_ITEM parts"
            );
            assert!(
                !t.parts.resolve(WidgetClass::MENU_ITEM).is_empty(),
                "{sys:?} {variant:?} missing MENU_ITEM parts"
            );

            // 5. Accurate StyleSource schema name (never generic DEFAULT).
            let src_name = t.source.theme;
            assert!(
                src_name != "Theme::DARK" && src_name != "Theme::LIGHT",
                "{sys:?} {variant:?} has stale StyleSource name {src_name}"
            );
        }
    }

    // MD1/MD2/MD3 disable glass_blur; iOS Light/Dark tab pill & text contrast >= 4.5:1
    for variant in [ThemeVariant::Light, ThemeVariant::Dark] {
        assert!(!md1::theme(variant, FontId::Body16).effects.glass_blur);
        assert!(!md2::theme(variant, FontId::Body16).effects.glass_blur);
        assert!(
            !md3::theme(md3::SEED_PRESETS[0].1, variant, FontId::Body16)
                .effects
                .glass_blur
        );

        let ios_t = ios::theme(variant, FontId::Body16);
        let tab_p = ios_t.parts.resolve(WidgetClass::TAB);
        assert_eq!(tab_p.indicator_layout().shape, IndicatorShape::Fill);
        assert_eq!(tab_p.indicator_layout().thickness, 0);
        assert!(
            contrast_ratio(ios_t.text, tab_p.indicator_color().unwrap()) >= 4.5,
            "iOS {variant:?} active tab label contrast < 4.5:1"
        );
        assert!(
            contrast_ratio(ios_t.text, tab_p.track_color().unwrap()) >= 4.5,
            "iOS {variant:?} inactive tab label contrast < 4.5:1"
        );
    }
}

#[test]
fn r2_themes_regressions_toggle_override_md3_emerald_dark_knob_and_showcase() {
    use liuli_widgets::contrast_ratio_x10;

    // 1. All 5 design systems place TOGGLE in ComponentParts::toggle so map_parts().with_toggle() overrides cleanly.
    let custom_knob = rgb8(255, 0, 0);
    for sys in [
        DesignSystem::Md1,
        DesignSystem::Md2,
        DesignSystem::Md3,
        DesignSystem::Ios,
        DesignSystem::Fluent,
    ] {
        for variant in [ThemeVariant::Light, ThemeVariant::Dark] {
            let t = build_theme(sys, variant, md3::SEED_PRESETS[0].1, FontId::Body16)
                .map_parts(|p| p.with_toggle(WidgetPartStyle::new().with_knob_color(custom_knob)));
            assert_eq!(
                t.toggle(true).parts.knob_color(),
                Some(custom_knob),
                "{sys:?} {variant:?} must allow map_parts().with_toggle() override"
            );
        }
    }

    // 2. All MD3 SEED_PRESETS (including Emerald Light) meet WCAG AA accent/on_accent >= 4.5:1 and accent/surface >= 3.0:1,
    //    and Dark mode slider knob fill uses bright primary (>= 4.5:1 vs surface).
    for (name, seed) in md3::SEED_PRESETS {
        let light = md3::theme(seed, ThemeVariant::Light, FontId::Body16);
        assert!(
            contrast_ratio_x10(light.accent, light.on_accent) >= 45,
            "MD3 {name} Light on_accent contrast {} < 45",
            contrast_ratio_x10(light.accent, light.on_accent)
        );
        assert!(
            contrast_ratio_x10(light.accent, light.surface) >= 30,
            "MD3 {name} Light accent-on-surface contrast {} < 30",
            contrast_ratio_x10(light.accent, light.surface)
        );
        let dark = md3::theme(seed, ThemeVariant::Dark, FontId::Body16);
        assert!(
            contrast_ratio_x10(dark.slider(50).fg, dark.surface) >= 45,
            "MD3 {name} Dark slider knob contrast {} < 45",
            contrast_ratio_x10(dark.slider(50).fg, dark.surface)
        );
        let dark_slider = dark.slider(50);
        let knob_border = dark_slider
            .parts
            .knob_border_color()
            .expect("MD3 dark slider sets high-contrast knob border");
        assert!(
            contrast_ratio_x10(knob_border, dark_slider.fg) >= 30
                && contrast_ratio_x10(knob_border, dark_slider.accent) >= 30,
            "MD3 {name} Dark slider knob border contrast insufficient"
        );
    }

    // 3. ShowcaseModel regressions: ShowcasePage::Detail scene::capacity, Mono Dark snackbar OK contrast,
    //    Display28 button height >= line height, Md2 cut-button ripple painter, KEY_SLIDER geometry.
    #[cfg(feature = "showcase")]
    {
        use liuli_themes::showcase::{
            KEY_HEADER, KEY_OPEN_SHEET_BTN, KEY_PRIMARY_BTN, KEY_SEED_BTN, KEY_SLIDER,
            KEY_SNACKBAR_CLOSE, KEY_SUB_BAR, ShowcaseModel, ShowcasePage, ThemeShowcaseApp,
        };

        let mut m = ShowcaseModel::new(Size::new(800, 480), FontId::Display28);
        m.page = ShowcasePage::Detail;
        liuli::scene::capacity::<ThemeShowcaseApp>(&m)
            .expect("ShowcasePage::Detail capacity must never fail with DuplicateKey");

        let mut storage = Storage::new();
        let mut mono_m = ShowcaseModel::new(Size::new(800, 480), FontId::Body16);
        mono_m.system = DesignSystem::Mono;
        mono_m.variant = ThemeVariant::Dark;
        mono_m.snackbar_open = true;
        let mono_s = AppSession::<ThemeShowcaseApp>::new(
            &mut storage,
            mono_m,
            font_set(),
            Size::new(800, 480),
            InstantMs(0),
            false,
        )
        .unwrap();
        let ok_fg = mono_s
            .engine()
            .active_tree()
            .node_by_key(KEY_SNACKBAR_CLOSE)
            .unwrap()
            .props
            .fg;
        assert!(
            contrast_ratio_x10(ok_fg, rgb8(50, 50, 52)) >= 45,
            "Mono Dark snackbar OK contrast {} < 45",
            contrast_ratio_x10(ok_fg, rgb8(50, 50, 52))
        );

        let mut d28_m = ShowcaseModel::new(Size::new(800, 480), FontId::Display28);
        d28_m.system = DesignSystem::Md3;
        let d28_s = AppSession::<ThemeShowcaseApp>::new(
            &mut storage,
            d28_m,
            font_set(),
            Size::new(800, 480),
            InstantMs(0),
            false,
        )
        .unwrap();
        let tree = d28_s.engine().active_tree();
        for k in [KEY_HEADER, KEY_SUB_BAR, KEY_SEED_BTN, KEY_OPEN_SHEET_BTN] {
            let h = tree.node_by_key(k).unwrap().layout_rect.h;
            assert!(h >= 34, "Display28 node {:?} too short: h={h}", k);
        }

        let mut md2_m = ShowcaseModel::new(Size::new(800, 480), FontId::Body16);
        md2_m.system = DesignSystem::Md2;
        md2_m.page = ShowcasePage::Forms;
        let md2_forms = AppSession::<ThemeShowcaseApp>::new(
            &mut storage,
            md2_m,
            font_set(),
            Size::new(800, 480),
            InstantMs(0),
            false,
        )
        .unwrap();
        let sl_props = &md2_forms
            .engine()
            .active_tree()
            .node_by_key(KEY_SLIDER)
            .unwrap()
            .props;
        assert!(sl_props.geometry.is_some());
        assert!(!sl_props.input_spec().repeatable);

        md2_m.page = ShowcasePage::Overview;
        let md2_over = AppSession::<ThemeShowcaseApp>::new(
            &mut storage,
            md2_m,
            font_set(),
            Size::new(800, 480),
            InstantMs(0),
            false,
        )
        .unwrap();
        let pri_key = md2_over
            .engine()
            .active_tree()
            .node_by_key(KEY_PRIMARY_BTN)
            .unwrap()
            .key;
        assert!(
            md2_over
                .engine()
                .active_tree()
                .part_style(pri_key)
                .has_painter()
        );
    }
}

#[test]
fn r4_ticked_slider_honors_md3_dark_parts_and_badge_button_contrasts() {
    use liuli_themes::md3;
    use liuli_widgets::{badge_button, contrast_ratio_x10, ticked_slider};

    struct ControlsApp {
        theme: Theme,
        badge_bg: Rgb565,
    }
    impl App for ControlsApp {
        type Model = ControlsApp;
        type Msg = ();
        fn update(_: &mut Self::Model, _: Self::Msg, _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
            None
        }
        fn view(m: &Self::Model) -> impl Scene {
            let t = m.theme;
            let badge_bg = m.badge_bg;
            layout(
                Key(1),
                NodeProps::new()
                    .width(Length::Px(240))
                    .height(Length::Px(120))
                    .bg(t.background),
                move |ui| {
                    ticked_slider(ui, Key(10), 0..=100, 50, 10, 5, t)?;
                    badge_button(
                        ui,
                        [Key(20), Key(21), Key(22)],
                        TextRef::Static("Alerts"),
                        TextRef::Static("9"),
                        badge_bg,
                        t,
                    )
                },
            )
        }
    }

    let fonts = FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).unwrap());
    let dark_md3 = md3::theme(md3::SEED_PRESETS[0].1, ThemeVariant::Dark, FontId::Body16);
    let mut storage = Storage::new();
    let sess_dark = AppSession::<ControlsApp>::new(
        &mut storage,
        ControlsApp {
            theme: dark_md3,
            badge_bg: dark_md3.colors.success,
        },
        fonts,
        Size::new(240, 120),
        InstantMs(0),
        true,
    )
    .unwrap();
    let tree_d = sess_dark.engine().active_tree();
    let slider_n = tree_d.node_by_key(Key(10)).unwrap();
    let knob_r = Rect::new(
        slider_n.layout_rect.x + slider_n.layout_rect.w as i32 / 2 - 8,
        slider_n.layout_rect.y,
        16,
        slider_n.layout_rect.h,
    );
    let on_pri = md3::Md3Scheme::from_seed(md3::SEED_PRESETS[0].1, ThemeVariant::Dark).on_primary;
    let on_pri_u16 = liuli::core::geometry::rgb565_to_u16(on_pri);
    let mut has_border_px = false;
    for y in knob_r.y..(knob_r.y + knob_r.h as i32) {
        for x in knob_r.x..(knob_r.x + knob_r.w as i32) {
            if sess_dark.screen().pixel(x as u32, y as u32) == on_pri_u16 {
                has_border_px = true;
            }
        }
    }
    assert!(
        has_border_px,
        "ticked_slider under MD3 Dark must render contrasting on_primary knob border"
    );
    let badge_d = tree_d.node_by_key(Key(22)).unwrap().props;
    assert!(
        contrast_ratio_x10(badge_d.fg, badge_d.bg().unwrap()) >= 35,
        "badge_button under MD3 Dark on success badge must preserve >= 3.5:1 contrast"
    );

    let light = Theme::LIGHT;
    let mut storage_l = Storage::new();
    let sess_light = AppSession::<ControlsApp>::new(
        &mut storage_l,
        ControlsApp {
            theme: light,
            badge_bg: light.colors.warning,
        },
        fonts,
        Size::new(240, 120),
        InstantMs(0),
        false,
    )
    .unwrap();
    let badge_l = sess_light
        .engine()
        .active_tree()
        .node_by_key(Key(22))
        .unwrap()
        .props;
    assert!(
        contrast_ratio_x10(badge_l.fg, badge_l.bg().unwrap()) >= 35,
        "badge_button on Theme::LIGHT warning must preserve >= 3.5:1 contrast"
    );
}

#[test]
fn r5_md3_contrast_floors_and_tonal_hierarchy_across_seeds() {
    use liuli_widgets::contrast_ratio_x10;

    let mut seeds: Vec<(&str, Rgb565)> = md3::SEED_PRESETS.to_vec();
    seeds.extend_from_slice(&[
        ("BrightYellow", rgb8(240, 220, 0)),
        ("Cyan", rgb8(0, 255, 255)),
        ("PureBlue", rgb8(0, 0, 255)),
        ("PureGreen", rgb8(0, 255, 0)),
        ("NeutralGray", rgb8(128, 128, 128)),
    ]);

    for (name, seed) in seeds {
        for variant in [ThemeVariant::Light, ThemeVariant::Dark] {
            let scheme = md3::Md3Scheme::from_seed(seed, variant);
            let t = md3::theme(seed, variant, FontId::Body16);

            assert!(
                contrast_ratio_x10(t.text_muted, t.background) >= 45,
                "MD3 {name} {variant:?} text_muted/bg contrast {} < 45",
                contrast_ratio_x10(t.text_muted, t.background)
            );
            assert!(
                contrast_ratio_x10(t.text_muted, t.surface_floating) >= 45,
                "MD3 {name} {variant:?} text_muted/surface_floating contrast {} < 45",
                contrast_ratio_x10(t.text_muted, t.surface_floating)
            );
            assert!(
                contrast_ratio_x10(t.text, t.surface_alt) >= 45,
                "MD3 {name} {variant:?} text/surface_alt contrast {} < 45",
                contrast_ratio_x10(t.text, t.surface_alt)
            );
            assert!(
                contrast_ratio_x10(t.accent, t.surface_alt) >= 30,
                "MD3 {name} {variant:?} accent/surface_alt contrast {} < 30",
                contrast_ratio_x10(t.accent, t.surface_alt)
            );
            assert!(
                contrast_ratio_x10(scheme.on_primary_container, scheme.primary_container) >= 45,
                "MD3 {name} {variant:?} on_primary_container/primary_container contrast {} < 45",
                contrast_ratio_x10(scheme.on_primary_container, scheme.primary_container)
            );
            assert_ne!(
                t.text, t.text_muted,
                "MD3 {name} {variant:?} text and text_muted must remain distinct"
            );
            assert!(contrast_ratio_x10(t.text_muted, scheme.surface_container_highest) >= 45);
            assert_ne!(scheme.surface, scheme.surface_container_low);
            assert_ne!(scheme.surface_container_low, scheme.surface_container);
            assert_ne!(scheme.surface_container, scheme.surface_container_high);
            assert_ne!(
                scheme.surface_container_high,
                scheme.surface_container_highest
            );
        }
    }
}
