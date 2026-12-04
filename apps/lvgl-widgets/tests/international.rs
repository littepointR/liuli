#![cfg(feature = "international")]

use liuli::enhanced::{ShapedFontSet, ShapingFont, shape_paragraph};
use liuli::prelude::*;
use liuli_lvgl_widgets::{Locale, Model, PROFILE_NAME, Page, Presentation, WidgetsApp};
use liuli_sim::session::AppSession;
type Screen<'a> = AppSession<'a, 'static, WidgetsApp, ShapedFontSet<'static>>;

fn step(s: &mut Screen<'_>, t: &mut InstantMs, event: RawInput) {
    t.0 += 16;
    s.step(*t, Some(event), true).unwrap();
}
fn show(s: &mut Screen<'_>, t: &mut InstantMs, k: Key) -> Rect {
    for _ in 0..32 {
        let n = s.engine().active_tree().node_by_key(k).unwrap();
        let r = n.layout_rect;
        let clip = n.clip_rect;
        if r.h > 0 && r.intersect(clip) == r {
            return r;
        }
        let v = s
            .engine()
            .active_tree()
            .node_by_key(Key(6 + s.engine().model().page as u32))
            .unwrap()
            .layout_rect;
        let dy = if r.bottom64() > v.bottom64() {
            r.bottom64() - v.bottom64()
        } else {
            i64::from(r.y - v.y)
        };
        step(
            s,
            t,
            RawInput::PointerWheel {
                pos: Point::new(v.x + 4, v.y + 8),
                delta: Point::new(0, dy.clamp(-1000, 1000) as i32),
            },
        );
    }
    panic!("key {k:?} not completely visible");
}
fn capture(s: &Screen<'_>, tag: &str) {
    if let Some(dir) = std::env::var_os("LIULI_WIDGET_FRAMES") {
        let d = std::path::PathBuf::from(dir).join(format!(
            "{}x{}",
            s.screen().width(),
            s.screen().height()
        ));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(format!("{tag}.png")), s.screen().to_png()).unwrap();
    }
}

fn assert_label_ink<A: App>(
    s: &AppSession<'_, 'static, A, ShapedFontSet<'static>>,
    options: Presentation,
    key: Key,
    card: Key,
) {
    use liuli::core::paint::{CommandList, PaintCmd, SliceSceneResources, TextId};
    use liuli_sim::screen::render_reference_fullscreen_with_provider;
    let tree = s.engine().active_tree();
    let slot = tree.find_slot_by_key(key).unwrap();
    let mut cmd = s
        .engine()
        .active_commands()
        .as_slice()
        .iter()
        .copied()
        .find(|c| matches!(c,PaintCmd::Text{text,..} if text.0==slot))
        .unwrap_or_else(|| {
            panic!(
                "{key:?} has no glyph command at {:?}",
                tree.node_by_key(key).unwrap().layout_rect
            )
        });
    let PaintCmd::Text {
        pos,
        clip,
        wrap_width,
        text,
        max_lines,
        ellipsis,
        ..
    } = &mut cmd
    else {
        unreachable!()
    };
    let origin = *pos;
    let original_clip = *clip;
    let mut full = CommandList::new();
    let bounds = tree.node_by_key(key).unwrap().layout_rect;
    full.screen = Rect::new(0, 0, *wrap_width + 24, bounds.h + 48);
    full.root_bg = tree.node_by_key(card).unwrap().props.bg().unwrap();
    *pos = Point::new(12, 12);
    *clip = full.screen;
    *text = TextId(0);
    *ellipsis = EllipsisMode::None;
    *max_lines = 0;
    full.push(cmd).unwrap();
    let value = s.node_text(key).unwrap();
    let scene = SliceSceneResources {
        texts: &[value],
        sparklines: &[],
    };
    let expected =
        render_reference_fullscreen_with_provider(&full, &scene, &options.shaped_fonts()).unwrap();
    let bg = liuli::core::geometry::rgb565_to_u16(full.root_bg);
    let mut ink = 0;
    for y in 0..expected.height() {
        for x in 0..expected.width() {
            let pixel = expected.pixel(x, y);
            if pixel != bg {
                let p = Point::new(origin.x + x as i32 - 12, origin.y + y as i32 - 12);
                assert!(
                    bounds.contains_point(p) && original_clip.contains_point(p),
                    "{value} at {p:?} outside {bounds:?} / {original_clip:?} ({options:?})"
                );
                assert_eq!(
                    s.screen().pixel(p.x as u32, p.y as u32),
                    pixel,
                    "{value} missing glyph at {p:?}: {bounds:?} / {original_clip:?} ({options:?})"
                );
                ink += 1;
            }
        }
    }
    assert!(ink > 0);
}

#[test]
fn three_locales_three_pages_and_breakpoint_neighbors_preserve_key_content() {
    for (width, height) in [
        (240, 536),
        (319, 240),
        (320, 240),
        (321, 240),
        (719, 480),
        (720, 480),
        (721, 480),
    ] {
        for (locale, dark, large_text) in [
            (Locale::LongEnglish, false, true),
            (Locale::Chinese, true, true),
            (Locale::Arabic, true, false),
        ] {
            let options = Presentation {
                locale,
                dark,
                large_text,
            };
            for page in [Page::Profile, Page::Analytics, Page::Shop] {
                let mut t = InstantMs(0);
                let mut storage = Box::new(Storage::new());
                let size = Size::new(width, height);
                let mut model = Model::with_presentation(size, options);
                model.page = page;
                let fonts = options.shaped_fonts();
                let mut s =
                    AppSession::<WidgetsApp, _>::new(&mut storage, model, fonts, size, t, true)
                        .unwrap_or_else(|e| {
                            panic!("{locale:?}/{page:?}/{width} initialization failed: {e}")
                        });
                let tree = s.engine().active_tree();
                assert_eq!(
                    tree.node_by_key(Key(1)).unwrap().props.is_rtl(),
                    locale == Locale::Arabic
                );
                match page {
                    Page::Profile => {
                        assert_eq!(
                            s.node_text(Key(27)),
                            Some(locale.text("Embedded systems designer"))
                        );
                        let avatar = tree.node_by_key(Key(25)).unwrap().layout_rect;
                        let title = tree.node_by_key(Key(26)).unwrap().layout_rect;
                        assert_eq!(avatar.x > title.x, locale == Locale::Arabic);
                        show(&mut s, &mut t, PROFILE_NAME);
                    }
                    Page::Analytics => {
                        assert_eq!(s.node_text(Key(1920)), Some(locale.text("Revenue")));
                        let r = show(&mut s, &mut t, Key(220));
                        let p = Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32);
                        step(
                            &mut s,
                            &mut t,
                            RawInput::PointerDown {
                                id: PointerId(0),
                                pos: p,
                            },
                        );
                        assert!(
                            s.engine()
                                .model()
                                .revenue
                                .display_cursor()
                                .sample_index
                                .is_some()
                        );
                        step(
                            &mut s,
                            &mut t,
                            RawInput::PointerUp {
                                id: PointerId(0),
                                pos: p,
                            },
                        );
                    }
                    Page::Shop => {
                        assert_eq!(s.node_text(Key(282)), Some(locale.text("8-15 July, 2021")));
                        assert_eq!(s.node_text(Key(340)), Some(locale.text("$722")));
                        for (label, card) in [
                            (Key(282), Key(280)),
                            (Key(283), Key(280)),
                            (Key(320), Key(290)),
                            (Key(330), Key(290)),
                            (Key(340), Key(290)),
                        ] {
                            show(&mut s, &mut t, label);
                            assert_label_ink(&s, options, label, card);
                        }
                        let r = show(&mut s, &mut t, Key(340));
                        assert!(r.w > 0 && r.h > 0);
                        let price = s.node_text(Key(340)).unwrap();
                        let face = options.shaped_fonts();
                        let extent = liuli::core::layout::TextMeasurer::measure_text(
                            &face,
                            FontId::Body16,
                            price,
                            r.w,
                            0,
                            false,
                            TextAlign::Start,
                        );
                        assert!(
                            extent.size.width <= r.w && extent.size.height <= r.h,
                            "clipped {price} {locale:?} at {width}: {r:?} {extent:?}"
                        );
                    }
                }
                if width == 240 {
                    capture(&s, &format!("{locale:?}-{page:?}"));
                }
            }
        }
    }
}

#[test]
fn mixed_arabic_name_uses_joined_glyphs_and_visual_caret_with_platform_preedit() {
    let size = Size::new(320, 240);
    let options = Presentation {
        locale: Locale::Arabic,
        dark: false,
        large_text: true,
    };
    let mut storage = Box::new(Storage::new());
    let mut t = InstantMs(0);
    let mut s = AppSession::<WidgetsApp, _>::new(
        &mut storage,
        Model::with_presentation(size, options),
        options.shaped_fonts(),
        size,
        t,
        true,
    )
    .unwrap();
    show(&mut s, &mut t, PROFILE_NAME);
    s.tap_key(&mut t, PROFILE_NAME, true).unwrap();
    let field = s
        .engine()
        .active_tree()
        .node_by_key(PROFILE_NAME)
        .unwrap()
        .layout_rect;
    let pixels = |s: &Screen<'_>| {
        (field.y..field.bottom64() as i32)
            .flat_map(|y| {
                (field.x..field.right64() as i32).map(move |x| s.screen().pixel(x as u32, y as u32))
            })
            .collect::<Vec<_>>()
    };
    let bg = s.screen().pixel((field.x + 4) as u32, (field.y + 4) as u32);
    let mut left_ink = 0;
    let mut right_ink = 0;
    for y in field.y + 5..field.bottom64() as i32 - 5 {
        for x in field.x + 8..field.right64() as i32 - 8 {
            if s.screen().pixel(x as u32, y as u32) != bg {
                if x < field.x + field.w as i32 / 2 {
                    left_ink += 1;
                } else {
                    right_ink += 1;
                }
            }
        }
    }
    assert_eq!(
        left_ink, 0,
        "short Arabic name must start at the physical right"
    );
    assert!(right_ink > 24);
    let name_bytes = s.engine().model().name.editor.text().len();
    for (x, expected) in [(field.x + 9, name_bytes), (field.right64() as i32 - 9, 0)] {
        let pos = Point::new(x, field.y + field.h as i32 / 2);
        for ev in [
            RawInput::PointerDown {
                id: PointerId(1),
                pos,
            },
            RawInput::PointerUp {
                id: PointerId(1),
                pos,
            },
        ] {
            step(&mut s, &mut t, ev);
        }
        assert_eq!(s.engine().model().name.editor.cursor(), expected);
    }
    let original_pixels = pixels(&s);
    let original = s.engine().model().name.editor.text().to_owned();
    for (ev, preedit) in [
        (TextInput::Compose("س"), "س"),
        (TextInput::Compose("سلام"), "سلام"),
        (TextInput::Cancel, ""),
    ] {
        t.0 += 16;
        s.text(t, ev, true).unwrap();
        assert_eq!(s.engine().model().name.editor.preedit(), preedit);
        assert_eq!(s.engine().model().name.editor.text(), original);
        assert_eq!(
            pixels(&s) == original_pixels,
            preedit.is_empty(),
            "preedit must affect the actual field surface"
        );
    }
    t.0 += 16;
    s.text(t, TextInput::Commit(" A12 سلام"), true).unwrap();
    let text = s.engine().model().name.editor.text().to_owned();
    assert!(text.contains("A12 سلام"));
    let bundled =
        ShapingFont::from_bytes(include_bytes!("../assets/international.ttf"), 0).unwrap();
    let mut visual = Vec::new();
    shape_paragraph("سلام", &[bundled], 24, |_, glyph| {
        visual.push((glyph.cluster, glyph.id))
    });
    assert!(visual.windows(2).any(|x| x[0].0 > x[1].0));
    assert!(
        visual.len() < 4 && visual.iter().all(|x| x.1 != 0),
        "joined Arabic must form the lam-alef glyph"
    );
    let before = s.engine().model().name.editor.cursor();
    t.0 += 16;
    s.text(t, TextInput::Left, true).unwrap();
    let after = s.engine().model().name.editor.cursor();
    let visual = liuli::enhanced::visual_carets(&text);
    let index = visual.iter().position(|&offset| offset == before).unwrap();
    assert_eq!(after, visual[index.saturating_sub(1)]);
    assert_ne!(before, after);
    t.0 += 16;
    s.text(t, TextInput::Right, true).unwrap();
    assert_eq!(s.engine().model().name.editor.cursor(), before);
    assert_ne!(pixels(&s), original_pixels);
    capture(&s, "arabic-mixed-input");
}

/// A departures sign draws names supplied by a timetable, outside the Widgets Demo.
struct Departures;
const DEPARTURES: [&str; 2] = ["محطة السلام A12", "محطة السوق B24"];
impl App for Departures {
    type Model = (usize, LayoutDir);
    type ViewState = ();
    type Msg = ();
    fn view(m: &Self::Model) -> impl Scene {
        let fill = NodeProps::new().size(Length::Fill(1), Length::Fill(1));
        layout(
            Key(1),
            Props::new()
                .size(Length::Fill(1), Length::Fill(1))
                .dir(m.1)
                .bg(Rgb565::new(0, 0, 0)),
            move |root| {
                root.custom(Key(2), fill.input(InputSpec::TAP))?;
                root.set_custom_rev(Key(2), m.0 as u32)
            },
        )
    }
    fn on_action(_: &Self::Model, _: UiAction) -> Option<()> {
        None
    }
    fn on_pointer(_: &Self::Model, key: Key, event: PointerEvent) -> Option<()> {
        (key == Key(2) && event.phase == PointerPhase::Up).then_some(())
    }
    fn update(m: &mut Self::Model, _: (), _: InstantMs) -> Change {
        m.0 ^= 1;
        Change::View
    }
    fn paint_model(
        m: &Self::Model,
        _: Key,
        _: &StoredProps,
        c: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        // Borrow a dynamic value rather than using a retained TextRef.
        let name = DEPARTURES[m.0].to_owned();
        c.text_ellipsis(
            Rect::new(0, 0, c.size().width, c.size().height),
            &name,
            Rgb565::new(31, 63, 31),
            FontId::Body16,
            TextAlign::Start,
            EllipsisMode::End,
        )
    }
}

#[test]
fn runtime_departure_names_match_whole_paragraph_shaping_in_ltr_and_rtl() {
    use liuli::core::paint::{CommandList, PaintCmd, SliceSceneResources, TextId};
    use liuli_sim::screen::render_reference_fullscreen_with_provider;
    let opts = Presentation {
        locale: Locale::Arabic,
        dark: false,
        large_text: true,
    };
    for width in [79, 260] {
        for direction in [LayoutDir::Ltr, LayoutDir::Rtl] {
            let mut storage = Box::new(Storage::new());
            let mut t = InstantMs(0);
            let mut session = AppSession::<Departures, _>::new(
                &mut storage,
                (0, direction),
                opts.shaped_fonts(),
                Size::new(width, 40),
                t,
                true,
            )
            .unwrap();
            for (i, name) in DEPARTURES.iter().enumerate() {
                if i != 0 {
                    session.tap_key(&mut t, Key(2), true).unwrap();
                }
                assert_eq!(session.engine().model().0, i);
                let cmds = session.engine().active_commands();
                assert_eq!(cmds.as_slice().iter().filter(|cmd|matches!(cmd,PaintCmd::TextRun{start,len,..} if cmds.text_run(*start,*len)==*name)).count(),1);
                // The expected path uses retained UTF-8 text, with the same physical
                // alignment and available width and without any command-list byte pool.
                let mut expected = CommandList::new();
                expected.screen = Rect::new(0, 0, width, 40);
                let rtl = direction == LayoutDir::Rtl;
                let style = TextStyleFlags::DEFAULT.with_resolved_align(rtl);
                expected
                    .push(PaintCmd::text_full(
                        Point::new(0, 0),
                        expected.screen,
                        TextId(0),
                        Rgb565::new(31, 63, 31),
                        width,
                        1,
                        EllipsisMode::End,
                        FontId::Body16,
                        if rtl {
                            TextAlign::End
                        } else {
                            TextAlign::Start
                        },
                        style,
                        0,
                        0,
                    ))
                    .unwrap();
                let reference = render_reference_fullscreen_with_provider(
                    &expected,
                    &SliceSceneResources {
                        texts: &[name],
                        sparklines: &[],
                    },
                    &opts.shaped_fonts(),
                )
                .unwrap();
                for y in 0..40 {
                    for x in 0..width {
                        assert_eq!(
                            session.screen().pixel(x, y),
                            reference.pixel(x, y),
                            "{direction:?} at {x},{y}: {name}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn dispatch_desk_reserves_diacritics_and_wraps_its_large_product_shelf_in_a_wide_window() {
    use liuli_lvgl_widgets::products::{CATALOG, product_rows};
    use liuli_widgets::{Theme, ThemedUi};
    struct DispatchDesk;
    impl App for DispatchDesk {
        type Model = (Presentation, &'static str);
        type ViewState = ();
        type Msg = &'static str;
        fn on_action(_: &Self::Model, _: UiAction) -> Option<Self::Msg> {
            None
        }
        fn update(m: &mut Self::Model, status: Self::Msg, _: InstantMs) -> Change {
            m.1 = status;
            Change::View
        }
        fn view(m: &Self::Model) -> impl Scene {
            layout(Key(1), Props::new(), move |root| {
                let props = Props::new()
                    .size(Length::Px(248), Length::Content)
                    .dir(m.0.locale.direction())
                    .bg(Theme::LIGHT.surface)
                    .gap(3);
                root.column(Key(2), props, |ui| {
                    let mut ui = ThemedUi::new(ui, Theme::LIGHT);
                    ui.paragraph(Key(3), m.1.into())?;
                    product_rows(&mut ui, &CATALOG[..1], m.0)
                })
            })
        }
    }
    for locale in [Locale::Arabic, Locale::LongEnglish] {
        let config = Presentation {
            locale,
            large_text: true,
            dark: false,
        };
        let mut storage = Box::new(Storage::new());
        let mut s = AppSession::<DispatchDesk, _>::new(
            &mut storage,
            (config, "123"),
            config.shaped_fonts(),
            Size::new(800, 480),
            InstantMs(0),
            true,
        )
        .unwrap();
        let height = s
            .engine()
            .active_tree()
            .node_by_key(Key(3))
            .unwrap()
            .layout_rect
            .h;
        for (now, status) in [(1, "قميص قطني أزرق"), (2, "123"), (3, "January")] {
            s.message(InstantMs(now), status, true).unwrap();
            let tree = s.engine().active_tree();
            let banner = tree.node_by_key(Key(3)).unwrap().layout_rect;
            let name = tree.node_by_key(Key(320)).unwrap().layout_rect;
            let category = tree.node_by_key(Key(330)).unwrap().layout_rect;
            let price = tree.node_by_key(Key(340)).unwrap().layout_rect;
            if status == "123" {
                assert_eq!(banner.h, height);
            } else if status == "قميص قطني أزرق" {
                assert!(
                    banner.h > height,
                    "diacritics extend above this font's line"
                );
            } else if locale == Locale::LongEnglish {
                assert_eq!(
                    banner.x, 0,
                    "the leading J touches the physical display edge"
                );
            }
            assert_eq!(tree.node_by_key(Key(300)).unwrap().layout_rect.w, 248);
            assert!(
                i64::from(price.y) >= category.bottom64() && i64::from(price.y) >= name.bottom64()
            );
            for key in [3, 320, 330, 340] {
                assert_label_ink(&s, config, Key(key), Key(2));
            }
        }
    }
}
