#![cfg(feature = "design-system")]

use core::convert::Infallible;
use liuli::prelude::*;
use liuli::render::drivers::{DisplayCmdBus, Ssd1306};
use liuli_sim::screen::MemoryScreen;
use liuli_widgets::*;

const SETTINGS_LF4: &[u8] = include_bytes!("assets/settings.lf4");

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
                .with_digit_cursor(0)
                .with_suffix(" C"),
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
    type ViewState = ();
    type Msg = ConsumerMsg;

    fn on_pointer(_: &Self::Model, key: Key, event: PointerEvent) -> Option<Self::Msg> {
        matches!(key.0, 10 | 11 | 12 | 14 | 16 | 17 | 18 | 19 | 20)
            .then_some(ConsumerMsg::Pointer(key, event))
    }

    fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
        Some(ConsumerMsg::Action(action))
    }

    fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
        let changed = match msg {
            ConsumerMsg::Pointer(key, ev) => match key.0 {
                10 => m.spin.on_pointer(ev.size, ev),
                11 => m.pin.on_pointer(ev.size, ev),
                12 => m.ipv4.on_pointer(ev.size, ev),
                14 => m.range.on_pointer(ev.size, ev),
                16 => m.date.on_pointer(ev.size, ev),
                17 => m.cal.on_pointer(ev.size, ev),
                18 => m.time.on_pointer(ev.size, ev),
                19 => m.repeat.on_pointer(ev.size, ev),
                20 => m.dur.on_pointer(ev.size, ev),
                _ => false,
            },
            ConsumerMsg::Action(act) => match act.key.0 {
                10 => m.spin.on_action(act),
                11 => m.pin.on_action(act),
                12 => m.ipv4.on_action(act),
                13 => m.hex.on_action(act),
                14 => m.range.on_action(act),
                15 => match act.kind {
                    ActionKind::SetValue(k) => {
                        let next = k.clamp(2700, 6500);
                        let diff = next != m.kelvin;
                        m.kelvin = next;
                        diff
                    }
                    _ => false,
                },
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
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .padding(EdgeInsets::all(if m.compact_128x64 { 2 } else { 6 }))
                .bg(t.background)
                .monochrome(t.is_monochrome()),
            move |ui| {
                if m.compact_128x64 {
                    ui.column(
                        Key(2),
                        Props::new().size(Length::Fill(1), Length::Fill(1)).gap(4),
                        |col| {
                            date_picker(col, Key(16), m.date, Length::Fill(1), 24, t)?;
                            softkey_bar(col, 30, &["Prev", "Set", "Ok"], Some(1), t)
                        },
                    )
                } else {
                    ui.column(
                        Key(2),
                        Props::new().size(Length::Fill(1), Length::Fill(1)).gap(4),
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
            10 => paint_spin_box(m.spin, props, st, canvas),
            11 => paint_pin_input(&m.pin, props, st, canvas),
            12 => paint_ipv4_input(m.ipv4, props, st, canvas),
            13 => paint_hex_input(m.hex, props, st, canvas),
            14 => paint_range_slider(m.range, props, st, canvas),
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

    let mut full = SpinBoxState::new(i32::MAX, i32::MIN, i32::MAX, 1).with_wrap(true);
    full.step_by(1);
    assert_eq!(full.value, i32::MIN);
    let mut range = RangeSliderState::new(0, 20, -50, 50, 5);
    range.step_active(i32::MAX);
    assert_eq!(range.low, 20);
    range.step_active(i32::MIN);
    assert_eq!(range.low, -50);
    let mut pin = PinInputState::<4>::new(false);
    pin.step_pending(1);
    pin.step_pending(i32::MAX);
    assert_eq!(pin.pending_digit, ((1 + i64::from(i32::MAX)) % 11) as u8);
    let mut ip = Ipv4InputState::new([1; 4]);
    ip.step(i32::MAX);
    assert_eq!(ip.octets[0], 0);
    let mut hex = HexInputState::new(0x10, 2);
    hex.step_active_nibble(i32::MAX);
    assert_eq!(hex.value, 0);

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
    let pin_pt = Point::new(
        r_pin.x + (r_pin.w as i32 / 8).max(4),
        r_pin.y + (r_pin.h as i32 / 2),
    );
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
    type ViewState = ();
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
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .padding(EdgeInsets::all(4))
                .bg(t.background)
                .monochrome(t.is_monochrome()),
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
                        Props::new().size(Length::Fill(1), Length::Fill(1)).gap(4),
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
                paint_rich_text_with(&spans, RichTextOptions::DEFAULT, props, canvas)
            }
            101 => paint_telemetry_chart(
                &[s0, s1],
                ChartAxisSpec::DEFAULT
                    .with_auto_range(true)
                    .with_x_labels(&["0", "5"])
                    .with_unit("%"),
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
            102 => paint_area_chart(s0, ChartAxisSpec::DEFAULT, props, canvas),
            103 => paint_stacked_bar_chart(&[s0, s1], 140, props, canvas),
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
                props,
                canvas,
            ),
            106 => paint_segmented_arc_gauge(7, 10, 6, 8, "70%", props, canvas),
            107 => paint_waveform(&m.wave, -100, 100, true, props, canvas),
            108 => paint_status_grid(
                2,
                3,
                &[10, 50, 90, 20, 75, 40],
                0,
                100,
                rgb8(34, 197, 94),
                rgb8(239, 68, 68),
                props,
                canvas,
            ),
            109 => paint_vu_meter(72, 100, 88, 12, false, props, canvas),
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
            Size::new(360, 32),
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
            Size::new(360, 32),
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
            if mode == 3 {
                let badge = eng.active_tree().node_by_key(Key(202)).unwrap();
                assert_eq!(badge.kind, NodeKind::Label);
                assert_eq!((badge.layout_rect.w, badge.layout_rect.h), (14, 14));
                let icon = eng
                    .active_commands()
                    .as_slice()
                    .iter()
                    .find_map(|command| match *command {
                        liuli::core::paint::PaintCmd::Icon {
                            kind: IconKind::Sliders,
                            rect,
                            clip,
                            ..
                        } if badge.layout_rect.intersects(rect) => Some(rect.intersect(clip)),
                        _ => None,
                    })
                    .expect("compact form row is missing its status icon");
                assert_eq!(badge.layout_rect.intersect(icon), icon);
                let first = scr.pixel(icon.x as u32, icon.y as u32);
                assert!(
                    (icon.y..icon.bottom64() as i32).any(|y| (icon.x..icon.right64() as i32)
                        .any(|x| scr.pixel(x as u32, y as u32) != first)),
                    "no contrast in the form row icon at {icon:?}"
                );
            }
            if mode == 0 {
                let line_height = fonts().line_height(FontId::Small12);
                for (key, count) in [(Key(101), 2), (Key(102), 1)] {
                    let chart = eng.active_tree().node_by_key(key).unwrap().layout_rect;
                    let plot = telemetry_plot_rect_with_line_height(
                        Size::new(chart.w, chart.h),
                        &ChartAxisSpec::DEFAULT,
                        count,
                        line_height,
                    );
                    let legends: Vec<_> = eng
                        .active_commands()
                        .as_slice()
                        .iter()
                        .filter_map(|cmd| {
                            if let liuli::core::paint::PaintCmd::InlineText {
                                pos,
                                clip,
                                bytes,
                                len: 3,
                                ..
                            } = cmd
                                && chart.contains_point(*pos)
                                && matches!(&bytes[..3], b"CH1" | b"CH2")
                            {
                                Some(clip)
                            } else {
                                None
                            }
                        })
                        .collect();
                    assert_eq!(legends.len(), count);
                    for clip in legends {
                        assert_eq!(clip.h, line_height);
                        assert!(clip.bottom64() <= i64::from(chart.y + plot.y));
                    }
                }
            }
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
    type ViewState = ();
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
                10 => m.spin.on_pointer(ev.size, ev),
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
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .padding(EdgeInsets::all(4))
                .bg(t.background)
                .monochrome(t.is_monochrome()),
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
                            Props::new()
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
            10 => paint_spin_box(m.spin, props, st, canvas),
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
// 5. Monochrome theme + spring cursor, XOR tabs, squeeze & bounce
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
    type ViewState = ();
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
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(t.background),
            move |ui| {
                ui.column(
                    Key(2),
                    Props::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .padding(EdgeInsets::all(4))
                        .gap(3),
                    move |col| {
                        tab_strip(
                            col,
                            Key(10),
                            &[
                                (Key(11), TextRef::Static("Alpha")),
                                (Key(12), TextRef::Static("Beta")),
                                (Key(13), TextRef::Static("Gamma")),
                            ],
                            Key(11 + m.tab as u32),
                            TabLayout::Columns(3),
                            t,
                        )?;
                        col.button(Key(20), t.primary_button().text(TextRef::Static("Trigger")))?;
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
                                ThemedUi::new(row, t).slider(Key(40), m.slider)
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
fn monochrome_spring_cursor_stretches_reverses_squeezes_and_settles() {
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

        // 1. Switch Tab 0 -> Tab 1: verify IndicatorShape::Invert slides mid-flight and inverts glyphs.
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

        // 2. Press & release button -> inward XOR squeeze changes interior pixels and settles back.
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

        // 3. Flip Toggle -> dual-edge stretch & bounce intermediate frames differ from idle.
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

        // 3b. Tap custom SpringCursor surface -> dual-edge cursor slides across items and settles cleanly.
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

#[test]
fn roller_and_datetime_wheels_support_drag_inertia_wrap_and_reduced_motion() {
    use liuli_widgets::{
        CalendarDate, CalendarState, DatePickerState, DurationPickerState, HexInputState,
        RangeSliderState, RollerState, SwipeDismiss, TimeOfDay, TimePickerState, WeekdayRepeat,
        WeekdayRepeatState, calendar, date_picker, duration_picker, duration_picker_sized,
        hex_input, paint_calendar, paint_date_picker, paint_duration_picker, paint_hex_input,
        paint_range_slider, paint_roller, paint_time_picker, paint_weekday_repeat, range_slider,
        roller, time_picker, weekday_repeat,
    };

    const OPTS: &[&str] = &["Slow", "Normal", "Turbo"];

    struct WheelTestModel {
        roller: RollerState<'static>,
        date: DatePickerState,
        time: TimePickerState,
        dur_wheel: DurationPickerState,
        dur_compact: DurationPickerState,
        hex: HexInputState,
        range: RangeSliderState,
        repeat: WeekdayRepeatState,
        cal: CalendarState,
        theme: Theme,
    }

    enum WheelMsg {
        Pointer(Key, PointerEvent),
        Action(UiAction),
    }

    struct WheelTestApp;

    impl App for WheelTestApp {
        type Model = WheelTestModel;
        type ViewState = ();
        type Msg = WheelMsg;

        fn on_pointer(_: &Self::Model, key: Key, ev: PointerEvent) -> Option<Self::Msg> {
            matches!(key.0, 10..=18).then_some(WheelMsg::Pointer(key, ev))
        }

        fn on_action(_: &Self::Model, act: UiAction) -> Option<Self::Msg> {
            Some(WheelMsg::Action(act))
        }

        fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
            let changed = match msg {
                WheelMsg::Pointer(k, ev) => match k.0 {
                    10 => m.roller.on_pointer(ev.size, ev),
                    11 => m.date.on_pointer(ev.size, ev),
                    12 => m.time.on_pointer(ev.size, ev),
                    13 => m.dur_wheel.on_pointer(ev.size, ev),
                    14 => m.dur_compact.on_pointer(ev.size, ev),
                    15 => m.hex.on_pointer(ev.size, ev),
                    16 => m.range.on_pointer(ev.size, ev),
                    17 => m.repeat.on_pointer(ev.size, ev),
                    18 => m.cal.on_pointer(ev.size, ev),
                    _ => false,
                },
                WheelMsg::Action(act) => match act.key.0 {
                    10 => m.roller.handle_action(act.kind),
                    11 => m.date.on_action(act),
                    12 => m.time.on_action(act),
                    13 => m.dur_wheel.on_action(act),
                    14 => m.dur_compact.on_action(act),
                    15 => m.hex.on_action(act),
                    16 => m.range.on_action(act),
                    17 => m.repeat.on_action(act),
                    18 => m.cal.on_action(act),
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
                Props::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .bg(t.background)
                    .monochrome(t.is_monochrome()),
                move |ui| {
                    ui.scroll_y(
                        Key(2),
                        NodeProps::new()
                            .size(Length::Fill(1), Length::Fill(1))
                            .gap(6)
                            .scroll_policy(t.scroll_policy(ScrollPolicy::FREE)),
                        |col| {
                            roller(col, Key(10), Length::Fill(1), 72, m.roller, t)?;
                            date_picker(col, Key(11), m.date, Length::Fill(1), 72, t)?;
                            time_picker(col, Key(12), m.time, Length::Fill(1), 72, t)?;
                            duration_picker_sized(
                                col,
                                Key(13),
                                m.dur_wheel,
                                Length::Fill(1),
                                72,
                                t,
                            )?;
                            duration_picker(col, Key(14), m.dur_compact, Length::Fill(1), t)?;
                            hex_input(col, Key(15), m.hex, Length::Fill(1), t)?;
                            range_slider(col, Key(16), m.range, Length::Fill(1), t)?;
                            weekday_repeat(col, Key(17), m.repeat, Length::Fill(1), t)?;
                            calendar(col, Key(18), m.cal, Length::Fill(1), 68, t)?;
                            col.column(
                                Key(99),
                                Props::new()
                                    .width(Length::Fill(1))
                                    .height(Length::Px(240))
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
                10 => paint_roller(m.roller, props, st, canvas),
                11 => paint_date_picker(m.date, props, st, canvas),
                12 => paint_time_picker(m.time, props, st, canvas),
                13 => paint_duration_picker(m.dur_wheel, props, st, canvas),
                14 => paint_duration_picker(m.dur_compact, props, st, canvas),
                15 => paint_hex_input(m.hex, props, st, canvas),
                16 => paint_range_slider(m.range, props, st, canvas),
                17 => paint_weekday_repeat(m.repeat, None, props, st, canvas),
                18 => paint_calendar(m.cal, props, st, canvas),
                _ => Ok(()),
            }
        }
    }

    let size = Size::new(220, 620);
    let mut storage = Storage::new();
    let mut engine = Engine::<WheelTestApp>::new_in_place_with_focus(
        &mut storage,
        WheelTestModel {
            roller: RollerState::new(OPTS, 2, true),
            date: DatePickerState::new(CalendarDate::new(2026, 11, 15)),
            time: TimePickerState::new(TimeOfDay::new(8, 30, 15), true, true),
            dur_wheel: DurationPickerState::new(900, 36_000),
            dur_compact: DurationPickerState::new(300, 36_000),
            hex: HexInputState::new(0x1234, 4),
            range: RangeSliderState::new(50, 50, 0, 100, 5),
            repeat: WeekdayRepeatState::new(WeekdayRepeat::NONE),
            cal: CalendarState::new(CalendarDate::new(2026, 5, 10)),
            theme: Theme::DARK,
        },
        fonts(),
        Rect::new(0, 0, size.width, size.height),
        InstantMs(0),
        InitialFocusRing::OnNavigation,
    )
    .unwrap();

    let mut scr = MemoryScreen::new(size.width, size.height);
    let mut scratch = vec![0u16; (size.width * 16) as usize];
    engine.present(&mut scr, &mut scratch).unwrap();

    let crop = |scr: &MemoryScreen, r: Rect| -> Vec<u16> {
        let mut out = Vec::new();
        for y in r.y.max(0)..(r.y + r.h as i32).min(size.height as i32) {
            for x in r.x.max(0)..(r.x + r.w as i32).min(size.width as i32) {
                out.push(scr.pixel(x as u32, y as u32));
            }
        }
        out
    };

    // 1. Roller vertical drag inside ScrollY: tracks finger 1:1 without scrolling page, wraps 2 -> 0 forward, and animates settle!
    let r_roller = engine
        .active_tree()
        .node_by_key(Key(10))
        .unwrap()
        .visible_rect;
    let idle_px = crop(&scr, r_roller);
    let p0 = Point::new(
        r_roller.x + r_roller.w as i32 / 2,
        r_roller.y + r_roller.h as i32 / 2,
    );
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(1),
                pos: p0,
            },
            InstantMs(10),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(1),
                pos: Point::new(p0.x, p0.y - 10),
            },
            InstantMs(26),
            false,
        )
        .unwrap();
    engine.present(&mut scr, &mut scratch).unwrap();
    let drag_partial_px = crop(&scr, r_roller);
    assert_ne!(
        drag_partial_px, idle_px,
        "roller must shift sub-row pixels live during drag"
    );
    assert_eq!(
        engine.active_tree().node_by_key(Key(2)).unwrap().scroll_y,
        0
    );

    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(1),
                pos: Point::new(p0.x, p0.y - 26),
            },
            InstantMs(42),
            false,
        )
        .unwrap();
    assert_eq!(
        engine.model().roller.selected,
        0,
        "dragging upward from last item (2) must wrap forward to 0"
    );
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(p0.x, p0.y - 28),
            },
            InstantMs(58),
            false,
        )
        .unwrap();
    engine.present(&mut scr, &mut scratch).unwrap();
    let release_px = crop(&scr, r_roller);
    engine.tick(InstantMs(120)).unwrap();
    engine.present(&mut scr, &mut scratch).unwrap();
    let mid_settle_px = crop(&scr, r_roller);
    for t in (150..=300).step_by(30) {
        engine.tick(InstantMs(t)).unwrap();
    }
    engine.present(&mut scr, &mut scratch).unwrap();
    let settled_px = crop(&scr, r_roller);
    assert_ne!(
        release_px, settled_px,
        "roller release from off-center drag must animate smoothly into detent"
    );
    assert_ne!(mid_settle_px, release_px);

    // 2. Roller neighbor row taps: top neighbor rolls -1 (0 -> 2), bottom neighbor rolls +1 (2 -> 0)
    let top_pt = Point::new(p0.x, r_roller.y + 6);
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(2),
                pos: top_pt,
            },
            InstantMs(320),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(2),
                pos: top_pt,
            },
            InstantMs(336),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().roller.selected, 2);
    // Verify wrap 2 -> 0 via bottom tap animates forward (custom_anim > 2000 -> 3000 range, never backwards!)
    for t in (360..=540).step_by(30) {
        engine.tick(InstantMs(t)).unwrap();
    }
    let bot_pt = Point::new(p0.x, r_roller.y + r_roller.h as i32 - 6);
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(3),
                pos: bot_pt,
            },
            InstantMs(560),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(3),
                pos: bot_pt,
            },
            InstantMs(576),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().roller.selected, 0);
    engine.tick(InstantMs(620)).unwrap();
    let anim_v = engine.custom_anim_value(Key(10), 0).unwrap();
    assert!(
        anim_v > 0,
        "cyclic wrap 2 -> 0 must roll forward monotonically instead of reversing across intermediate items"
    );
    for t in (650..=820).step_by(30) {
        engine.tick(InstantMs(t)).unwrap();
    }

    // 3. DatePicker & TimePicker & DurationPickerSized column-specific vertical drag + animation
    let r_date = engine
        .active_tree()
        .node_by_key(Key(11))
        .unwrap()
        .visible_rect;
    let month_pt = Point::new(
        r_date.x + (r_date.w * 55 / 100) as i32,
        r_date.y + r_date.h as i32 / 2,
    );
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(4),
                pos: month_pt,
            },
            InstantMs(840),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(4),
                pos: Point::new(month_pt.x, month_pt.y - 28),
            },
            InstantMs(856),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(4),
                pos: Point::new(month_pt.x, month_pt.y - 28),
            },
            InstantMs(872),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().date.date.month, 12);
    assert_eq!(engine.model().date.date.year, 2026);
    assert_eq!(engine.model().date.date.day, 15);

    let r_time = engine
        .active_tree()
        .node_by_key(Key(12))
        .unwrap()
        .visible_rect;
    let min_pt = Point::new(
        r_time.x + r_time.w as i32 / 2,
        r_time.y + r_time.h as i32 / 2,
    );
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(5),
                pos: min_pt,
            },
            InstantMs(900),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(5),
                pos: Point::new(min_pt.x, min_pt.y - 28),
            },
            InstantMs(916),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(5),
                pos: Point::new(min_pt.x, min_pt.y - 28),
            },
            InstantMs(932),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().time.time.minute, 31);
    // Fast flick on TimePicker minute column advances multiple minutes in one flick:
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(51),
                pos: min_pt,
            },
            InstantMs(934),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(51),
                pos: Point::new(min_pt.x, min_pt.y - 8),
            },
            InstantMs(938),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(51),
                pos: Point::new(min_pt.x, min_pt.y - 34),
            },
            InstantMs(942),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(51),
                pos: Point::new(min_pt.x, min_pt.y - 34),
            },
            InstantMs(946),
            false,
        )
        .unwrap();
    assert!(
        engine.model().time.time.minute >= 34,
        "fast vertical flick must coast multiple rows beyond dragged displacement"
    );

    let r_dur_w = engine
        .active_tree()
        .node_by_key(Key(13))
        .unwrap()
        .visible_rect;
    let sec_pt = Point::new(
        r_dur_w.x + (r_dur_w.w * 82 / 100) as i32,
        r_dur_w.y + r_dur_w.h as i32 / 2,
    );
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(6),
                pos: sec_pt,
            },
            InstantMs(950),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(6),
                pos: Point::new(sec_pt.x, sec_pt.y - 28),
            },
            InstantMs(966),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(6),
                pos: Point::new(sec_pt.x, sec_pt.y - 28),
            },
            InstantMs(982),
            false,
        )
        .unwrap();
    assert!(engine.model().dur_wheel.total_seconds > 900);

    // 4. HexInput tap inside ScrollY, RangeSlider overlapping thumbs (50 == 50) unsticking, WeekdayRepeat drag-paint, Calendar swipe
    let r_hex = engine
        .active_tree()
        .node_by_key(Key(15))
        .unwrap()
        .visible_rect;
    let hex_last = Point::new(r_hex.x + r_hex.w as i32 - 12, r_hex.y + 4);
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(7),
                pos: hex_last,
            },
            InstantMs(1000),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(7),
                pos: hex_last,
            },
            InstantMs(1016),
            false,
        )
        .unwrap();
    assert_eq!(engine.model().hex.active_nibble, 3);

    let r_rng = engine
        .active_tree()
        .node_by_key(Key(16))
        .unwrap()
        .visible_rect;
    let rng_right = Point::new(
        r_rng.x + (r_rng.w * 80 / 100) as i32,
        r_rng.y + r_rng.h as i32 / 2,
    );
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(8),
                pos: rng_right,
            },
            InstantMs(1030),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(8),
                pos: rng_right,
            },
            InstantMs(1046),
            false,
        )
        .unwrap();
    assert!(
        engine.model().range.high > 50,
        "overlapping thumbs must unstick when tapping/dragging right"
    );

    let r_rep = engine
        .active_tree()
        .node_by_key(Key(17))
        .unwrap()
        .visible_rect;
    let rep_start = Point::new(r_rep.x + 8, r_rep.y + r_rep.h as i32 / 2);
    let rep_end = Point::new(r_rep.x + (r_rep.w * 60 / 100) as i32, rep_start.y);
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(9),
                pos: rep_start,
            },
            InstantMs(1060),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(9),
                pos: rep_end,
            },
            InstantMs(1076),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(9),
                pos: rep_end,
            },
            InstantMs(1092),
            false,
        )
        .unwrap();
    assert!(
        engine.model().repeat.mask.0.count_ones() >= 2,
        "weekday_repeat must drag-paint across swept days"
    );

    let r_cal = engine
        .active_tree()
        .node_by_key(Key(18))
        .unwrap()
        .visible_rect;
    let cal_c = Point::new(r_cal.x + r_cal.w as i32 / 2, r_cal.y + r_cal.h as i32 / 2);
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(10),
                pos: cal_c,
            },
            InstantMs(1110),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(10),
                pos: Point::new(cal_c.x - 32, cal_c.y),
            },
            InstantMs(1126),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(10),
                pos: Point::new(cal_c.x - 32, cal_c.y),
            },
            InstantMs(1142),
            false,
        )
        .unwrap();
    assert_eq!(
        engine.model().cal.view_month,
        6,
        "horizontal swipe left on calendar must advance month"
    );

    // 5. Compact single-row duration_picker inside ScrollY yields vertical drag to ScrollY!
    let r_compact = engine
        .active_tree()
        .node_by_key(Key(14))
        .unwrap()
        .visible_rect;
    let cp = Point::new(r_compact.x + 20, r_compact.y + r_compact.h as i32 / 2);
    engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(11),
                pos: cp,
            },
            InstantMs(1160),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerMove {
                id: PointerId(11),
                pos: Point::new(cp.x, cp.y - 36),
            },
            InstantMs(1176),
            false,
        )
        .unwrap();
    engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(11),
                pos: Point::new(cp.x, cp.y - 36),
            },
            InstantMs(1192),
            false,
        )
        .unwrap();
    assert!(
        engine.active_tree().node_by_key(Key(2)).unwrap().scroll_y > 0,
        "vertical drag over compact single-row picker must scroll parent ScrollY"
    );

    // 6. SwipeDismiss preserves fling velocity when TouchTracker emits Up at same pos as last Move
    let mut sd = SwipeDismiss::new(60, 160);
    let _ = sd.handle_pointer(
        PointerEvent {
            phase: PointerPhase::Down,
            rtl: false,
            local: Point::new(10, 10),
            delta: Point::new(8, 0),
            size: Size::new(160, 32),
        },
        InstantMs(0),
    );
    let _ = sd.handle_pointer(
        PointerEvent {
            phase: PointerPhase::Move,
            rtl: false,
            local: Point::new(34, 10),
            delta: Point::new(32, 0),
            size: Size::new(160, 32),
        },
        InstantMs(16),
    );
    // TouchTracker lift repeats delta = 32 (zero step on Up itself):
    let (dismissed, _) = sd.handle_pointer(
        PointerEvent {
            phase: PointerPhase::Up,
            rtl: false,
            local: Point::new(34, 10),
            delta: Point::new(32, 0),
            size: Size::new(160, 32),
        },
        InstantMs(32),
    );
    assert!(
        dismissed,
        "fast horizontal flick < threshold_px must dismiss using last Move velocity"
    );

    // 7. Reduced motion (Theme::EINK_LIGHT) settles roller in 0 frames with zero wakeups
    let mut eink_storage = Storage::new();
    let mut eink_engine = Engine::<WheelTestApp>::new_in_place_with_focus(
        &mut eink_storage,
        WheelTestModel {
            roller: RollerState::new(OPTS, 0, true),
            date: DatePickerState::default(),
            time: TimePickerState::default(),
            dur_wheel: DurationPickerState::default(),
            dur_compact: DurationPickerState::default(),
            hex: HexInputState::default(),
            range: RangeSliderState::new(20, 80, 0, 100, 5),
            repeat: WeekdayRepeatState::default(),
            cal: CalendarState::default(),
            theme: Theme::EINK_LIGHT,
        },
        fonts(),
        Rect::new(0, 0, size.width, size.height),
        InstantMs(0),
        InitialFocusRing::OnNavigation,
    )
    .unwrap();
    let er = eink_engine
        .active_tree()
        .node_by_key(Key(10))
        .unwrap()
        .visible_rect;
    let eb = Point::new(er.x + 20, er.y + er.h as i32 - 6);
    eink_engine
        .dispatch(
            RawInput::PointerDown {
                id: PointerId(12),
                pos: eb,
            },
            InstantMs(10),
            false,
        )
        .unwrap();
    eink_engine
        .dispatch(
            RawInput::PointerUp {
                id: PointerId(12),
                pos: eb,
            },
            InstantMs(20),
            false,
        )
        .unwrap();
    assert_eq!(eink_engine.model().roller.selected, 1);
    eink_engine.present(&mut scr, &mut scratch).unwrap();
    assert_eq!(
        eink_engine.wakeup(InstantMs(20)),
        NextWakeup::OnEvent,
        "EINK_LIGHT / Motion::REDUCED must snap immediately without scheduling animation ticks"
    );
}

// ---------------------------------------------------------------------------
// 8. Orthogonal Multi-Device Input Architecture Consumer Regression
//    (Exact same composite form driven by TOUCH_ONLY, ENCODER, KEYPAD, SingleButton)
// ---------------------------------------------------------------------------

struct MultiDeviceFormModel {
    date: DatePickerState,
    ipv4: Ipv4InputState,
    range: RangeSliderState,
    spin: SpinBoxState,
    pin: PinInputState<4>,
    saved: u32,
}

impl MultiDeviceFormModel {
    fn new() -> Self {
        Self {
            date: DatePickerState::new(CalendarDate::new(2026, 3, 15)),
            ipv4: Ipv4InputState::new([192, 168, 1, 10]),
            range: RangeSliderState::new(20, 80, 0, 100, 5),
            spin: SpinBoxState::new(1200, 0, 9999, 1).with_digit_cursor(3),
            pin: PinInputState::new(false),
            saved: 0,
        }
    }
}

enum MultiFormMsg {
    Pointer(Key, PointerEvent),
    Action(UiAction),
}

struct MultiDeviceFormApp;

impl App for MultiDeviceFormApp {
    type Model = MultiDeviceFormModel;
    type ViewState = ();
    type Msg = MultiFormMsg;

    fn on_pointer(_: &Self::Model, key: Key, ev: PointerEvent) -> Option<Self::Msg> {
        matches!(key.0, 10..=14).then_some(MultiFormMsg::Pointer(key, ev))
    }

    fn on_action(_: &Self::Model, action: UiAction) -> Option<Self::Msg> {
        Some(MultiFormMsg::Action(action))
    }

    fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
        let changed = match msg {
            MultiFormMsg::Pointer(key, ev) => match key.0 {
                10 => m.date.on_pointer(ev.size, ev),
                11 => m.ipv4.on_pointer(ev.size, ev),
                12 => m.range.on_pointer(ev.size, ev),
                13 => m.spin.on_pointer(ev.size, ev),
                14 => m.pin.on_pointer(ev.size, ev),
                _ => false,
            },
            MultiFormMsg::Action(act) => match act.key.0 {
                10 => m.date.on_action(act),
                11 => m.ipv4.on_action(act),
                12 => m.range.on_action(act),
                13 => m.spin.on_action(act),
                14 => m.pin.on_action(act),
                15 if act.kind == ActionKind::Activate => {
                    m.saved += 1;
                    true
                }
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
        let t = Theme::DARK;
        layout(
            Key(1),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .padding(EdgeInsets::all(8))
                .bg(t.background),
            move |ui| {
                ui.column(
                    Key(2),
                    Props::new().size(Length::Fill(1), Length::Fill(1)).gap(6),
                    |col| {
                        date_picker(col, Key(10), m.date, Length::Fill(1), 64, t)?;
                        ipv4_input(col, Key(11), m.ipv4, Length::Fill(1), t)?;
                        range_slider(col, Key(12), m.range, Length::Fill(1), t)?;
                        spin_box(col, Key(13), m.spin, Length::Fill(1), t)?;
                        pin_input(col, Key(14), &m.pin, Length::Fill(1), t)?;
                        col.button(Key(15), t.primary_button().text(TextRef::Static("Save")))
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
            10 => paint_date_picker(m.date, props, st, canvas),
            11 => paint_ipv4_input(m.ipv4, props, st, canvas),
            12 => paint_range_slider(m.range, props, st, canvas),
            13 => paint_spin_box(m.spin, props, st, canvas),
            14 => paint_pin_input(&m.pin, props, st, canvas),
            _ => Ok(()),
        }
    }
}

#[test]
fn same_composite_controls_operate_across_touch_encoder_keypad_and_single_button() {
    use liuli_sim::session::AppSession;

    let size = Size::new(320, 360);

    // --- 1. Pure Rotary Encoder (`InputProfile::ENCODER` + `RotaryDetent`) ---
    // Zero helper buttons: Activate enters segment 0, Adjust modifies, Activate advances through
    // every segment and automatically exits editing on the final segment!
    {
        let mut storage = Storage::new();
        let mut app = AppSession::<MultiDeviceFormApp>::with_profile(
            &mut storage,
            MultiDeviceFormModel::new(),
            fonts(),
            size,
            InstantMs(0),
            InputProfile::ENCODER,
            true,
        )
        .unwrap();
        let mut t = 10u64;
        let mut wheel = RotaryDetent::new(2);
        let mut turn =
            |app: &mut AppSession<'_, 'static, MultiDeviceFormApp>, t: &mut u64, pulses: i16| {
                if let Some(ev) = wheel.feed(pulses) {
                    *t += 16;
                    app.step(InstantMs(*t), Some(ev), true).unwrap();
                }
            };
        let press = |app: &mut AppSession<'_, 'static, MultiDeviceFormApp>, t: &mut u64| {
            *t += 16;
            app.step(InstantMs(*t), Some(RawInput::Activate), true)
                .unwrap();
        };

        // DatePicker (Key 10, 3 segments: Year -> Month -> Day -> exit): 2026-03-15 -> 2028-05-14
        assert_eq!(app.engine().focus().focused_key(), Some(Key(10)));
        press(&mut app, &mut t);
        assert!(app.engine().focus().editing);
        turn(&mut app, &mut t, 4); // +2 detents -> Year 2028
        press(&mut app, &mut t); // -> Month
        turn(&mut app, &mut t, 4); // +2 detents -> Month 5
        press(&mut app, &mut t); // -> Day
        turn(&mut app, &mut t, -2); // -1 detent -> Day 14
        press(&mut app, &mut t); // -> exits edit mode & wraps active_field back to 0!
        assert!(!app.engine().focus().editing);
        assert_eq!(
            app.engine().model().date.date,
            CalendarDate::new(2028, 5, 14)
        );
        assert_eq!(app.engine().model().date.active_field, 0);

        // Turn knob to Ipv4Input (Key 11, 4 segments): 192.168.1.10 -> 10.0.2.99
        turn(&mut app, &mut t, 2);
        assert_eq!(app.engine().focus().focused_key(), Some(Key(11)));
        press(&mut app, &mut t);
        turn(&mut app, &mut t, -364); // -182 detents -> 10
        press(&mut app, &mut t);
        turn(&mut app, &mut t, -336); // -168 -> 0
        press(&mut app, &mut t);
        turn(&mut app, &mut t, 2); // +1 -> 2
        press(&mut app, &mut t);
        turn(&mut app, &mut t, 178); // +89 -> 99
        press(&mut app, &mut t); // exits edit!
        assert!(!app.engine().focus().editing);
        assert_eq!(app.engine().model().ipv4.octets, [10, 0, 2, 99]);

        // Turn knob to RangeSlider (Key 12, 2 segments: low -> high -> exit): 20..80 -> 30..90
        turn(&mut app, &mut t, 2);
        assert_eq!(app.engine().focus().focused_key(), Some(Key(12)));
        press(&mut app, &mut t);
        turn(&mut app, &mut t, 4); // low +10 -> 30
        press(&mut app, &mut t);
        turn(&mut app, &mut t, 4); // high +10 -> 90
        press(&mut app, &mut t); // exits edit!
        assert!(!app.engine().focus().editing);
        assert_eq!(
            (
                app.engine().model().range.low,
                app.engine().model().range.high
            ),
            (30, 90)
        );

        // Turn knob to SpinBox (Key 13, 4 digit segments 10^3 -> 10^2 -> 10^1 -> 10^0 -> exit): 1200 -> 2345
        turn(&mut app, &mut t, 2);
        assert_eq!(app.engine().focus().focused_key(), Some(Key(13)));
        press(&mut app, &mut t);
        turn(&mut app, &mut t, 2); // +1000 -> 2200
        press(&mut app, &mut t);
        turn(&mut app, &mut t, 2); // +100 -> 2300
        press(&mut app, &mut t);
        turn(&mut app, &mut t, 8); // +40 -> 2340
        press(&mut app, &mut t);
        turn(&mut app, &mut t, 10); // +5 -> 2345
        press(&mut app, &mut t); // exits edit!
        assert!(!app.engine().focus().editing);
        assert_eq!(app.engine().model().spin.value, 2345);

        // Turn knob to PinInput<4> (Key 14, 4 segments): enter "1357" and auto-exit on 4th digit!
        turn(&mut app, &mut t, 2);
        assert_eq!(app.engine().focus().focused_key(), Some(Key(14)));
        press(&mut app, &mut t);
        for d in [1i16, 2, 2, 2] {
            turn(&mut app, &mut t, d * 2);
            press(&mut app, &mut t);
        }
        assert!(!app.engine().focus().editing);
        assert_eq!(app.engine().model().pin.digits(), &[1, 3, 5, 7]);

        // Turn knob once more to Save button (Key 15) and press!
        turn(&mut app, &mut t, 2);
        assert_eq!(app.engine().focus().focused_key(), Some(Key(15)));
        press(&mut app, &mut t);
        assert_eq!(app.engine().model().saved, 1);
    }

    // --- 2. 5-Way Directional Keypad (`InputProfile::KEYPAD`: Left/Right switches segments, Up/Down adjusts) ---
    {
        let mut storage = Storage::new();
        let mut app = AppSession::<MultiDeviceFormApp>::with_profile(
            &mut storage,
            MultiDeviceFormModel::new(),
            fonts(),
            size,
            InstantMs(0),
            InputProfile::KEYPAD,
            true,
        )
        .unwrap();
        let mut t = 10u64;
        let key =
            |app: &mut AppSession<'_, 'static, MultiDeviceFormApp>, t: &mut u64, raw: RawInput| {
                *t += 16;
                app.step(InstantMs(*t), Some(raw), true).unwrap();
            };

        // DatePicker: enter edit, Right -> Right to Day, Up (+1 -> 16), Left to Month, Down (-1 -> 2), Back to exit
        key(&mut app, &mut t, RawInput::Activate);
        key(&mut app, &mut t, RawInput::Nav(NavDir::Right));
        key(&mut app, &mut t, RawInput::Nav(NavDir::Right));
        key(&mut app, &mut t, RawInput::Nav(NavDir::Up));
        key(&mut app, &mut t, RawInput::Nav(NavDir::Left));
        key(&mut app, &mut t, RawInput::Nav(NavDir::Down));
        key(&mut app, &mut t, RawInput::Back);
        assert_eq!(
            app.engine().model().date.date,
            CalendarDate::new(2026, 2, 16)
        );

        // Down to Ipv4Input, enter edit, Right x 3 to last octet, Up x 2 (10 -> 12), Activate exits from last segment!
        key(&mut app, &mut t, RawInput::Nav(NavDir::Down));
        assert_eq!(app.engine().focus().focused_key(), Some(Key(11)));
        key(&mut app, &mut t, RawInput::Activate);
        key(&mut app, &mut t, RawInput::Nav(NavDir::Right));
        key(&mut app, &mut t, RawInput::Nav(NavDir::Right));
        key(&mut app, &mut t, RawInput::Nav(NavDir::Right));
        key(&mut app, &mut t, RawInput::Nav(NavDir::Up));
        key(&mut app, &mut t, RawInput::Nav(NavDir::Up));
        key(&mut app, &mut t, RawInput::Activate);
        assert!(!app.engine().focus().editing);
        assert_eq!(app.engine().model().ipv4.octets, [192, 168, 1, 12]);

        // Down to RangeSlider: Right selects high thumb, Down steps high 80 -> 75, Left selects low thumb, Up steps low 20 -> 25
        key(&mut app, &mut t, RawInput::Nav(NavDir::Down));
        key(&mut app, &mut t, RawInput::Activate);
        key(&mut app, &mut t, RawInput::Nav(NavDir::Right));
        key(&mut app, &mut t, RawInput::Nav(NavDir::Down));
        key(&mut app, &mut t, RawInput::Nav(NavDir::Left));
        key(&mut app, &mut t, RawInput::Nav(NavDir::Up));
        key(&mut app, &mut t, RawInput::Back);
        assert_eq!(
            (
                app.engine().model().range.low,
                app.engine().model().range.high
            ),
            (25, 75)
        );
    }

    // --- 3. Pure Capacitive Touch (`InputProfile::TOUCH_ONLY`) + 4. SingleButton ---
    {
        let mut storage = Storage::new();
        let mut app = AppSession::<MultiDeviceFormApp>::with_profile(
            &mut storage,
            MultiDeviceFormModel::new(),
            fonts(),
            size,
            InstantMs(0),
            InputProfile::TOUCH_ONLY,
            true,
        )
        .unwrap();
        assert_eq!(app.engine().focus().focused_key(), None);
        let mut now = InstantMs(16);
        app.tap_key(&mut now, Key(15), true).unwrap();
        assert_eq!(app.engine().model().saved, 1);
        assert!(!app.engine().focus().ring_visible);

        // Hot-plug switch to ENCODER + SingleButton raw waveform: short press (Next) x 5 -> Save, mid press (Activate) -> saved=2!
        app.engine_mut().set_input_profile(InputProfile::ENCODER);
        let mut button = SingleButton::new();
        let mut pulse = |app: &mut AppSession<'_, 'static, MultiDeviceFormApp>,
                         now: &mut InstantMs,
                         hold_ms: u64| {
            let start = now.0;
            for dt in [0u64, 35, hold_ms, hold_ms + 35] {
                *now = InstantMs(start + dt);
                let raw_down = dt < hold_ms;
                let (_, ev) = button.sample_transition(raw_down, *now);
                app.step(*now, ev, true).unwrap();
            }
        };
        for _ in 0..6 {
            pulse(&mut app, &mut now, 120); // short press -> Nav(Next) wraps 15 -> 10..14 -> 15 (Save)
        }
        assert_eq!(app.engine().focus().focused_key(), Some(Key(15)));
        pulse(&mut app, &mut now, 900); // mid press -> Activate Save!
        assert_eq!(app.engine().model().saved, 2);
    }
}

#[test]
fn r1_widgets_nav2d_ime_aux_demand_display28_narrow_40x20_and_rtl_contracts() {
    use liuli::component::Component;
    use liuli_sim::session::AppSession;

    fn demand_of<C: Component>(_: &C) -> liuli::component::AuxDemand {
        C::AUX_DEMAND
    }

    // 1. SoftKeyboard narrow (<96px) clamp never panics and layout_size parity matches 2D nav & pointer.
    let mut ime = ImeState::new(InputMode::ZhPinyin);
    let mut editor = FixedTextEditor::<64>::new();
    let f = fonts();
    let theme = Theme::DARK;
    assert_eq!(ime.layout_size(), Size::new(320, 160));

    struct NarrowImeModel {
        ime: ImeState,
        ed: FixedTextEditor<64>,
        wiz: u8,
        cal: CalendarState,
        spin: SpinBoxState,
        pin: PinInputState<4>,
        dur: DurationPickerState,
        range: RangeSliderState,
        repeat: WeekdayRepeatState,
        ipv4: Ipv4InputState,
        kelvin: i16,
        dd: DropdownState,
        menu: MenuState<4>,
        wiz_actions: u16,
    }
    struct NarrowImeApp;
    impl App for NarrowImeApp {
        type Model = NarrowImeModel;
        type ViewState = ();
        type Msg = (Key, Option<UiAction>, Option<PointerEvent>);
        fn on_action(_: &Self::Model, a: UiAction) -> Option<Self::Msg> {
            Some((a.key, Some(a), None))
        }
        fn on_pointer(_: &Self::Model, k: Key, p: PointerEvent) -> Option<Self::Msg> {
            Some((k, None, Some(p)))
        }
        fn update(m: &mut Self::Model, msg: Self::Msg, _: InstantMs) -> Change {
            match msg {
                (Key(10), Some(act), None) => {
                    let ev = soft_keyboard_on_action(&mut m.ime, &DEFAULT_PINYIN_DICT, act.kind);
                    let _ = m.ed.apply_ime(ev);
                    Change::View
                }
                (Key(10), None, Some(_)) => Change::View,
                (Key(20), Some(act), None) => {
                    if wizard_steps_on_action(act, 4, &mut m.wiz) {
                        m.wiz_actions += 1;
                    }
                    Change::View
                }
                (Key(30), Some(act), None) => {
                    if m.cal.on_action(act) {
                        Change::View
                    } else {
                        Change::Unchanged
                    }
                }
                (Key(40), Some(act), None) => {
                    if m.spin.on_action(act) {
                        Change::View
                    } else {
                        Change::Unchanged
                    }
                }
                (Key(50), None, Some(ev)) => {
                    if m.pin.on_pointer(ev.size, ev) {
                        Change::View
                    } else {
                        Change::Unchanged
                    }
                }
                _ => Change::Unchanged,
            }
        }
        fn view(m: &Self::Model) -> impl Scene {
            let t = Theme::DARK.with_font(FontId::Display28);
            layout(
                Key(1),
                Props::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .bg(t.background)
                    .dir(LayoutDir::Rtl),
                move |ui| {
                    ui.column(
                        Key(2),
                        Props::new().size(Length::Fill(1), Length::Fill(1)).gap(2),
                        |col| {
                            soft_keyboard(col, Key(10), &m.ime, 96, t)?;
                            wizard_steps(col, Key(20), &["A", "B", "C", "D"], m.wiz, 28, t)?;
                            calendar(col, Key(30), m.cal, Length::Fill(1), 64, t)?;
                            spin_box(col, Key(40), m.spin, Length::Fill(1), t)?;
                            pin_input_sized(col, Key(50), &m.pin, Length::Fill(1), 64, t)?;
                            date_picker(
                                col,
                                Key(60),
                                DatePickerState::default(),
                                Length::Px(40),
                                20,
                                t,
                            )?;
                            time_picker(
                                col,
                                Key(61),
                                TimePickerState::default(),
                                Length::Px(40),
                                20,
                                t,
                            )?;
                            duration_picker_sized(col, Key(62), m.dur, Length::Px(40), 20, t)?;
                            weekday_repeat(col, Key(63), m.repeat, Length::Px(40), t)?;
                            ipv4_input(col, Key(64), m.ipv4, Length::Px(40), t)?;
                            color_temp_slider(col, Key(65), m.kelvin, 2700, 6500, t)?;
                            col.custom(
                                Key(66),
                                NodeProps::new().size(Length::Px(40), Length::Px(20)),
                            )?;
                            col.custom(
                                Key(67),
                                NodeProps::new().size(Length::Px(40), Length::Px(20)),
                            )?;
                            range_slider(col, Key(68), m.range, Length::Px(40), t)?;
                            ticked_slider(col, Key(69), 0..=100, 50, 5, 5, t)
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
                10 => paint_soft_keyboard(&m.ime, &DEFAULT_PINYIN_DICT, props, canvas),
                30 => paint_calendar(m.cal, props, st, canvas),
                40 => paint_spin_box(m.spin, props, st, canvas),
                50 => paint_pin_input(&m.pin, props, st, canvas),
                60 => paint_date_picker(DatePickerState::default(), props, st, canvas),
                61 => paint_time_picker(TimePickerState::default(), props, st, canvas),
                62 => paint_duration_picker(m.dur, props, st, canvas),
                63 => paint_weekday_repeat(m.repeat, None, props, st, canvas),
                64 => paint_ipv4_input(m.ipv4, props, st, canvas),
                66 => paint_horizontal_bar_chart(
                    &[HBarItem {
                        label: "X",
                        value: 50,
                        color: props.accent,
                    }],
                    100,
                    "%",
                    props,
                    canvas,
                ),
                67 => paint_vu_meter(70, 100, 85, 8, false, props, canvas),
                68 => paint_range_slider(m.range, props, st, canvas),
                _ => Ok(()),
            }
        }
    }

    assert_eq!(DurationPickerState::new(900, 36_000).active_field, 0);
    assert_eq!(font_min_line_height(FontId::Display28), 30);

    // AUX_DEMAND checks via public component builders & Menu::can_back without focus
    let spin_c = components::spin_box(Key(2), SpinBoxState::default(), Length::Px(80), Theme::DARK);
    let _ = demand_of(&spin_c);
    let dd_d = demand_of(&components::dropdown::<2, &str>(
        [Key(3), Key(4), Key(5)],
        10,
        &["a", "b"],
        DropdownState::new(0),
        Theme::DARK,
    ));
    assert!(dd_d.overlays >= 1);
    let mut mc = MenuController::<4>::new();
    let sub: [MenuItem<'_, u8>; 1] = [MenuItem::action(2, "Leaf", 1u8)];
    let items: [MenuItem<'_, u8>; 1] = [MenuItem::branch(1, "Sub", &sub)];
    let menu = Menu::<u8, 1, 160, 24>::new(Key(90), &items, "Back");
    let _ = demand_of(&menu.component(&mc.state, Theme::DARK));
    let _ = menu.handle(
        &mut mc.state,
        UiAction {
            key: menu.item_key(1),
            kind: ActionKind::Activate,
        },
        Theme::DARK,
        InstantMs(0),
    );
    assert!(mc.depth() > 0 && menu.can_back(&mc.state, None));
    assert!(mc.local_back(&menu, None).is_some());

    // Mount NarrowImeApp on narrow 48x360 and ensure SoftKeyboard + Display28 + 40x20 never panic!
    let mut storage = Storage::new();
    let app = AppSession::<NarrowImeApp>::with_profile(
        &mut storage,
        NarrowImeModel {
            ime: ImeState::new(InputMode::ZhPinyin),
            ed: FixedTextEditor::new(),
            wiz: 0,
            cal: CalendarState::new(CalendarDate::new(2026, 11, 1)).with_bounds(
                Some(CalendarDate::new(2026, 11, 10)),
                Some(CalendarDate::new(2026, 11, 20)),
            ),
            spin: SpinBoxState::new(100_000, 0, 200_000, 1).with_digit_cursor(5),
            pin: PinInputState::new(false),
            dur: DurationPickerState::default(),
            range: RangeSliderState::default(),
            repeat: WeekdayRepeatState::default(),
            ipv4: Ipv4InputState::default(),
            kelvin: 4000,
            dd: DropdownState::new(99),
            menu: MenuState::default(),
            wiz_actions: 0,
        },
        fonts(),
        Size::new(48, 360),
        InstantMs(0),
        InputProfile::KEYPAD,
        true,
    )
    .unwrap();
    let _ = (
        app.engine().model().dd,
        &app.engine().model().menu,
        theme,
        f,
    );
    assert!(app.engine().model().ime.layout_size().width > 0);
    // Calendar with_bounds clamped selected to 2026-11-10
    assert_eq!(
        app.engine().model().cal.selected,
        CalendarDate::new(2026, 11, 10)
    );
    // SpinBox 0..=200_000 has max_power_10() == 5 and steps by 100_000
    assert_eq!(app.engine().model().spin.max_power_10(), 5);
    assert!(
        app.engine()
            .active_tree()
            .node_by_key(Key(40))
            .unwrap()
            .props
            .segments()
            >= 6
    );

    // Calendar 2D nav & swipe month switch
    let mut cal = app.engine().model().cal;
    cal.set_rtl(true);
    assert!(cal.on_action(UiAction {
        key: Key(30),
        kind: ActionKind::Nav(NavDir::Down),
    }));
    assert_eq!(cal.selected, CalendarDate::new(2026, 11, 17));
    assert!(cal.on_action(UiAction {
        key: Key(30),
        kind: ActionKind::SwipeLeft,
    }));
    assert_eq!(cal.view_month, 10);

    // PinInput touch strip at height=64
    let mut pin = PinInputState::<4>::new(false);
    let key_w = (160u32 - 2 * 10) / 11;
    let x_7 = (7 * (key_w + 2) + 4) as i32;
    assert!(pin.on_pointer(
        Size::new(160, 64),
        PointerEvent {
            phase: PointerPhase::Down,
            rtl: false,
            local: Point::new(x_7, 48),
            delta: Point::zero(),
            size: Size::new(160, 64),
        }
    ));
    assert_eq!(pin.digits(), &[7]);
    let x_back = (10 * (key_w + 2) + 4) as i32;
    assert!(pin.on_pointer(
        Size::new(160, 64),
        PointerEvent {
            phase: PointerPhase::Down,
            rtl: false,
            local: Point::new(x_back, 48),
            delta: Point::zero(),
            size: Size::new(160, 64),
        }
    ));
    assert!(pin.is_empty());

    // MultiLineState nav_2d (cursor starts at end on line 4)
    let mut mle = MultiLineState::<64>::from_text("l1\nl2\nl3\nl4\nl5");
    assert!(mle.apply_nav(NavDir::Up));
    assert_eq!(mle.cursor_line_col().0, 3);
    assert!(mle.apply_nav(NavDir::Down));
    assert_eq!(mle.cursor_line_col().0, 4);

    // FixedTextEditor apply_ime(Done) commits active preedit
    editor.apply_ime(ImeEvent::Text(TextInput::Compose("ni")));
    assert!(editor.apply_ime(ImeEvent::Done));
    assert_eq!(editor.text(), "ni");

    ime.set_layout_size(Size::new(320, 96));
    assert_eq!(ime.layout_size(), Size::new(320, 96));
}

#[test]
fn r2_widgets_regressions_slider_ime_rtl_wizard_and_aux_demand() {
    // 1. paint_mono_slider at height = 6 and height = 7 never panics on u32 underflow.
    struct MonoSliderApp;
    impl App for MonoSliderApp {
        type Model = ();
        type ViewState = ();
        type Msg = ();
        fn update(_: &mut (), _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &(), _: UiAction) -> Option<()> {
            None
        }
        fn view(_: &()) -> impl Scene {
            layout(
                Key(1),
                Props::new().size(Length::Fill(1), Length::Fill(1)),
                |ui| {
                    ui.column(
                        Key(2),
                        Props::new().size(Length::Px(40), Length::Px(20)).gap(1),
                        |col| {
                            col.leaf(
                                Key(3),
                                NodeKind::Slider,
                                Theme::MONO_DARK.slider(50).height(Length::Px(6)),
                            )?;
                            col.leaf(
                                Key(4),
                                NodeKind::Slider,
                                Theme::MONO_DARK.slider(75).height(Length::Px(7)),
                            )
                        },
                    )
                },
            )
        }
    }
    let mut storage = Storage::new();
    let mut sess = liuli_sim::session::AppSession::<MonoSliderApp>::new(
        &mut storage,
        (),
        fonts(),
        Size::new(64, 32),
        InstantMs(0),
        false,
    )
    .unwrap();
    sess.step(InstantMs(16), None, false).unwrap();

    // 2. SoftKeyboard multimodal layout_size sync without prior touch (<48x32 and 48x48)
    //    and left-to-right candidate-bar order [ClearCode, PrevPage, Candidate.., NextPage].
    let mut tiny_ime = ImeState::new(InputMode::ZhPinyin);
    struct TinyKbApp;
    impl App for TinyKbApp {
        type Model = (ImeState, Size);
        type ViewState = ();
        type Msg = ();
        fn update(_: &mut Self::Model, _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &Self::Model, _: UiAction) -> Option<()> {
            None
        }
        fn view((ime, kb_sz): &Self::Model) -> impl Scene {
            let ime = ime.clone();
            let (kw, kh) = (kb_sz.width, kb_sz.height);
            layout(
                Key(1),
                Props::new().size(Length::Fill(1), Length::Fill(1)),
                move |ui| {
                    ui.row(
                        Key(2),
                        NodeProps::new().size(Length::Px(kw), Length::Px(kh)),
                        move |r| soft_keyboard(r, Key(10), &ime, kh as u16, Theme::DARK),
                    )
                },
            )
        }
        fn paint_model(
            (ime, _): &Self::Model,
            key: Key,
            props: &StoredProps,
            canvas: &mut WidgetCanvas<'_>,
        ) -> Result<(), BuildError> {
            if key == Key(10) {
                paint_soft_keyboard(ime, &DEFAULT_PINYIN_DICT, props, canvas)?;
            }
            Ok(())
        }
    }
    let tiny_sess = liuli_sim::session::AppSession::<TinyKbApp>::new(
        &mut storage,
        (tiny_ime.clone(), Size::new(40, 20)),
        fonts(),
        Size::new(64, 32),
        InstantMs(0),
        false,
    )
    .unwrap();
    assert_eq!(
        tiny_sess.engine().model().0.layout_size(),
        Size::new(40, 20)
    );
    tiny_ime = tiny_sess.engine().model().0.clone();
    assert!(!soft_keyboard_on_nav(
        &mut tiny_ime,
        &DEFAULT_PINYIN_DICT,
        NavDir::Down
    ));

    let kb_sz = Size::new(320, 160);
    let _ = liuli_sim::session::AppSession::<TinyKbApp>::new(
        &mut storage,
        (ImeState::new(InputMode::ZhPinyin), kb_sz),
        fonts(),
        kb_sz,
        InstantMs(0),
        false,
    )
    .unwrap();
    // Candidate bar at 320x160 Left/Right order: ClearCode -> PrevPage("<") -> Candidates -> NextPage(">").
    let mut comp_ime = ImeState::new(InputMode::ZhPinyin);
    comp_ime.set_layout_size(kb_sz);
    for lbl in ["s", "h"] {
        let kr = comp_ime.key_rect(&DEFAULT_PINYIN_DICT, kb_sz, lbl).unwrap();
        let pt = rect_mid(kr);
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            let _ = soft_keyboard_on_pointer(
                &mut comp_ime,
                &DEFAULT_PINYIN_DICT,
                PointerEvent {
                    phase,
                    rtl: false,
                    local: pt,
                    delta: Point::zero(),
                    size: kb_sz,
                },
            );
        }
    }
    assert_eq!(comp_ime.code(), "sh");
    while comp_ime.cursor_idx() > 0
        && soft_keyboard_on_nav(&mut comp_ime, &DEFAULT_PINYIN_DICT, NavDir::Up)
    {}
    while comp_ime.cursor_idx() > 0
        && soft_keyboard_on_nav(&mut comp_ime, &DEFAULT_PINYIN_DICT, NavDir::Left)
    {}
    assert_eq!(comp_ime.cursor_idx(), 0);
    assert!(soft_keyboard_on_nav(
        &mut comp_ime,
        &DEFAULT_PINYIN_DICT,
        NavDir::Right
    ));
    assert_eq!(comp_ime.cursor_idx(), 1); // "<"
    assert!(soft_keyboard_on_nav(
        &mut comp_ime,
        &DEFAULT_PINYIN_DICT,
        NavDir::Right
    ));
    assert_eq!(comp_ime.cursor_idx(), 2); // Candidate(0), not ">"
    for _ in 0..4 {
        let _ = soft_keyboard_on_nav(&mut comp_ime, &DEFAULT_PINYIN_DICT, NavDir::Right);
    }
    let prev_page_cursor = comp_ime.cursor_idx();
    let _ = soft_keyboard_on_action(&mut comp_ime, &DEFAULT_PINYIN_DICT, ActionKind::Activate);
    assert!(prev_page_cursor >= 3);

    // 3. NavigationDrawer LTR/RTL double-inversion check in narrow modal (240x320) & wide inline (800x480).
    let mut drawer_rtl = NavigationDrawer::new(220, 600).with_side(DrawerSide::Start);
    drawer_rtl.set_rtl(true);
    drawer_rtl.set_open(true, InstantMs(0));
    let mut drawer_left_rtl = NavigationDrawer::new(220, 600).with_side(DrawerSide::Left);
    drawer_left_rtl.set_rtl(true);
    drawer_left_rtl.set_open(true, InstantMs(0));
    struct DrawerApp;
    impl App for DrawerApp {
        type Model = NavigationDrawer;
        type ViewState = ();
        type Msg = ();
        fn update(_: &mut Self::Model, _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &Self::Model, _: UiAction) -> Option<()> {
            None
        }
        fn view(d: &Self::Model) -> impl Scene {
            let d = *d;
            layout(
                Key(1),
                Props::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .dir(LayoutDir::Rtl),
                move |ui| {
                    d.view(
                        ui,
                        [Key(10), Key(11), Key(12), Key(13)],
                        &[
                            (Key(14), TextRef::Static("One"), IconKind::Check),
                            (Key(15), TextRef::Static("Two"), IconKind::Plus),
                        ],
                        0,
                        Theme::DARK,
                        |body| {
                            ThemedUi::new(body, Theme::DARK)
                                .caption(Key(20), TextRef::Static("Body"))
                        },
                    )
                },
            )
        }
    }
    let ds = liuli_sim::session::AppSession::<DrawerApp>::new(
        &mut storage,
        drawer_rtl,
        fonts(),
        Size::new(240, 320),
        InstantMs(0),
        false,
    )
    .unwrap();
    let panel_r = ds
        .engine()
        .active_tree()
        .node_by_key(Key(12))
        .unwrap()
        .layout_rect;
    assert!(
        panel_r.x > 100,
        "RTL Start modal drawer must be on right, got {:?}",
        panel_r
    );
    let ds_wide = liuli_sim::session::AppSession::<DrawerApp>::new(
        &mut storage,
        drawer_rtl,
        fonts(),
        Size::new(800, 480),
        InstantMs(0),
        false,
    )
    .unwrap();
    let rail_start_r = ds_wide
        .engine()
        .active_tree()
        .node_by_key(Key(12))
        .unwrap()
        .layout_rect;
    assert!(
        rail_start_r.x >= 500,
        "RTL Start wide rail must be on right, got {:?}",
        rail_start_r
    );
    let ds_wide_left = liuli_sim::session::AppSession::<DrawerApp>::new(
        &mut storage,
        drawer_left_rtl,
        fonts(),
        Size::new(800, 480),
        InstantMs(0),
        false,
    )
    .unwrap();
    let rail_left_r = ds_wide_left
        .engine()
        .active_tree()
        .node_by_key(Key(12))
        .unwrap()
        .layout_rect;
    assert_eq!(
        rail_left_r.x, 0,
        "RTL Left wide rail must stay on left, got {:?}",
        rail_left_r
    );

    // 4. AUX_DEMAND completeness + Menu RTL chevron.
    use liuli::component::Component;
    fn demand_of<C: Component>(_: &C) -> liuli::component::AuxDemand {
        C::AUX_DEMAND
    }
    let cols = [
        TableColumn::new("A", Length::Fill(1), TextAlign::Start),
        TableColumn::new("B", Length::Fill(1), TextAlign::Start),
    ];
    let empty_rows: &[&[&str]] = &[];
    const SUB: [MenuItem<'static, u8>; 1] = [MenuItem::action(2, "Leaf", 1u8)];
    const ITEMS: [MenuItem<'static, u8>; 1] = [MenuItem::branch(1, "Sub", &SUB)];
    let mc = MenuController::<4>::new();
    let menu = Menu::<u8, 2, 240, 36>::new(Key(100), &ITEMS, "Back");
    let dlg_aux = demand_of(&liuli::component::presence(
        false,
        dialog_component(
            DialogKeys::new([Key(30), Key(31), Key(32), Key(33)]),
            DialogSpec::confirm("Confirm", "Cancel"),
            &Theme::DARK,
        ),
    ));
    let tbl_aux = demand_of(&components::data_table::<&str, 4, 2>(
        Key(40),
        &cols,
        empty_rows,
        None,
        24,
        Theme::DARK,
    ));
    let dd_aux = demand_of(&components::dropdown::<2, &str>(
        [Key(50), Key(51), Key(52)],
        28,
        &["A", "B"],
        DropdownState::new(0),
        Theme::DARK,
    ));
    let menu_aux = demand_of(&menu.component(&mc.state, Theme::DARK));
    assert!(
        dlg_aux.effects >= 1 && dlg_aux.part_styles >= 2,
        "dialog aux: {:?}",
        dlg_aux
    );
    assert!(tbl_aux.part_styles >= 2, "table aux: {:?}", tbl_aux);
    assert!(
        dd_aux.effects >= 1 && dd_aux.part_styles >= 2,
        "dropdown aux: {:?}",
        dd_aux
    );
    assert!(
        menu_aux.text_bytes >= 128 && menu_aux.part_styles >= 3 && menu_aux.effects >= 1,
        "menu aux: {:?}",
        menu_aux
    );

    // Verify Menu branch icon uses ChevronLeft in RTL tree.
    struct MenuRtlApp;
    impl App for MenuRtlApp {
        type Model = ();
        type ViewState = ();
        type Msg = ();
        fn update(_: &mut (), _: (), _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &(), _: UiAction) -> Option<()> {
            None
        }
        fn view(_: &()) -> impl Scene {
            layout(
                Key(1),
                Props::new()
                    .size(Length::Fill(1), Length::Fill(1))
                    .dir(LayoutDir::Rtl),
                |ui| {
                    let mc = MenuController::<4>::new();
                    let menu = Menu::<u8, 2, 240, 36>::new(Key(100), &ITEMS, "Back");
                    menu.component(&mc.state, Theme::DARK).render(ui)
                },
            )
        }
    }
    let mut msess = liuli_sim::session::AppSession::<MenuRtlApp>::new(
        &mut storage,
        (),
        fonts(),
        Size::new(320, 240),
        InstantMs(0),
        false,
    )
    .unwrap();
    msess.step(InstantMs(16), None, false).unwrap();
    assert_eq!(
        msess
            .engine()
            .active_tree()
            .node_by_key(menu.item_key(1))
            .unwrap()
            .props
            .icon,
        IconKind::ChevronLeft
    );

    // 5. RTL visual-vs-input parity: hit_test_rich_text, RangeSliderState, and inherited LayoutDir::Rtl.
    let link_spans = [TextSpan::new("Tap").with_link(77)];
    let rt_opts = RichTextOptions::DEFAULT.with_rtl(true);
    assert_eq!(
        hit_test_rich_text(
            None,
            &link_spans,
            FontId::Body16,
            Size::new(200, 32),
            rt_opts,
            Point::new(190, 8)
        ),
        Some(77)
    );
    assert_eq!(
        hit_test_rich_text(
            None,
            &link_spans,
            FontId::Body16,
            Size::new(200, 32),
            rt_opts,
            Point::new(10, 8)
        ),
        None
    );

    let mut range_rtl = RangeSliderState::new(20, 80, 0, 100, 5).with_rtl(true);
    assert_eq!(range_rtl.active_thumb, 0);
    assert!(range_rtl.on_action(UiAction {
        key: Key(1),
        kind: ActionKind::SwipeLeft,
    }));
    assert_eq!(range_rtl.active_thumb, 1);
    assert!(range_rtl.on_action(UiAction {
        key: Key(1),
        kind: ActionKind::SwipeRight,
    }));
    assert_eq!(range_rtl.active_thumb, 0);

    let mut spin_inh = SpinBoxState::new(50, 0, 100, 1);
    assert!(spin_inh.on_pointer(
        Size::new(160, 32),
        PointerEvent {
            phase: PointerPhase::Up,
            rtl: true,
            local: Point::new(8, 16),
            delta: Point::zero(),
            size: Size::new(160, 32),
        }
    ));
    assert_eq!(spin_inh.value, 51);

    let mut rep_inh = WeekdayRepeatState::new(WeekdayRepeat::NONE);
    assert!(rep_inh.on_pointer(
        Size::new(210, 32),
        PointerEvent {
            phase: PointerPhase::Down,
            rtl: true,
            local: Point::new(8, 16),
            delta: Point::zero(),
            size: Size::new(210, 32),
        }
    ));
    assert_eq!(rep_inh.mask, WeekdayRepeat(1 << 6));

    let mut cal_inh = CalendarState::new(CalendarDate::new(2026, 11, 1));
    assert!(cal_inh.on_pointer(
        Size::new(210, 140),
        PointerEvent {
            phase: PointerPhase::Down,
            rtl: true,
            local: Point::new(8, 8),
            delta: Point::zero(),
            size: Size::new(210, 140),
        }
    ));
    assert_eq!(cal_inh.view_month, 12);

    let mut rng_inh = RangeSliderState::new(20, 80, 0, 100, 5);
    assert!(rng_inh.on_pointer(
        Size::new(200, 32),
        PointerEvent {
            phase: PointerPhase::Down,
            rtl: true,
            local: Point::new(16, 16),
            delta: Point::zero(),
            size: Size::new(200, 32),
        }
    ));
    assert!(rng_inh.high > 80);

    // 6. Round 3: format_fixed_decimal preserves UTF-8 prefix/suffix on overflow, and
    //    NavigationDrawer::handle_pointer honors inherited LayoutDir::Rtl (ev.rtl).
    let mut dec_buf = [0u8; 10];
    assert_eq!(
        format_fixed_decimal(&mut dec_buf, 12345678, 0, "", "℃"),
        "12345678"
    );
    let mut drawer_inh = NavigationDrawer::new(120, 600);
    let r_drawer = drawer_inh.handle_pointer(
        PointerEvent {
            phase: PointerPhase::Move,
            rtl: true,
            local: Point::new(200, 100),
            delta: Point::new(-60, 0),
            size: Size::new(240, 240),
        },
        InstantMs(20),
    );
    assert!(r_drawer == Change::View && drawer_inh.current_open_permille() > 0);

    // 7. Round 4: rich_text handles >= 65536-byte TextSpan with multi-byte UTF-8 without u16 overflow.
    static BIG_RICH_TXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let big_txt = BIG_RICH_TXT.get_or_init(|| {
        let mut s = String::with_capacity(67_000);
        for _ in 0..265 {
            s.push_str(&" ".repeat(250));
            s.push('\n');
        }
        // Starts at byte 265 * 251 = 66_515 (past u16::MAX).
        s.push_str("中文测试");
        s
    });
    let big_spans = [TextSpan::new(big_txt.as_str())];
    let f = fonts();
    let sz = measure_rich_text(
        Some(&f),
        &big_spans,
        FontId::Body16,
        240,
        RichTextOptions::DEFAULT.with_wrap(WrapMode::None),
    );
    assert!(sz.height > 4_000);
    static BIG_H: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    BIG_H.store(sz.height, std::sync::atomic::Ordering::Relaxed);
    struct BigRichApp;
    impl App for BigRichApp {
        type Model = ();
        type ViewState = ();
        type Msg = ();
        fn update(_: &mut Self::Model, _: Self::Msg, _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
            None
        }
        fn view(_: &Self::Model) -> impl Scene {
            let h = BIG_H.load(std::sync::atomic::Ordering::Relaxed);
            layout(
                Key(1),
                Props::new()
                    .width(Length::Px(240))
                    .height(Length::Px(120))
                    .clip_children(true),
                move |ui| {
                    ui.custom(
                        Key(2),
                        NodeProps::new()
                            .width(Length::Px(240))
                            .height(Length::Px(h)),
                    )?;
                    ui.set_offset(Key(2), 0, -((h as i32).saturating_sub(60)) as i16)
                },
            )
        }
        fn paint_custom(
            key: Key,
            props: &StoredProps,
            canvas: &mut WidgetCanvas<'_>,
        ) -> Result<(), BuildError> {
            if key == Key(2) {
                let spans = [TextSpan::new(BIG_RICH_TXT.get().unwrap().as_str())];
                paint_rich_text(&spans, props, canvas)?;
            }
            Ok(())
        }
    }
    let mut big_storage = Storage::new();
    let _big_sess = liuli_sim::session::AppSession::<BigRichApp>::new(
        &mut big_storage,
        (),
        f,
        Size::new(240, 120),
        InstantMs(0),
        false,
    )
    .expect("rich_text >= 65536 bytes must measure and paint without panicking");
}

#[test]
fn rich_text_wraps_and_truncates_logical_lines() {
    let f = fonts();
    let measure = |spans: &[TextSpan<'_>], width, opts| {
        measure_rich_text(Some(&f), spans, FontId::Body16, width, opts)
    };
    let nowrap = RichTextOptions::DEFAULT.with_wrap(WrapMode::None);
    let h = measure(&[TextSpan::new("A")], 200, nowrap).height;
    let two_lines = h * 2 + u32::from(nowrap.line_gap);
    assert_eq!(
        measure(
            &[TextSpan::new("Hello "), TextSpan::new("World")],
            48,
            nowrap
        )
        .height,
        h
    );
    assert_eq!(
        measure(
            &[TextSpan::new("Hello "), TextSpan::new("World\nNext")],
            48,
            nowrap
        )
        .height,
        two_lines
    );
    let two = measure(&[TextSpan::new("A\nB")], 80, nowrap);
    for spans in [
        [TextSpan::new("A\rB"), TextSpan::new("")],
        [TextSpan::new("A\r"), TextSpan::new("\nB")],
        [TextSpan::new("A\r\nB"), TextSpan::new("")],
    ] {
        assert_eq!(measure(&spans, 80, nowrap), two);
    }
    let mut fragments = [TextSpan::new("A"); 32];
    fragments[31] = fragments[31].with_link(17);
    let cell = measure(&fragments[..1], 600, nowrap).width;
    assert_eq!(measure(&fragments, 600, nowrap), Size::new(cell * 32, h));
    assert_eq!(
        hit_test_rich_text(
            Some(&f),
            &fragments,
            FontId::Body16,
            Size::new(600, 32),
            nowrap,
            Point::new((cell * 31) as i32, 2)
        ),
        Some(17)
    );
    let text = [TextSpan::new("AAAA")];
    let two_glyphs = measure(&[TextSpan::new("AA")], 200, nowrap).width;
    for wrap in [WrapMode::Char, WrapMode::Word] {
        assert_eq!(
            measure(&text, two_glyphs, nowrap.with_wrap(wrap)).height,
            two_lines
        );
    }
}

#[test]
fn rich_text_ellipsis_matches_visible_bounds_and_link_hits() {
    struct RichPaintApp;
    impl App for RichPaintApp {
        type Model = (&'static [TextSpan<'static>], RichTextOptions);
        type ViewState = ();
        type Msg = ();
        fn update(_: &mut Self::Model, _: Self::Msg, _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
            None
        }
        fn view(_: &Self::Model) -> impl Scene {
            layout(Key(1), Props::new().bg(rgb8(255, 255, 255)), |ui| {
                ui.custom(
                    Key(2),
                    NodeProps::new()
                        .size(Length::Fill(1), Length::Fill(1))
                        .bg(rgb8(255, 255, 255))
                        .fg(rgb8(0, 0, 0))
                        .font(FontId::Body16),
                )
            })
        }
        fn paint_model(
            (spans, opts): &Self::Model,
            key: Key,
            props: &StoredProps,
            canvas: &mut WidgetCanvas<'_>,
        ) -> Result<(), BuildError> {
            if key == Key(2) {
                paint_rich_text_with(spans, *opts, props, canvas)?;
            }
            Ok(())
        }
    }
    let f = fonts();
    let one = RichTextOptions::DEFAULT
        .with_wrap(WrapMode::None)
        .with_max_lines(1, true);
    let measure = |spans: &[TextSpan<'_>], width, opts| {
        measure_rich_text(Some(&f), spans, FontId::Body16, width, opts)
    };
    let render = |spans, width, opts| {
        let mut storage = Storage::new();
        liuli_sim::session::AppSession::<RichPaintApp>::new(
            &mut storage,
            (spans, opts),
            f,
            Size::new(width, 32),
            InstantMs(0),
            false,
        )
        .unwrap()
        .screen()
        .clone()
    };
    // Render the actual glyph independently to include the font's antialias coverage.
    const DOTS: &[TextSpan<'static>] = &[TextSpan::new("...")];
    const ELLIPSIS: &[TextSpan<'static>] = &[TextSpan::new("…")];
    let marker = if f.get(FontId::Body16).lookup_exact('…').is_some() {
        ELLIPSIS
    } else {
        DOTS
    };
    let marker_image = render(marker, 140, one);
    let marker_w = measure(marker, 140, one).width;
    let assert_marker = |image: &MemoryScreen, start: u32| {
        let mut ink = 0;
        for y in 0..32 {
            for x in 0..marker_w {
                let reference = marker_image.pixel(x, y);
                assert_eq!(image.pixel(start + x, y), reference, "marker pixel {x},{y}");
                ink += usize::from(reference != u16::MAX);
            }
        }
        assert!(ink > 0);
    };
    const PILL: TextSpan<'static> =
        TextSpan::badge("SYS", rgb8(255, 255, 255), rgb8(24, 98, 210)).with_link(42);
    const TRUNCATED: &[TextSpan<'static>] = &[PILL, TextSpan::new("\nMore")];
    let pill_w = measure(&[PILL], 140, one).width;
    for (opts, start) in [
        (one, 0),
        (
            one.with_align(TextAlign::Center),
            (140 - pill_w - marker_w) / 2,
        ),
        (one.with_rtl(true), 140 - pill_w - marker_w),
    ] {
        assert_eq!(measure(TRUNCATED, 140, opts).width, pill_w + marker_w);
        assert_marker(&render(TRUNCATED, 140, opts), start + pill_w);
        let hit = |x| {
            hit_test_rich_text(
                Some(&f),
                TRUNCATED,
                FontId::Body16,
                Size::new(140, 32),
                opts,
                Point::new(x as i32, 4),
            )
        };
        assert_eq!(hit(start), Some(42));
        assert_eq!(hit(start + pill_w), None);
    }
    const EMPTY_FIRST: &[TextSpan<'static>] = &[TextSpan::new("\nMore")];
    assert_marker(&render(EMPTY_FIRST, 140, one), 0);

    const SHORT: &[TextSpan<'static>] = &[TextSpan::new("OK")];
    const NL: &[TextSpan<'static>] = &[TextSpan::new("OK\n")];
    const SPACE: &[TextSpan<'static>] = &[TextSpan::new("OK"), TextSpan::new(" ")];
    let short_w = measure(SHORT, 140, one).width;
    for spans in [NL, SPACE] {
        let reference = render(SHORT, short_w, one);
        let image = render(spans, short_w, one);
        for y in 0..32 {
            for x in 0..short_w {
                assert_eq!(image.pixel(x, y), reference.pixel(x, y));
            }
        }
    }
    // Limiting the actual widget height removes the same linked suffix as a one-line cap.
    const TWO_LINKS: &[TextSpan<'static>] = &[
        TextSpan::new("OK").with_link(1),
        TextSpan::new("A").with_link(2),
        TextSpan::new("\nLink").with_link(3),
    ];
    let width = measure(&TWO_LINKS[..2], 140, one).width;
    let line_h = measure(SHORT, width, one).height;
    let unlimited = one.with_max_lines(0, true);
    let hit_at = |height, x, y| {
        hit_test_rich_text(
            Some(&f),
            TWO_LINKS,
            FontId::Body16,
            Size::new(width, height),
            unlimited,
            Point::new(x as i32, y as i32),
        )
    };
    assert_eq!(hit_at(2 * line_h + 2, width - 1, 4), Some(2));
    assert_eq!(hit_at(line_h, width - 1, 4), None);
    assert_eq!(hit_at(2 * line_h + 2, 1, line_h + 3), Some(3));
    assert_eq!(hit_at(line_h, 1, line_h + 3), None);

    const LONG: &[TextSpan<'static>] = &[TextSpan::new("Very long text")];
    assert_marker(&render(LONG, marker_w, one), 0);
}

#[test]
fn coincident_range_slider_paints_active_thumb_last() {
    const FOCUS: Rgb565 = rgb8(0, 0, 128);
    let f = fonts();
    struct RangeFocusApp;
    impl App for RangeFocusApp {
        type Model = RangeSliderState;
        type ViewState = ();
        type Msg = ();
        fn update(_: &mut Self::Model, _: Self::Msg, _: InstantMs) -> Change {
            Change::Unchanged
        }
        fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
            None
        }
        fn view(state: &Self::Model) -> impl Scene {
            let st = *state;
            let theme = Theme::DARK.with_colors(ColorScheme {
                focus: FOCUS,
                ..Theme::DARK.colors
            });
            layout(
                Key(1),
                Props::new()
                    .width(Length::Px(200))
                    .height(Length::Px(60))
                    .bg(theme.background)
                    .padding(EdgeInsets::all(8)),
                move |ui| range_slider(ui, Key(10), st, Length::Fill(1), theme),
            )
        }
        fn paint_model(
            state: &Self::Model,
            key: Key,
            props: &StoredProps,
            canvas: &mut WidgetCanvas<'_>,
        ) -> Result<(), BuildError> {
            if key == Key(10) {
                let mut pst = canvas.state;
                pst.focused = true;
                return paint_range_slider(*state, props, pst, canvas);
            }
            Ok(())
        }
    }

    let mut range_st = RangeSliderState::new(50, 50, 0, 100, 1);
    range_st.active_thumb = 0;

    let mut r_storage = Storage::new();
    let r_sess = liuli_sim::session::AppSession::<RangeFocusApp>::new(
        &mut r_storage,
        range_st,
        f,
        Size::new(200, 60),
        InstantMs(0),
        true,
    )
    .unwrap();
    let r_rect = r_sess
        .engine()
        .active_tree()
        .node_by_key(Key(10))
        .unwrap()
        .layout_rect;
    let theme_focus_u16 = liuli::core::geometry::rgb565_to_u16(FOCUS);
    let cx = (r_rect.x + r_rect.w as i32 / 2) as u32;
    let mut has_focus_px = false;
    for y in r_rect.y..(r_rect.y + r_rect.h as i32) {
        for x in cx.saturating_sub(10)..(cx + 10) {
            if r_sess.screen().pixel(x, y as u32) == theme_focus_u16 {
                has_focus_px = true;
            }
        }
    }
    assert!(
        has_focus_px,
        "coincident range_slider with active_thumb == 0 must keep focused thumb border visible"
    );
}

#[test]
fn numeric_controls_share_range_endpoints_and_editable_places_across_inputs() {
    let key = Key(4);
    let adjust = UiAction {
        key,
        kind: ActionKind::Adjust(1),
    };
    let activate = UiAction {
        key,
        kind: ActionKind::Activate,
    };
    let mut spin = SpinBoxState::new(5, 0, 9, 1).with_digit_cursor(0);
    assert!(!spin.on_action(activate));
    assert!(spin.on_action(adjust));
    assert_eq!((spin.cursor_digit, spin.value), (Some(0), 6));
    let decimal = SpinBoxState::new(5, -9, 9, 1)
        .with_decimals(2)
        .with_digit_cursor(8);
    assert_eq!(decimal.cursor_digit, Some(2));
    let mut wide = SpinBoxState::new(0, i32::MIN, i32::MAX, 1).with_digit_cursor(9);
    assert!(wide.on_action(adjust));
    assert_eq!(wide.value, 1_000_000_000);

    let size = Size::new(116, 32);
    for (rtl, x) in [(false, 108), (true, 8)] {
        let mut range = RangeSliderState::new(0, 90, 0, 100, 30).with_rtl(rtl);
        let down = PointerEvent::new(PointerPhase::Down, Point::new(x, 16), Point::zero(), size);
        range.on_pointer(size, down);
        assert_eq!((range.active_thumb, range.high), (1, 100));
        for (delta, expected) in [(-1, 90), (-1, 60), (2, 100), (i32::MIN, 0), (i32::MAX, 100)] {
            range.step_active(delta);
            assert_eq!(range.high, expected);
        }
    }
}

#[test]
fn empty_drawer_obeys_dismiss_policy() {
    let overlay = Key(22);
    for dismiss in [false, true] {
        let mut drawer = NavigationDrawer::new(80, 200).with_dismiss_on_scrim(dismiss);
        drawer.set_open(true, InstantMs(0));
        drawer.handle_action(
            overlay,
            &[],
            UiAction {
                key: overlay,
                kind: ActionKind::Dismiss,
            },
            InstantMs(1),
        );
        assert_eq!(drawer.open, !dismiss);
    }
}
