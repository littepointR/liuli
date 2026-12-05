use super::tape::Clock;
use super::*;
use liuli::core::bitmap::Bitmap;
use liuli_widgets::{ButtonVariant as V, ThemedUi, tokens::rgb8};

pub(super) static CASSETTE: Bitmap =
    Bitmap::from_asset(include_bytes!("../assets/cassette.l565")).unwrap();

pub(super) fn palette(theme: Theme) -> Theme {
    if theme.preset != ThemePreset::Liuli {
        return theme;
    }
    let mut p = theme.colors;
    if theme.is_dark {
        p.background = rgb8(22, 38, 39);
        p.surface = rgb8(34, 53, 54);
        p.surface_alt = rgb8(46, 69, 69);
        p.surface_raised = p.surface_alt;
        p.surface_floating = rgb8(57, 79, 77);
        p.text = rgb8(245, 236, 211);
        p.text_muted = rgb8(181, 204, 192);
        p.accent = rgb8(246, 183, 109);
        p.on_accent = rgb8(32, 40, 38);
        p.border = rgb8(77, 98, 94);
        p.focus = rgb8(159, 229, 212);
    } else {
        p.background = rgb8(235, 234, 215);
        p.surface = rgb8(248, 247, 229);
        p.surface_alt = rgb8(212, 220, 202);
        p.surface_raised = p.surface;
        p.surface_floating = rgb8(251, 249, 238);
        p.text = rgb8(24, 50, 48);
        p.text_muted = rgb8(61, 87, 81);
        p.accent = rgb8(133, 68, 32);
        p.on_accent = rgb8(255, 248, 223);
        p.border = rgb8(145, 161, 147);
        p.focus = rgb8(0, 100, 94);
    }
    p.border_strong = p.text_muted;
    p.success = if theme.is_dark {
        rgb8(124, 207, 182)
    } else {
        rgb8(39, 105, 87)
    };
    theme.with_colors(p)
}

pub(super) fn group() -> NodeProps {
    NodeProps {
        width: Length::Fill(1),
        height: Length::Content,
        gap: 7,
        align_cross: Align::Stretch,
        ..NodeProps::new()
    }
}
pub(super) fn row_props(t: Theme) -> NodeProps {
    NodeProps {
        width: Length::Fill(1),
        height: Length::Px(t.control_height().into()),
        gap: 6,
        ..NodeProps::new()
    }
}
#[liuli::page_widget(::liuli_widgets::ThemedUi, name = Link)]
pub(super) fn page_link(
    ui: &mut ThemedUi<'_, '_, '_>,
    page: Page,
    label: &'static str,
    v: V,
) -> Result<(), BuildError> {
    ui.button(page.route_key(), label, IconKind::None, v)
}

pub(super) fn paint_cassette(
    m: &Model,
    c: &mut WidgetCanvas<'_>,
    fill_bg: bool,
) -> Result<(), BuildError> {
    let size = c.size();
    if fill_bg {
        c.fill(Rect::new(0, 0, size.width, size.height), rgb8(69, 120, 115))?;
    }
    let scale = m.scale.clamp(1, 100) as u32;
    let w = (size.width.min(u32::from(CASSETTE.width())) * scale / 100).max(1);
    let h = (size.height.min(u32::from(CASSETTE.height())) * scale / 100).max(1);
    c.bitmap_fit(
        Rect::new(
            ((size.width - w) / 2) as i32,
            ((size.height - h) / 2) as i32,
            w,
            h,
        ),
        &CASSETTE,
        liuli::core::bitmap::ImageFit::Contain,
        m.angle,
        m.alpha as u8,
    )
}

pub(super) fn paint_tape(m: &Model, c: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    paint_cassette(m, c, true)
}
pub(super) const ARTWORK: Output = output!(
    widget(NodeKind::Custom),
    [
        angle = StudioField::Angle.source(),
        scale = StudioField::Scale.source(),
        alpha = StudioField::Alpha.source()
    ],
    LeafUpdate::new().revision(u32::from(angle) | (scale as u32) << 8 | (alpha as u32) << 16)
);

fn artwork(
    ui: &mut ThemedUi<'_, '_, '_>,
    values: OutputValues<'_>,
    height: u32,
) -> Result<(), BuildError> {
    ui.custom(
        Key(450),
        NodeProps {
            height: Length::Px(height),
            width: Length::Fill(1),
            ..NodeProps::new()
        },
    )?;
    ui.raw().bind_output(Key(450), values, &ARTWORK)
}
#[liuli::page_widget(::liuli_widgets::ThemedUi, name = Loaded)]
pub(super) fn loaded(
    ui: &mut ThemedUi<'_, '_, '_>,
    m: &Model,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    artwork(ui, values, if m.landscape { 208 } else { 121 })?;
    let name = ui.text_fmt(format_args!("{}", m.deck.loaded))?;
    ui.title(Key(451), name)?;
    const TIME: Output = text_output!(
        [
            pos = Clock::Position.source(),
            take = Clock::Loaded.source()
        ],
        "{}:{:02}  /  {}:{:02}     Tape {:02}",
        pos / 60_000,
        pos / 1000 % 60,
        take.seconds / 60,
        take.seconds % 60,
        take.number
    );
    const PROGRESS: Output = output!(
        progress,
        [
            pos = Clock::Position.source(),
            take = Clock::Loaded.source()
        ],
        (100 * (pos / 1000) / u64::from(take.seconds)) as i16
    );
    let t = ui.theme();
    ui.raw().output(Key(452), t.caption(), values, &TIME)?;
    ui.raw()
        .output(Key(453), t.progress_bar(0), values, &PROGRESS)
}
#[liuli::page_widget(::liuli_widgets::ThemedUi, name = Transport)]
fn transport(ui: &mut ThemedUi<'_, '_, '_>, values: OutputValues<'_>) -> Result<(), BuildError> {
    let t = ui.theme();
    const PLAY: Output = output!(
        widget(NodeKind::Button),
        [state = Clock::Playing.source()],
        LeafUpdate::new().text(format_args!(
            "{}",
            if state.is_some() { "Pause" } else { "Play" }
        ))
    );
    page! { children(ui.raw()) {
        values: values;
        Row(Key(454)) {
            props: row_props(t); monochrome: t.is_monochrome();
            Button(Key(90)) { props: t.button(V::Primary).into(); output: &PLAY; }
            Link { page: Page::Feedback; label: "New take"; v: V::Secondary; theme: t; }
        }
    }}
}
#[liuli::page_widget(::liuli_widgets::ThemedUi, name = DeckTools)]
fn deck_tools(
    ui: &mut ThemedUi<'_, '_, '_>,
    m: &Model,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    let t = ui.theme();
    const DECK_GAIN: Output = text_output!(
        [
            input = StudioField::Input.source(),
            gain = StudioField::Gain.source()
        ],
        "{} input    /    Gain {}%",
        source(input),
        gain
    );
    ui.raw().output(Key(455), t.caption(), values, &DECK_GAIN)?;
    const WAVEFORM: Output = output!(
        widget(NodeKind::Custom),
        [
            pos = Clock::Position.source(),
            take = Clock::Loaded.source(),
            env = Clock::Envelope.source()
        ],
        LeafUpdate::new()
            .value((1000 * (pos / 1000) / u64::from(take.seconds)) as i16)
            .range(0, env)
    );
    ui.custom(
        Key(456),
        NodeProps {
            width: Length::Fill(1),
            height: Length::Px(if m.landscape { 100 } else { 72 }),
            theme_id: m.deck.loaded.key.0 as u16,
            fg: t.success,
            bg: Some(t.surface),
            accent: t.accent,
            ..NodeProps::new()
        },
    )?;
    ui.raw().bind_output(Key(456), values, &WAVEFORM)?;
    page! { children(ui.raw()) {
        Row(Key(457)) {
            props: row_props(t); monochrome: t.is_monochrome();
            Link { page: Page::Depth; label: "Sleeve"; v: V::Surface; theme: t; }
            Link { page: Page::Motion; label: "Fade"; v: V::Surface; theme: t; }
        }
    }}
}

// A repeatable waveform thumbnail for each simulated tape. Each column is a single paint command.
pub(super) fn waveform(p: &StoredProps, c: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    let size = c.size();
    c.fill(Rect::new(0, 0, size.width, size.height), p.bg_raw)?;
    if size.width < 12 || size.height < 8 {
        return Ok(());
    }
    let span = size.width - 12;
    let columns = (span / 4).clamp(1, 58);
    let middle = (size.height / 2) as i32;
    let position = span * p.value as u32 / 1000;
    let mut seed = u32::from(p.theme_id);
    for i in 0..columns {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let envelope = 5 + ((i * 3 + p.theme_id as u32) % 17).abs_diff(8);
        let amplitude =
            1 + (size.height - 6) * (5 + (seed >> 26)) * envelope / (69 * 14) * p.max as u32 / 1000;
        let left = i * span / columns;
        let right = (i + 1) * span / columns;
        let color = if left < position { p.accent } else { p.fg };
        c.fill(
            Rect::new(
                6 + left as i32,
                middle - (amplitude / 2) as i32,
                (right - left).saturating_sub(1).max(1),
                amplitude,
            ),
            color,
        )?;
    }
    c.fill(
        Rect::new(6 + position as i32, 3, 1, size.height - 6),
        p.accent,
    )
}

pub(super) fn deck(
    ui: &mut ThemedUi<'_, '_, '_>,
    m: &Model,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    if m.landscape {
        let ui_panel = ui.theme().card();
        let t = ui.theme();
        page! { children(ui.raw()) {
            Row(Key(460)) {
                props: group(); monochrome: t.is_monochrome();
                Column(Key(461)) {
                    props: NodeProps {
                        width: Length::Fill(6),
                        ..group()
                    };
                    monochrome: t.is_monochrome();
                    Loaded { m: m; values: values; theme: t; }
                }
                Column(Key(462)) {
                    props: NodeProps {
                        width: Length::Fill(4),
                        padding: EdgeInsets::all(12),
                        ..ui_panel
                    };
                    monochrome: t.is_monochrome();
                    Label(Key(463)) { props: t.title(); text: TextRef::Static("Transport"); }
                    Transport { values: values; theme: t; }
                    DeckTools { m: m; values: values; theme: t; }
                }
            }
        }}?;
        const LAST_CUE: Output =
            text_output!([cue = StudioField::LastCue.source()], "{}", CueText(cue));
        page! { children(ui.raw()) {
            values: values;
            Row(Key(466)) {
                props: row_props(t); monochrome: t.is_monochrome();
                let caption = t.caption();
                Label(Key(464)) { props: caption; output: &LAST_CUE; }
                Button(Key(30)) {
                    props: t
                        .button_state(V::Outline, m.enabled)
                        .width(Length::Px(140))
                        .icon(pages::ICONS[m.icon].0).into(); text: "Drop cue";
                    apply: t.apply_button_hover();
                }
            }
        }}
    } else {
        loaded(ui, m, values)?;
        transport(ui, values)?;
        deck_tools(ui, m, values)
    }
}

struct CueText(Option<(usize, u32)>);
impl core::fmt::Display for CueText {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self.0 {
            Some((icon, sec)) => write!(
                f,
                "Last cue    {}    {}:{:02}",
                pages::ICONS[icon].1,
                sec / 60,
                sec % 60
            ),
            None => f.write_str("Cue sheet    /    No markers"),
        }
    }
}

pub(super) const GAIN_SLIDER: Output = Output::slider(StudioField::Gain.source());
fn source(input: Key) -> &'static str {
    match input.0 {
        54 => "Line",
        55 => "Aux",
        _ => "Mic",
    }
}
pub(super) fn mixer(
    ui: &mut ThemedUi<'_, '_, '_>,
    m: &Model,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    let strip = |ui: &mut ThemedUi<'_, '_, '_>| {
        const MIX_GAIN: Output = text_output!(
            [
                input = StudioField::Input.source(),
                gain = StudioField::Gain.source()
            ],
            "{} gain   {}%",
            source(input),
            gain
        );
        let t = ui.theme();
        ui.raw().output(Key(20), t.title(), values, &MIX_GAIN)?;
        ui.raw()
            .output(Key(32), t.slider(0), values, &GAIN_SLIDER)?;
        ui.toggle_row(
            Key(33),
            Key(34),
            Key(31),
            TextRef::Static("Cue markers"),
            m.enabled,
        )?;
        const CUES: Output = text_output!(
            [
                icon = StudioField::Stamp.source(),
                count = StudioField::Count.source()
            ],
            "{}   /   {} cues",
            pages::ICONS[icon].1,
            count
        );
        ui.raw().output(Key(21), t.caption(), values, &CUES)?;
        ui.button_enabled(
            Key(30),
            "Drop cue",
            pages::ICONS[m.icon].0,
            V::Secondary,
            m.enabled,
        )
    };
    let patch = |ui: &mut ThemedUi<'_, '_, '_>| {
        ui.caption(Key(22), TextRef::Static("Signal path"))?;
        let t = ui.theme();
        page! { children(ui.raw()) {
            Row(Key(467)) {
                props: row_props(t); monochrome: t.is_monochrome();
                Link { page: Page::Choices; label: "Routing"; v: V::Surface; theme: t; }
                Link { page: Page::Data; label: "Line check"; v: V::Surface; theme: t; }
            }
        }}?;
        page_link(ui, Page::Image, "Deck artwork", V::Outline)
    };
    if m.landscape {
        ui.row(Key(460), group(), |row| {
            row.container(Key(461), NodeKind::Column, row.theme().card(), strip)?;
            row.container(Key(462), NodeKind::Column, row.theme().card(), patch)
        })
    } else {
        strip(ui)?;
        patch(ui)
    }
}

pub(super) fn capture(
    ui: &mut ThemedUi<'_, '_, '_>,
    m: &Model,
    values: OutputValues<'_>,
) -> Result<(), BuildError> {
    let recording = m.deck.recording.is_some();
    let sec = m.deck.recording_seconds;
    let label = ui.text_fmt(format_args!(
        "{}    {:02}:{:02}",
        if recording {
            "Recording"
        } else if m.capture_saved {
            "Take saved"
        } else {
            "Ready"
        },
        sec / 60,
        sec % 60
    ))?;
    ui.title(Key(20), label)?;
    ui.sparkline_ring(Key(42), &m.samples)?;
    const RECORD_GAIN: Output = text_output!(
        [
            input = StudioField::Input.source(),
            gain = StudioField::Gain.source()
        ],
        "{} input   /   Gain {}%",
        source(input),
        gain
    );
    let t = ui.theme();
    ui.raw()
        .output(Key(21), t.caption(), values, &RECORD_GAIN)?;
    ui.raw()
        .output(Key(32), t.slider(0), values, &GAIN_SLIDER)?;
    ui.button(
        Key(60),
        if recording {
            "Finish take"
        } else {
            "Start recording"
        },
        IconKind::Waveform,
        V::Primary,
    )?;
    if ui.raw().optional(recording) {
        let cue = ui.text_fmt(format_args!("Drop cue    {}", m.count))?;
        ui.button_props(
            Key(65),
            ui.theme()
                .button_state(V::Surface, m.enabled)
                .text(cue)
                .icon(pages::ICONS[m.icon].0),
        )?;
    }
    if ui.raw().optional(m.toast_until.is_some()) {
        ui.toast(
            Key(66),
            TextRef::Static(if recording {
                "Cue added"
            } else {
                "Saved to tape library"
            }),
        )?;
    }
    Ok(())
}
