use super::*;
use alloc::vec::Vec;
use liuli::enhanced::{
    ShapedFontSet, ShapingFont,
    field::{FieldStyle, TextField},
};
use liuli_widgets::{ImeEvent, soft_keyboard_on_action, soft_keyboard_on_pointer};

const UI_FACE: &[u8] = include_bytes!("../assets/international.ttf");
const CHINESE_FACE: &[u8] = include_bytes!("../assets/international-zh.ttf");

impl Presentation {
    pub fn uses_shaping(self) -> bool {
        self.locale != Locale::English || self.large_text
    }

    fn faces(self) -> Vec<ShapingFont<'static>> {
        let mut faces = alloc::vec![
            ShapingFont::from_bytes(UI_FACE, 0).expect("bundled Latin and Arabic typeface")
        ];
        // The same published CJK repertoire is also available to an Arabic name
        // containing Chinese characters. Face selection happens per grapheme.
        faces.push(ShapingFont::from_bytes(CHINESE_FACE, 0).expect("bundled Chinese typeface"));
        faces
    }

    pub fn shaped_fonts(self) -> ShapedFontSet<'static> {
        let mut fonts = ShapedFontSet::new(self.faces(), 32_768);
        let sizes = if self.large_text {
            [24, 20, 28, 32]
        } else {
            [16, 14, 20, 28]
        };
        for (slot, px) in [
            FontId::Body16,
            FontId::Small12,
            FontId::Title20,
            FontId::Display28,
        ]
        .into_iter()
        .zip(sizes)
        {
            fonts = fonts.with_slot_px(slot, px);
        }
        fonts
    }
}

pub(super) struct International {
    pub fonts: ShapedFontSet<'static>,
    pub name: TextField<'static>,
}
impl International {
    pub fn new(options: Presentation) -> Self {
        let style = FieldStyle {
            width: 48,
            height: 32,
            px: if options.large_text { 24 } else { 16 },
            foreground: if options.dark {
                Theme::DARK.text
            } else {
                Theme::LIGHT.text
            },
        };
        let mut name = TextField::new(
            options.locale.text("Elena Smith").into(),
            options.faces(),
            style,
            48,
        )
        .expect("initial name fits editor");
        name.set_start_edge(options.locale.direction())
            .expect("initial viewport");
        Self {
            fonts: options.shaped_fonts(),
            name,
        }
    }
    pub fn resize(&mut self, size: Size) -> bool {
        let pad_x = (TextField::DEFAULT_PAD_X.max(0) as u32).saturating_mul(2);
        self.name
            .set_size(
                size.width
                    .saturating_sub(pad_x)
                    .clamp(1, u32::from(u16::MAX)) as u16,
                size.height.saturating_sub(4).clamp(1, u32::from(u16::MAX)) as u16,
            )
            .unwrap_or(false)
    }

    pub fn paint(
        &self,
        p: &StoredProps,
        c: &mut WidgetCanvas<'_>,
        editing: bool,
    ) -> Result<(), BuildError> {
        c.body_surface(
            p.bg(),
            if editing || c.has_input_focus() {
                Some(p.focus_color)
            } else {
                p.border_color()
            },
            p.border_width,
        )?;
        self.name.paint_at(
            c,
            Point::new(TextField::DEFAULT_PAD_X, 2),
            p.fg,
            editing || c.has_input_focus(),
        )
    }

    /// Preserve the public fixed-buffer representation used for inspection and SDK consumers.
    /// The shaped editor supplies the visual caret and the committed UTF-8 cursor.
    pub fn sync(&self, plain: &mut FixedTextEditor<48>) {
        let edit = self.name.editor();
        *plain = FixedTextEditor::from_text(edit.text());
        while plain.cursor() > edit.cursor() {
            plain.apply(TextInput::Left);
        }
        if let Some(s) = edit.preedit() {
            plain.apply(TextInput::Compose(s));
        }
    }

    pub fn input(&mut self, input: TextInput<'_>, plain: &mut FixedTextEditor<48>) -> bool {
        if self.name.apply(input).is_err() {
            return false;
        }
        self.sync(plain);
        true
    }

    pub fn keyboard(&mut self, controller: &mut ImeController<48>, event: Message) -> (bool, bool) {
        let before = controller.ime.revision();
        let event = match event {
            Message::Pointer(_, ev) => {
                soft_keyboard_on_pointer(&mut controller.ime, &AsciiImeDict, ev)
            }
            Message::Action(a) => {
                soft_keyboard_on_action(&mut controller.ime, &AsciiImeDict, a.kind)
            }
        };
        let (edited, done) = match event {
            ImeEvent::None => (false, false),
            ImeEvent::Done => (self.input(TextInput::Cancel, &mut controller.editor), true),
            ImeEvent::Text(t) => (self.input(t, &mut controller.editor), false),
            ImeEvent::CommitCompose { commit, compose } => {
                let first = self.input(TextInput::Commit(commit), &mut controller.editor);
                (
                    self.input(TextInput::Compose(compose), &mut controller.editor) || first,
                    false,
                )
            }
        };
        (edited || controller.ime.revision() != before, done)
    }
}
