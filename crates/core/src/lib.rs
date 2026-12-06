#![no_std]
#![forbid(unsafe_code)]

#[cfg(any(
    test,
    feature = "owned-images",
    feature = "shaped-inline",
    feature = "inspector",
    all(feature = "scene-planner", not(target_os = "none"))
))]
extern crate alloc;
pub mod animation;
pub mod bitmap;
pub mod capacity;
pub mod color;
pub mod component;
pub mod composition;
pub mod damage;
pub mod dither;
pub mod effects;
pub mod fill;
pub mod focus;
pub mod geometry;
#[cfg(feature = "multitouch")]
pub mod gestures;
#[cfg(feature = "grid-tracks")]
pub mod grid;
pub mod i18n;
pub mod input;
#[cfg(feature = "layer-pool")]
pub mod layer_memory;
#[cfg(feature = "layers")]
pub mod layers;
pub mod layout;
pub mod node;
#[cfg(feature = "output-routing")]
pub mod output;
pub mod paint;
pub mod part_style;
pub mod parts;
pub use parts::{PartId, PartMap, PartRect, PartSlots, WidgetParts};
pub mod path;
pub mod path_ring;
#[cfg(feature = "raster-profile")]
pub mod profile;
pub mod props;
pub mod reconcile;
pub mod scene;
pub mod style_source;
#[cfg(feature = "layers")]
pub mod surface;
pub mod time;
pub mod trace;
pub mod view;

#[cfg(test)]
mod tests {
    use crate::capacity::{BuildError, MAX_DAMAGE, MAX_NODES};
    use crate::damage::DamageSet;
    use crate::focus::{FocusState, PointerState, dispatch_input};
    use crate::geometry::{Point, Rect, Size};
    use crate::input::{ActionKind, NavDir, PointerId, RawInput};
    use crate::layout::{TextMeasureOut, TextMeasurer};
    use crate::node::{RetainedTree, ScenePools};
    use crate::reconcile::reconcile_into;
    use crate::time::{ANIM_SCALE, AnimPool, AnimProp, ClockTracker, InstantMs};
    use crate::view::{
        Align, DraftTree, EdgeInsets, Key, Length, NodeKind, NodeProps, SlotLink, StoredProps,
        ViewBuilder,
    };

    struct FixedMeasurer;

    impl TextMeasurer for FixedMeasurer {
        fn line_height(&self, font: crate::view::FontId) -> u32 {
            match font {
                crate::view::FontId::Body16 => 16,
                crate::view::FontId::Small12 => 12,
                crate::view::FontId::Title20 => 20,
                crate::view::FontId::Display28 => 28,
                _ => 16,
            }
        }

        fn measure(&self, text: &str, spec: crate::layout::TextMeasureSpec) -> TextMeasureOut {
            let cw = match spec.font {
                crate::view::FontId::Body16 => 8,
                crate::view::FontId::Small12 => 6,
                crate::view::FontId::Title20 => 10,
                crate::view::FontId::Display28 => 14,
                _ => 8,
            };
            let lh = self.line_height(spec.font);
            let chars = text.chars().count() as u32;
            let raw_w = chars * cw;
            let w = raw_w.min(spec.max_width);
            let lines = if raw_w == 0 {
                0
            } else if spec.max_width == 0 {
                1
            } else {
                raw_w.div_ceil(spec.max_width.max(cw)).max(1)
            };
            let h = lines * lh;
            let x_off = match spec.align {
                crate::view::TextAlign::Start => 0,
                crate::view::TextAlign::Center => spec.max_width.saturating_sub(w) as i32 / 2,
                crate::view::TextAlign::End => spec.max_width.saturating_sub(w) as i32,
            };
            TextMeasureOut {
                size: Size::new(w, h),
                ink: Rect::new(x_off, 0, w, h),
                lines: lines as u16,
                cacheable: true,
            }
        }
    }

    #[test]
    fn geometry_extreme_no_wrap() {
        let a = Rect::new(i32::MAX - 10, i32::MAX - 10, 100, 100);
        let b = Rect::new(i32::MAX - 5, i32::MAX - 5, 100, 100);
        assert!(a.intersects(b));
        let u = a.union(b);
        assert!(u.w >= 100);
        assert!(Rect::new(0, 0, 0, 10).is_empty());
        assert!(!Rect::new(0, 0, 10, 10).contains_point(Point::new(10, 5)));
    }

    #[test]
    fn damage_merge_rules_5_4_and_corner() {
        let screen = Rect::new(0, 0, 320, 240);
        let mut dmg = DamageSet::new();

        // Corner touch only: must NOT merge
        dmg.add(Rect::new(0, 0, 10, 10), screen);
        dmg.add(Rect::new(10, 10, 10, 10), screen);
        assert_eq!(dmg.as_slice().len(), 2);

        // Edge touch with union <= 5/4 sum (exact flush 10x10 + 10x10 => union 20x10 = 200 <= 200*5/4)
        dmg.clear();
        dmg.add(Rect::new(0, 0, 10, 10), screen);
        dmg.add(Rect::new(10, 0, 10, 10), screen);
        assert_eq!(dmg.as_slice(), &[Rect::new(0, 0, 20, 10)]);

        // Edge touch with tiny + huge where union > 5/4 sum: must NOT merge
        dmg.clear();
        dmg.add(Rect::new(0, 0, 10, 100), screen); // area 1000
        dmg.add(Rect::new(10, 0, 10, 10), screen); // area 100, union = 20*100 = 2000 > 1100*5/4=1375
        assert_eq!(dmg.as_slice().len(), 2);

        // Overflow > MAX_DAMAGE degrades to full screen (disjoint 5x5 grid well under 60% area)
        dmg.clear();
        for i in 0..=MAX_DAMAGE {
            let gx = ((i % 16) as i32) * 20;
            let gy = ((i / 16) as i32) * 20;
            dmg.add(Rect::new(gx, gy, 5, 5), screen);
        }
        assert!(dmg.is_full_screen());
        assert_eq!(dmg.as_slice(), &[screen]);

        // Single viewport rect covering >= 60% does NOT expand into untouched header/footer
        dmg.clear();
        dmg.add(Rect::new(0, 32, 320, 184), screen);
        assert!(!dmg.is_full_screen());
        assert_eq!(dmg.as_slice(), &[Rect::new(0, 32, 320, 184)]);

        // Disjoint windows retain their geometry until submission.
        dmg.clear();
        dmg.add(Rect::new(0, 0, 320, 80), screen);
        dmg.add(Rect::new(0, 120, 320, 80), screen);
        dmg.plan_for_present(screen, Default::default(), 8, 320 * 8);
        assert_eq!(dmg.as_slice().len(), 2);
    }

    #[test]
    fn builder_rejects_errors_atomically() {
        let mut draft = DraftTree::new();
        let mut pools = ScenePools::new();
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            vb.begin(Key(1), NodeKind::Root, NodeProps::new()).unwrap();
            vb.leaf(Key(2), NodeKind::Label, NodeProps::new()).unwrap();
            assert_eq!(
                vb.leaf(Key(2), NodeKind::Label, NodeProps::new()),
                Err(BuildError::DuplicateKey)
            );
        }

        // ScrollY rejecting Fill height on child
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            vb.begin(Key(1), NodeKind::Root, NodeProps::new()).unwrap();
            vb.begin(Key(2), NodeKind::ScrollY, NodeProps::new())
                .unwrap();
            let mut p = NodeProps::new();
            p.height = Length::Fill(1);
            assert_eq!(
                vb.leaf(Key(3), NodeKind::Label, p),
                Err(BuildError::InvalidScrollFill)
            );
        }

        // Modal / overlay pool capacity limit rejected
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            vb.begin(Key(1), NodeKind::Root, NodeProps::new()).unwrap();
            for i in 0..crate::capacity::MAX_MODALS {
                vb.begin(Key(2 + i as u32), NodeKind::Modal, NodeProps::new())
                    .unwrap();
            }
            assert_eq!(
                vb.begin(
                    Key(2 + crate::capacity::MAX_MODALS as u32),
                    NodeKind::Modal,
                    NodeProps::new(),
                ),
                Err(BuildError::NestedModal)
            );
        }

        // Unmatched end rejected
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            assert_eq!(vb.end(), Err(BuildError::UnmatchedEnd));
        }

        // Unclosed container rejected on finish
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            vb.begin(Key(1), NodeKind::Root, NodeProps::new()).unwrap();
            assert_eq!(vb.finish(), Err(BuildError::UnclosedContainer));
        }
    }

    #[test]
    fn reconcile_preserves_id_reuses_deleted_slots_and_skips_same_width_text() {
        let screen = Rect::new(0, 0, 320, 240);
        let mut t1 = RetainedTree::new();
        let mut t2 = RetainedTree::new();
        let mut draft = DraftTree::new();
        let mut anims = AnimPool::new();
        let mut dmg = DamageSet::new();

        // Build initial tree: Root -> Row(10) + Label(20)
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut t2.pools);
            vb.begin(Key(1), NodeKind::Root, NodeProps::new()).unwrap();
            vb.begin(
                Key(10),
                NodeKind::Column,
                NodeProps {
                    width: Length::Fill(1),
                    height: Length::Fill(1),
                    ..NodeProps::new()
                },
            )
            .unwrap();
            let txt = vb.text_fmt(format_args!("23.0 C")).unwrap();
            vb.leaf(
                Key(20),
                NodeKind::Label,
                NodeProps {
                    width: Length::Px(100),
                    height: Length::Px(24),
                    text: txt,
                    ..NodeProps::new()
                },
            )
            .unwrap();
            vb.leaf(
                Key(30),
                NodeKind::Button,
                NodeProps {
                    width: Length::Px(100),
                    height: Length::Px(32),
                    focusable: true,
                    ..NodeProps::new()
                },
            )
            .unwrap();
            vb.end().unwrap();
            vb.end().unwrap();
            vb.finish().unwrap();
        }
        reconcile_into(
            &draft,
            &t1,
            &mut t2,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(0),
            &mut dmg,
        )
        .unwrap();
        let btn_id_before = t2.get_id(Key(30)).unwrap();

        // Swap order of 30 and 20 + change text to same-width "24.5 C" -> NodeId preserved, layout skipped if no reorder,
        // wait: here reorder WILL relayout, so first test pure same-width text update!
        dmg.clear();
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut t1.pools);
            vb.begin(Key(1), NodeKind::Root, NodeProps::new()).unwrap();
            vb.begin(
                Key(10),
                NodeKind::Column,
                NodeProps {
                    width: Length::Fill(1),
                    height: Length::Fill(1),
                    ..NodeProps::new()
                },
            )
            .unwrap();
            let txt = vb.text_fmt(format_args!("24.5 C")).unwrap();
            vb.leaf(
                Key(20),
                NodeKind::Label,
                NodeProps {
                    width: Length::Px(100),
                    height: Length::Px(24),
                    text: txt,
                    ..NodeProps::new()
                },
            )
            .unwrap();
            vb.leaf(
                Key(30),
                NodeKind::Button,
                NodeProps {
                    width: Length::Px(100),
                    height: Length::Px(32),
                    focusable: true,
                    ..NodeProps::new()
                },
            )
            .unwrap();
            vb.end().unwrap();
            vb.end().unwrap();
            vb.finish().unwrap();
        }
        let out = reconcile_into(
            &draft,
            &t2,
            &mut t1,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(1000),
            &mut dmg,
        )
        .unwrap();
        assert!(!out.relayout_needed);
        assert_eq!(out.measured_nodes, 0);
        assert_eq!(t1.get_id(Key(30)), Some(btn_id_before));
        assert_eq!(dmg.as_slice(), &[Rect::new(0, 0, 100, 24)]);

        // Now reorder 30 before 20: NodeId of 30 MUST still be identical!
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut t2.pools);
            vb.begin(Key(1), NodeKind::Root, NodeProps::new()).unwrap();
            vb.begin(
                Key(10),
                NodeKind::Column,
                NodeProps {
                    width: Length::Fill(1),
                    height: Length::Fill(1),
                    ..NodeProps::new()
                },
            )
            .unwrap();
            vb.leaf(
                Key(30),
                NodeKind::Button,
                NodeProps {
                    width: Length::Px(100),
                    height: Length::Px(32),
                    focusable: true,
                    ..NodeProps::new()
                },
            )
            .unwrap();
            let txt = vb.text_fmt(format_args!("24.5 C")).unwrap();
            vb.leaf(
                Key(20),
                NodeKind::Label,
                NodeProps {
                    width: Length::Px(100),
                    height: Length::Px(24),
                    text: txt,
                    ..NodeProps::new()
                },
            )
            .unwrap();
            vb.end().unwrap();
            vb.end().unwrap();
            vb.finish().unwrap();
        }
        reconcile_into(
            &draft,
            &t1,
            &mut t2,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(1010),
            &mut dmg,
        )
        .unwrap();
        assert_eq!(t2.get_id(Key(30)), Some(btn_id_before));
    }

    #[test]
    fn full_pool_64_replacement_succeeds() {
        let screen = Rect::new(0, 0, 320, 240);
        let mut t1 = RetainedTree::new();
        let mut t2 = RetainedTree::new();
        let mut draft = DraftTree::new();
        let mut anims = AnimPool::new();
        let mut dmg = DamageSet::new();

        {
            let mut vb = ViewBuilder::new(&mut draft, &mut t2.pools);
            vb.begin(Key(1), NodeKind::Root, NodeProps::new()).unwrap();
            for i in 2..=MAX_NODES as u32 {
                vb.leaf(Key(i), NodeKind::Label, NodeProps::new()).unwrap();
            }
            vb.end().unwrap();
            vb.finish().unwrap();
        }
        reconcile_into(
            &draft,
            &t1,
            &mut t2,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(0),
            &mut dmg,
        )
        .unwrap();
        assert_eq!(t2.active_count as usize, MAX_NODES);

        // Replace all 63 children with completely new Keys (1002..=1064)
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut t1.pools);
            vb.begin(Key(1), NodeKind::Root, NodeProps::new()).unwrap();
            for i in 2..=MAX_NODES as u32 {
                vb.leaf(Key(1000 + i), NodeKind::Label, NodeProps::new())
                    .unwrap();
            }
            vb.end().unwrap();
            vb.finish().unwrap();
        }
        reconcile_into(
            &draft,
            &t2,
            &mut t1,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(10),
            &mut dmg,
        )
        .unwrap();
        assert_eq!(t1.active_count as usize, MAX_NODES);
        assert!(t1.get_id(Key(2)).is_none());
        assert!(t1.get_id(Key(1002)).is_some());
    }

    #[test]
    fn layout_fill_remainder_and_scroll_drag_capture() {
        let screen = Rect::new(0, 0, 320, 240);
        let t1 = RetainedTree::new();
        let mut t2 = RetainedTree::new();
        let mut draft = DraftTree::new();
        let mut anims = AnimPool::new();
        let mut dmg = DamageSet::new();

        {
            let mut vb = ViewBuilder::new(&mut draft, &mut t2.pools);
            vb.begin(Key(1), NodeKind::Root, NodeProps::new()).unwrap();
            vb.begin(
                Key(2),
                NodeKind::Column,
                NodeProps {
                    width: Length::Fill(1),
                    height: Length::Fill(1),
                    ..NodeProps::new()
                },
            )
            .unwrap();
            // 100 px row split into 3 equal Fill(1) -> 34, 33, 33
            vb.begin(
                Key(3),
                NodeKind::Row,
                NodeProps {
                    width: Length::Px(100),
                    height: Length::Px(30),
                    align_cross: Align::Stretch,
                    ..NodeProps::new()
                },
            )
            .unwrap();
            for k in [4u32, 5, 6] {
                vb.leaf(
                    Key(k),
                    NodeKind::Button,
                    NodeProps {
                        width: Length::Fill(1),
                        height: Length::Fill(1),
                        focusable: true,
                        ..NodeProps::new()
                    },
                )
                .unwrap();
            }
            vb.end().unwrap();

            // ScrollY viewport height 60, containing 2 buttons height 50 each (total 100)
            vb.begin(
                Key(10),
                NodeKind::ScrollY,
                NodeProps {
                    width: Length::Px(200),
                    height: Length::Px(60),
                    padding: EdgeInsets::ZERO,
                    ..NodeProps::new()
                },
            )
            .unwrap();
            vb.leaf(
                Key(11),
                NodeKind::Button,
                NodeProps {
                    width: Length::Fill(1),
                    height: Length::Px(50),
                    focusable: true,
                    ..NodeProps::new()
                },
            )
            .unwrap();
            vb.leaf(
                Key(12),
                NodeKind::Button,
                NodeProps {
                    width: Length::Fill(1),
                    height: Length::Px(50),
                    focusable: true,
                    ..NodeProps::new()
                },
            )
            .unwrap();
            vb.end().unwrap();

            vb.end().unwrap();
            vb.end().unwrap();
            vb.finish().unwrap();
        }

        reconcile_into(
            &draft,
            &t1,
            &mut t2,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(0),
            &mut dmg,
        )
        .unwrap();

        assert_eq!(t2.node_by_key(Key(4)).unwrap().layout_rect.w, 34);
        assert_eq!(t2.node_by_key(Key(5)).unwrap().layout_rect.w, 33);
        assert_eq!(t2.node_by_key(Key(6)).unwrap().layout_rect.w, 33);

        // Drag inside ScrollY beyond 6px threshold must scroll and NOT activate button 11
        let mut focus = FocusState::new();
        let mut pointer = PointerState::new();
        let (_, act1) = dispatch_input(
            &mut t2,
            &mut focus,
            &mut pointer,
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(50, 50),
            },
            screen,
            &mut dmg,
        );
        assert!(act1.is_none());
        let (_, act2) = dispatch_input(
            &mut t2,
            &mut focus,
            &mut pointer,
            RawInput::PointerMove {
                id: PointerId(1),
                pos: Point::new(50, 30),
            },
            screen,
            &mut dmg,
        );
        assert!(act2.is_none());
        assert_eq!(t2.node_by_key(Key(10)).unwrap().scroll_y, 20);
        let (_, act3) = dispatch_input(
            &mut t2,
            &mut focus,
            &mut pointer,
            RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(50, 30),
            },
            screen,
            &mut dmg,
        );
        assert!(act3.is_none());

        // Second pointer ignored while first is active; normal tap activates button
        let (_, act_nav) = dispatch_input(
            &mut t2,
            &mut focus,
            &mut pointer,
            RawInput::Nav(NavDir::Next),
            screen,
            &mut dmg,
        );
        assert!(act_nav.is_none());
        let (_, act_btn) = dispatch_input(
            &mut t2,
            &mut focus,
            &mut pointer,
            RawInput::Activate,
            screen,
            &mut dmg,
        );
        assert_eq!(act_btn.unwrap().kind, ActionKind::Activate);
    }

    #[test]
    fn clock_backwards_and_animation_reverse() {
        let mut clk = ClockTracker::new();
        assert!(clk.advance_to(InstantMs(100)).is_ok());
        assert!(clk.advance_to(InstantMs(99)).is_err());

        let mut anims = AnimPool::new();
        let r = Rect::new(0, 0, 40, 24);
        anims.start(
            Key(7),
            AnimProp::ToggleKnob,
            0,
            ANIM_SCALE,
            InstantMs(0),
            160,
            r,
        );
        assert_eq!(
            anims.current_value(Key(7), AnimProp::ToggleKnob, InstantMs(80)),
            Some(500)
        );

        // Reverse midway at 80ms
        anims.start(
            Key(7),
            AnimProp::ToggleKnob,
            ANIM_SCALE,
            0,
            InstantMs(80),
            160,
            r,
        );
        assert_eq!(
            anims.current_value(Key(7), AnimProp::ToggleKnob, InstantMs(80)),
            Some(500)
        );
        assert_eq!(
            anims.current_value(Key(7), AnimProp::ToggleKnob, InstantMs(160)),
            Some(250)
        );
        assert_eq!(
            anims.current_value(Key(7), AnimProp::ToggleKnob, InstantMs(240)),
            Some(0)
        );
    }

    #[test]
    fn zero_storage_sentinels_and_slot_link_bounds() {
        use crate::geometry::Rgb565;

        assert!(SlotLink::NONE.is_none());
        assert_eq!(SlotLink::NONE.get(), None);
        assert_eq!(SlotLink::from_slot(0).unwrap().get(), Some(0));
        assert_eq!(
            SlotLink::from_slot(MAX_NODES - 1).unwrap().get(),
            Some(MAX_NODES - 1)
        );
        assert!(SlotLink::from_slot(MAX_NODES).is_none());

        let mut focus = FocusState::ZERO;
        assert_eq!(focus.focused_key(), None);
        focus.set_focused_key(Some(Key(0)));
        assert_eq!(focus.focused_key(), Some(Key(0)));

        let mut ptr = PointerState::ZERO;
        assert_eq!(ptr.active_id(), None);
        ptr.set_active_id(Some(PointerId(0)));
        assert_eq!(ptr.active_id(), Some(PointerId(0)));

        let mut clk = ClockTracker::ZERO;
        assert_eq!(clk.last(), None);
        clk.advance_to(InstantMs(0)).unwrap();
        assert_eq!(clk.last(), Some(InstantMs(0)));
        assert!(clk.advance_to(InstantMs(0)).is_ok());

        let none_bg = StoredProps::from_props(NodeProps::new());
        assert_eq!(none_bg.bg(), None);
        assert_eq!(none_bg.border_color(), None);

        let mut black_props = NodeProps::new();
        black_props.bg = Some(Rgb565::new(0, 0, 0));
        black_props.border_color = Some(Rgb565::new(0, 0, 0));
        let black_bg = StoredProps::from_props(black_props);
        assert_eq!(black_bg.bg(), Some(Rgb565::new(0, 0, 0)));
        assert_eq!(black_bg.border_color(), Some(Rgb565::new(0, 0, 0)));
        assert_ne!(none_bg, black_bg);
    }

    #[test]
    fn builder_latches_first_error_and_validates_kinds_roots_and_ranges() {
        let mut draft = DraftTree::new();
        let mut pools = ScenePools::new();

        // First error latches across subsequent errors until finish()
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            vb.begin(Key(1), NodeKind::Root, NodeProps::new()).unwrap();
            vb.leaf(Key(2), NodeKind::Label, NodeProps::new()).unwrap();
            assert_eq!(
                vb.leaf(Key(2), NodeKind::Label, NodeProps::new()),
                Err(BuildError::DuplicateKey)
            );
            assert_eq!(vb.end(), Ok(()));
            assert_eq!(vb.end(), Err(BuildError::UnmatchedEnd));
            assert_eq!(vb.finish(), Err(BuildError::DuplicateKey));
        }

        // begin() rejects non-containers, leaf() rejects containers
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            vb.begin(Key(1), NodeKind::Root, NodeProps::new()).unwrap();
            assert_eq!(
                vb.begin(Key(2), NodeKind::Label, NodeProps::new()),
                Err(BuildError::InvalidKind)
            );
            assert_eq!(
                vb.leaf(Key(3), NodeKind::Row, NodeProps::new()),
                Err(BuildError::InvalidKind)
            );
            assert_eq!(vb.finish(), Err(BuildError::InvalidKind));
        }

        // Second root fails with MultipleRoots
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            vb.root(Key(1), crate::props::Props::new(), |_| Ok(()))
                .unwrap();
            assert_eq!(
                vb.root(Key(2), crate::props::Props::new(), |_| Ok(())),
                Err(BuildError::MultipleRoots)
            );
            assert_eq!(vb.finish(), Err(BuildError::MultipleRoots));
        }

        // Slider range validation: min > max or step <= 0 rejected with InvalidRange
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            let bad_range = crate::props::Props::new().range(50, 10, 1);
            let err = vb.root(Key(1), crate::props::Props::new(), |ui| {
                ui.slider(Key(2), bad_range)
            });
            assert_eq!(err, Err(BuildError::InvalidRange));
            assert_eq!(vb.finish(), Err(BuildError::InvalidRange));

            let mut vb2 = ViewBuilder::new(&mut draft, &mut pools);
            let bad_step = crate::props::Props::new().range(0, 100, 0);
            assert_eq!(
                vb2.root(Key(1), crate::props::Props::new(), |ui| ui
                    .slider(Key(2), bad_step)),
                Err(BuildError::InvalidRange)
            );
            let bad_step = crate::props::Props::new().range(0, 100, -5);
            let mut vb3 = ViewBuilder::new(&mut draft, &mut pools);
            assert_eq!(
                vb3.root(Key(1), crate::props::Props::new(), |ui| ui
                    .slider(Key(2), bad_step)),
                Err(BuildError::InvalidRange)
            );
        }

        // Unwinding inside vb.root when inner closure fails keeps depth balanced
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            let err = vb.root(Key(1), crate::props::Props::new(), |ui| {
                ui.column(Key(2), crate::props::Props::new(), |ui| {
                    ui.label(Key(1), crate::props::Props::new())
                })
            });
            assert_eq!(err, Err(BuildError::DuplicateKey));
            assert_eq!(vb.finish(), Err(BuildError::DuplicateKey));
        }
    }

    #[test]
    fn small_geometry_toggle_slider_and_scrolly_never_panic() {
        use crate::paint::{CommandList, PaintFocusInfo, emit_commands};

        let mut prev = RetainedTree::new();
        let mut tree = RetainedTree::new();
        let mut draft = DraftTree::new();
        let mut anims = AnimPool::new();
        let mut dmg = DamageSet::new();
        let mut cmds = CommandList::new();

        for w in 0u32..=30 {
            for h in 0u32..=30 {
                let screen = Rect::new(0, 0, w.max(1), h.max(1));
                for checked in [false, true] {
                    prev.reset();
                    dmg.clear();
                    let mut vb = ViewBuilder::new(&mut draft, &mut tree.pools);
                    vb.root(
                        Key(1),
                        crate::props::Props::new()
                            .width(Length::Px(w))
                            .height(Length::Px(h)),
                        |ui| {
                            ui.toggle(
                                Key(2),
                                NodeProps {
                                    width: Length::Px(w),
                                    height: Length::Px(h),
                                    checked,
                                    ..NodeProps::new()
                                },
                            )
                        },
                    )
                    .unwrap();
                    vb.finish().unwrap();
                    reconcile_into(
                        &draft,
                        &prev,
                        &mut tree,
                        screen,
                        &FixedMeasurer,
                        &mut anims,
                        None,
                        None,
                        InstantMs(0),
                        &mut dmg,
                    )
                    .unwrap();
                    emit_commands(&tree, &anims, PaintFocusInfo::EMPTY, screen, &mut cmds).unwrap();
                }

                // Slider tiny geometry
                {
                    prev.reset();
                    dmg.clear();
                    let mut vb = ViewBuilder::new(&mut draft, &mut tree.pools);
                    vb.root(
                        Key(1),
                        crate::props::Props::new()
                            .width(Length::Px(w))
                            .height(Length::Px(h)),
                        |ui| {
                            ui.slider(
                                Key(3),
                                crate::props::Props::new()
                                    .width(Length::Px(w))
                                    .height(Length::Px(h))
                                    .value(50)
                                    .range(0, 100, 5),
                            )
                        },
                    )
                    .unwrap();
                    vb.finish().unwrap();
                    reconcile_into(
                        &draft,
                        &prev,
                        &mut tree,
                        screen,
                        &FixedMeasurer,
                        &mut anims,
                        None,
                        None,
                        InstantMs(0),
                        &mut dmg,
                    )
                    .unwrap();
                    emit_commands(&tree, &anims, PaintFocusInfo::EMPTY, screen, &mut cmds).unwrap();
                }

                // ScrollY overflowing viewport including 9..=15 px heights
                if w >= 7 {
                    prev.reset();
                    dmg.clear();
                    let mut vb = ViewBuilder::new(&mut draft, &mut tree.pools);
                    vb.root(
                        Key(1),
                        crate::props::Props::new()
                            .width(Length::Px(w))
                            .height(Length::Px(h)),
                        |ui| {
                            ui.scroll_y(
                                Key(4),
                                NodeProps {
                                    width: Length::Px(w),
                                    height: Length::Px(h),
                                    ..NodeProps::new()
                                },
                                |ui| {
                                    ui.label(
                                        Key(5),
                                        crate::props::Props::new()
                                            .width(Length::Px(w))
                                            .height(Length::Px(50)),
                                    )
                                },
                            )
                        },
                    )
                    .unwrap();
                    vb.finish().unwrap();
                    reconcile_into(
                        &draft,
                        &prev,
                        &mut tree,
                        screen,
                        &FixedMeasurer,
                        &mut anims,
                        None,
                        None,
                        InstantMs(0),
                        &mut dmg,
                    )
                    .unwrap();
                    emit_commands(&tree, &anims, PaintFocusInfo::EMPTY, screen, &mut cmds).unwrap();
                }
            }
        }
    }

    #[test]
    fn slider_full_i16_range_and_degenerate_range_safe() {
        use crate::paint::{CommandList, PaintFocusInfo, emit_commands};

        let screen = Rect::new(0, 0, 200, 40);
        let mut prev = RetainedTree::new();
        let mut tree = RetainedTree::new();
        let mut draft = DraftTree::new();
        let mut anims = AnimPool::new();
        let mut dmg = DamageSet::new();
        let mut cmds = CommandList::new();
        let mut focus = FocusState::new();
        let mut pointer = PointerState::new();

        {
            let mut vb = ViewBuilder::new(&mut draft, &mut tree.pools);
            vb.root(
                Key(1),
                crate::props::Props::new()
                    .width(Length::Px(200))
                    .height(Length::Px(40)),
                |ui| {
                    ui.slider(
                        Key(2),
                        crate::props::Props::new()
                            .width(Length::Px(200))
                            .height(Length::Px(30))
                            .value(0)
                            .focusable(true)
                            .range(i16::MIN, i16::MAX, 1),
                    )
                },
            )
            .unwrap();
            vb.finish().unwrap();
        }

        reconcile_into(
            &draft,
            &prev,
            &mut tree,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(0),
            &mut dmg,
        )
        .unwrap();
        emit_commands(&tree, &anims, PaintFocusInfo::EMPTY, screen, &mut cmds).unwrap();

        let (c1, a1) = dispatch_input(
            &mut tree,
            &mut focus,
            &mut pointer,
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(0, 15),
            },
            screen,
            &mut dmg,
        );
        assert!(c1);
        assert_eq!(a1.unwrap().kind, ActionKind::SetValue(i16::MIN));

        let (c2, a2) = dispatch_input(
            &mut tree,
            &mut focus,
            &mut pointer,
            RawInput::PointerMove {
                id: PointerId(1),
                pos: Point::new(199, 15),
            },
            screen,
            &mut dmg,
        );
        assert!(c2);
        assert_eq!(a2.unwrap().kind, ActionKind::SetValue(i16::MAX));

        let _ = dispatch_input(
            &mut tree,
            &mut focus,
            &mut pointer,
            RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(199, 15),
            },
            screen,
            &mut dmg,
        );

        // Keyboard edit at i16 extremes must clamp safely
        focus.set_focused_key(Some(Key(2)));
        focus.editing = true;
        tree.nodes[tree.find_slot_by_key(Key(2)).unwrap() as usize]
            .props
            .value = i16::MAX;
        let (_, a3) = dispatch_input(
            &mut tree,
            &mut focus,
            &mut pointer,
            RawInput::Adjust(100),
            screen,
            &mut dmg,
        );
        assert!(a3.is_none());

        // Degenerate min == max slider returns (true, None) and paints cleanly
        prev.reset();
        let mut vb2 = ViewBuilder::new(&mut draft, &mut tree.pools);
        vb2.root(
            Key(1),
            crate::props::Props::new()
                .width(Length::Px(200))
                .height(Length::Px(40)),
            |ui| {
                ui.slider(
                    Key(2),
                    crate::props::Props::new()
                        .width(Length::Px(200))
                        .height(Length::Px(30))
                        .value(42)
                        .focusable(true)
                        .range(42, 42, 1),
                )
            },
        )
        .unwrap();
        vb2.finish().unwrap();
        reconcile_into(
            &draft,
            &prev,
            &mut tree,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(0),
            &mut dmg,
        )
        .unwrap();
        emit_commands(&tree, &anims, PaintFocusInfo::EMPTY, screen, &mut cmds).unwrap();
        let mut focus2 = FocusState::new();
        let mut ptr2 = PointerState::new();
        let (cd, ad) = dispatch_input(
            &mut tree,
            &mut focus2,
            &mut ptr2,
            RawInput::PointerDown {
                id: PointerId(2),
                pos: Point::new(50, 15),
            },
            screen,
            &mut dmg,
        );
        assert!(cd);
        assert!(ad.is_none());
    }

    #[test]
    fn stale_node_id_capture_is_invalidated_on_recycle_and_modal() {
        use crate::focus::CaptureKind;

        let screen = Rect::new(0, 0, 120, 80);
        let mut t1 = RetainedTree::new();
        let mut t2 = RetainedTree::new();
        let mut draft = DraftTree::new();
        let mut anims = AnimPool::new();
        let mut dmg = DamageSet::new();
        let mut focus = FocusState::new();
        let mut pointer = PointerState::new();

        // Build initial tree with Button Key(10)
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut t1.pools);
            vb.root(
                Key(1),
                crate::props::Props::new()
                    .width(Length::Px(120))
                    .height(Length::Px(80)),
                |ui| {
                    ui.button(
                        Key(10),
                        crate::props::Props::new()
                            .width(Length::Px(100))
                            .height(Length::Px(40))
                            .clickable(true)
                            .focusable(true),
                    )
                },
            )
            .unwrap();
            vb.finish().unwrap();
        }
        reconcile_into(
            &draft,
            &RetainedTree::new(),
            &mut t1,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(0),
            &mut dmg,
        )
        .unwrap();

        let (c_down, _) = dispatch_input(
            &mut t1,
            &mut focus,
            &mut pointer,
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(20, 20),
            },
            screen,
            &mut dmg,
        );
        assert!(c_down);
        let old_id = t1.get_id(Key(10)).unwrap();
        assert_eq!(pointer.capture, CaptureKind::Button(old_id));

        // Replace Key(10) with Button Key(20) in the same recycled slot with bumped generation
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut t2.pools);
            vb.root(
                Key(1),
                crate::props::Props::new()
                    .width(Length::Px(120))
                    .height(Length::Px(80)),
                |ui| {
                    ui.button(
                        Key(20),
                        crate::props::Props::new()
                            .width(Length::Px(100))
                            .height(Length::Px(40))
                            .clickable(true)
                            .focusable(true),
                    )
                },
            )
            .unwrap();
            vb.finish().unwrap();
        }
        reconcile_into(
            &draft,
            &t1,
            &mut t2,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(10),
            &mut dmg,
        )
        .unwrap();
        let new_id = t2.get_id(Key(20)).unwrap();
        assert_eq!(new_id.slot(), old_id.slot());
        assert_ne!(new_id.generation(), old_id.generation());
        assert!(!t2.is_id_valid(old_id));

        // Even with stale CaptureKind::Button(old_id), move/up must neither activate nor press Key(20)
        let mut stale_ptr_move = pointer;
        let (cm, am) = dispatch_input(
            &mut t2,
            &mut focus,
            &mut stale_ptr_move,
            RawInput::PointerMove {
                id: PointerId(1),
                pos: Point::new(20, 20),
            },
            screen,
            &mut dmg,
        );
        assert!(!cm);
        assert!(am.is_none());
        assert_eq!(stale_ptr_move.capture, CaptureKind::None);
        assert!(!t2.nodes[new_id.slot() as usize].pressed);

        let mut stale_ptr_up = pointer;
        let (cu, au) = dispatch_input(
            &mut t2,
            &mut focus,
            &mut stale_ptr_up,
            RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(20, 20),
            },
            screen,
            &mut dmg,
        );
        assert!(!cu);
        assert!(au.is_none());
        assert_eq!(stale_ptr_up.capture, CaptureKind::None);

        // Modal opening behind an active capture must block activation and clear pressed
        let mut t_modal = RetainedTree::new();
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut t_modal.pools);
            vb.root(
                Key(1),
                crate::props::Props::new()
                    .width(Length::Px(120))
                    .height(Length::Px(80)),
                |ui| {
                    ui.button(
                        Key(10),
                        crate::props::Props::new()
                            .width(Length::Px(100))
                            .height(Length::Px(40))
                            .clickable(true)
                            .focusable(true),
                    )?;
                    ui.modal(
                        Key(99),
                        NodeProps {
                            width: Length::Fill(1),
                            height: Length::Fill(1),
                            ..NodeProps::new()
                        },
                        |ui| ui.label(Key(100), crate::props::Props::new()),
                    )
                },
            )
            .unwrap();
            vb.finish().unwrap();
        }
        reconcile_into(
            &draft,
            &t1,
            &mut t_modal,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(20),
            &mut dmg,
        )
        .unwrap();
        assert!(t_modal.nodes[old_id.slot() as usize].pressed);
        let mut modal_ptr = pointer;
        let (cmu, amu) = dispatch_input(
            &mut t_modal,
            &mut focus,
            &mut modal_ptr,
            RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(20, 20),
            },
            screen,
            &mut dmg,
        );
        assert!(!cmu);
        assert!(amu.is_none());
        assert_eq!(modal_ptr.capture, CaptureKind::None);
        assert!(!t_modal.nodes[old_id.slot() as usize].pressed);
    }

    #[test]
    fn progress_bar_values_clamping_degenerate_and_zero_measure_update() {
        use crate::geometry::Rgb565;
        use crate::paint::{CommandList, PaintCmd, PaintFocusInfo, emit_commands};

        let screen = Rect::new(0, 0, 120, 40);
        let mut t1 = RetainedTree::new();
        let mut t2 = RetainedTree::new();
        let mut draft = DraftTree::new();
        let mut anims = AnimPool::new();
        let mut dmg = DamageSet::new();
        let mut cmds = CommandList::new();

        // min > max rejected with InvalidRange
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut t1.pools);
            let mut bad = NodeProps::new();
            bad.min = 50;
            bad.max = 10;
            assert_eq!(
                vb.root(Key(1), crate::props::Props::new(), |ui| ui
                    .progress_bar(Key(2), bad)),
                Err(BuildError::InvalidRange)
            );
            assert_eq!(vb.finish(), Err(BuildError::InvalidRange));
        }

        let build_bar = |draft: &mut DraftTree,
                         pools: &mut ScenePools,
                         w: u32,
                         min: i16,
                         max: i16,
                         val: i16| {
            let mut vb = ViewBuilder::new(draft, pools);
            vb.root(
                Key(1),
                crate::props::Props::new()
                    .width(Length::Px(120))
                    .height(Length::Px(40)),
                |ui| {
                    ui.progress_bar(
                        Key(2),
                        NodeProps {
                            width: Length::Px(w),
                            height: Length::Px(10),
                            min,
                            max,
                            value: val,
                            bg: Some(Rgb565::new(2, 4, 2)),
                            accent: Rgb565::new(0, 63, 0),
                            ..NodeProps::new()
                        },
                    )
                },
            )
            .unwrap();
            vb.finish().unwrap();
        };

        // 0% -> track only (no fill command)
        build_bar(&mut draft, &mut t1.pools, 100, 0, 100, 0);
        reconcile_into(
            &draft,
            &RetainedTree::new(),
            &mut t1,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(0),
            &mut dmg,
        )
        .unwrap();
        emit_commands(&t1, &anims, PaintFocusInfo::EMPTY, screen, &mut cmds).unwrap();
        assert_eq!(
            cmds.as_slice()
                .iter()
                .filter(|c| matches!(c, PaintCmd::FillRoundedRect { .. }))
                .count(),
            1
        );

        // 50% -> track + 50px fill, AND zero measured nodes on value change
        build_bar(&mut draft, &mut t2.pools, 100, 0, 100, 50);
        dmg.clear();
        let out = reconcile_into(
            &draft,
            &t1,
            &mut t2,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(10),
            &mut dmg,
        )
        .unwrap();
        assert_eq!(out.measured_nodes, 0);
        assert_eq!(
            dmg.as_slice(),
            &[t2.node_by_key(Key(2)).unwrap().visible_rect]
        );
        emit_commands(&t2, &anims, PaintFocusInfo::EMPTY, screen, &mut cmds).unwrap();
        let mut fill_count = 0usize;
        let mut second_w = None;
        for cmd in cmds.as_slice() {
            if let PaintCmd::FillRoundedRect { rect, .. } = *cmd {
                if fill_count == 1 {
                    second_w = Some(rect.w);
                }
                fill_count += 1;
            }
        }
        assert_eq!(fill_count, 2);
        assert_eq!(second_w, Some(50));

        // Over-max, under-min, min==max degenerate (full), and 1px wide
        for (w, min, max, val, expected_fill) in [
            (100u32, 0i16, 100i16, 200i16, Some(100u32)),
            (100, 0, 100, -25, None),
            (100, 42, 42, 42, Some(100)),
            (1, 0, 100, 100, Some(1)),
        ] {
            build_bar(&mut draft, &mut t1.pools, w, min, max, val);
            reconcile_into(
                &draft,
                &RetainedTree::new(),
                &mut t1,
                screen,
                &FixedMeasurer,
                &mut anims,
                None,
                None,
                InstantMs(20),
                &mut dmg,
            )
            .unwrap();
            emit_commands(&t1, &anims, PaintFocusInfo::EMPTY, screen, &mut cmds).unwrap();
            let got_fill = cmds
                .as_slice()
                .iter()
                .filter_map(|c| match *c {
                    PaintCmd::FillRoundedRect { rect, .. } => Some(rect),
                    _ => None,
                })
                .nth(1)
                .map(|r| r.w);
            assert_eq!(got_fill, expected_fill);
        }
    }

    #[test]
    fn sparkline_capacity_ring_order_and_offscreen_zero_damage() {
        use crate::capacity::MAX_SPARKLINES;
        use crate::view::SampleRing;

        // 1. SampleRing wraparound ordering
        let mut ring: SampleRing<4> = SampleRing::new();
        for v in 1i16..=6 {
            ring.push(v);
        }
        assert_eq!(ring.len(), 4);
        let mut out4 = [0i16; 4];
        assert_eq!(ring.copy_ordered(&mut out4), 4);
        assert_eq!(out4, [3, 4, 5, 6]);
        let mut out2 = [0i16; 2];
        assert_eq!(ring.copy_ordered(&mut out2), 2);
        assert_eq!(out2, [5, 6]);

        // 2. MAX_SPARKLINES = 2 allowed, 3rd fails with Sparklines, min > max fails with InvalidRange
        let mut draft = DraftTree::new();
        let mut pools = ScenePools::new();
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            let res = vb.root(Key(1), crate::props::Props::new(), |ui| {
                for i in 0..MAX_SPARKLINES {
                    ui.sparkline_ring(Key(10 + i as u32), &ring, NodeProps::new())?;
                }
                ui.sparkline(Key(99), &[1, 2, 3], NodeProps::new())
            });
            assert_eq!(res, Err(BuildError::Sparklines));
            assert_eq!(vb.finish(), Err(BuildError::Sparklines));

            let mut vb_rng = ViewBuilder::new(&mut draft, &mut pools);
            let mut bad_p = NodeProps::new();
            bad_p.min = 10;
            bad_p.max = 5;
            assert_eq!(
                vb_rng.root(Key(1), crate::props::Props::new(), |ui| {
                    ui.sparkline(Key(2), &[7], bad_p)
                }),
                Err(BuildError::InvalidRange)
            );
        }

        // 3. Updating visible Sparkline => measured_nodes == 0 & bounded damage;
        //    Updating scrolled-off-screen Sparkline => 0 damage & measured_nodes == 0
        let screen = Rect::new(0, 0, 120, 60);
        let mut t1 = RetainedTree::new();
        let mut t2 = RetainedTree::new();
        let mut anims = AnimPool::new();
        let mut dmg = DamageSet::new();

        let build_scroll_with_spark =
            |draft: &mut DraftTree, pools: &mut ScenePools, s_vis: &[i16], s_off: &[i16]| {
                let mut vb = ViewBuilder::new(draft, pools);
                vb.root(
                    Key(1),
                    crate::props::Props::new()
                        .width(Length::Px(120))
                        .height(Length::Px(60)),
                    |ui| {
                        ui.scroll_y(
                            Key(2),
                            NodeProps {
                                width: Length::Fill(1),
                                height: Length::Fill(1),
                                ..NodeProps::new()
                            },
                            |ui| {
                                ui.sparkline(
                                    Key(10),
                                    s_vis,
                                    NodeProps {
                                        width: Length::Px(100),
                                        height: Length::Px(40),
                                        min: 0,
                                        max: 100,
                                        ..NodeProps::new()
                                    },
                                )?;
                                ui.label(
                                    Key(11),
                                    crate::props::Props::new()
                                        .width(Length::Px(100))
                                        .height(Length::Px(80)),
                                )?;
                                ui.sparkline(
                                    Key(12),
                                    s_off,
                                    NodeProps {
                                        width: Length::Px(100),
                                        height: Length::Px(40),
                                        min: 0,
                                        max: 100,
                                        ..NodeProps::new()
                                    },
                                )
                            },
                        )
                    },
                )
                .unwrap();
                vb.finish().unwrap();
            };

        build_scroll_with_spark(&mut draft, &mut t1.pools, &[10, 20, 30], &[5, 15, 25]);
        reconcile_into(
            &draft,
            &RetainedTree::new(),
            &mut t1,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(0),
            &mut dmg,
        )
        .unwrap();
        assert!(!t1.node_by_key(Key(10)).unwrap().visible_rect.is_empty());
        assert!(t1.node_by_key(Key(12)).unwrap().visible_rect.is_empty());

        // Visible sample update => measured_nodes == 0 and damage == visible sparkline rect
        dmg.clear();
        build_scroll_with_spark(&mut draft, &mut t2.pools, &[10, 80, 30], &[5, 15, 25]);
        let out_vis = reconcile_into(
            &draft,
            &t1,
            &mut t2,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(10),
            &mut dmg,
        )
        .unwrap();
        assert_eq!(out_vis.measured_nodes, 0);
        assert_eq!(
            dmg.as_slice(),
            &[t2.node_by_key(Key(10)).unwrap().visible_rect]
        );

        // Off-screen sample update => measured_nodes == 0 and dmg is empty!
        dmg.clear();
        build_scroll_with_spark(&mut draft, &mut t1.pools, &[10, 80, 30], &[99, 1, 50]);
        let out_off = reconcile_into(
            &draft,
            &t2,
            &mut t1,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(20),
            &mut dmg,
        )
        .unwrap();
        assert_eq!(out_off.measured_nodes, 0);
        assert!(dmg.is_empty());
    }

    #[test]
    fn easing_linear_and_cubic_endpoints_midpoint_875_reverse_and_pool_full() {
        use crate::capacity::MAX_ANIMATIONS;
        use crate::time::Easing;

        assert_eq!(Easing::Linear.apply(0), 0);
        assert_eq!(Easing::Linear.apply(500), 500);
        assert_eq!(Easing::Linear.apply(1000), 1000);

        assert_eq!(Easing::EaseOutCubic.apply(0), 0);
        assert_eq!(Easing::EaseOutCubic.apply(500), 875);
        assert_eq!(Easing::EaseOutCubic.apply(1000), 1000);

        let mut pool = AnimPool::new();
        let r = Rect::new(0, 0, 48, 24);
        pool.start_with_easing(
            Key(50),
            AnimProp::ToggleKnob,
            0,
            ANIM_SCALE,
            InstantMs(0),
            160,
            r,
            Easing::EaseOutCubic,
        );
        assert_eq!(
            pool.current_value(Key(50), AnimProp::ToggleKnob, InstantMs(0)),
            Some(0)
        );
        assert_eq!(
            pool.current_value(Key(50), AnimProp::ToggleKnob, InstantMs(80)),
            Some(875)
        );
        assert_eq!(
            pool.current_value(Key(50), AnimProp::ToggleKnob, InstantMs(160)),
            Some(1000)
        );

        // Reverse midway at 80ms from visual value 875 back toward 0 with EaseOutCubic
        pool.start_with_easing(
            Key(50),
            AnimProp::ToggleKnob,
            ANIM_SCALE,
            0,
            InstantMs(80),
            160,
            r,
            Easing::EaseOutCubic,
        );
        assert_eq!(
            pool.current_value(Key(50), AnimProp::ToggleKnob, InstantMs(80)),
            Some(875)
        );
        // Halfway through reverse (elapsed=80/160 -> eased=875/1000): 875 + (-875 * 875)/1000 = 875 - 765 = 110
        assert_eq!(
            pool.current_value(Key(50), AnimProp::ToggleKnob, InstantMs(160)),
            Some(110)
        );
        assert_eq!(
            pool.current_value(Key(50), AnimProp::ToggleKnob, InstantMs(240)),
            Some(0)
        );

        // Linear midpoint check remains exact 500
        pool.start_with_easing(
            Key(51),
            AnimProp::ToggleKnob,
            0,
            ANIM_SCALE,
            InstantMs(0),
            160,
            r,
            Easing::Linear,
        );
        assert_eq!(
            pool.current_value(Key(51), AnimProp::ToggleKnob, InstantMs(80)),
            Some(500)
        );

        // Pool exhaustion: inserting past MAX_ANIMATIONS jumps straight to end value cleanly
        let mut full = AnimPool::new();
        for i in 0..MAX_ANIMATIONS {
            full.start_with_easing(
                Key(100 + i as u32),
                AnimProp::ToggleKnob,
                0,
                ANIM_SCALE,
                InstantMs(0),
                160,
                r,
                Easing::EaseOutCubic,
            );
        }
        full.start_with_easing(
            Key(999),
            AnimProp::ToggleKnob,
            0,
            ANIM_SCALE,
            InstantMs(0),
            160,
            r,
            Easing::EaseOutCubic,
        );
        assert_eq!(
            full.current_value(Key(999), AnimProp::ToggleKnob, InstantMs(1)),
            Some(ANIM_SCALE)
        );
    }

    fn reconcile_fresh(draft: &DraftTree, pools: &mut ScenePools, screen: Rect) -> RetainedTree {
        let prev = RetainedTree::new();
        let mut next = RetainedTree::new();
        next.pools = core::mem::take(pools);
        let mut anims = AnimPool::new();
        let mut dmg = DamageSet::new();
        reconcile_into(
            draft,
            &prev,
            &mut next,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(0),
            &mut dmg,
        )
        .unwrap();
        next
    }

    #[test]
    fn justify_variants_distribute_children_along_row() {
        use crate::view::Justify;

        let screen = Rect::new(0, 0, 200, 60);
        let run = |justify: Justify| -> [i32; 3] {
            let mut draft = DraftTree::new();
            let mut pools = ScenePools::new();
            {
                let mut vb = ViewBuilder::new(&mut draft, &mut pools);
                let mut row_props = NodeProps::new();
                row_props.width = Length::Fill(1);
                row_props.height = Length::Fill(1);
                row_props.justify = justify;
                vb.root(Key(1), crate::props::Props::new(), |ui| {
                    ui.row(Key(2), row_props, |r| {
                        for id in 0..3u32 {
                            let p = crate::props::Props::new()
                                .width(Length::Px(30))
                                .height(Length::Px(20));
                            r.label(Key(10 + id), p)?;
                        }
                        Ok(())
                    })
                })
                .unwrap();
                vb.finish().unwrap();
            }
            let tree = reconcile_fresh(&draft, &mut pools, screen);
            [
                tree.nodes[tree.find_slot_by_key(Key(10)).unwrap() as usize]
                    .layout_rect
                    .x,
                tree.nodes[tree.find_slot_by_key(Key(11)).unwrap() as usize]
                    .layout_rect
                    .x,
                tree.nodes[tree.find_slot_by_key(Key(12)).unwrap() as usize]
                    .layout_rect
                    .x,
            ]
        };

        // Total children = 90px in 200px row => 110px free space.
        assert_eq!(run(Justify::Start), [0, 30, 60]);
        assert_eq!(run(Justify::Center), [55, 85, 115]);
        assert_eq!(run(Justify::End), [110, 140, 170]);
        assert_eq!(run(Justify::SpaceBetween), [0, 85, 170]);
        // SpaceAround: unit = 36, rem = 2 => lead 18, gap1 36+1, gap2 36+1 => 18, 85, 152 (trailing 18)
        assert_eq!(run(Justify::SpaceAround), [18, 85, 152]);
        // SpaceEvenly: gaps = 4, unit = 27, rem = 2 => lead 28, gap1 28, gap2 27 => 28, 86, 143 (trailing 27)
        assert_eq!(run(Justify::SpaceEvenly), [28, 86, 143]);
    }

    #[test]
    fn grid_arranges_columns_and_row_heights_with_remainder_distribution() {
        let screen = Rect::new(0, 0, 100, 120);
        let mut draft = DraftTree::new();
        let mut pools = ScenePools::new();
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            let mut gprops = NodeProps::new();
            gprops.width = Length::Fill(1);
            gprops.height = Length::Content;
            gprops.gap = 5;
            gprops.line_spacing = 4;

            vb.root(Key(1), crate::props::Props::new(), |ui| {
                // 3 columns across 100px width, gap 5 => 2*5=10px gaps => 90px avail => 30px per col
                ui.grid(Key(2), 3, gprops, |g| {
                    for i in 0..5u32 {
                        let p = crate::props::Props::new()
                            .width(Length::Fill(1))
                            .height(Length::Px(if i == 1 { 24 } else { 16 }));
                        g.label(Key(20 + i), p)?;
                    }
                    Ok(())
                })
            })
            .unwrap();
            vb.finish().unwrap();
        }
        let tree = reconcile_fresh(&draft, &mut pools, screen);

        let r = |k: u32| tree.nodes[tree.find_slot_by_key(Key(k)).unwrap() as usize].layout_rect;
        assert_eq!(r(20), Rect::new(0, 0, 30, 16));
        assert_eq!(r(21), Rect::new(35, 0, 30, 24));
        assert_eq!(r(22), Rect::new(70, 0, 30, 16));
        // Second row advances by max row1 height (24) + row_gap (4) = 28
        assert_eq!(r(23), Rect::new(0, 28, 30, 16));
        assert_eq!(r(24), Rect::new(35, 28, 30, 16));
        // Grid measured height = 24 + 4 + 16 = 44
        assert_eq!(r(2).h, 44);
    }

    #[test]
    fn slider_touch_style_and_rotary_share_stops() {
        let screen = Rect::new(0, 0, 200, 40);
        let mut draft = DraftTree::new();
        let mut pools = ScenePools::new();
        let mut vb = ViewBuilder::new(&mut draft, &mut pools);
        vb.root(Key(1), crate::props::Props::new(), |ui| {
            ui.slider(
                Key(2),
                crate::props::Props::new()
                    .width(Length::Px(200))
                    .height(Length::Px(40))
                    .value(3)
                    .focusable(true)
                    .range(-5, 8, 4),
            )?;
            ui.style_parts(
                Key(2),
                crate::part_style::ResolvedParts::ZERO.apply_part(
                    crate::part_style::WidgetPart::Knob,
                    crate::part_style::PartStyle::new().size(80, 20),
                ),
            )
        })
        .unwrap();
        vb.finish().unwrap();
        let mut tree = reconcile_fresh(&draft, &mut pools, screen);
        let mut focus = FocusState::new();
        let mut pointer = PointerState::new();
        let mut damage = DamageSet::new();
        let id = PointerId(1);
        for (x, expected) in [(40, -5), (160, 8)] {
            let pos = Point::new(x, 20);
            let (_, action) = dispatch_input(
                &mut tree,
                &mut focus,
                &mut pointer,
                RawInput::PointerDown { id, pos },
                screen,
                &mut damage,
            );
            assert_eq!(action.unwrap().kind, ActionKind::SetValue(expected));
            dispatch_input(
                &mut tree,
                &mut focus,
                &mut pointer,
                RawInput::PointerUp { id, pos },
                screen,
                &mut damage,
            );
        }
        let slot = tree.find_slot_by_key(Key(2)).unwrap();
        tree.nodes[slot as usize].props.value = 8;
        focus.set_focused_key(Some(Key(2)));
        focus.editing = true;
        let (_, action) = dispatch_input(
            &mut tree,
            &mut focus,
            &mut pointer,
            RawInput::Adjust(-1),
            screen,
            &mut damage,
        );
        assert_eq!(action.unwrap().kind, ActionKind::SetValue(7));
    }

    #[test]
    fn nested_scroll_routes_drag_and_focus_to_the_required_axes() {
        let screen = Rect::new(0, 0, 120, 60);
        let mut draft = DraftTree::new();
        let mut pools = ScenePools::new();
        let mut vb = ViewBuilder::new(&mut draft, &mut pools);
        vb.root(Key(1), crate::props::Props::new(), |ui| {
            ui.scroll_y(
                Key(2),
                NodeProps::new()
                    .width(Length::Fill(1))
                    .height(Length::Fill(1)),
                |outer| {
                    outer.label(Key(3), crate::props::Props::new().height(Length::Px(40)))?;
                    outer.scroll_x(
                        Key(4),
                        NodeProps::new()
                            .width(Length::Fill(1))
                            .height(Length::Px(40)),
                        |inner| {
                            for k in 5..8 {
                                inner.button(
                                    Key(k),
                                    crate::props::Props::new()
                                        .input(crate::input::InputSpec::READ_ONLY)
                                        .width(Length::Px(80))
                                        .height(Length::Px(34))
                                        .focusable(true),
                                )?;
                            }
                            Ok(())
                        },
                    )?;
                    outer.label(Key(8), crate::props::Props::new().height(Length::Px(60)))
                },
            )
        })
        .unwrap();
        vb.finish().unwrap();
        let mut tree = reconcile_fresh(&draft, &mut pools, screen);
        let mut focus = FocusState::new();
        let mut pointer = PointerState::new();
        let mut damage = DamageSet::new();
        let id = PointerId(1);
        for input in [
            RawInput::PointerDown {
                id,
                pos: Point::new(40, 53),
            },
            RawInput::PointerMove {
                id,
                pos: Point::new(39, 18),
            },
            RawInput::PointerUp {
                id,
                pos: Point::new(39, 18),
            },
        ] {
            dispatch_input(
                &mut tree,
                &mut focus,
                &mut pointer,
                input,
                screen,
                &mut damage,
            );
        }
        assert_eq!(tree.node_by_key(Key(2)).unwrap().scroll_y, 35);
        assert_eq!(tree.node_by_key(Key(4)).unwrap().scroll_y, 0);
        let mut tree = reconcile_fresh(&draft, &mut pools, screen);
        focus.set_focused_key(Some(Key(6)));
        dispatch_input(
            &mut tree,
            &mut focus,
            &mut pointer,
            RawInput::Nav(NavDir::Next),
            screen,
            &mut damage,
        );
        let target = tree.node_by_key(Key(7)).unwrap();
        assert_eq!(focus.focused_key(), Some(Key(7)));
        assert_eq!(
            target.layout_rect.intersect(target.clip_rect),
            target.layout_rect
        );
    }

    #[test]
    fn scroll_x_validates_fill_scrolls_horizontally_and_renders_scrollbar() {
        let screen = Rect::new(0, 0, 120, 60);

        // Reject horizontal Fill width directly inside ScrollX
        let mut bad_draft = DraftTree::new();
        let mut bad_pools = ScenePools::new();
        let mut vb = ViewBuilder::new(&mut bad_draft, &mut bad_pools);
        let mut sp = NodeProps::new();
        sp.width = Length::Fill(1);
        let err = vb.root(Key(1), crate::props::Props::new(), |ui| {
            ui.scroll_x(Key(2), sp, |sx| {
                let lp = crate::props::Props::new().width(Length::Fill(1));
                sx.label(Key(3), lp)
            })
        });
        assert_eq!(err, Err(BuildError::InvalidScrollFill));

        // Valid ScrollX with 3 60px buttons + gap 10 = 200px total in 120px viewport
        let mut draft = DraftTree::new();
        let mut pools = ScenePools::new();
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            vb.root(Key(1), crate::props::Props::new(), |ui| {
                let mut sxp = NodeProps::new();
                sxp.width = Length::Fill(1);
                sxp.height = Length::Fill(1);
                sxp.gap = 10;
                ui.scroll_x(Key(2), sxp, |sx| {
                    for i in 0..3u32 {
                        let bp = crate::props::Props::new()
                            .width(Length::Px(60))
                            .height(Length::Px(30))
                            .focusable(true)
                            .clickable(true);
                        sx.button(Key(10 + i), bp)?;
                    }
                    Ok(())
                })
            })
            .unwrap();
            vb.finish().unwrap();
        }
        let mut tree = reconcile_fresh(&draft, &mut pools, screen);

        let sx_slot = tree.find_slot_by_key(Key(2)).unwrap();
        assert_eq!(tree.nodes[sx_slot as usize].content_height, 200);

        let mut focus = FocusState::new();
        let mut ptr = PointerState::new();
        let mut dmg = DamageSet::new();
        // Horizontal drag left by 50px should scroll_x forward by 50px (max scroll = 80)
        dispatch_input(
            &mut tree,
            &mut focus,
            &mut ptr,
            RawInput::PointerDown {
                id: PointerId(0),
                pos: Point::new(80, 15),
            },
            screen,
            &mut dmg,
        );
        dispatch_input(
            &mut tree,
            &mut focus,
            &mut ptr,
            RawInput::PointerMove {
                id: PointerId(0),
                pos: Point::new(30, 15),
            },
            screen,
            &mut dmg,
        );
        assert_eq!(tree.nodes[sx_slot as usize].scroll_y, 50);

        // Emit commands and ensure horizontal scrollbar FillRoundedRect is emitted at bottom
        let mut cmds = crate::paint::CommandList::new();
        let anims = AnimPool::new();
        crate::paint::emit_commands(
            &tree,
            &anims,
            crate::paint::PaintFocusInfo::EMPTY,
            screen,
            &mut cmds,
        )
        .unwrap();
        let has_h_scrollbar = cmds.as_slice().iter().any(|c| match c {
            crate::paint::PaintCmd::FillRoundedRect { rect, .. } => rect.y >= 54 && rect.w > rect.h,
            _ => false,
        });
        assert!(has_h_scrollbar);

        // Focusing first button brings scroll_x back to 0 via ensure_visible
        let b0 = tree.find_slot_by_key(Key(10)).unwrap();
        let _ = crate::layout::ensure_visible(&mut tree, b0, screen);
        assert_eq!(tree.nodes[sx_slot as usize].scroll_y, 0);
    }

    #[test]
    fn layout_extra_constraints_and_margins_affect_box_and_neighbors() {
        let screen = Rect::new(0, 0, 200, 100);
        let mut draft = DraftTree::new();
        let mut pools = ScenePools::new();
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            vb.root(Key(1), crate::props::Props::new(), |ui| {
                let mut rp = NodeProps::new();
                rp.width = Length::Fill(1);
                rp.height = Length::Fill(1);
                ui.row(Key(2), rp, |r| {
                    let lp = crate::props::Props::new().text(crate::view::TextRef::Static("A"));
                    r.label(Key(10), lp)?;
                    r.set_layout_constraints(Key(10), Some(50), Some(80), Some(30), None)?;
                    r.set_margin(
                        Key(10),
                        EdgeInsets {
                            top: 4,
                            right: 10,
                            bottom: 4,
                            left: 6,
                        },
                    )?;
                    let np = crate::props::Props::new()
                        .width(Length::Px(20))
                        .height(Length::Px(20));
                    r.label(Key(11), np)
                })
            })
            .unwrap();
            vb.finish().unwrap();
        }
        let tree = reconcile_fresh(&draft, &mut pools, screen);

        let r10 = tree.nodes[tree.find_slot_by_key(Key(10)).unwrap() as usize].layout_rect;
        let r11 = tree.nodes[tree.find_slot_by_key(Key(11)).unwrap() as usize].layout_rect;
        // Key(10) clamped to min_w=50, min_h=30, offset by left margin 6 and top margin 4
        assert_eq!(r10, Rect::new(6, 4, 50, 30));
        // Key(11) follows after Key(10) left margin (6) + width (50) + right margin (10) = 66
        assert_eq!(r11.x, 66);
    }

    #[test]
    fn spatial_nav_2d_moves_and_wraps_along_axes() {
        let screen = Rect::new(0, 0, 200, 120);
        let mut draft = DraftTree::new();
        let mut pools = ScenePools::new();
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            vb.root(Key(1), crate::props::Props::new(), |ui| {
                let mut gp = NodeProps::new();
                gp.width = Length::Fill(1);
                gp.height = Length::Fill(1);
                ui.grid(Key(2), 2, gp, |g| {
                    for k in 10..14u32 {
                        let bp = crate::props::Props::new()
                            .width(Length::Px(80))
                            .height(Length::Px(40))
                            .focusable(true)
                            .clickable(true);
                        g.button(Key(k), bp)?;
                    }
                    Ok(())
                })
            })
            .unwrap();
            vb.finish().unwrap();
        }
        let mut tree = reconcile_fresh(&draft, &mut pools, screen);

        let mut focus = FocusState::new();
        let mut ptr = PointerState::new();
        let mut dmg = DamageSet::new();
        focus.set_focused_key(Some(Key(10)));

        dispatch_input(
            &mut tree,
            &mut focus,
            &mut ptr,
            RawInput::Nav(NavDir::Right),
            screen,
            &mut dmg,
        );
        assert_eq!(focus.focused_key(), Some(Key(11)));

        dispatch_input(
            &mut tree,
            &mut focus,
            &mut ptr,
            RawInput::Nav(NavDir::Down),
            screen,
            &mut dmg,
        );
        assert_eq!(focus.focused_key(), Some(Key(13)));

        dispatch_input(
            &mut tree,
            &mut focus,
            &mut ptr,
            RawInput::Nav(NavDir::Left),
            screen,
            &mut dmg,
        );
        assert_eq!(focus.focused_key(), Some(Key(12)));

        dispatch_input(
            &mut tree,
            &mut focus,
            &mut ptr,
            RawInput::Nav(NavDir::Up),
            screen,
            &mut dmg,
        );
        assert_eq!(focus.focused_key(), Some(Key(10)));

        // Wrap fallback left from top-left jumps back to top-right
        dispatch_input(
            &mut tree,
            &mut focus,
            &mut ptr,
            RawInput::Nav(NavDir::Left),
            screen,
            &mut dmg,
        );
        assert_eq!(focus.focused_key(), Some(Key(11)));
    }

    #[test]
    fn scroll_physics_inertia_bounce_and_snap_settle_cleanly() {
        use crate::time::ScrollPhysics;

        let mut phys = ScrollPhysics::new(0, 200).with_bounce(24).with_snap(50);
        phys.begin_drag(InstantMs(0));
        let off = phys.drag_by(-10, InstantMs(16));
        // Overscroll past min=0 gets damped by 1/3 => -3 px
        assert!((-24..0).contains(&off));
        phys.release(InstantMs(16));
        for step in 1..=20u64 {
            phys.advance(InstantMs(16 + step * 16));
        }
        assert_eq!(phys.offset(), 0);
        assert!(!phys.is_active());

        // Forward fling settles onto a 50px snap boundary inside [0, 200]
        phys.set_offset(10);
        phys.release_with_velocity(600, InstantMs(500));
        for step in 1..=60u64 {
            phys.advance(InstantMs(500 + step * 16));
        }
        assert!(!phys.is_active());
        assert!(phys.offset() > 10 && phys.offset() <= 200);
        assert_eq!(phys.offset() % 50, 0);
    }

    #[test]
    fn set_offset_applies_to_all_containers_and_overwrites_zero() {
        let screen = Rect::new(0, 0, 240, 180);
        let mut draft = DraftTree::new();
        let mut pools = ScenePools::new();
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            vb.root(Key(1), crate::props::Props::new(), |ui| {
                let col_p = crate::props::Props::new()
                    .width(Length::Fill(1))
                    .height(Length::Fill(1));
                ui.column(Key(2), col_p, |c| {
                    let p = crate::props::Props::new()
                        .width(Length::Px(120))
                        .height(Length::Px(24));
                    c.label(Key(10), p)?;
                    c.set_offset(Key(10), 14, 6)?;

                    let mut rp = NodeProps::new();
                    rp.width = Length::Fill(1);
                    rp.height = Length::Px(30);
                    c.row(Key(20), rp, |r| {
                        let lp = crate::props::Props::new()
                            .width(Length::Px(40))
                            .height(Length::Px(20));
                        r.label(Key(21), lp)?;
                        r.set_offset(Key(21), -8, 3)?;
                        // Verify zero overwrite clears previous offset on the same key.
                        r.label(Key(22), lp)?;
                        r.set_offset(Key(22), 12, 9)?;
                        r.set_offset(Key(22), 0, 0)
                    })?;

                    let mut sxp = NodeProps::new();
                    sxp.width = Length::Px(100);
                    sxp.height = Length::Px(24);
                    c.scroll_x(Key(30), sxp, |sx| {
                        let ip = crate::props::Props::new()
                            .width(Length::Px(180))
                            .height(Length::Px(20));
                        sx.label(Key(31), ip)?;
                        sx.set_offset(Key(31), -25, 0)
                    })?;

                    let mut gp = NodeProps::new();
                    gp.width = Length::Fill(1);
                    gp.height = Length::Content;
                    c.grid(Key(40), 2, gp, |g| {
                        let tp = crate::props::Props::new()
                            .width(Length::Px(50))
                            .height(Length::Px(20));
                        g.label(Key(41), tp)?;
                        g.set_offset(Key(41), 5, -2)
                    })?;

                    let mut wp = NodeProps::new();
                    wp.width = Length::Fill(1);
                    wp.height = Length::Content;
                    c.wrap(Key(50), wp, |w| {
                        let tp = crate::props::Props::new()
                            .width(Length::Px(50))
                            .height(Length::Px(20));
                        w.label(Key(51), tp)?;
                        w.set_offset(Key(51), 7, 4)
                    })
                })
            })
            .unwrap();
            vb.finish().unwrap();
        }
        let tree = reconcile_fresh(&draft, &mut pools, screen);

        let r10 = tree.nodes[tree.find_slot_by_key(Key(10)).unwrap() as usize].layout_rect;
        assert_eq!(r10, Rect::new(14, 6, 120, 24));

        let r21 = tree.nodes[tree.find_slot_by_key(Key(21)).unwrap() as usize].layout_rect;
        let r22 = tree.nodes[tree.find_slot_by_key(Key(22)).unwrap() as usize].layout_rect;
        assert_eq!((r21.x, r21.y), (-8, 27));
        assert_eq!((r22.x, r22.y), (40, 24));

        let n30 = &tree.nodes[tree.find_slot_by_key(Key(30)).unwrap() as usize];
        let n31 = &tree.nodes[tree.find_slot_by_key(Key(31)).unwrap() as usize];
        assert_eq!(n31.layout_rect.x, -25);
        assert_eq!(n31.visible_rect, n31.ink_rect.intersect(n30.clip_rect));
        assert!(n31.visible_rect.x >= n30.layout_rect.x);

        let n40 = &tree.nodes[tree.find_slot_by_key(Key(40)).unwrap() as usize];
        let n41 = &tree.nodes[tree.find_slot_by_key(Key(41)).unwrap() as usize];
        assert_eq!(
            (n41.layout_rect.x, n41.layout_rect.y),
            (5, n40.layout_rect.y - 2)
        );

        let n50 = &tree.nodes[tree.find_slot_by_key(Key(50)).unwrap() as usize];
        let n51 = &tree.nodes[tree.find_slot_by_key(Key(51)).unwrap() as usize];
        assert_eq!(
            (n51.layout_rect.x, n51.layout_rect.y),
            (7, n50.layout_rect.y + 4)
        );
    }

    #[test]
    fn scroll_physics_non_bounce_clamps_without_rebound() {
        use crate::time::ScrollPhysics;

        let mut phys = ScrollPhysics::new(0, 100);
        assert_eq!(phys.bounce_px, 0);
        phys.set_offset(80);
        phys.release_with_velocity(5000, InstantMs(0));
        let prev = phys.step_ms(16);
        assert_eq!(prev, 100);
        for step in 2..=10u32 {
            let cur = phys.step_ms(16);
            assert_eq!(cur, 100, "unexpected rebound at step {step}");
        }
        assert_eq!(phys.velocity_q8, 0);
        assert!(!phys.is_active());
    }

    #[test]
    fn tab_press_uses_indicator_pill_bounds_and_radius() {
        use alloc::vec::Vec;
        use embedded_graphics_core::pixelcolor::RgbColor;

        use crate::focus::dispatch_input_ext;
        use crate::geometry::Rgb565;
        use crate::paint::{CommandList, PaintCmd, PaintFocusInfo, emit_commands};
        use crate::part_style::{
            IndicatorLayout, IndicatorMotion, IndicatorShape, IndicatorSpan, PartStyle,
            ResolvedParts, WidgetPart,
        };
        use crate::view::{PressFeedback, TabLayout, TextRef};

        let screen = Rect::new(0, 0, 200, 60);
        let mut t = RetainedTree::new();
        let mut draft = DraftTree::new();
        let mut anims = AnimPool::new();
        let mut dmg = DamageSet::new();
        let mut cmds = CommandList::new();
        let mut focus = FocusState::new();
        let mut pointer = PointerState::new();

        let part = ResolvedParts::new()
            .apply_part(
                WidgetPart::Indicator,
                PartStyle::new().layout(IndicatorLayout {
                    shape: IndicatorShape::Fill,
                    span: IndicatorSpan::Control,
                    thickness: 0,
                    edge_offset: 3,
                }),
            )
            .apply_part(WidgetPart::Indicator, PartStyle::new().inset(4))
            .apply_part(WidgetPart::Indicator, PartStyle::new().radius(12))
            .apply_part(
                WidgetPart::Indicator,
                PartStyle::new().motion(IndicatorMotion::Slide),
            )
            .apply_part(WidgetPart::Track, PartStyle::new().thickness(0));

        {
            let mut vb = ViewBuilder::new(&mut draft, &mut t.pools);
            vb.root(
                Key(1),
                crate::props::Props::new()
                    .width(Length::Px(200))
                    .height(Length::Px(60)),
                |ui| {
                    ui.tab_bar(
                        Key(2),
                        TabLayout::Columns(2),
                        NodeProps {
                            width: Length::Px(200),
                            height: Length::Px(40),
                            ..NodeProps::new()
                        },
                        |bar| {
                            bar.leaf(
                                Key(10),
                                NodeKind::Tab,
                                NodeProps {
                                    width: Length::Px(90),
                                    height: Length::Px(36),
                                    text: TextRef::Static("One"),
                                    checked: true,
                                    clickable: true,
                                    accent: Rgb565::new(0, 20, 31),
                                    fg: Rgb565::WHITE,
                                    parts: part,
                                    ..NodeProps::new()
                                },
                            )?;
                            bar.leaf(
                                Key(11),
                                NodeKind::Tab,
                                NodeProps {
                                    width: Length::Px(90),
                                    height: Length::Px(36),
                                    text: TextRef::Static("Two"),
                                    checked: false,
                                    clickable: true,
                                    accent: Rgb565::new(0, 20, 31),
                                    fg: Rgb565::WHITE,
                                    press_feedback: PressFeedback::AccentTint(4),
                                    parts: part,
                                    ..NodeProps::new()
                                },
                            )
                        },
                    )
                },
            )
            .unwrap();
            vb.finish().unwrap();
        }
        reconcile_into(
            &draft,
            &RetainedTree::new(),
            &mut t,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(0),
            &mut dmg,
        )
        .unwrap();

        let tab2_rect = t.nodes[t.find_slot_by_key(Key(11)).unwrap() as usize].layout_rect;
        let tab2_center = Point::new(
            tab2_rect.x + tab2_rect.w as i32 / 2,
            tab2_rect.y + tab2_rect.h as i32 / 2,
        );
        let (consumed, _, _) = dispatch_input_ext(
            &mut t,
            &mut focus,
            &mut pointer,
            RawInput::PointerDown {
                id: PointerId(1),
                pos: tab2_center,
            },
            screen,
            &mut dmg,
        );
        assert!(consumed);
        emit_commands(&t, &anims, PaintFocusInfo::EMPTY, screen, &mut cmds).unwrap();

        let expected_pill = tab2_rect.inset(4, 3, 4, 3);
        let pressed_pills: Vec<_> = cmds
            .as_slice()
            .iter()
            .filter_map(|cmd| match *cmd {
                PaintCmd::FillRoundedRect {
                    rect,
                    radius,
                    color,
                    ..
                } if rect == expected_pill => Some((rect, radius, color)),
                _ => None,
            })
            .collect();
        assert_eq!(
            pressed_pills.len(),
            1,
            "pressed tab should draw a single inset FillRoundedRect matching IndicatorShape::Fill"
        );
        assert_eq!(pressed_pills[0].1, 12);
        assert!(
            !cmds
                .as_slice()
                .iter()
                .any(|cmd| matches!(*cmd, PaintCmd::FillRect { rect, .. } if rect == tab2_rect)),
            "pressed fill tab must not emit a sharp outer FillRect"
        );
    }

    #[test]
    fn standalone_lock_y_handle_distinguishes_tap_from_drag() {
        use crate::focus::dispatch_input_ext;
        use crate::input::{PointerCaptureMode, PointerPhase, UiAction};

        let screen = Rect::new(0, 0, 240, 240);
        let mut draft = DraftTree::new();
        let mut pools = ScenePools::new();
        let mut anims = AnimPool::new();
        let mut dmg = DamageSet::new();
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            vb.root(
                Key(1),
                crate::props::Props::new()
                    .width(Length::Px(240))
                    .height(Length::Px(240)),
                |ui| {
                    ui.button(
                        Key(10),
                        crate::props::Props::new()
                            .size(Length::Px(60), Length::Px(20))
                            .input(crate::input::InputSpec {
                                pointer_capture: PointerCaptureMode::LockY,
                                ..crate::input::InputSpec::TRIGGER
                            }),
                    )
                },
            )
            .unwrap();
            vb.finish().unwrap();
        }
        let mut t = reconcile_fresh(&draft, &mut pools, screen);
        anims.advance(InstantMs(0), |_| {});
        let mut focus = FocusState::new();
        let mut pointer = PointerState::new();

        // Tap with 2px vertical jitter (< DRAG_THRESHOLD_PX): activates without pointer events.
        let (_, act, pev) = dispatch_input_ext(
            &mut t,
            &mut focus,
            &mut pointer,
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(20, 10),
            },
            screen,
            &mut dmg,
        );
        assert!(act.is_none() && pev.is_none());
        let (_, act, pev) = dispatch_input_ext(
            &mut t,
            &mut focus,
            &mut pointer,
            RawInput::PointerMove {
                id: PointerId(1),
                pos: Point::new(20, 12),
            },
            screen,
            &mut dmg,
        );
        assert!(act.is_none() && pev.is_none());
        let (_, act, pev) = dispatch_input_ext(
            &mut t,
            &mut focus,
            &mut pointer,
            RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(20, 12),
            },
            screen,
            &mut dmg,
        );
        assert!(pev.is_none());
        assert_eq!(
            act,
            Some(UiAction {
                key: Key(10),
                kind: ActionKind::Activate
            })
        );

        // Vertical drag >= threshold promotes to CustomPointer with preserved delta and no Activate.
        let (_, _, pev) = dispatch_input_ext(
            &mut t,
            &mut focus,
            &mut pointer,
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(20, 10),
            },
            screen,
            &mut dmg,
        );
        assert!(pev.is_none());
        let (_, act, pev) = dispatch_input_ext(
            &mut t,
            &mut focus,
            &mut pointer,
            RawInput::PointerMove {
                id: PointerId(1),
                pos: Point::new(20, 22),
            },
            screen,
            &mut dmg,
        );
        assert!(act.is_none());
        let down = pev.expect("crossing vertical threshold must emit PointerPhase::Down");
        assert_eq!(down.0, Key(10));
        assert_eq!(down.1.phase, PointerPhase::Down);
        assert_eq!(down.1.delta, Point::new(0, 12));

        let (_, act, pev) = dispatch_input_ext(
            &mut t,
            &mut focus,
            &mut pointer,
            RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(20, 30),
            },
            screen,
            &mut dmg,
        );
        assert!(act.is_none(), "drag release must not emit Activate");
        let up = pev.expect("drag release must emit PointerPhase::Up");
        assert_eq!(up.0, Key(10));
        assert_eq!(up.1.phase, PointerPhase::Up);
        assert_eq!(up.1.delta, Point::new(0, 20));
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn light_dismiss_panel_interior_absorbs_click_while_scrim_dismisses() {
        use embedded_graphics_core::pixelcolor::RgbColor;

        use crate::focus::{CaptureKind, dispatch_input_ext};
        use crate::geometry::Rgb565;
        use crate::input::UiAction;
        use crate::view::{Align, Justify, OverlayPolicy, TextRef};

        let screen = Rect::new(0, 0, 240, 240);
        let mut draft = DraftTree::new();
        let mut pools = ScenePools::new();
        let mut dmg = DamageSet::new();
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            vb.root(
                Key(1),
                crate::props::Props::new()
                    .width(Length::Fill(1))
                    .height(Length::Fill(1)),
                |ui| {
                    ui.overlay(
                        Key(99),
                        OverlayPolicy::LightDismiss,
                        NodeProps {
                            width: Length::Fill(1),
                            height: Length::Fill(1),
                            justify: Justify::End,
                            align_cross: Align::Stretch,
                            overlay_color: Rgb565::BLACK,
                            overlay_alpha: 6,
                            ..NodeProps::new()
                        },
                        |ov| {
                            ov.column(
                                Key(100),
                                crate::props::Props::new()
                                    .width(Length::Fill(1))
                                    .height(Length::Px(100))
                                    .bg(Rgb565::WHITE),
                                |panel| {
                                    panel.label(
                                        Key(101),
                                        crate::props::Props::new()
                                            .width(Length::Fill(1))
                                            .height(Length::Px(30))
                                            .text(TextRef::Static("Sheet heading"))
                                            .fg(Rgb565::BLACK),
                                    )
                                },
                            )
                        },
                    )
                },
            )
            .unwrap();
            vb.finish().unwrap();
        }
        let mut t = reconcile_fresh(&draft, &mut pools, screen);
        let mut focus = FocusState::new();
        let mut pointer = PointerState::new();

        // Tap inert Label inside filled modal panel -> absorbed, NO ScrimDismiss.
        let (c1, a1, _) = dispatch_input_ext(
            &mut t,
            &mut focus,
            &mut pointer,
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(60, 150),
            },
            screen,
            &mut dmg,
        );
        assert!(c1 && a1.is_none());
        assert_eq!(pointer.capture, CaptureKind::None);
        let (c2, a2, _) = dispatch_input_ext(
            &mut t,
            &mut focus,
            &mut pointer,
            RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(60, 150),
            },
            screen,
            &mut dmg,
        );
        assert!(!c2 && a2.is_none());
        assert_eq!(pointer.capture, CaptureKind::None);
        assert!(pointer.active_id().is_none());

        // Tap on the dimmed backdrop above the panel -> ScrimDismiss fires ActionKind::Dismiss.
        let (c3, a3, _) = dispatch_input_ext(
            &mut t,
            &mut focus,
            &mut pointer,
            RawInput::PointerDown {
                id: PointerId(1),
                pos: Point::new(60, 30),
            },
            screen,
            &mut dmg,
        );
        assert!(c3 && a3.is_none());
        let (c4, a4, _) = dispatch_input_ext(
            &mut t,
            &mut focus,
            &mut pointer,
            RawInput::PointerUp {
                id: PointerId(1),
                pos: Point::new(60, 30),
            },
            screen,
            &mut dmg,
        );
        assert!(c4);
        assert_eq!(
            a4,
            Some(UiAction {
                key: Key(99),
                kind: ActionKind::Dismiss
            })
        );
    }

    #[test]
    fn tab_bar_defaults_group_scope_and_custom_press_feedback_applies_without_bg() {
        use crate::geometry::Rgb565;
        use crate::paint::{CommandList, PaintCmd, PaintFocusInfo, emit_commands};
        use crate::view::{FocusScope, PressFeedback, TabLayout};

        let screen = Rect::new(0, 0, 200, 100);
        let mut draft = DraftTree::new();
        let mut pools = ScenePools::new();
        {
            let mut vb = ViewBuilder::new(&mut draft, &mut pools);
            vb.root(
                Key(1),
                crate::props::Props::new().bg(Rgb565::new(0, 0, 0)),
                |ui| {
                    ui.tab_bar(
                        Key(2),
                        TabLayout::Scroll,
                        NodeProps::new().size(Length::Px(120), Length::Px(28)),
                        |bar| {
                            bar.leaf(
                                Key(3),
                                NodeKind::Tab,
                                NodeProps::new().size(Length::Px(40), Length::Px(24)),
                            )
                        },
                    )?;
                    let mut custom_props = NodeProps::new()
                        .size(Length::Px(40), Length::Px(24))
                        .clickable(true)
                        .accent(Rgb565::new(31, 0, 0));
                    custom_props.press_feedback = PressFeedback::AccentTint(8);
                    ui.custom_container(Key(4), custom_props, |_| Ok(()))
                },
            )
            .unwrap();
            vb.finish().unwrap();
        }
        let mut tree = RetainedTree::new();
        let mut anims = AnimPool::new();
        let mut dmg = DamageSet::new();
        reconcile_into(
            &draft,
            &RetainedTree::new(),
            &mut tree,
            screen,
            &FixedMeasurer,
            &mut anims,
            None,
            None,
            InstantMs(0),
            &mut dmg,
        )
        .unwrap();

        let bar = tree.node_by_key(Key(2)).unwrap();
        assert_eq!(bar.props.focus_scope(), FocusScope::GroupImmediateWrap);

        let custom_slot = usize::from(tree.find_slot_by_key(Key(4)).unwrap());
        tree.nodes[custom_slot].pressed = true;
        let custom_rect = tree.nodes[custom_slot].layout_rect;
        let mut cmds = CommandList::new();
        emit_commands(&tree, &anims, PaintFocusInfo::EMPTY, screen, &mut cmds).unwrap();
        assert!(cmds.as_slice().iter().any(|cmd| matches!(
            cmd,
            PaintCmd::FillRect { rect, color, .. }
                if *rect == custom_rect && *color != Rgb565::new(0, 0, 0)
        )));
    }
}
