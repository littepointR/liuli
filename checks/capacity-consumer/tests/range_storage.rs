use liuli::core::capacity::{FIXED_NUMERIC_RANGES, FIXED_RANGES, PAGE_LOCAL_RANGES};
use liuli::core::node::ScenePools;
use liuli::core::output::LeafFields;
use liuli::core::view::{DraftTree, NumericRange, StoredProps};
use liuli::prelude::*;

#[test]
fn public_slider_range_survives_mount_and_checked_updates() {
    let empty = StoredProps::ZERO;
    assert_eq!((empty.min, empty.max, empty.step), (0, 0, 0));
    assert_eq!(empty.align_cross(), Align::Start);
    assert!(!empty.monochrome());
    assert_eq!(empty.segments(), 1);
    for align in [
        Align::Start,
        Align::Center,
        Align::End,
        Align::Stretch,
        Align::Baseline,
    ] {
        let mut raw = NodeProps::new();
        raw.align_cross = align;
        raw.monochrome = Some(true);
        raw.segments = 16;
        let props = StoredProps::from_props(raw);
        assert_eq!(props.align_cross(), align);
        assert!(props.monochrome());
        assert_eq!(props.segments(), 16);
        assert_eq!(props.max, 100);
    }

    let mut draft = DraftTree::new();
    let mut pools = ScenePools::new();
    let mut view = ViewBuilder::new(&mut draft, &mut pools);
    view.root(Key(1), Props::new(), |ui| {
        ui.label(Key(2), Props::new().text("x"))?;
        ui.slider(Key(3), Props::new().range(0, 100, 1).value(30))
    })
    .unwrap();
    view.finish().unwrap();
    assert_eq!(draft.numeric_range(2), NumericRange::DEFAULT);
    draft
        .apply_fields(
            2,
            LeafFields {
                range: Some((0, 100)),
                value: Some(150),
                ..LeafFields::default()
            },
        )
        .unwrap();
    assert_eq!(draft.nodes[2].props.value, 100);
    let committed = draft.nodes[2].props;
    let invalid = LeafFields {
        range: Some((70, 10)),
        value: Some(20),
        overlay: Some(Rgb565::new(31, 0, 0)),
        ..LeafFields::default()
    };
    assert_eq!(
        draft.apply_fields(2, invalid),
        Err(BuildError::InvalidRange)
    );
    assert_eq!(draft.nodes[2].props, committed);
    let new_min = (i16::MIN..0)
        .find(|min| {
            !FIXED_NUMERIC_RANGES
                .iter()
                .any(|r| (r.min, r.max, r.step) == (*min, 10, 1))
        })
        .unwrap();
    let shifted = draft.apply_fields(
        2,
        LeafFields {
            range: Some((new_min, 10)),
            ..LeafFields::default()
        },
    );
    let standalone = StoredProps::try_from_props(NodeProps::new().range(new_min, 10, 1));
    if FIXED_RANGES {
        assert_eq!(shifted, Err(BuildError::InvalidRange));
        if PAGE_LOCAL_RANGES {
            assert_eq!(standalone.unwrap().min, new_min);
        } else {
            assert_eq!(standalone, Err(BuildError::InvalidRange));
        }
        assert_eq!(draft.numeric_range(2), NumericRange::DEFAULT);
    } else {
        shifted.unwrap();
        assert_eq!(standalone.unwrap().min, new_min);
        let range = draft.numeric_range(2);
        assert_eq!((range.min, range.max), (new_min, 10));
    }
}

#[test]
fn packed_tab_keys_never_masquerade_as_a_supported_fixed_range() {
    let mut draft = DraftTree::new();
    let mut pools = ScenePools::new();
    let mut view = ViewBuilder::new(&mut draft, &mut pools);
    let result = view.root(Key(1), Props::new(), |ui| {
        // Low half > high half cannot occur in a valid immutable slider range.
        ui.tab_panel(Key(2), Key(0x1234_5678), NodeProps::new(), |_| Ok(()))
    });
    if FIXED_RANGES {
        assert_eq!(result, Err(BuildError::InvalidRange));
    } else {
        result.unwrap();
        view.finish().unwrap();
        let panel = draft.numeric_range(1);
        assert_eq!((panel.min as u16, panel.max as u16), (0x5678, 0x1234));
    }
}

#[test]
fn fixed_slider_and_default_label_keep_their_own_bounds_at_all_widths() {
    for range in
        core::iter::once(&liuli::core::view::NumericRange::DEFAULT).chain(&FIXED_NUMERIC_RANGES)
    {
        let label = StoredProps::from_props(NodeProps::new());
        assert_eq!((label.min, label.max, label.step), (0, 100, 1));
        for width in [
            Length::Content,
            Length::Fill(0),
            Length::Fill(u16::MAX),
            Length::Px(0),
            Length::Px(1 << 25),
            Length::Px((1 << 26) - 1),
        ] {
            let mut slider = StoredProps::try_from_props(
                NodeProps::new()
                    .size(width, Length::Fill(2))
                    .range(range.min, range.max, range.step),
            )
            .unwrap();
            assert_eq!(slider.width.unpack(), width);
            slider.width = liuli::core::view::PackedLength::pack(Length::Content);
            slider.flags = 0;
            assert_eq!(
                (slider.min, slider.max, slider.step),
                (range.min, range.max, range.step)
            );
            slider.width = liuli::core::view::PackedLength::pack(width);
            assert_eq!(slider.width.is_content(), width == Length::Content);
            assert_eq!(slider.width.is_fill(), matches!(width, Length::Fill(_)));
            assert_eq!(
                (slider.min, slider.max, slider.step),
                (range.min, range.max, range.step)
            );
            LeafFields {
                value: Some(i16::MIN),
                ..LeafFields::default()
            }
            .apply(NodeKind::Slider, &mut slider)
            .unwrap();
            assert_eq!(slider.value, range.min);
        }
    }
}
