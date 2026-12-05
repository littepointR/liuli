#![cfg(feature = "mono")]

use liuli::prelude::*;
use liuli::render::mono::{MonoFont, MonoFrame};
use liuli::text::misc_fixed::{bold_8x13, medium_6x10};
use liuli_sim::screen::MemoryScreen;
use liuli_widgets::flow::mono::{MonoPage, MonoStyle};
use liuli_widgets::flow::{Control, FlowItem, FlowLayout, FlowValues};
use liuli_widgets::{Menu, MenuItem, *};

fn mono_fonts() -> FontSet<'static> {
    FontSet::new(bold_8x13(), medium_6x10())
}

#[derive(Copy, Clone)]
enum Kind {
    FocusTokens,
    RollerMicro,
    CheckboxMicro,
    CalendarMicro(Length),
    DialogMicro,
}

struct WidgetTestModel {
    kind: Kind,
    theme: Theme,
    cal: CalendarState,
}

impl App for WidgetTestModel {
    type Model = Self;
    type ViewState = ();
    type Msg = ();

    fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
        None
    }

    fn update(_: &mut Self::Model, _: Self::Msg, _: InstantMs) -> Change {
        Change::Unchanged
    }

    fn view(m: &Self::Model) -> impl Scene {
        let t = m.theme;
        let kind = m.kind;
        let cal = m.cal;
        layout(
            Key(1),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .padding(EdgeInsets::all(3))
                .bg(t.background)
                .monochrome(t.is_monochrome()),
            move |ui| match kind {
                Kind::FocusTokens => ui.column(
                    Key(10),
                    Props::new().size(Length::Fill(1), Length::Fill(1)).gap(2),
                    |c| {
                        roller(
                            c,
                            Key(20),
                            Length::Fill(1),
                            40,
                            RollerState::new(&["A", "B", "C"], 1, true),
                            t,
                        )?;
                        dropdown(
                            c,
                            [Key(22), Key(21), Key(23)],
                            30,
                            &["One", "Two"],
                            DropdownState {
                                open: true,
                                selected: 0,
                            },
                            t,
                        )?;
                        checkbox(c, Key(24), TextRef::Static("Lock"), true, t)?;
                        radio(c, Key(25), TextRef::Static("Auto"), true, t)?;
                        let cols = [TableColumn::new("K", Length::Fill(1), TextAlign::Start)];
                        let rows: &[&[&str]] = &[&["R0"]];
                        data_table(c, 50, &cols, rows, Some(0), 16, t)
                    },
                ),
                Kind::RollerMicro => roller(
                    ui,
                    Key(100),
                    Length::Fill(1),
                    54,
                    RollerState::new(&["48kHz", "96kHz", "192kHz"], 1, true),
                    t,
                ),
                Kind::CheckboxMicro => checkbox(ui, Key(10), TextRef::Static("TEST"), false, t),
                Kind::CalendarMicro(width) => calendar(ui, Key(100), cal, width, 56, t),
                Kind::DialogMicro => dialog(
                    ui,
                    DialogKeys::new([Key(930), Key(933), Key(931), Key(932)]),
                    DialogSpec::confirm("Save", "Back"),
                    t,
                ),
            },
        )
    }

    fn paint_model(
        m: &Self::Model,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let st = canvas.state;
        match (m.kind, key.0) {
            (Kind::RollerMicro, 100) => paint_roller(
                RollerState::new(&["48kHz", "96kHz", "192kHz"], 1, true),
                props,
                st,
                canvas,
            ),
            (Kind::CalendarMicro(_), 100) => paint_calendar(m.cal, props, st, canvas),
            _ => Ok(()),
        }
    }
}

fn render_micro(theme: Theme, kind: Kind) -> (Vec<u16>, Vec<Rect>) {
    render_micro_model(WidgetTestModel {
        kind,
        theme,
        cal: CalendarState::new(CalendarDate::new(2026, 11, 15)),
    })
}

fn render_micro_model(model: WidgetTestModel) -> (Vec<u16>, Vec<Rect>) {
    let mut storage = Storage::new();
    let screen_rect = Rect::new(0, 0, 128, 64);
    let mut engine = Engine::<WidgetTestModel>::new_in_place_with_focus(
        &mut storage,
        model,
        mono_fonts(),
        screen_rect,
        InstantMs(0),
        InitialFocusRing::Visible,
    )
    .expect("engine init");
    let mut screen = MemoryScreen::new(128, 64);
    let mut scratch = vec![0u16; 128 * 8];
    engine.present(&mut screen, &mut scratch).expect("present");
    let rects = (0..usize::from(engine.active_tree().active_count))
        .filter(|&i| engine.active_tree().nodes[i].occupied)
        .map(|i| engine.active_tree().nodes[i].layout_rect)
        .collect();
    (screen.words().to_vec(), rects)
}

#[test]
fn dropdown_roller_checkbox_radio_and_table_inherit_theme_focus_tokens() {
    for theme in [Theme::MONO_DARK, Theme::MONO_LIGHT] {
        let model = WidgetTestModel {
            kind: Kind::FocusTokens,
            theme,
            cal: CalendarState::new(CalendarDate::new(2026, 11, 15)),
        };
        let mut storage = Storage::new();
        let engine = Engine::<WidgetTestModel>::new_in_place_with_focus(
            &mut storage,
            model,
            mono_fonts(),
            Rect::new(0, 0, 128, 220),
            InstantMs(0),
            InitialFocusRing::Visible,
        )
        .expect("mount");

        let expected_ring = theme.interaction.focus;
        for key in [Key(20), Key(22), Key(30), Key(24), Key(25), Key(150)] {
            let slot = engine
                .active_tree()
                .find_slot_by_key(key)
                .expect("node present");
            let props = &engine.active_tree().nodes[slot as usize].props;
            assert_eq!(
                props.focus_color, theme.focus,
                "key {:?} focus_color mismatch",
                key
            );
            assert_eq!(
                props.focus_ring(),
                expected_ring,
                "key {:?} focus_ring mismatch",
                key
            );
        }
    }
}

#[test]
fn roller_corner_and_focus_border_symmetry_across_oled_and_st7565() {
    let (oled_fb, _) = render_micro(Theme::MONO_DARK, Kind::RollerMicro);
    let (st_fb, _) = render_micro(Theme::MONO_LIGHT, Kind::RollerMicro);

    let oled_bg = oled_fb[0];
    let st_bg = st_fb[0];
    assert_ne!(oled_bg, st_bg);

    let oled_ink = oled_fb.iter().filter(|&&c| c != oled_bg).count();
    let st_ink = st_fb.iter().filter(|&&c| c != st_bg).count();
    assert_eq!(
        oled_ink, st_ink,
        "OLED dark ({oled_ink}) and ST7565 light ({st_ink}) must light identical pixel counts"
    );

    // Outer focus ring at offset=1 sits at (2, 2); corner must be sharp and visibly inked on both screens.
    assert_ne!(oled_fb[2 * 128 + 2], oled_bg);
    assert_ne!(st_fb[2 * 128 + 2], st_bg);
}

#[test]
fn checkbox_and_monopage_text_are_vertically_centered() {
    let (cb_fb, _) = render_micro(Theme::MONO_DARK, Kind::CheckboxMicro);
    let bg = cb_fb[0];
    // Checkbox sits at y=3..19 (h=16). Measure label ink rows to the right of box (x >= 20).
    let mut rows_lit = Vec::new();
    for y in 3..19 {
        if (20..80).any(|x| cb_fb[y * 128 + x] != bg) {
            rows_lit.push(y - 3);
        }
    }
    let top_pad = *rows_lit.first().expect("label ink");
    let bot_pad = 15 - *rows_lit.last().expect("label ink");
    assert!(
        (top_pad as i32 - bot_pad as i32).abs() <= 1,
        "checkbox text top={top_pad}, bot={bot_pad}"
    );

    // MonoPage row centering: row_height=13, body=6x10 (2px descender reserve) -> >=2px clearance and <=2px cap-only delta.
    static ITEMS: [MenuItem<'static, u8>; 2] = [
        MenuItem::action(1, "LEVEL", 1),
        MenuItem::action(2, "DISPLAY", 2),
    ];
    static PAGE: FlowLayout<2> = FlowLayout::new([
        FlowItem::new(0, Key(90), Control::Column),
        FlowItem::new(0, Key(1), Control::Menu),
    ]);
    struct V;
    impl FlowValues for V {
        fn text(&self, _: Key) -> &str {
            ""
        }
        fn percent(&self, _: Key) -> u8 {
            0
        }
    }
    let mut mp: MonoPage<'static, 2, 2, 0> = MonoPage::new(
        &PAGE,
        MonoStyle {
            title: MonoFont::new(bold_8x13()).unwrap(),
            body: MonoFont::new(medium_6x10()).unwrap(),
            inset: 0,
            gap: 2,
            row_height: 13,
            meter_height: 6,
            title_leading: 1,
        },
        Rect::new(0, 0, 128, 64),
    );
    #[cfg(feature = "flow-motion")]
    mp.set_reduced_motion(true);
    let mut frame = MonoFrame::<128, 8>::new();
    let menu: Menu<'_, u8, 2, 64, 13> = Menu::new(Key(1), &ITEMS, "<");
    mp.draw(&mut frame, &V, menu, InstantMs(0));
    // Row 1 ("DISPLAY", not inverted): scan rows 13..26 at cols 3..45.
    let mut r_lit = Vec::new();
    for y in 13..26usize {
        if (3..45).any(|x| (frame.0[y / 8][x] >> (y % 8)) & 1 != 0) {
            r_lit.push(y - 13);
        }
    }
    let mp_top = *r_lit.first().expect("row 1 ink");
    let mp_bot = 12 - *r_lit.last().expect("row 1 ink");
    assert!(
        mp_top >= 2 && mp_bot >= 2 && (mp_top as i32 - mp_bot as i32).abs() <= 2,
        "MonoPage row 1 ink must keep >=2px margins and <=2px descender reserve delta (top={mp_top}, bot={mp_bot})"
    );
}

#[test]
fn compact_calendar_draws_whole_digits_in_their_touch_cells() {
    for (theme, width, rtl) in [
        (Theme::MONO_DARK, Length::Fill(1), false),
        (Theme::MONO_LIGHT, Length::Px(56), true),
    ] {
        let mut state = CalendarState::new(CalendarDate::new(2026, 11, 15)).with_rtl(rtl);
        let (pixels, rects) = render_micro_model(WidgetTestModel {
            kind: Kind::CalendarMicro(width),
            theme,
            cal: state,
        });
        let rect = rects.into_iter().find(|r| r.h == 56).unwrap();
        // November 2026 begins on Sunday and ends in the sixth row.
        for (day, column, row, bitmap) in [
            (1, 6, 0, ["010", "110", "010", "010", "111"]),
            (2, 0, 1, ["111", "001", "111", "100", "111"]),
            (
                30,
                0,
                5,
                ["1110111", "0010101", "1110101", "0010101", "1110111"],
            ),
        ] {
            let cell_w = rect.w as i32 / 7;
            let column = if rtl { 6 - column } else { column };
            let left = (rect.w as i32 - 7 * cell_w) / 2 + column * cell_w;
            let top = 12 + row * 7;
            let size = Size::new(rect.w, rect.h);
            let local = Point::new(left + cell_w / 2, top + 3);
            assert!(state.on_pointer(
                size,
                PointerEvent::new(PointerPhase::Down, local, Point::zero(), size)
            ));
            assert_eq!(state.selected.day, day);
            let x = rect.x + left + (cell_w - bitmap[0].len() as i32) / 2;
            let y = rect.y + top + 1;
            for (dy, line) in bitmap.iter().enumerate() {
                for (dx, bit) in line.bytes().enumerate() {
                    let index = (y as usize + dy) * 128 + x as usize + dx;
                    assert_eq!(
                        pixels[index] == liuli::core::geometry::rgb565_to_u16(theme.text),
                        bit == b'1',
                        "date {day}, glyph pixel ({dx}, {dy})"
                    );
                }
            }
        }
    }
}

#[test]
fn micro_calendar_and_confirm_dialog_stay_within_128x64() {
    let (_, cal_rects) = render_micro(Theme::MONO_DARK, Kind::CalendarMicro(Length::Fill(1)));
    for r in cal_rects {
        assert!(
            r.right64() <= 128 && r.bottom64() <= 64,
            "calendar rect overflow: {:?}",
            r
        );
    }

    let (_, dlg_rects) = render_micro(Theme::MONO_LIGHT, Kind::DialogMicro);
    for r in dlg_rects {
        assert!(
            r.right64() <= 128 && r.bottom64() <= 64,
            "dialog rect overflow: {:?}",
            r
        );
    }
}

struct FlushFocusModel {
    theme: Theme,
}

impl App for FlushFocusModel {
    type Model = Self;
    type ViewState = ();
    type Msg = ();

    fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
        None
    }

    fn update(_: &mut Self::Model, _: Self::Msg, _: InstantMs) -> Change {
        Change::Unchanged
    }

    fn view(m: &Self::Model) -> impl Scene {
        let t = m.theme;
        layout(
            Key(1),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(t.background),
            move |ui| {
                ui.column(
                    Key(90),
                    Props::new().size(Length::Fill(1), Length::Fill(1)).gap(1),
                    |c| {
                        tabs::tab_strip(
                            c,
                            Key(100),
                            &[
                                (Key(11), TextRef::Static("A")),
                                (Key(12), TextRef::Static("B")),
                            ],
                            Key(11),
                            tabs::TabLayout::Scroll,
                            t,
                        )?;
                        c.row(
                            Key(200),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Content)
                                .gap(2),
                            |r| {
                                r.button(
                                    Key(101),
                                    t.button(ButtonVariant::Primary)
                                        .width(Length::Fill(1))
                                        .text(TextRef::Static("Pri")),
                                )?;
                                r.button(
                                    Key(102),
                                    t.button(ButtonVariant::Outline)
                                        .width(Length::Fill(1))
                                        .text(TextRef::Static("Out")),
                                )?;
                                r.toggle(Key(103), t.toggle(true))?;
                                r.toggle(Key(104), t.toggle(false))
                            },
                        )?;
                        c.row(
                            Key(201),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Content)
                                .gap(2),
                            |r| {
                                dropdown(
                                    r,
                                    [Key(106), Key(105), Key(107)],
                                    28,
                                    &["96k", "115k"],
                                    DropdownState::new(0),
                                    t,
                                )?;
                                checkbox(r, Key(108), TextRef::Static("L"), true, t)?;
                                radio(r, Key(109), TextRef::Static("R"), true, t)
                            },
                        )?;
                        c.row(
                            Key(202),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(16))
                                .gap(2),
                            |r| {
                                roller(
                                    r,
                                    Key(110),
                                    Length::Fill(1),
                                    16,
                                    RollerState::new(&["48kHz", "96kHz", "192kHz"], 1, true),
                                    t,
                                )
                            },
                        )
                    },
                )
            },
        )
    }

    fn paint_model(
        _: &Self::Model,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let st = canvas.state;
        match key.0 {
            110 => paint_roller(
                RollerState::new(&["48kHz", "96kHz", "192kHz"], 1, true),
                props,
                st,
                canvas,
            ),
            _ => Ok(()),
        }
    }
}

#[test]
fn mono_flush_controls_visibly_indicate_focus_on_oled_and_st7565() {
    for (name, base) in [
        ("OLED", Theme::MONO_COMPACT_DARK),
        ("ST7565", Theme::MONO_COMPACT_LIGHT),
    ] {
        let mut theme = base
            .with_typography(Typography::STANDARD.with_body(FontId::Small12))
            .with_density(base.density.with_control_height(14).with_pad(3, 1));
        theme.density.toggle_width = 24;

        let mut storage = Storage::new();
        let mut app = liuli_sim::session::AppSession::<FlushFocusModel>::new(
            &mut storage,
            FlushFocusModel { theme },
            mono_fonts(),
            Size::new(128, 64),
            InstantMs(0),
            true,
        )
        .expect("flush focus mount");

        let mut prev = app.screen().words().to_vec();
        let mut visited = vec![app.engine().focus().focused_key().expect("initial focused")];
        let mut t = 16u64;

        for step in 0..9 {
            app.step(InstantMs(t), Some(RawInput::Nav(NavDir::Next)), true)
                .expect("step nav");
            t += 16;
            let cur = app.screen().words();
            for &p in cur {
                assert_eq!(
                    (p >> 11) & 0x1F,
                    p & 0x1F,
                    "{name} non-neutral pixel {p:#06x}"
                );
            }
            let diff = prev.iter().zip(cur.iter()).filter(|(a, b)| a != b).count();
            let k = app.engine().focus().focused_key().expect("focused");
            assert!(
                diff > 0,
                "{name} step {step} -> focus {k:?} produced 0 diff pixels"
            );
            visited.push(k);
            prev.copy_from_slice(cur);
        }

        for expected in [11u32, 101, 102, 103, 104, 106, 108, 109, 110] {
            assert!(
                visited.contains(&Key(expected)),
                "{name} missed focus key {expected} in {visited:?}"
            );
        }
    }
}

struct CircleParityModel {
    theme: Theme,
}

impl App for CircleParityModel {
    type Model = Self;
    type ViewState = ();
    type Msg = ();

    fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
        None
    }

    fn update(_: &mut Self::Model, _: Self::Msg, _: InstantMs) -> Change {
        Change::Unchanged
    }

    fn view(m: &Self::Model) -> impl Scene {
        let t = m.theme;
        layout(
            Key(1),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .padding(EdgeInsets::all(2))
                .bg(t.background),
            move |ui| {
                ui.row(
                    Key(10),
                    NodeProps::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .gap(3)
                        .align_cross(Align::Center),
                    |r| {
                        r.column(
                            Key(11),
                            Props::new()
                                .width(Length::Px(40))
                                .height(Length::Content)
                                .gap(4),
                            |c| {
                                radio(c, Key(101), TextRef::Static("A"), false, t)?;
                                radio(c, Key(102), TextRef::Static("B"), true, t)
                            },
                        )?;
                        r.leaf(
                            Key(103),
                            NodeKind::Slider,
                            SliderTrack::ARC.apply(
                                t.slider(62)
                                    .range(0, 100, 5)
                                    .size(Length::Px(38), Length::Px(38))
                                    .text(TextRef::Static("K")),
                            ),
                        )?;
                        gauge(
                            r,
                            Key(104),
                            GaugeSpec {
                                dial: &GaugeDial::DEFAULT,
                                min: 0,
                                max: 100,
                                value: 45,
                                ticks: 5,
                                diameter: 38,
                                label: TextRef::Static("G"),
                            },
                            t,
                        )
                    },
                )
            },
        )
    }

    fn paint_override(
        _: &Self::Model,
        key: Key,
        _: NodeKind,
        props: &StoredProps,
        state: PaintState,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<PaintOverride, BuildError> {
        if key != Key(103) {
            return Ok(PaintOverride::Default);
        }
        paint_arc_slider(props, state, canvas)?;
        Ok(PaintOverride::Handled)
    }

    fn paint_model(
        _: &Self::Model,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let st = canvas.state;
        match key.0 {
            101 | 102 => paint_radio(props, st, canvas),
            104 => paint_gauge(
                GaugeSpec {
                    dial: &GaugeDial::DEFAULT,
                    min: 0,
                    max: 100,
                    value: 45,
                    ticks: 5,
                    diameter: 38,
                    label: TextRef::Static("G"),
                },
                props,
                canvas,
            ),
            _ => Ok(()),
        }
    }
}

#[test]
fn mono_circles_and_dials_match_bit_for_bit_across_oled_and_st7565() {
    let mut oled_base =
        Theme::MONO_COMPACT_DARK.with_typography(Typography::STANDARD.with_body(FontId::Small12));
    oled_base.density.control_height = 16;
    let mut st_base =
        Theme::MONO_COMPACT_LIGHT.with_typography(Typography::STANDARD.with_body(FontId::Small12));
    st_base.density.control_height = 16;

    let mut oled_storage = Storage::new();
    let oled_app = liuli_sim::session::AppSession::<CircleParityModel>::new(
        &mut oled_storage,
        CircleParityModel { theme: oled_base },
        mono_fonts(),
        Size::new(128, 64),
        InstantMs(0),
        false,
    )
    .expect("oled circle mount");

    let mut st_storage = Storage::new();
    let st_app = liuli_sim::session::AppSession::<CircleParityModel>::new(
        &mut st_storage,
        CircleParityModel { theme: st_base },
        mono_fonts(),
        Size::new(128, 64),
        InstantMs(0),
        false,
    )
    .expect("st7565 circle mount");

    let oled_words = oled_app.screen().words();
    let st_words = st_app.screen().words();
    let to_gray =
        |w: u16| liuli::core::color::rgb565_to_gray8(liuli::core::geometry::u16_to_rgb565(w)).0;
    let oled_mask: Vec<bool> = oled_words.iter().map(|&w| to_gray(w) >= 128).collect();
    let st_mask: Vec<bool> = st_words.iter().map(|&w| to_gray(w) < 128).collect();

    let diff_count = oled_mask
        .iter()
        .zip(st_mask.iter())
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(
        diff_count, 0,
        "OLED and ST7565 1bpp circle/dial masks must match bit-for-bit at threshold 128 (diff={diff_count})"
    );

    // Check top edge of second radio circle (Key(102)) is continuous (>= 3 contiguous lit pixels).
    let r2 = st_app
        .engine()
        .active_tree()
        .node_by_key(Key(102))
        .expect("radio 2")
        .layout_rect;
    let rad = (r2.h.saturating_sub(4) / 2).clamp(4, 10) as i32;
    let cy = r2.y + (r2.h / 2) as i32;
    let cx = r2.x + rad + 3;
    let top_y = cy - rad;
    let top_lit: usize = (cx - rad..=cx + rad)
        .filter(|&x| oled_mask[top_y as usize * 128 + x as usize])
        .count();
    assert!(
        top_lit >= 3,
        "radio circle top row should be continuous (>= 3 lit pixels), got {top_lit} at y={top_y}"
    );
}

#[test]
fn direct_flow_reads_only_changed_fields_until_a_label_changes_width() {
    use core::cell::Cell;
    static PAGE: FlowLayout<5> = liuli_widgets::flow::page! {
        Column(Key(1)) {
            Title(Key(2)) {}
            ProgressBar(Key(3)) {}
            Menu(Key(4)) {}
            Label(Key(5)) {}
        }
    };
    static ITEMS: [MenuItem<'static, u8>; 1] = [MenuItem::action(1, "Settings", 1)];
    struct Readout<'a> {
        title: &'a str,
        value: u8,
        footer_reads: &'a Cell<usize>,
    }
    impl FlowValues for Readout<'_> {
        fn text(&self, key: Key) -> &str {
            if key == Key(2) {
                self.title
            } else {
                assert_eq!(key, Key(5));
                self.footer_reads.set(self.footer_reads.get() + 1);
                "Hold to select"
            }
        }
        fn percent(&self, key: Key) -> u8 {
            assert_eq!(key, Key(3));
            self.value
        }
    }
    let make_page = || {
        let mut page: MonoPage<'static, 5, 2, 1> = MonoPage::new(
            &PAGE,
            MonoStyle {
                title: MonoFont::new(bold_8x13()).unwrap(),
                body: MonoFont::new(medium_6x10()).unwrap(),
                inset: 2,
                gap: 3,
                row_height: 13,
                meter_height: 6,
                title_leading: 1,
            },
            Rect::new(0, 0, 128, 64),
        );
        #[cfg(feature = "flow-motion")]
        page.set_reduced_motion(true);
        page.invert(true);
        page
    };
    let mut local = make_page();
    let mut full = make_page();
    let mut actual = MonoFrame::<128, 8>::new();
    let mut expected = MonoFrame::<128, 8>::new();
    let menu: Menu<'_, u8, 1, 64, 13> = Menu::new(Key(4), &ITEMS, "<");
    let footer_reads = Cell::new(0);
    let values = |title, value| Readout {
        title,
        value,
        footer_reads: &footer_reads,
    };
    let mut previous = values("25%", 25);
    local.draw(&mut actual, &previous, menu, InstantMs(0));
    for (title, value, must_arrange) in [("50%", 50, false), ("100%", 100, true), ("0%", 0, true)] {
        footer_reads.set(0);
        let current = values(title, value);
        local.draw_updated(
            &mut actual,
            &previous,
            &current,
            &[Key(2), Key(3)],
            menu,
            InstantMs(16),
        );
        assert_eq!(footer_reads.get() != 0, must_arrange);
        full.invalidate_values();
        full.draw(&mut expected, &current, menu, InstantMs(16));
        assert_eq!(actual.0, expected.0);
        previous = current;
    }
}
