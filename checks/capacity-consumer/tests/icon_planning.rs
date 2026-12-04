use liuli::{component::FullDemand, core::paint::PaintCmd, prelude::*};

const ROOT: Key = Key(1);
const CONTENT: Key = Key(2);
const GLYPH: IconKind = IconKind::Warning;
const OFF: IconKind = IconKind::None;
const COLOR: Rgb565 = Rgb565::new(31, 0, 0);
const WIDTH: Length = Length::Px(74);
const HEIGHT: Length = Length::Px(18);
const ACTIVE: Source<bool> = Source::new(0);

const fn controls(label: IconKind, button: IconKind, tab: IconKind) -> [PageNode; 5] {
    [
        PageNode::root(ROOT, Props::new().dir(LayoutDir::Rtl)),
        PageNode::column(CONTENT, ROOT, Props::new()),
        PageNode::leaf(
            Key(3),
            CONTENT,
            Props::<Label>::new()
                .size(WIDTH, HEIGHT)
                .text("Label")
                .icon(label)
                .fixed(),
        ),
        PageNode::leaf(
            Key(4),
            CONTENT,
            Props::<Button>::new()
                .size(WIDTH, HEIGHT)
                .text("Button")
                .icon(button)
                .fixed(),
        ),
        PageNode::child(
            Key(5),
            CONTENT,
            NodeKind::Tab,
            NodeProps::new()
                .size(WIDTH, HEIGHT)
                .text(TextRef::Static("Tab"))
                .icon(tab),
        ),
    ]
}
fixed_page! { static PLAIN = controls(OFF, OFF, OFF); }
fixed_page! { static BUTTON = controls(OFF, GLYPH, OFF); }
fixed_page! { static LABEL = controls(GLYPH, OFF, OFF); }
fixed_page! { static TAB = controls(OFF, OFF, GLYPH); }
fixed_page! {
    static PAINTED = [
        PageNode::root(ROOT, Props::new()),
        PageNode::column(CONTENT, ROOT, Props::new()),
        PageNode::child(Key(3), CONTENT, NodeKind::Custom, NodeProps::new().size(WIDTH, HEIGHT)),
        PageNode::child(Key(4), CONTENT, NodeKind::Button, NodeProps::new().size(WIDTH, HEIGHT).paint_mode(PaintMode::Override)),
    ];
}

static PAINT_SLOT: PartPainter = PartPainter(|part, _, canvas| {
    if part.role == WidgetPart::Icon {
        canvas.fill(part.bounds, COLOR)?;
        Ok(PaintOverride::Handled)
    } else {
        Ok(PaintOverride::Default)
    }
});
const PARTS: WidgetPartStyle = WidgetPartStyle::new().with_painter(Some(&PAINT_SLOT));
fixed_page! {
    static STYLED = [
        PageNode::root(ROOT, Props::new()),
        PageNode::column(CONTENT, ROOT, Props::new()),
        PageNode::leaf(Key(3), CONTENT, Props::<Button>::new().size(WIDTH, HEIGHT).icon(GLYPH).with_parts(PARTS).fixed()),
        PageNode::child(Key(4), CONTENT, NodeKind::Tab, NodeProps::new().size(WIDTH, HEIGHT).icon(GLYPH).with_parts(PARTS)),
    ];
}

struct Screen<const CASE: u8>;
impl<const CASE: u8> App for Screen<CASE> {
    type Model = bool;
    type ViewState = bool;
    type Msg = bool;
    const OUTPUT_VIEW: Option<OutputView<bool, bool>> = Some({
        macro_rules! show {
            ($page:ident) => {
                OutputView::fixed(
                    layout_inputs!([on = ACTIVE], on),
                    |model, _| Some(SourceValue::scalar(model)),
                    &$page,
                    |on, _, node| {
                        if *on && let PageStyle::Other(_, mut style) = node {
                            style.bg(Rgb565::new(0, 0, 1));
                        }
                    },
                )
            };
        }
        match CASE {
            0 => show!(PLAIN),
            1 => show!(LABEL),
            2 => show!(BUTTON),
            3 => show!(TAB),
            4 => show!(PAINTED),
            _ => show!(STYLED),
        }
    });
    fn update(model: &mut bool, on: bool, _: InstantMs) -> Change {
        *model = on;
        Change::Sources(ACTIVE.mask())
    }
    fn on_action(_: &bool, _: UiAction) -> Option<bool> {
        None
    }
    fn paint_model(
        on: &bool,
        _: Key,
        _: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if *on {
            canvas.icon(Rect::new(2, 2, 10, 10), GLYPH, COLOR)?;
        }
        Ok(())
    }
    fn paint_override(
        on: &bool,
        _: Key,
        _: NodeKind,
        _: &StoredProps,
        _: PaintState,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<PaintOverride, BuildError> {
        if *on {
            canvas.icon(Rect::new(2, 2, 10, 10), IconKind::Info, COLOR)?;
        }
        Ok(PaintOverride::Handled)
    }
}

fn planned_mask(plan: FullDemand) -> Option<u32> {
    plan.report()
        .to_string()
        .split_whitespace()
        .find_map(|token| {
            token
                .strip_prefix("USED_CONTENT_ICON_KINDS=")
                .map(|mask| mask.parse().unwrap())
        })
}
fn demand<const CASE: u8>() -> FullDemand {
    liuli::scene::capacity_full::<Screen<CASE>>(&false).unwrap()
}

#[test]
fn fixed_pages_plan_native_icons_by_control_kind() {
    let label = 1 << NodeKind::Label as u8;
    let button = 1 << NodeKind::Button as u8;
    let tab = 1 << NodeKind::Tab as u8;
    assert_eq!(planned_mask(demand::<0>()), Some(0));
    assert_eq!(planned_mask(demand::<1>()), Some(label));
    assert_eq!(planned_mask(demand::<2>()), Some(button));
    assert_eq!(planned_mask(demand::<3>()), Some(tab));
    assert_eq!(planned_mask(demand::<4>()), Some(0));
    assert_eq!(planned_mask(demand::<5>()), Some(button | tab));
    assert_eq!(
        planned_mask(demand::<1>().alternative(demand::<3>())),
        Some(label | tab)
    );
    let ordinary = FullDemand {
        tree: liuli::component::Demand::LEAF,
        ..FullDemand::default()
    };
    assert_eq!(planned_mask(ordinary), None);
    assert_eq!(planned_mask(demand::<1>().alternative(ordinary)), None);
}

fn mount<const CASE: u8>(
    storage: &mut Storage,
) -> Result<Engine<'_, 'static, Screen<CASE>>, BuildError> {
    Engine::<Screen<CASE>>::new_in_place(
        storage,
        false,
        liuli::text::misc_fixed::MEDIUM_6X10,
        Rect::new(0, 0, 80, 64),
        InstantMs(0),
    )
}
fn compiled_slot(kind: NodeKind) -> bool {
    liuli::core::capacity::USED_CONTENT_ICON_KINDS & (1 << kind as u8) != 0
}
fn icons<A: App>(engine: &Engine<'_, '_, A>) -> Vec<IconKind> {
    engine
        .active_commands()
        .as_slice()
        .iter()
        .filter_map(|cmd| match *cmd {
            PaintCmd::Icon { kind, .. } => Some(kind),
            _ => None,
        })
        .collect()
}

#[test]
fn native_icon_commands_follow_the_compiled_mask() {
    fn check<const CASE: u8>(kind: NodeKind) {
        let mut storage = Box::new(Storage::new());
        let result = mount::<CASE>(&mut storage);
        let has_slot = compiled_slot(kind);
        if !liuli::core::capacity::ICONS
            && has_slot
            && matches!(kind, NodeKind::Button | NodeKind::Tab)
        {
            assert_eq!(
                result.err(),
                Some(BuildError::UnsupportedEffect),
                "{kind:?}"
            );
            return;
        }
        let expected = if liuli::core::capacity::ICONS && has_slot {
            &[GLYPH][..]
        } else {
            &[]
        };
        assert_eq!(icons(&result.unwrap()), expected, "{kind:?}");
    }
    check::<1>(NodeKind::Label);
    check::<2>(NodeKind::Button);
    check::<3>(NodeKind::Tab);
}

#[test]
fn button_and_tab_painters_can_draw_the_icon_slot_with_icons_disabled() {
    let mut storage = Box::new(Storage::new());
    let engine = mount::<5>(&mut storage).unwrap();
    assert!(icons(&engine).is_empty());
    let painted = engine
        .active_commands()
        .as_slice()
        .iter()
        .filter(|cmd| matches!(cmd, PaintCmd::FillRect { color: COLOR, .. }))
        .count();
    assert_eq!(
        painted,
        usize::from(compiled_slot(NodeKind::Button)) + usize::from(compiled_slot(NodeKind::Tab))
    );
}

#[test]
fn painters_can_emit_icons_after_mount_without_declaring_native_icons() {
    let mut storage = Box::new(Storage::new());
    let mut engine = mount::<4>(&mut storage).unwrap();
    assert!(icons(&engine).is_empty());
    let updated = engine.send(true, InstantMs(16));
    if !liuli::core::capacity::ICONS {
        assert_eq!(
            updated,
            Err(TransactionError::Build(BuildError::UnsupportedEffect))
        );
        return;
    }
    updated.unwrap();
    assert_eq!(icons(&engine), [GLYPH, IconKind::Info]);
    struct Visible(bool);
    impl DisplaySink for Visible {
        type Error = ();
        fn flush_rect(&mut self, _: Rect, pixels: &[u16]) -> Result<(), ()> {
            self.0 |= pixels.contains(&rgb565_to_u16(COLOR));
            Ok(())
        }
    }
    let mut surface = Visible(false);
    engine.present(&mut surface, &mut [0; 1280]).unwrap();
    assert!(surface.0);
}
