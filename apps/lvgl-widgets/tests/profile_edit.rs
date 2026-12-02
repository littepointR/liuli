use liuli::prelude::*;
use liuli_lvgl_widgets::{Model, PROFILE_NAME, PROFILE_PASSWORD, WidgetsApp, fonts};
use liuli_sim::session::AppSession;

const SCROLL: Key = Key(6);
const KEYBOARD: Key = Key(70);
type Session<'a> = AppSession<'a, 'static, WidgetsApp>;

fn input(s: &mut Session<'_>, t: &mut InstantMs, event: RawInput) {
    t.0 += 16;
    s.step(*t, Some(event), true).unwrap();
}
fn reveal(s: &mut Session<'_>, t: &mut InstantMs, key: Key) {
    for _ in 0..24 {
        let tree = s.engine().active_tree();
        let n = tree.node_by_key(key).unwrap();
        let view = tree.node_by_key(SCROLL).unwrap().layout_rect;
        if n.layout_rect == n.layout_rect.intersect(n.clip_rect) && n.layout_rect.h != 0 {
            return;
        }
        let dy = if n.layout_rect.y < view.y { -40 } else { 40 };
        input(
            s,
            t,
            RawInput::PointerWheel {
                pos: Point::new(view.x + 16, view.y + 8),
                delta: Point::new(0, dy),
            },
        );
    }
    panic!("field {key:?} did not scroll into view");
}
fn check_editor_above_keyboard(s: &Session<'_>, key: Key) {
    let tree = s.engine().active_tree();
    let field = tree.node_by_key(key).unwrap();
    let keyboard = tree.node_by_key(KEYBOARD).unwrap().layout_rect;
    assert_eq!(
        field.layout_rect.intersect(field.clip_rect),
        field.layout_rect,
        "{key:?} occluded when keyboard opens: {:?}, keyboard {keyboard:?}",
        field.clip_rect
    );
    assert!(field.layout_rect.bottom64() <= i64::from(keyboard.y));
}

#[test]
fn composition_switches_fields_and_back_releases_keyboard_on_a_short_screen() {
    let size = Size::new(320, 240);
    let mut storage = Box::new(Storage::new());
    let mut t = InstantMs(0);
    let mut s =
        AppSession::<WidgetsApp>::new(&mut storage, Model::new(size), fonts(), size, t, true)
            .unwrap();
    reveal(&mut s, &mut t, PROFILE_NAME);
    s.tap_key(&mut t, PROFILE_NAME, true).unwrap();
    check_editor_above_keyboard(&s, PROFILE_NAME);
    assert_eq!(s.engine().text_target(), Some(PROFILE_NAME));
    let region = s
        .engine()
        .active_tree()
        .node_by_key(PROFILE_NAME)
        .unwrap()
        .layout_rect;
    let ink = |session: &Session<'_>| -> Vec<u16> {
        (region.y as u32..region.bottom64() as u32)
            .flat_map(|y| {
                (region.x as u32..region.right64() as u32)
                    .map(move |x| session.screen().pixel(x, y))
            })
            .collect()
    };
    let original_ink = ink(&s);
    let saved = s.engine().model().name.editor.text().to_owned();
    t.0 += 16;
    s.text(t, TextInput::Compose("ni"), true).unwrap();
    assert_ne!(
        ink(&s),
        original_ink,
        "visible preedit must update field pixels"
    );
    assert_eq!(s.engine().model().name.editor.preedit(), "ni");
    if let Some(dir) = std::env::var_os("LIULI_WIDGET_FRAMES") {
        let dir = std::path::PathBuf::from(dir).join("320x240");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("profile-edit-preedit.png"), s.screen().to_png()).unwrap();
    }
    assert_eq!(s.engine().model().name.editor.text(), saved);
    reveal(&mut s, &mut t, PROFILE_PASSWORD);
    s.tap_key(&mut t, PROFILE_PASSWORD, true).unwrap();
    assert_eq!(s.engine().model().name.editor.preedit(), "");
    assert_eq!(s.engine().model().name.editor.text(), saved);
    check_editor_above_keyboard(&s, PROFILE_PASSWORD);
    assert_eq!(s.engine().text_target(), Some(PROFILE_PASSWORD));
    t.0 += 16;
    s.text(t, TextInput::Commit("密a"), true).unwrap();
    let masked = s.node_text(PROFILE_PASSWORD).unwrap().to_owned();
    assert_eq!(masked.chars().count(), 2);
    assert!(!masked.contains(['密', 'a']));
    t.0 += 16;
    s.text(t, TextInput::Compose("字bc"), true).unwrap();
    assert_eq!(s.node_text(PROFILE_PASSWORD), Some("*****"));
    input(&mut s, &mut t, RawInput::Back);
    assert!(s.engine().active_tree().node_by_key(KEYBOARD).is_none());
    assert_eq!(s.node_text(PROFILE_PASSWORD), Some(masked.as_str()));
    assert_eq!(s.engine().focus().focused_key(), Some(PROFILE_PASSWORD));
    assert_eq!(s.engine().model().name.editor.text(), saved);
}

#[test]
fn physical_navigation_moves_text_ownership_and_rotary_operates_the_date_dialog() {
    let size = Size::new(320, 240);
    let mut storage = Box::new(Storage::new());
    let mut t = InstantMs(0);
    let mut s = AppSession::<WidgetsApp>::with_profile(
        &mut storage,
        Model::new(size),
        fonts(),
        size,
        t,
        InputProfile::DESKTOP,
        true,
    )
    .unwrap();
    for _ in 0..20 {
        if s.engine().focus().focused_key() == Some(PROFILE_NAME) {
            break;
        }
        input(&mut s, &mut t, RawInput::Nav(NavDir::Next));
    }
    assert_eq!(s.engine().text_target(), Some(PROFILE_NAME));
    assert!(s.engine().active_tree().node_by_key(KEYBOARD).is_none());
    t.0 += 16;
    s.text(t, TextInput::Compose("te"), true).unwrap();
    input(&mut s, &mut t, RawInput::Nav(NavDir::Next));
    assert_eq!(s.engine().text_target(), Some(PROFILE_PASSWORD));
    assert_eq!(s.engine().model().name.editor.preedit(), "");
    t.0 += 16;
    s.text(t, TextInput::Commit("A"), true).unwrap();
    let password = s.node_text(PROFILE_PASSWORD).unwrap();
    assert_eq!(password.chars().count(), 1);
    assert_ne!(password, "A");
    t.0 += 16;
    s.engine_mut()
        .try_set_input_profile(InputProfile::ENCODER, t)
        .unwrap();
    for _ in 0..24 {
        if s.engine().focus().focused_key() == Some(liuli_lvgl_widgets::BIRTHDAY) {
            break;
        }
        input(&mut s, &mut t, RawInput::Adjust(1));
    }
    assert_eq!(
        s.engine().focus().focused_key(),
        Some(liuli_lvgl_widgets::BIRTHDAY)
    );
    input(&mut s, &mut t, RawInput::Activate);
    let first = s.engine().model().birthday.value();
    assert_eq!(s.engine().model().birthday.draft(), Some(first));
    if !s.engine().focus().editing {
        input(&mut s, &mut t, RawInput::Activate);
    }
    input(&mut s, &mut t, RawInput::Adjust(1));
    assert_eq!(s.engine().model().birthday.draft(), Some(first.add_days(1)));
    for _ in 0..2 {
        if s.engine().model().birthday.is_open() {
            input(&mut s, &mut t, RawInput::Back);
        }
    }
    assert_eq!(s.engine().model().birthday.value(), first);
    assert_eq!(
        s.engine().focus().focused_key(),
        Some(liuli_lvgl_widgets::BIRTHDAY)
    );
}

/// Render one platform composition and commit in the real short-screen Profile,
/// capturing only the editable field. Identical input timing also fixes caret phase.
fn name_pixels(set: FontSet<'static>, committed: &str) -> Vec<u16> {
    let size = Size::new(320, 240);
    let mut storage = Box::new(Storage::new());
    let mut model = Model::new(size);
    model.name.editor = liuli_widgets::FixedTextEditor::new();
    let mut t = InstantMs(0);
    let mut session =
        AppSession::<WidgetsApp>::new(&mut storage, model, set, size, t, true).unwrap();
    reveal(&mut session, &mut t, PROFILE_NAME);
    session.tap_key(&mut t, PROFILE_NAME, true).unwrap();
    check_editor_above_keyboard(&session, PROFILE_NAME);
    t.0 += 16;
    session.text(t, TextInput::Compose("ni"), true).unwrap();
    t.0 += 16;
    session.text(t, TextInput::Commit(committed), true).unwrap();
    assert_eq!(session.engine().model().name.editor.text(), committed);
    assert!(session.engine().model().name.editor.preedit().is_empty());
    let field = session
        .engine()
        .active_tree()
        .node_by_key(PROFILE_NAME)
        .unwrap()
        .layout_rect;
    #[cfg(feature = "ime-zh-font")]
    if committed == "你"
        && set == fonts()
        && let Some(dir) = std::env::var_os("LIULI_WIDGET_FRAMES")
    {
        let dir = std::path::PathBuf::from(dir).join("320x240");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("profile-name-zh.png"), session.screen().to_png()).unwrap();
    }
    let screen = session.screen();
    (field.y as u32..field.bottom64() as u32)
        .flat_map(|y| (field.x as u32..field.right64() as u32).map(move |x| screen.pixel(x, y)))
        .collect()
}

#[test]
fn profile_uses_primary_latin_and_a_stable_missing_character_glyph() {
    let primary = FontSet::single(*fonts().body16());
    assert!(primary.body16().lookup_exact('E').is_some());
    assert!(primary.body16().lookup_exact('龘').is_none());
    assert_eq!(name_pixels(fonts(), "Elena"), name_pixels(primary, "Elena"));
    assert_eq!(name_pixels(fonts(), "龘"), name_pixels(primary, "龘"));
    assert_eq!(name_pixels(fonts(), "龘"), name_pixels(fonts(), "𰻞"));
    #[cfg(not(feature = "ime-zh-font"))]
    assert_eq!(name_pixels(fonts(), "你"), name_pixels(primary, "龘"));
}

#[cfg(feature = "ime-zh-font")]
#[test]
fn chinese_name_pixels_match_the_licensed_face_for_each_known_character() {
    let face = liuli_widgets::ime::ZH_BODY16;
    let missing = name_pixels(fonts(), "龘");
    for sample in ["你", "张", "王", "李", "明"] {
        let ch = sample.chars().next().unwrap();
        assert!(fonts().body16().lookup_exact(ch).is_none());
        assert!(face.lookup_exact(ch).is_some());
        let actual = name_pixels(fonts(), sample);
        let reference = name_pixels(FontSet::single(face), sample);
        assert!(actual == reference, "{ch} must render the exact IME glyph");
        assert!(
            actual != missing,
            "{ch} must be distinct from the missing glyph"
        );
    }
}
