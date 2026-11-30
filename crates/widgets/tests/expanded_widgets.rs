#![cfg(feature = "design-system")]

use core::convert::Infallible;
use liuli::prelude::*;
use liuli::render::drivers::{DisplayCmdBus, Ssd1306};
use liuli_sim::screen::MemoryScreen;
use liuli_widgets::*;

const SETTINGS_LF4: &[u8] = include_bytes!("../../../apps/settings/assets/settings.lf4");

fn fonts() -> FontSet<'static> {
    FontSet::single(Lf4Font::from_bytes(SETTINGS_LF4).expect("settings font"))
}

fn rect_mid(r: Rect) -> Point {
    Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32)
}

#[derive(Default)]
struct SpyMonoBus {
    cmds: Vec<(u8, Vec<u8>)>,
    pixel_bytes: Vec<u8>,
}

impl DisplayCmdBus for SpyMonoBus {
    type Error = Infallible;

    fn write_command(&mut self, cmd: u8, data: &[u8]) -> Result<(), Self::Error> {
        self.cmds.push((cmd, data.to_vec()));
        Ok(())
    }

    fn write_pixels(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
        self.pixel_bytes.extend_from_slice(bytes);
        Ok(())
    }

    fn delay_ms(&mut self, _ms: u32) {}
}

// ---------------------------------------------------------------------------
// 1. Numeric + Date/Time consumer app (pointer vs action arbitration + 128x64)
// ---------------------------------------------------------------------------

struct InputConsumerModel {
    spin: SpinBoxState,
    pin: PinInputState<4>,
    ipv4: Ipv4InputState,
    hex: HexInputState,
    range: RangeSliderState,
    kelvin: i16,
    date: DatePickerState,
    cal: CalendarState,
    time: TimePickerState,
    dur: DurationPickerState,
    repeat: WeekdayRepeatState,
    theme: Theme,
    compact_128x64: bool,
}

impl InputConsumerModel {
    fn standard() -> Self {
        Self {
            spin: SpinBoxState::new(125, 0, 5000, 5)
                .with_decimals(1)
                .with_digit_cursor(0),
            pin: PinInputState::new(false),
            ipv4: Ipv4InputState::new([192, 168, 1, 10]),
            hex: HexInputState::new(0x1A2F, 4),
            range: RangeSliderState::new(20, 75, 0, 100, 5),
            kelvin: 4200,
            date: DatePickerState::new(CalendarDate::new(2024, 2, 29)),
            cal: CalendarState::new(CalendarDate::new(2026, 11, 15)).with_bounds(
                Some(CalendarDate::new(2026, 11, 5)),
                Some(CalendarDate::new(2026, 11, 28)),
            ),
            time: TimePickerState::new(TimeOfDay::new(23, 59, 0), false, false),
            dur: DurationPickerState::new(900, 36000),
            repeat: WeekdayRepeatState::new(WeekdayRepeat::WEEKDAYS),
            theme: Theme::DARK,
            compact_128x64: false,
        }
    }
}

enum ConsumerMsg {
    Pointer(Key, PointerEvent),
    Action(UiAction),
}

struct InputConsumerApp;

impl App for InputConsumerApp {
    type Model = InputConsumerModel;
    type Msg = ConsumerMsg;

    fn on_pointer(_: &Self::Model, key: Key, event: PointerEvent) -> Option<Self::Msg> {
        matches!(key.0, 10 | 11 | 12 | 14 | 15 | 16 | 17 | 18 | 19)
            .then_some(ConsumerMsg::Pointer(key, event))
    }

    fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
        Some(ConsumerMsg::Action(action))
    }

    fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
        let changed = match msg {
            ConsumerMsg::Pointer(key, ev) => match key.0 {
                10 => m.spin.on_pointer(ev.size, ev, true),
                11 => m.pin.on_pointer(ev.size, ev),
                12 => m.ipv4.on_pointer(ev.size, ev),
                14 => m.range.on_pointer(ev.size, ev),
                15 if matches!(ev.phase, PointerPhase::Down | PointerPhase::Move)
                    && ev.size.width > 12 =>
                {
                    m.kelvin = 5400;
                    true
                }
                16 => m.date.on_pointer(ev.size, ev),
                17 => m.cal.on_pointer(ev.size, ev),
                18 => m.time.on_pointer(ev.size, ev),
                19 => m.repeat.on_pointer(ev.size, ev),
                _ => false,
            },
            ConsumerMsg::Action(act) => match act.key.0 {
                10 => m.spin.on_action(act),
                11 => m.pin.on_action(act),
                12 => m.ipv4.on_action(act),
                13 => m.hex.on_action(act),
                14 => m.range.on_action(act),
                16 => m.date.on_action(act),
                17 => m.cal.on_action(act),
                18 => m.time.on_action(act),
                19 => m.repeat.on_action(act),
                20 => m.dur.on_action(act),
                _ => false,
            },
        };
        if changed {
            Change::View
        } else {
            Change::Unchanged
        }
    }

    fn view(m: &Self::Model) -> impl Scene {
        let t = m.theme;
        layout(
            Key(1),
            NodeProps::new()
                .size(Length::Fill(1), Length::Fill(1))
                .padding(EdgeInsets::all(if m.compact_128x64 { 2 } else { 6 }))
                .bg(t.background),
            move |ui| {
                if m.compact_128x64 {
                    ui.column(
                        Key(2),
                        NodeProps::new()
                            .size(Length::Fill(1), Length::Fill(1))
                            .gap(4),
                        |col| {
                            date_picker(col, Key(16), m.date, Length::Fill(1), 24, t)?;
                            softkey_bar(col, 30, &["Prev", "Set", "Ok"], Some(1), t)
                        },
                    )
                } else {
                    ui.column(
                        Key(2),
                        NodeProps::new()
                            .size(Length::Fill(1), Length::Fill(1))
                            .gap(4),
                        |col| {
                            spin_box(col, Key(10), m.spin, Length::Fill(1), t)?;
                            pin_input(col, Key(11), &m.pin, Length::Fill(1), t)?;
                            ipv4_input(col, Key(12), m.ipv4, Length::Fill(1), t)?;
                            hex_input(col, Key(13), m.hex, Length::Fill(1), t)?;
                            range_slider(col, Key(14), m.range, Length::Fill(1), t)?;
                            color_temp_slider(col, Key(15), m.kelvin, 2700, 6500, t)?;
                            date_picker(col, Key(16), m.date, Length::Fill(1), 76, t)?;
                            calendar(col, Key(17), m.cal, Length::Fill(1), 130, t)?;
                            time_picker(col, Key(18), m.time, Length::Fill(1), 76, t)?;
                            weekday_repeat(col, Key(19), m.repeat, Length::Fill(1), t)?;
                            duration_picker(col, Key(20), m.dur, Length::Fill(1), t)
                        },
                    )
                }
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
        match key.0 {
            10 => paint_spin_box(
                m.spin,
                SpinBoxSpec::DEFAULT.with_suffix(" C"),
                props,
                st,
                canvas,
            ),
            11 => paint_pin_input(&m.pin, props, st, canvas),
            12 => paint_ipv4_input(m.ipv4, props, st, canvas),
            13 => paint_hex_input(m.hex, props, st, canvas),
            14 => paint_range_slider(m.range, props, st, canvas),
            15 => paint_color_temp_slider(props, st, canvas),
            16 => paint_date_picker(m.date, props, st, canvas),
            17 => paint_calendar(m.cal, props, st, canvas),
            18 => paint_time_picker(m.time, props, st, canvas),
            19 => paint_weekday_repeat(m.repeat, None, props, st, canvas),
            20 => paint_duration_picker(m.dur, props, st, canvas),
            _ => Ok(()),
        }
    }
}

#[test]
fn numeric_and_datetime_contracts_pointer_arbitration_and_micro_128x64() {
    // Pure calendar/fixed-point contracts
    let mut fmt_buf = [0u8; 24];
    assert_eq!(
        format_fixed_decimal(&mut fmt_buf, -125, 2, "$", "V"),
        "$-1.25V"
    );

    assert!(CalendarDate::is_leap_year(2024));
    assert!(!CalendarDate::is_leap_year(2025));
    assert_eq!(CalendarDate::days_in_month(2024, 2), 29);
    assert_eq!(CalendarDate::days_in_month(2025, 2), 28);
    assert_eq!(
        CalendarDate::new(2024, 1, 31).add_months(1),
        CalendarDate::new(2024, 2, 29)
    );
    assert_eq!(
        CalendarDate::new(2025, 1, 31).add_months(1),
        CalendarDate::new(2025, 2, 28)
    );
    assert_eq!(CalendarDate::new(2026, 11, 30).weekday_mon0(), 0);
    assert_eq!(CalendarDate::new(2026, 11, 30).weekday_sun0(), 1);
    for days in [0i32, 10_957, 19_782, 20_787, 45_000] {
        let d = CalendarDate::from_days(days);
        assert_eq!(d.to_days(), days);
    }

    let mut wrapped = SpinBoxState::new(98, 0, 100, 5).with_wrap(true);
    assert!(wrapped.step_by(1));
    assert_eq!(wrapped.value, 2);

    // Interactive Engine test (480x640 RGB565)
    let size = Size::new(480, 640);
    let mut storage = Storage::new();
    let mut engine = Engine::<InputConsumerApp>::new_in_place_with_focus(
        &mut storage,
        InputConsumerModel::standard(),
        fonts(),
        Rect::new(0, 0, size.width, size.height),
        InstantMs(0),
        InitialFocusRing::Visible,
    )
    .unwrap();
    let mut screen = MemoryScreen::new(size.width, size.height);
    let mut scratch = vec![0u16; size.width as usize * 8];
    engine.present(&mut screen, &mut scratch).unwrap();
    let initial_words = screen.words().to_vec();

    // Pointer tap on SpinBox `+` button MUST step once and PointerUp's Activate MUST NOT cycle digit_cursor!
    let r_spin = engine
        .active_tree()
        .node_by_key(Key(10))
        .unwrap()
        .layout_rect;
    let plus_pt = Point::new(
        r_spin.x + r_spin.w as i32 - 8,
        r_spin.y + r_spin.h as i32 / 2,
    );
    let cursor_before = engine.model().spin.cursor_digit;
    let val_before = engine.model().spin.value;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: plus_pt,
            },
            InstantMs(16),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().spin.value, val_before + 1);
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: plus_pt,
            },
            InstantMs(32),
            false,
        )
        .unwrap();
    assert_eq!(
        engine.model().spin.cursor_digit,
        cursor_before,
        "PointerUp must not double-fire SpinBox Activate"
    );

    // Tapping SpinBox center cycles cursor_digit (`Some(0) -> Some(3)`)
    let mid_pt = rect_mid(r_spin);
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: mid_pt,
            },
            InstantMs(40),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: mid_pt,
            },
            InstantMs(48),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().spin.cursor_digit, Some(3));

    // Hardware RawInput::Activate enters edit mode, then RawInput::Adjust(1) steps by 10^3 = +1000!
    engine
        .dispatch(RawInput::Activate, InstantMs(52), false)
        .unwrap();
    let v_edit = engine.model().spin.value;
    engine
        .dispatch(RawInput::Adjust(1), InstantMs(56), false)
        .unwrap();
    assert_eq!(engine.model().spin.value, v_edit + 1000);
    engine
        .dispatch(RawInput::Back, InstantMs(60), false)
        .unwrap();

    // Pointer tap on PinInput adds 1 digit on Down, PointerUp must not commit a duplicate digit!
    let r_pin = engine
        .active_tree()
        .node_by_key(Key(11))
        .unwrap()
        .layout_rect;
    let pin_pt = rect_mid(r_pin);
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: pin_pt,
            },
            InstantMs(64),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().pin.len(), 1);
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: pin_pt,
            },
            InstantMs(80),
            false,
        )
        .unwrap();
    assert_eq!(
        engine.model().pin.len(),
        1,
        "PointerUp Activate must not commit extra PIN digit"
    );

    // Pointer tap on WeekdayRepeat day index 5 (Saturday): Down toggles bit 5 ONCE, Up must not toggle back!
    let r_rep = engine
        .active_tree()
        .node_by_key(Key(19))
        .unwrap()
        .layout_rect;
    let sat_pt = Point::new(r_rep.x + (r_rep.w as i32 * 5 + 10) / 7, r_rep.y + 8);
    assert!(!engine.model().repeat.mask.has(5));
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: sat_pt,
            },
            InstantMs(96),
            false,
        )
        .unwrap();
    assert!(engine.model().repeat.mask.has(5));
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: sat_pt,
            },
            InstantMs(112),
            false,
        )
        .unwrap();
    assert!(
        engine.model().repeat.mask.has(5),
        "PointerUp Activate must not toggle Saturday back off"
    );

    // Calendar bounds check & grid tap selection via PointerDown
    let mut cal_check = engine.model().cal;
    assert!(!cal_check.is_enabled(CalendarDate::new(2026, 11, 2)));
    assert!(cal_check.is_enabled(CalendarDate::new(2026, 11, 18)));
    assert!(cal_check.select_date(CalendarDate::new(2026, 11, 18)));
    assert!(!cal_check.select_date(CalendarDate::new(2026, 11, 2)));
    let r_cal = engine
        .active_tree()
        .node_by_key(Key(17))
        .unwrap()
        .layout_rect;
    let cal_before = engine.model().cal.selected;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: rect_mid(r_cal),
            },
            InstantMs(120),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: rect_mid(r_cal),
            },
            InstantMs(124),
            false,
        )
        .unwrap();
    assert_ne!(engine.model().cal.selected, cal_before);

    // RangeSlider drag preserves low <= high invariant
    let r_rng = engine
        .active_tree()
        .node_by_key(Key(14))
        .unwrap()
        .layout_rect;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(r_rng.x + 12, r_rng.y + r_rng.h as i32 / 2),
            },
            InstantMs(128),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(1),
                pos: Point::new(r_rng.x + r_rng.w as i32 - 12, r_rng.y + r_rng.h as i32 / 2),
            },
            InstantMs(144),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(r_rng.x + r_rng.w as i32 - 12, r_rng.y + r_rng.h as i32 / 2),
            },
            InstantMs(160),
            false,
        )
        .unwrap();
    assert!(engine.model().range.low <= engine.model().range.high);

    engine.present(&mut screen, &mut scratch).unwrap();
    assert_ne!(screen.words(), initial_words.as_slice());

    // 128x64 compact [YYYY]-[MM]-[DD] mono OLED test + SSD1306 band conversion
    let micro = Size::new(128, 64);
    let mut micro_model = InputConsumerModel::standard();
    micro_model.theme = Theme::MONO_DARK;
    micro_model.compact_128x64 = true;
    let mut st_micro = Storage::new();
    let mut eng_micro = Engine::<InputConsumerApp>::new_in_place_with_focus(
        &mut st_micro,
        micro_model,
        fonts(),
        Rect::new(0, 0, micro.width, micro.height),
        InstantMs(0),
        InitialFocusRing::OnNavigation,
    )
    .unwrap();
    let dp_rect = eng_micro
        .active_tree()
        .node_by_key(Key(16))
        .unwrap()
        .layout_rect;
    assert!(dp_rect.h < 72, "128x64 compact mode uses <72px date layout");
    let mut m_screen = MemoryScreen::new(micro.width, micro.height);
    let mut m_scratch = vec![0u16; micro.width as usize * 8];
    eng_micro.present(&mut m_screen, &mut m_scratch).unwrap();
    assert!(
        m_screen.words().iter().all(|&w| {
            let r = ((w >> 11) & 0x1F) as i32;
            let g5 = ((w >> 6) & 0x1F) as i32;
            let b = (w & 0x1F) as i32;
            (r - b).abs() <= 1 && (g5 - r).abs() <= 1
        }),
        "128x64 Theme::MONO_DARK must emit strictly zero-chroma neutral pixels"
    );
    let pure_bw = m_screen
        .words()
        .iter()
        .filter(|&&w| w == 0x0000 || w == 0xFFFF)
        .count();
    assert!(
        pure_bw * 100 >= m_screen.words().len() * 85,
        "128x64 mono UI must be predominantly crisp 0x0000/0xFFFF pixels"
    );
    let mut ssd = Ssd1306::new(SpyMonoBus::default(), 128, 64);
    ssd.init().unwrap();
    let mut page_buf = [0u8; 128];
    for band_y in (0..64).step_by(8) {
        let off = band_y * 128;
        ssd.flush_rgb565_band(
            Rect::new(0, band_y as i32, 128, 8),
            &m_screen.words()[off..off + 128 * 8],
            &mut page_buf,
            128,
        )
        .unwrap();
    }
    assert!(ssd.into_bus().pixel_bytes.iter().any(|&b| b != 0));

    #[cfg(feature = "mono")]
    {
        use liuli::render::mono::MonoFrame;
        let frame = MonoFrame::<128, 8>::new();
        let mut drv = Ssd1306::new(SpyMonoBus::default(), 128, 64);
        drv.flush_mono_frame(&frame).unwrap();
        assert_eq!(drv.into_bus().pixel_bytes.len(), 128 * 8);
    }
}

// ---------------------------------------------------------------------------
// 2. RichText + Charts + HMI + QR consumer app (band equivalence & V1..V4 QR)
// ---------------------------------------------------------------------------

struct DataConsumerModel {
    theme: Theme,
    compact_hmi: bool,
    qr: QrCode,
    wave: WaveformBuffer<16>,
    mode: u8,
}

struct DataConsumerApp;

impl App for DataConsumerApp {
    type Model = DataConsumerModel;
    type Msg = ();

    fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
        None
    }

    fn update(_: &mut Self::Model, _: (), _: InstantMs) -> Change {
        Change::Unchanged
    }

    fn view(m: &Self::Model) -> impl Scene {
        let t = m.theme;
        layout(
            Key(1),
            NodeProps::new()
                .size(Length::Fill(1), Length::Fill(1))
                .padding(EdgeInsets::all(4))
                .bg(t.background),
            move |ui| {
                if m.mode == 0 {
                    ui.grid(
                        Key(2),
                        2,
                        NodeProps::new()
                            .size(Length::Fill(1), Length::Fill(1))
                            .gap(4),
                        |g| {
                            rich_text(g, Key(100), Length::Fill(1), 64, t)?;
                            for k in 101..=102u32 {
                                g.custom(
                                    Key(k),
                                    NodeProps::new()
                                        .size(Length::Fill(1), Length::Px(110))
                                        .bg(t.surface)
                                        .fg(t.text)
                                        .accent(t.accent)
                                        .border(t.border, 1),
                                )?;
                            }
                            Ok(())
                        },
                    )
                } else if m.mode == 1 {
                    ui.grid(
                        Key(2),
                        2,
                        NodeProps::new()
                            .size(Length::Fill(1), Length::Fill(1))
                            .gap(4),
                        |g| {
                            for k in 103..=105u32 {
                                g.custom(
                                    Key(k),
                                    NodeProps::new()
                                        .size(Length::Fill(1), Length::Px(110))
                                        .bg(t.surface)
                                        .fg(t.text)
                                        .accent(t.accent)
                                        .border(t.border, 1),
                                )?;
                            }
                            Ok(())
                        },
                    )
                } else if m.mode == 2 {
                    ui.grid(
                        Key(2),
                        2,
                        NodeProps::new()
                            .size(Length::Fill(1), Length::Fill(1))
                            .gap(4),
                        |g| {
                            for k in 106..=109u32 {
                                g.custom(
                                    Key(k),
                                    NodeProps::new()
                                        .size(Length::Fill(1), Length::Px(110))
                                        .bg(t.surface)
                                        .fg(t.text)
                                        .accent(t.accent)
                                        .border(t.border, 1),
                                )?;
                            }
                            Ok(())
                        },
                    )
                } else if m.mode == 3 {
                    ui.column(
                        Key(2),
                        NodeProps::new()
                            .size(Length::Fill(1), Length::Fill(1))
                            .gap(4),
                        |col| {
                            form_row(
                                col,
                                200,
                                FormRowSpec::new(TextRef::Static("Sample Rate"))
                                    .with_icon(IconKind::Sliders)
                                    .with_subtitle(TextRef::Static("ADC channel 1"))
                                    .with_error(TextRef::Static("Over threshold"))
                                    .with_compact(m.compact_hmi),
                                t,
                                |tr| tr.toggle(Key(210), t.toggle(true)),
                            )?;
                            accordion_header(
                                col,
                                Key(220),
                                TextRef::Static("Telemetry"),
                                Some(TextRef::Static("2 ch")),
                                true,
                                t,
                            )?;
                            tree_row(
                                col,
                                Key(230),
                                TreeNodeSpec::new(TextRef::Static("Sensor Bus"), 1)
                                    .with_children(true, true)
                                    .with_selected(true),
                                t,
                            )?;
                            wizard_steps(col, Key(240), &["Init", "Cal", "Run"], 1, 28, t)?;
                            banner(
                                col,
                                250,
                                BannerKind::Warning,
                                TextRef::Static("Low battery"),
                                Some(TextRef::Static("Fix")),
                                t,
                            )?;
                            empty_state(
                                col,
                                260,
                                IconKind::Diagnostics,
                                TextRef::Static("No Faults"),
                                TextRef::Static("System ready"),
                                Some(TextRef::Static("Scan")),
                                t,
                            )?;
                            softkey_bar(col, 280, &["F1", "F2", "F3"], Some(1), t)
                        },
                    )
                } else {
                    qr_code(ui, Key(270), &m.qr, 84, t)
                }
            },
        )
    }

    fn paint_model(
        m: &Self::Model,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let mono = m.theme.is_monochrome();
        let s0 = ChartSeries {
            name: "CH1",
            color: props.accent,
            values: &[18, 42, 65, 55, 84, 72],
        };
        let s1 = ChartSeries {
            name: "CH2",
            color: rgb8(245, 158, 11),
            values: &[30, 28, 36, 48, 52, 60],
        };
        match key.0 {
            100 => {
                let spans = [
                    TextSpan::badge("OK", m.theme.on_accent, props.accent),
                    TextSpan::new(" Node ")
                        .with_icon(IconKind::Gauge)
                        .with_bold(true),
                    TextSpan::new("v1.0 ")
                        .with_strikethrough(true)
                        .with_color(props.fg),
                    TextSpan::new("Inspect").with_underline(true).with_link(42),
                ];
                paint_rich_text_with(
                    &spans,
                    RichTextOptions::DEFAULT.with_mono(mono),
                    props,
                    canvas,
                )
            }
            101 => paint_telemetry_chart(
                &[s0, s1],
                ChartAxisSpec::DEFAULT
                    .with_auto_range(true)
                    .with_x_labels(&["0", "5"])
                    .with_unit("%")
                    .with_mono(mono),
                Some(
                    ThresholdBand::new(rgb8(239, 68, 68))
                        .with_upper(80)
                        .with_lower(20),
                ),
                ChartCursor {
                    sample_index: Some(4),
                },
                props,
                canvas,
            ),
            102 => paint_area_chart(s0, ChartAxisSpec::DEFAULT.with_mono(mono), props, canvas),
            103 => paint_stacked_bar_chart(&[s0, s1], 140, mono, props, canvas),
            104 => paint_horizontal_bar_chart(
                &[
                    HBarItem {
                        label: "CPU",
                        value: 64,
                        color: props.accent,
                    },
                    HBarItem {
                        label: "RAM",
                        value: 48,
                        color: rgb8(64, 214, 164),
                    },
                ],
                100,
                "%",
                mono,
                props,
                canvas,
            ),
            105 => paint_donut_chart(
                &[
                    DonutSlice {
                        label: "A",
                        value: 60,
                        color: props.accent,
                    },
                    DonutSlice {
                        label: "B",
                        value: 40,
                        color: rgb8(245, 158, 11),
                    },
                ],
                55,
                "60%",
                mono,
                props,
                canvas,
            ),
            106 => paint_segmented_arc_gauge(7, 10, 6, 8, mono, "70%", props, canvas),
            107 => paint_waveform(&m.wave, -100, 100, true, mono, props, canvas),
            108 => paint_status_grid(
                2,
                3,
                &[10, 50, 90, 20, 75, 40],
                0,
                100,
                rgb8(34, 197, 94),
                rgb8(239, 68, 68),
                mono,
                props,
                canvas,
            ),
            109 => paint_vu_meter(72, 100, 88, 12, false, mono, props, canvas),
            230 => paint_tree_row(
                TreeNodeSpec::new(TextRef::Static("Sensor Bus"), 1)
                    .with_children(true, true)
                    .with_selected(true),
                props,
                canvas.state,
                canvas,
            ),
            240 => paint_wizard_steps(&["Init", "Cal", "Run"], 1, 0, props, canvas),
            270 => paint_qr_code(&m.qr, 2, props, canvas),
            _ => Ok(()),
        }
    }
}

#[test]
fn rich_text_measure_and_hit_test_contracts() {
    let f = fonts();
    let spans = [
        TextSpan::badge("SYS", rgb8(255, 255, 255), rgb8(24, 98, 210)),
        TextSpan::new(" Diagnostic telemetry reading ").with_icon(IconKind::Gauge),
        TextSpan::new("Details").with_underline(true).with_link(42),
    ];
    let opts = RichTextOptions::DEFAULT;
    let wide = measure_rich_text(Some(&f), &spans, FontId::Body16, 360, opts);
    let narrow = measure_rich_text(Some(&f), &spans, FontId::Body16, 96, opts);
    assert!(
        narrow.height > wide.height,
        "narrow box must wrap to more lines"
    );
    assert!(narrow.width <= 96);

    let line1_y = (f.line_height(FontId::Body16) / 2) as i32;
    assert_eq!(
        hit_test_rich_text(
            Some(&f),
            &spans,
            FontId::Body16,
            360,
            opts,
            Point::new(8, line1_y)
        ),
        None,
        "badge span without link_id must not report link"
    );
    let link_x = (wide.width.saturating_sub(8)) as i32;
    assert_eq!(
        hit_test_rich_text(
            Some(&f),
            &spans,
            FontId::Body16,
            360,
            opts,
            Point::new(link_x, line1_y),
        ),
        Some(42),
        "link span right edge must hit link_id=42"
    );
}

#[test]
fn charts_hmi_and_iso_qr_v1_through_v4_render_cleanly_in_color_and_mono() {
    // 1. ISO/IEC 18004 V1..V4 matrix invariants
    let cases = [
        (5usize, QrEcc::Low, 1u8, 21u8),
        (24, QrEcc::Low, 2, 25),
        (40, QrEcc::Low, 3, 29),
        (60, QrEcc::Low, 4, 33),
        (10, QrEcc::Medium, 1, 21),
    ];
    for (len, ecc, ver, size) in cases {
        let payload = vec![b'A'; len];
        let qr = QrCode::encode_bytes(&payload, ecc).expect("qr should fit");
        assert_eq!(qr.version(), ver);
        assert_eq!(qr.size(), size);
        // Check 3 finder cores (center 3x3 dark) and 7x7 outer ring
        for &(ox, oy) in &[(0u8, 0u8), (size - 7, 0), (0, size - 7)] {
            assert!(qr.module(ox, oy));
            assert!(!qr.module(ox + 1, oy + 1));
            assert!(qr.module(ox + 3, oy + 3));
            assert!(qr.module(ox + 6, oy + 6));
        }
        // Timing pattern alternates along row 6 / col 6
        assert!(qr.module(8, 6));
        assert!(!qr.module(9, 6));
    }
    assert!(QrCode::encode_bytes(&[0u8; 90], QrEcc::Low).is_none());

    // 2. Waveform ring order & peak decay
    let mut wave = WaveformBuffer::<16>::new();
    for v in -40..=40i16 {
        wave.push(v * 2);
    }
    assert_eq!(wave.len(), 16);
    assert_eq!(wave.peak_hold, 80);
    wave.decay_peak(5);
    assert_eq!(wave.peak_hold, 75);

    // 3. Charts (modes 0, 1, 2), HMI (mode 3), and V2 QR (mode 4) under RGB565 Dark and Monochrome1Bit
    for theme in [Theme::DARK, Theme::MONO_LIGHT] {
        for mode in [0u8, 1u8, 2u8, 3u8, 4u8] {
            let size = match mode {
                0 | 1 | 2 => Size::new(640, 360),
                3 => Size::new(320, 620),
                _ => Size::new(128, 128),
            };
            let qr = QrCode::encode_bytes(b"https://liuli.dev/v4", QrEcc::Medium).unwrap();
            let mut st = Storage::new();
            let mut eng = Engine::<DataConsumerApp>::new_in_place_with_focus(
                &mut st,
                DataConsumerModel {
                    theme,
                    compact_hmi: mode == 3,
                    qr,
                    wave,
                    mode,
                },
                fonts(),
                Rect::new(0, 0, size.width, size.height),
                InstantMs(0),
                InitialFocusRing::OnNavigation,
            )
            .unwrap_or_else(|e| {
                panic!(
                    "init failed mono={} mode={mode}: {e:?}",
                    theme.is_monochrome()
                )
            });
            let mut scr = MemoryScreen::new(size.width, size.height);
            let mut band = vec![0u16; size.width as usize * 8];
            eng.present(&mut scr, &mut band).unwrap_or_else(|e| {
                panic!(
                    "present failed mono={} mode={mode}: {e:?}",
                    theme.is_monochrome()
                )
            });
            let distinct = scr.words().iter().any(|&px| px != scr.words()[0]);
            assert!(distinct, "mode={mode} theme must render non-blank output");
            if theme.is_monochrome() {
                assert!(
                    scr.words().iter().all(|&px| {
                        let r = ((px >> 11) & 0x1F) as i32;
                        let g5 = ((px >> 6) & 0x1F) as i32;
                        let b = (px & 0x1F) as i32;
                        (r - b).abs() <= 1 && (g5 - r).abs() <= 1
                    }),
                    "monochrome render mode={mode} must emit strictly zero-chroma neutral pixels"
                );
            }
        }
    }
}

struct ScrollArbitrationModel {
    spin: SpinBoxState,
    range: RangeSliderState,
    theme: Theme,
}

struct ScrollArbitrationApp;

impl App for ScrollArbitrationApp {
    type Model = ScrollArbitrationModel;
    type Msg = ConsumerMsg;

    fn on_pointer(_: &Self::Model, key: Key, event: PointerEvent) -> Option<Self::Msg> {
        matches!(key.0, 10 | 14).then_some(ConsumerMsg::Pointer(key, event))
    }

    fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
        Some(ConsumerMsg::Action(action))
    }

    fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
        let changed = match msg {
            ConsumerMsg::Pointer(key, ev) => match key.0 {
                10 => m.spin.on_pointer(ev.size, ev, true),
                14 => m.range.on_pointer(ev.size, ev),
                _ => false,
            },
            ConsumerMsg::Action(act) => match act.key.0 {
                10 => m.spin.on_action(act),
                14 => m.range.on_action(act),
                _ => false,
            },
        };
        if changed {
            Change::View
        } else {
            Change::Unchanged
        }
    }

    fn view(m: &Self::Model) -> impl Scene {
        let t = m.theme;
        layout(
            Key(1),
            NodeProps::new()
                .size(Length::Fill(1), Length::Fill(1))
                .padding(EdgeInsets::all(4))
                .bg(t.background),
            move |ui| {
                ui.scroll_y(
                    Key(2),
                    NodeProps::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .gap(8)
                        .scroll_policy(t.scroll_policy(ScrollPolicy::FREE)),
                    |col| {
                        spin_box(col, Key(10), m.spin, Length::Fill(1), t)?;
                        range_slider(col, Key(14), m.range, Length::Fill(1), t)?;
                        col.column(
                            Key(99),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Px(260))
                                .bg(t.surface),
                            |_| Ok(()),
                        )
                    },
                )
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
        match key.0 {
            10 => paint_spin_box(m.spin, SpinBoxSpec::DEFAULT, props, st, canvas),
            14 => paint_range_slider(m.range, props, st, canvas),
            _ => Ok(()),
        }
    }
}

#[test]
fn scroll_container_arbitrates_vertical_drag_vs_tap_and_horizontal_drag() {
    let size = Size::new(240, 180);
    let mut storage = Storage::new();
    let mut engine = Engine::<ScrollArbitrationApp>::new_in_place_with_focus(
        &mut storage,
        ScrollArbitrationModel {
            spin: SpinBoxState::new(100, 0, 500, 5),
            range: RangeSliderState::new(20, 75, 0, 100, 5),
            theme: Theme::DARK,
        },
        fonts(),
        Rect::new(0, 0, size.width, size.height),
        InstantMs(0),
        InitialFocusRing::OnNavigation,
    )
    .unwrap();

    // 1. Short tap on SpinBox `+` button inside scroll_y must increment via PointerUp without scrolling
    let r_spin = engine
        .active_tree()
        .node_by_key(Key(10))
        .unwrap()
        .visible_rect;
    let plus_pt = Point::new(
        r_spin.x + r_spin.w as i32 - 8,
        r_spin.y + r_spin.h as i32 / 2,
    );
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: plus_pt,
            },
            InstantMs(16),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: plus_pt,
            },
            InstantMs(32),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().spin.value, 105);
    assert_eq!(
        engine.active_tree().node_by_key(Key(2)).unwrap().scroll_y,
        0
    );

    // 2. Vertical drag starting over SpinBox must scroll scroll_y WITHOUT stepping SpinBox
    let spin_val = engine.model().spin.value;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(2),
                pos: plus_pt,
            },
            InstantMs(48),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(2),
                pos: Point::new(plus_pt.x, plus_pt.y - 18),
            },
            InstantMs(64),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(2),
                pos: Point::new(plus_pt.x, plus_pt.y - 48),
            },
            InstantMs(80),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(2),
                pos: Point::new(plus_pt.x, plus_pt.y - 48),
            },
            InstantMs(96),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().spin.value, spin_val);
    assert!(engine.active_tree().node_by_key(Key(2)).unwrap().scroll_y > 20);

    // 3. Scroll back to top, then horizontal drag on RangeSlider must update RangeSlider without vertical scroll
    let sc_mid = rect_mid(
        engine
            .active_tree()
            .node_by_key(Key(2))
            .unwrap()
            .visible_rect,
    );
    for (t, dy) in [(112, 24), (128, 64)] {
        if t == 112 {
            engine
                .dispatch(
                    RawInput::PointerDown {
                        id: PointerId(3),
                        pos: sc_mid,
                    },
                    InstantMs(104),
                    false,
                )
                .unwrap();
        }
        engine
            .dispatch(
                RawInput::PointerMove {
                    id: PointerId(3),
                    pos: Point::new(sc_mid.x, sc_mid.y + dy),
                },
                InstantMs(t),
                false,
            )
            .unwrap();
    }
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(3),
                pos: Point::new(sc_mid.x, sc_mid.y + 64),
            },
            InstantMs(144),
            false,
        )
        .unwrap();
    assert_eq!(
        engine.active_tree().node_by_key(Key(2)).unwrap().scroll_y,
        0
    );

    let r_rng = engine
        .active_tree()
        .node_by_key(Key(14))
        .unwrap()
        .visible_rect;
    let from = Point::new(r_rng.x + 14, r_rng.y + r_rng.h as i32 / 2);
    let mid = Point::new(r_rng.x + 48, from.y);
    let to = Point::new(r_rng.x + r_rng.w as i32 * 2 / 5, from.y);
    let low_before = engine.model().range.low;
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(4),
                pos: from,
            },
            InstantMs(160),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(4),
                pos: mid,
            },
            InstantMs(176),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(4),
                pos: to,
            },
            InstantMs(192),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(4),
                pos: to,
            },
            InstantMs(208),
            false,
        )
        .unwrap();
    assert!(engine.model().range.low > low_before);
    assert_eq!(
        engine.active_tree().node_by_key(Key(2)).unwrap().scroll_y,
        0
    );
}

// ---------------------------------------------------------------------------
// 5. Monochrome theme + NUCLEO-U545RE-Q spring cursor, XOR tabs, squeeze & bounce
// ---------------------------------------------------------------------------

struct MonoConsumerModel {
    theme: Theme,
    tab: usize,
    button_taps: u16,
    toggle: bool,
    slider: i16,
    progress: i16,
    cursor: SpringCursor,
    cursor_row: usize,
}

impl MonoConsumerModel {
    fn new(dark: bool) -> Self {
        Self {
            theme: if dark {
                Theme::MONO_COMPACT_DARK
            } else {
                Theme::MONO_COMPACT_LIGHT
            },
            tab: 0,
            button_taps: 0,
            toggle: false,
            slider: 25,
            progress: 30,
            cursor: SpringCursor::new(4, 52),
            cursor_row: 0,
        }
    }
}

enum MonoConsumerMsg {
    Action(UiAction),
    CursorPress(bool),
}

struct MonoConsumerApp;

impl App for MonoConsumerApp {
    type Model = MonoConsumerModel;
    type Msg = MonoConsumerMsg;

    fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
        Some(MonoConsumerMsg::Action(action))
    }

    fn on_pointer(_: &Self::Model, key: Key, ev: PointerEvent) -> Option<Self::Msg> {
        if key == Key(60) {
            match ev.phase {
                PointerPhase::Down => Some(MonoConsumerMsg::CursorPress(true)),
                PointerPhase::Up | PointerPhase::Cancel => {
                    Some(MonoConsumerMsg::CursorPress(false))
                }
                PointerPhase::Move => None,
            }
        } else {
            None
        }
    }

    fn update(m: &mut Self::Model, msg: Self::Msg, now: InstantMs) -> Change {
        match msg {
            MonoConsumerMsg::CursorPress(pressed) => {
                m.cursor.set_pressed(pressed, now);
                Change::View
            }
            MonoConsumerMsg::Action(act) => match (act.key.0, act.kind) {
                (11..=13, ActionKind::Activate) => {
                    m.tab = (act.key.0 - 11) as usize;
                    Change::View
                }
                (20, ActionKind::Activate) => {
                    m.button_taps += 1;
                    m.progress = (m.progress + 35).min(100);
                    Change::View
                }
                (30, ActionKind::Toggle | ActionKind::Activate) => {
                    m.toggle = !m.toggle;
                    Change::View
                }
                (40, ActionKind::SetValue(v)) => {
                    m.slider = v.clamp(0, 100);
                    Change::View
                }
                (40, ActionKind::Adjust(d)) => {
                    m.slider = (m.slider + d * 10).clamp(0, 100);
                    Change::View
                }
                (60, ActionKind::Activate) => {
                    m.cursor_row = (m.cursor_row + 1) % 3;
                    m.cursor.aim((4 + m.cursor_row as i16 * 64) as i16, 52, now);
                    Change::View
                }
                _ => Change::Unchanged,
            },
        }
    }

    fn animations(m: &mut Self::Model, bind: &mut dyn FnMut(Key, &mut dyn Animation)) {
        bind(Key(60), &mut m.cursor);
    }

    fn animation_paints_only(key: Key) -> bool {
        key == Key(60)
    }

    fn paint_model(
        m: &Self::Model,
        key: Key,
        _props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if key == Key(60) {
            let sz = canvas.size();
            for (idx, lbl) in ["SYS", "IO", "NET"].iter().enumerate() {
                canvas.text(
                    Rect::new(10 + idx as i32 * 64, 4, 48, 14),
                    lbl,
                    m.theme.text,
                    FontId::Small12,
                    TextAlign::Start,
                )?;
            }
            m.cursor
                .paint_invert(2, sz.height.saturating_sub(4), true, 1, canvas)?;
        }
        Ok(())
    }

    fn view(m: &Self::Model) -> impl Scene {
        let t = m.theme;
        layout(
            Key(1),
            NodeProps::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(t.background),
            move |ui| {
                ui.column(
                    Key(2),
                    NodeProps::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .padding(EdgeInsets::all(4))
                        .gap(3),
                    move |col| {
                        tabs_in_columns(
                            col,
                            Key(10),
                            &[
                                (Key(11), TextRef::Static("Alpha")),
                                (Key(12), TextRef::Static("Beta")),
                                (Key(13), TextRef::Static("Gamma")),
                            ],
                            Key(11 + m.tab as u32),
                            3,
                            t,
                        )?;
                        col.button(
                            Key(20),
                            NodeProps {
                                text: TextRef::Static("Trigger"),
                                ..t.primary_button()
                            },
                        )?;
                        badge_button(
                            col,
                            [Key(21), Key(22), Key(23)],
                            TextRef::Static("Alerts"),
                            TextRef::Static("3"),
                            t.danger,
                            t,
                        )?;
                        col.row(
                            Key(29),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Content)
                                .gap(6)
                                .align_cross(Align::Center),
                            |row| {
                                row.toggle(Key(30), t.toggle(m.toggle))?;
                                row.slider(Key(40), t.slider(m.slider))
                            },
                        )?;
                        col.progress_bar(Key(50), t.progress_bar(m.progress))?;
                        col.leaf(
                            Key(60),
                            NodeKind::Custom,
                            NodeProps::new()
                                .size(Length::Fill(1), Length::Px(20))
                                .bg(t.surface)
                                .border(t.border, 1)
                                .clickable(true)
                                .focusable(true)
                                .paint_mode(PaintMode::Override),
                        )
                    },
                )
            },
        )
    }
}

#[test]
fn u545_spring_cursor_stretches_reverses_squeezes_and_settles() {
    let mut cursor = SpringCursor::new(10, 40);
    assert_eq!(cursor.span(), (10, 40));

    // Aim rightward -> trailing edge (DEFAULT) lags leading edge (BOUNCY) so span widens mid-flight
    // and leads past destination before settling smoothly to (90, 40).
    cursor.aim(90, 40, InstantMs(0));
    let mut max_w = 40u16;
    let mut max_end = 50i16;
    for t in (8..=760).step_by(8) {
        let _ = cursor.advance(InstantMs(t));
        let (o, w) = cursor.span();
        max_w = max_w.max(w);
        max_end = max_end.max(o + w as i16);
    }
    assert!(
        max_w > 44,
        "dual-edge spring cursor must stretch mid-flight (max_w={max_w})"
    );
    assert!(
        max_end > 130,
        "bouncy leading edge must overshoot gently before settling (max_end={max_end})"
    );
    assert_eq!(cursor.span(), (90, 40));
    assert_eq!(cursor.next_wakeup(InstantMs(760)), NextWakeup::OnEvent);

    // Mid-flight reversal must preserve continuous position without teleporting.
    cursor.aim(20, 40, InstantMs(500));
    let _ = cursor.advance(InstantMs(532));
    let before_rev = cursor.span().0;
    cursor.aim(100, 40, InstantMs(532));
    assert_eq!(
        cursor.span().0,
        before_rev,
        "mid-flight retargeting must keep origin continuous at event boundary"
    );
    for t in (540..=1100).step_by(8) {
        let _ = cursor.advance(InstantMs(t));
    }
    assert_eq!(cursor.span(), (100, 40));

    // Press inward contraction squeezes extent symmetrically and recovers cleanly on release.
    cursor.set_pressed(true, InstantMs(1100));
    for t in (1108..=1350).step_by(8) {
        let _ = cursor.advance(InstantMs(t));
    }
    assert!(cursor.span().1 < 40);
    cursor.set_pressed(false, InstantMs(1350));
    for t in (1358..=1800).step_by(8) {
        let _ = cursor.advance(InstantMs(t));
    }
    assert_eq!(cursor.span(), (100, 40));
    assert_eq!(cursor.next_wakeup(InstantMs(1800)), NextWakeup::OnEvent);
}

#[test]
fn mono_compact_theme_xor_tabs_button_squeeze_toggle_stretch_and_ssd1306() {
    let f = fonts();
    for dark in [true, false] {
        let size = Size::new(220, 160);
        let mut storage = Storage::new();
        let mut engine = Engine::<MonoConsumerApp>::new_in_place_with_focus(
            &mut storage,
            MonoConsumerModel::new(dark),
            fonts(),
            Rect::new(0, 0, size.width, size.height),
            InstantMs(0),
            InitialFocusRing::Visible,
        )
        .unwrap();
        let mut screen = MemoryScreen::new(size.width, size.height);
        let mut scratch = vec![0u16; size.width as usize * 8];
        let mut present_and_verify = |eng: &mut Engine<'_, '_, MonoConsumerApp>,
                                      scr: &mut MemoryScreen| {
            eng.present(scr, &mut scratch).unwrap();
            let ref_scr = liuli_sim::screen::render_reference_fullscreen(
                eng.active_commands(),
                eng.active_tree(),
                &f,
            );
            assert_eq!(
                scr.words(),
                ref_scr.words(),
                "BandTarget != reference for dark={dark}"
            );
            assert!(
                scr.words().iter().all(|&p| {
                    let r5 = (p >> 11) & 0x1F;
                    let b5 = p & 0x1F;
                    r5 == b5
                }),
                "non-neutral chroma pixel on mono theme dark={dark}"
            );
        };
        present_and_verify(&mut engine, &mut screen);

        // 1. Switch Tab 0 -> Tab 1: verify U545 IndicatorShape::Invert slides mid-flight and inverts glyphs.
        let tab1_r = engine
            .active_tree()
            .node_by_key(Key(12))
            .unwrap()
            .layout_rect;
        let tab1_mid = rect_mid(tab1_r);
        let mut now = 16u64;
        assert!(
            engine
                .dispatch(
                    RawInput::PointerDown {
                        id: PointerId(1),
                        pos: tab1_mid,
                    },
                    InstantMs(now),
                    false,
                )
                .unwrap()
        );
        present_and_verify(&mut engine, &mut screen);
        now += 16;
        assert!(
            engine
                .dispatch(
                    RawInput::PointerUp {
                        id: PointerId(1),
                        pos: tab1_mid,
                    },
                    InstantMs(now),
                    false,
                )
                .unwrap()
        );
        assert_eq!(engine.model().tab, 1);
        present_and_verify(&mut engine, &mut screen);
        let mut tab_frames = Vec::new();
        for dt in [40, 80, 130, 260] {
            now += dt;
            engine.tick(InstantMs(now)).unwrap();
            present_and_verify(&mut engine, &mut screen);
            tab_frames.push(screen.words().to_vec());
        }
        assert_ne!(tab_frames[0], tab_frames[3]);
        assert_eq!(engine.wakeup(InstantMs(now)), NextWakeup::OnEvent);

        // Verify selected tab pill center inverted cleanly over background vs text glyphs:
        let fg_word = if dark { 0xFFFF } else { 0x0000 };
        let bg_word = if dark { 0x0000 } else { 0xFFFF };
        let mut has_inverted_bg = false;
        let mut has_inverted_glyph = false;
        for y in tab1_r.y + 3..tab1_r.y + tab1_r.h as i32 - 3 {
            for x in tab1_r.x + 3..tab1_r.x + tab1_r.w as i32 - 3 {
                let px = screen.pixel(x as u32, y as u32);
                if px == fg_word {
                    has_inverted_bg = true;
                } else if px == bg_word {
                    has_inverted_glyph = true;
                }
            }
        }
        assert!(
            has_inverted_bg && has_inverted_glyph,
            "selected Invert tab must show inverted label"
        );

        // 2. Press & release button -> U545 inward XOR squeeze changes interior pixels and settles back.
        let btn_r = engine
            .active_tree()
            .node_by_key(Key(20))
            .unwrap()
            .layout_rect;
        let btn_before = screen.words().to_vec();
        now += 20;
        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(2),
                    pos: rect_mid(btn_r),
                },
                InstantMs(now),
                false,
            )
            .unwrap();
        now += 64;
        engine.tick(InstantMs(now)).unwrap();
        present_and_verify(&mut engine, &mut screen);
        let btn_pressed = screen.words().to_vec();
        assert_ne!(btn_before, btn_pressed);
        now += 16;
        engine
            .dispatch(
                RawInput::PointerUp {
                    id: PointerId(2),
                    pos: rect_mid(btn_r),
                },
                InstantMs(now),
                false,
            )
            .unwrap();
        assert_eq!(engine.model().button_taps, 1);
        now += 260;
        engine.tick(InstantMs(now)).unwrap();
        present_and_verify(&mut engine, &mut screen);

        // 3. Flip Toggle -> U545 dual-edge stretch & bounce intermediate frames differ from idle.
        let tog_r = engine
            .active_tree()
            .node_by_key(Key(30))
            .unwrap()
            .layout_rect;
        let tog_mid = rect_mid(tog_r);
        now += 20;
        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(3),
                    pos: tog_mid,
                },
                InstantMs(now),
                false,
            )
            .unwrap();
        now += 16;
        engine
            .dispatch(
                RawInput::PointerUp {
                    id: PointerId(3),
                    pos: tog_mid,
                },
                InstantMs(now),
                false,
            )
            .unwrap();
        assert!(engine.model().toggle);
        now += 64;
        engine.tick(InstantMs(now)).unwrap();
        present_and_verify(&mut engine, &mut screen);
        let mid_tog = screen.words().to_vec();
        now += 260;
        engine.tick(InstantMs(now)).unwrap();
        present_and_verify(&mut engine, &mut screen);
        assert_ne!(mid_tog, screen.words());
        assert_eq!(engine.wakeup(InstantMs(now)), NextWakeup::OnEvent);

        // 3b. Tap custom SpringCursor surface -> U545 dual-edge cursor slides across items and settles cleanly.
        let cur_r = engine
            .active_tree()
            .node_by_key(Key(60))
            .unwrap()
            .layout_rect;
        let cur_mid = rect_mid(cur_r);
        now += 20;
        engine
            .dispatch(
                RawInput::PointerDown {
                    id: PointerId(4),
                    pos: cur_mid,
                },
                InstantMs(now),
                false,
            )
            .unwrap();
        now += 16;
        engine
            .dispatch(
                RawInput::PointerUp {
                    id: PointerId(4),
                    pos: cur_mid,
                },
                InstantMs(now),
                false,
            )
            .unwrap();
        assert_eq!(engine.model().cursor_row, 1);
        present_and_verify(&mut engine, &mut screen);
        now += 96;
        engine.tick(InstantMs(now)).unwrap();
        present_and_verify(&mut engine, &mut screen);
        let cur_mid_frame = screen.words().to_vec();
        for _ in 0..8 {
            now += 100;
            engine.tick(InstantMs(now)).unwrap();
        }
        present_and_verify(&mut engine, &mut screen);
        assert_ne!(cur_mid_frame, screen.words());
        assert_eq!(engine.wakeup(InstantMs(now)), NextWakeup::OnEvent);
    }

    // 4. Verify 1-bit driver pipeline compatibility via Ssd1306 (128x64).
    let mut micro_storage = Storage::new();
    let mut micro_engine = Engine::<MonoConsumerApp>::new_in_place_with_focus(
        &mut micro_storage,
        MonoConsumerModel {
            theme: Theme::mono_for_viewport(Size::new(128, 64), true),
            ..MonoConsumerModel::new(true)
        },
        fonts(),
        Rect::new(0, 0, 128, 64),
        InstantMs(0),
        InitialFocusRing::Visible,
    )
    .unwrap();
    let mut m_screen = MemoryScreen::new(128, 64);
    let mut m_scratch = vec![0u16; 128 * 8];
    micro_engine.present(&mut m_screen, &mut m_scratch).unwrap();
    let mut ssd = Ssd1306::new(SpyMonoBus::default(), 128, 64);
    ssd.init().unwrap();
    let mut page_buf = [0u8; 128];
    for band_y in (0..64).step_by(8) {
        let off = band_y * 128;
        ssd.flush_rgb565_band(
            Rect::new(0, band_y as i32, 128, 8),
            &m_screen.words()[off..off + 128 * 8],
            &mut page_buf,
            128,
        )
        .unwrap();
    }
    assert!(ssd.into_bus().pixel_bytes.iter().any(|&b| b != 0));
}
