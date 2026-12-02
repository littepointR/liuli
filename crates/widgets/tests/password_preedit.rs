use liuli::prelude::TextInput;
use liuli_widgets::{FixedTextEditor, PasswordPreedit};

#[test]
fn password_preedit_uses_the_same_display_and_hit_widths() {
    for (policy, expected, cursor) in [
        (PasswordPreedit::Visible, "*界界*", 1),
        (PasswordPreedit::Masked, "****", 2),
    ] {
        let mut editor = FixedTextEditor::<32>::from_text("ab")
            .with_password(true)
            .with_password_preedit(policy);
        editor.apply(TextInput::Left);
        editor.apply(TextInput::Compose("界界"));
        let mut out = [0u8; 32];
        let (rendered, start, end, caret) = editor.format_display(&mut out);
        assert_eq!(rendered, expected);
        assert_eq!(start, 1);
        assert_eq!(end, expected.len() - 1);
        assert_eq!(caret, end);
        assert_eq!(editor.text(), "ab");
        // With the fixed fallback metrics the fourth eight-pixel advance ends after the last
        // masked glyph. With visible preedit it falls inside the second wide composing glyph.
        editor.set_cursor_from_x(8 + 32, 0, None);
        assert_eq!(editor.cursor(), cursor);
        assert_eq!(editor.preedit(), "");
    }
}
