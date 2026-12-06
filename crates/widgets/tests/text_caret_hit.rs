use liuli::core::layout::{TextMeasureOut, TextMeasurer};
use liuli::core::paint::PaintCmd;
use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_widgets::{
    FixedTextEditor, TextBox, Theme, paint_text_box, text_box_on_pointer,
    text_box_on_pointer_measured,
};

const SETTINGS_LF4: &[u8] = include_bytes!("assets/settings.lf4");

struct KerningMeasurer;

impl TextMeasurer for KerningMeasurer {
    fn line_height(&self, _font: FontId) -> u32 {
        16
    }

    fn measure(&self, text: &str, spec: TextMeasureSpec) -> TextMeasureOut {
        let mut w = 0i32;
        let mut prev: Option<char> = None;
        for ch in text.chars() {
            if let Some(p) = prev {
                w += i32::from(spec.letter_spacing);
                if (p == 'A' && ch == 'V') || (p == 'T' && ch == 'o') || (p == 'V' && ch == 'A') {
                    w -= 3;
                }
            }
            w += if ch.is_ascii() { 9 } else { 18 };
            prev = Some(ch);
        }
        let w = (w.max(0) as u32).min(spec.max_width);
        TextMeasureOut {
            size: Size::new(w, 16),
            ink: Rect::new(0, 0, w, 16),
            lines: 1,
            cacheable: true,
        }
    }
}

struct TextBoxApp;

#[derive(Clone, Copy)]
struct TextBoxModel {
    editor: FixedTextEditor<64>,
}

impl App for TextBoxApp {
    type Model = TextBoxModel;
    type ViewState = ();
    type Msg = ();

    fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
        None
    }

    fn update(_: &mut Self::Model, _: Self::Msg, _: InstantMs) -> Change {
        Change::Unchanged
    }

    fn view(m: &Self::Model) -> impl Scene {
        let ed = m.editor;
        layout(
            Key(1),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .bg(Theme::LIGHT.background),
            move |ui| {
                TextBox::new(&ed, "")
                    .active(true)
                    .show(ui, Key(2), Theme::LIGHT)
            },
        )
    }

    fn paint_model(
        m: &Self::Model,
        key: Key,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if key == Key(2) {
            paint_text_box(&m.editor, props, canvas.state, canvas)?;
        }
        Ok(())
    }
}

fn painted_caret_x(editor: &FixedTextEditor<64>, width: u32, fonts: FontSet<'_>) -> i32 {
    let mut storage = Box::new(Storage::new());
    let model = TextBoxModel { editor: *editor };
    let mut app = AppSession::<TextBoxApp>::new(
        &mut storage,
        model,
        fonts,
        Size::new(width, 48),
        InstantMs(0),
        true,
    )
    .unwrap();
    app.step(InstantMs(16), None, true).unwrap();
    let box_rect = app
        .engine()
        .active_tree()
        .node_by_key(Key(2))
        .unwrap()
        .layout_rect;
    let caret_abs_x = app
        .engine()
        .active_commands()
        .as_slice()
        .iter()
        .rev()
        .find_map(|cmd| match cmd {
            PaintCmd::FillRect { rect, color, .. }
                if *color == Theme::LIGHT.accent && rect.w == 2 =>
            {
                Some(rect.x)
            }
            _ => None,
        })
        .expect("painted caret FillRect");
    caret_abs_x - box_rect.x
}

#[test]
fn text_measurer_caret_and_hit_parity_across_scripts_and_kerning() {
    let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    let fonts = FontSet::single(font);
    let spec = TextMeasureSpec::new(FontId::Body16, 48);

    // Mid-UTF-8 byte index clamps to char boundary in caret_x.
    let cjk = "a中文b";
    assert_eq!(fonts.caret_x(cjk, 2, spec), fonts.caret_x(cjk, 1, spec));
    assert_eq!(fonts.caret_x(cjk, 3, spec), fonts.caret_x(cjk, 1, spec));

    // Binary-search hit_byte_index hits every exact char boundary on kerning + CJK.
    let kern = KerningMeasurer;
    let kern_spec = TextMeasureSpec::new(FontId::Body16, 40).letter_spacing(1);
    for text in ["AVATAR To", "a中文b测试"] {
        let mut boundaries: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
        boundaries.push(text.len());
        for &b in &boundaries {
            let cx = kern.caret_x(text, b, kern_spec);
            assert_eq!(
                kern.hit_byte_index(text, cx, kern_spec),
                b,
                "kerning/UTF-8 boundary {b} at x={cx} for {text:?}"
            );
        }
    }

    // ensure_caret_visible_scroll keeps caret inside viewport and preserves valid scroll.
    assert_eq!(ensure_caret_visible_scroll(20, 40, 100, 0), 0);
    assert_eq!(ensure_caret_visible_scroll(120, 150, 100, 0), 23);
    assert_eq!(ensure_caret_visible_scroll(60, 150, 100, 23), 23);
    assert_eq!(ensure_caret_visible_scroll(10, 150, 100, 23), 10);
    assert_eq!(ensure_caret_visible_scroll(10, 40, 100, 50), 0);

    // caret_hit_with_padding works symmetrically in LTR and RTL.
    let hit_ltr = caret_hit_with_padding(
        &kern,
        "ABCD",
        8 + 18,
        200,
        8,
        0,
        TextMeasureSpec::new(FontId::Body16, 200),
        false,
    );
    let hit_rtl = caret_hit_with_padding(
        &kern,
        "ABCD",
        200 - (8 + 18),
        200,
        8,
        0,
        TextMeasureSpec::new(FontId::Body16, 200),
        true,
    );
    assert_eq!(hit_ltr, 2);
    assert_eq!(hit_rtl, 2);
}

#[test]
fn textbox_clicking_painted_caret_x_hits_exact_char_boundaries() {
    let font = Lf4Font::from_bytes(SETTINGS_LF4).unwrap();
    let fonts = FontSet::single(font);

    // 1. ASCII, CJK, kerning pairs, and password-masked text with real painted caret X.
    for (sample, password) in [
        ("Hello!", false),
        ("AVATAR To", false),
        ("中文Abc测试", false),
        ("p@中w1", true),
    ] {
        let box_w = 240u32;
        let mut boundaries: Vec<usize> = sample.char_indices().map(|(i, _)| i).collect();
        boundaries.push(sample.len());

        for &target_b in &boundaries {
            let mut probe = FixedTextEditor::<64>::from_text(sample).with_password(password);
            let steps_left = sample[target_b..].chars().count();
            for _ in 0..steps_left {
                probe.apply(TextInput::Left);
            }
            assert_eq!(probe.cursor(), target_b);

            let caret_local_x = painted_caret_x(&probe, box_w, fonts);

            let mut clicked = FixedTextEditor::<64>::from_text(sample).with_password(password);
            let ev = PointerEvent::new(
                PointerPhase::Down,
                Point::new(caret_local_x, 16),
                Point::zero(),
                Size::new(box_w, 32),
            );
            text_box_on_pointer_measured(&mut clicked, ev, FontId::Body16, &fonts);
            assert_eq!(
                clicked.cursor(),
                target_b,
                "text_box_on_pointer_measured mismatch for {sample:?} (password={password}) at x={caret_local_x}"
            );

            let mut clicked_font = FixedTextEditor::<64>::from_text(sample).with_password(password);
            text_box_on_pointer(&mut clicked_font, ev, Some(&font));
            assert_eq!(
                clicked_font.cursor(),
                target_b,
                "text_box_on_pointer(Some(font)) mismatch for {sample:?} at x={caret_local_x}"
            );
        }
    }

    // 2. Scrolled overflow text: narrow box where scroll_x > 0 when cursor is at end.
    let overflow_text = "0123456789ABCDEF";
    let narrow_w = 72u32; // inner_w = 56
    let end_editor = FixedTextEditor::<64>::from_text(overflow_text);
    let end_caret_local_x = painted_caret_x(&end_editor, narrow_w, fonts);
    assert!(end_caret_local_x < 72);

    let spec = TextMeasureSpec::new(FontId::Body16, u32::MAX / 4)
        .max_lines(1)
        .wrap(WrapMode::None)
        .ellipsis(EllipsisMode::None);
    let end_x = fonts.caret_x(overflow_text, overflow_text.len(), spec);
    let inner_w = (narrow_w - 16) as i32;
    let scroll_x = ensure_caret_visible_scroll(end_x, end_x, inner_w, 0);
    assert!(scroll_x > 0);

    for (idx, _) in overflow_text.char_indices() {
        let bx = fonts.caret_x(overflow_text, idx, spec);
        let vis_x = 8 + bx - scroll_x;
        if vis_x >= 8 && vis_x < 8 + inner_w {
            let mut scrolled_ed = FixedTextEditor::<64>::from_text(overflow_text);
            let moved = scrolled_ed.place_cursor_with_measurer(
                vis_x,
                narrow_w,
                FontId::Body16,
                &fonts,
                false,
            );
            assert!(moved);
            assert_eq!(
                scrolled_ed.cursor(),
                idx,
                "scrolled overflow click at vis_x={vis_x} (scroll_x={scroll_x}) should land on {idx}"
            );
        }
    }

    // 3. Kerning pairs through KerningMeasurer directly.
    let kern = KerningMeasurer;
    let kern_text = "AVATAR To";
    let kern_spec = TextMeasureSpec::new(FontId::Body16, u32::MAX / 4)
        .max_lines(1)
        .wrap(WrapMode::None);
    for b in 0..=kern_text.len() {
        let cx = 8 + kern.caret_x(kern_text, b, kern_spec);
        let mut ed = FixedTextEditor::<64>::from_text(kern_text);
        ed.place_cursor_with_measurer(cx, 240, FontId::Body16, &kern, false);
        assert_eq!(ed.cursor(), b, "kerning click at x={cx} should land on {b}");
    }
}
