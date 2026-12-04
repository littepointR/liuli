use liuli::prelude::*;
use liuli_widgets::{CalendarDate, CalendarParts, CalendarState};

fn rect_center(r: Rect) -> Point {
    Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32)
}

#[test]
fn calendar_parts_hit_and_actions_match_in_ltr_and_rtl() {
    for rtl in [false, true] {
        for size in [Size::new(210, 168), Size::new(128, 56)] {
            let parts = PartMap::<46>::resolve(&CalendarParts, size, rtl);
            assert_eq!(parts.len(), 46);

            // Prev arrow: click at center and edges of resolved PREV rect.
            let prev_rect = parts.rect(CalendarParts::PREV).expect("prev rect");
            assert!(!prev_rect.is_empty());
            for pt in [
                rect_center(prev_rect),
                Point::new(prev_rect.x, prev_rect.y),
                Point::new(
                    prev_rect.x + prev_rect.w as i32 - 1,
                    prev_rect.y + prev_rect.h as i32 - 1,
                ),
            ] {
                assert_eq!(parts.hit(pt), Some(CalendarParts::PREV));
                assert_eq!(
                    CalendarParts.hit_part(size, rtl, pt),
                    Some(CalendarParts::PREV)
                );
                let mut cal = CalendarState::new(CalendarDate::new(2026, 11, 15)).with_rtl(rtl);
                assert!(cal.on_pointer(
                    size,
                    PointerEvent::new(PointerPhase::Down, pt, Point::zero(), size)
                ));
                assert_eq!(cal.view_year, 2026);
                assert_eq!(cal.view_month, 10);
            }

            // Next arrow: click at center and edges of resolved NEXT rect.
            let next_rect = parts.rect(CalendarParts::NEXT).expect("next rect");
            assert!(!next_rect.is_empty());
            for pt in [
                rect_center(next_rect),
                Point::new(next_rect.x, next_rect.y),
                Point::new(
                    next_rect.x + next_rect.w as i32 - 1,
                    next_rect.y + next_rect.h as i32 - 1,
                ),
            ] {
                assert_eq!(parts.hit(pt), Some(CalendarParts::NEXT));
                assert_eq!(
                    CalendarParts.hit_part(size, rtl, pt),
                    Some(CalendarParts::NEXT)
                );
                let mut cal = CalendarState::new(CalendarDate::new(2026, 11, 15)).with_rtl(rtl);
                assert!(cal.on_pointer(
                    size,
                    PointerEvent::new(PointerPhase::Down, pt, Point::zero(), size)
                ));
                assert_eq!(cal.view_year, 2026);
                assert_eq!(cal.view_month, 12);
            }

            // Header title and weekday band hit their respective non-actionable parts.
            let header_rect = parts.rect(CalendarParts::HEADER).expect("header rect");
            let header_mid = rect_center(header_rect);
            assert_eq!(parts.hit(header_mid), Some(CalendarParts::HEADER));
            let mut cal_hdr = CalendarState::new(CalendarDate::new(2026, 11, 15)).with_rtl(rtl);
            assert!(!cal_hdr.on_pointer(
                size,
                PointerEvent::new(PointerPhase::Down, header_mid, Point::zero(), size)
            ));
            assert_eq!(cal_hdr.view_month, 11);

            let weekday_rect = parts
                .rect(CalendarParts::WEEKDAY_BAND)
                .expect("weekday rect");
            if !weekday_rect.is_empty() {
                let wd_mid = rect_center(weekday_rect);
                assert_eq!(parts.hit(wd_mid), Some(CalendarParts::WEEKDAY_BAND));
                assert!(!cal_hdr.on_pointer(
                    size,
                    PointerEvent::new(PointerPhase::Down, wd_mid, Point::zero(), size)
                ));
            }

            // Every day cell in the 42-slot grid hits its exact part and selects the expected date.
            let base = CalendarState::new(CalendarDate::new(2026, 11, 15)).with_rtl(rtl);
            let first = CalendarDate::new(base.view_year, base.view_month, 1);
            let lead = first.weekday_mon0() as usize; // monday_first == true by default
            let dim = CalendarDate::days_in_month(base.view_year, base.view_month) as usize;

            for slot in 0..42u8 {
                let cell_id = CalendarParts::day_cell(slot);
                let cell_rect = parts.rect(cell_id).expect("day cell rect");
                assert_eq!(CalendarParts.part_rect(size, rtl, cell_id), Some(cell_rect));
                let center = rect_center(cell_rect);
                assert_eq!(parts.hit(center), Some(cell_id));

                let mut cal = base;
                let changed = cal.on_pointer(
                    size,
                    PointerEvent::new(PointerPhase::Down, center, Point::zero(), size),
                );
                let idx = usize::from(slot);
                if idx >= lead && idx < lead + dim {
                    let expected_day = (idx - lead + 1) as u8;
                    assert!(
                        changed,
                        "valid day slot {slot} should select day {expected_day}"
                    );
                    assert_eq!(cal.selected, CalendarDate::new(2026, 11, expected_day));
                } else {
                    assert!(!changed, "out-of-month slot {slot} must be ignored");
                }
            }
        }
    }
}

#[test]
fn part_slots_reverse_hit_and_intrinsic_height_work() {
    let mut buf = [PartRect::ZERO; 3];
    let mut slots = PartSlots::new(&mut buf);
    assert!(slots.push(PartId(1), Rect::new(0, 0, 40, 40)));
    assert!(slots.push(PartId(2), Rect::new(10, 10, 20, 20)));
    assert!(slots.push(PartId(3), Rect::new(30, 30, 10, 10)));
    assert!(!slots.push(PartId(4), Rect::new(0, 0, 5, 5)));
    assert_eq!(slots.len(), 3);
    assert_eq!(slots.hit(Point::new(15, 15)), Some(PartId(2)));
    assert_eq!(slots.hit(Point::new(35, 35)), Some(PartId(3)));
    assert_eq!(slots.hit(Point::new(5, 5)), Some(PartId(1)));
    assert_eq!(slots.rect(PartId(2)), Some(Rect::new(10, 10, 20, 20)));

    fn dummy_measure(
        _: &StoredProps,
        _: PartMetrics,
        _: FontId,
        avail: Size,
        _: &dyn liuli::core::layout::TextMeasurer,
    ) -> Size {
        avail
    }
    fn dummy_layout(_: &StoredProps, _: &[Size], avail: Size, _: &mut [Rect]) -> Size {
        avail
    }
    fn dummy_paint(
        _: &StoredProps,
        _: PaintState,
        _: &mut WidgetCanvas<'_>,
    ) -> Result<PaintOverride, BuildError> {
        Ok(PaintOverride::Handled)
    }
    fn dummy_pointer(_: &StoredProps, _: PointerEvent) -> Option<ActionKind> {
        Some(ActionKind::Activate)
    }
    let behavior = WidgetBehavior::EMPTY
        .with_measure(dummy_measure)
        .with_layout(dummy_layout)
        .with_paint(dummy_paint)
        .with_on_pointer(dummy_pointer);
    assert!(behavior.measure.is_some());
    assert!(behavior.layout.is_some());
    assert!(behavior.paint.is_some());
    assert!(behavior.on_pointer.is_some());

    let font = Lf4Font::from_bytes(include_bytes!("assets/settings.lf4")).unwrap();
    let fonts = FontSet::single(font);
    let expected = fonts.line_height(FontId::Body16) * 3 + 8;
    assert_eq!(
        intrinsic_text_height(&fonts, FontId::Body16, 3, 8),
        expected
    );
}
