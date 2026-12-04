#![cfg(feature = "interactive-overlays")]
use liuli::prelude::*;
use liuli_sim::session::AppSession;
use liuli_widgets::{
    CalendarDate, CalendarState, Theme, ThemedUi,
    date_field::{DateField, DateFieldEvent, DateFieldLabels},
};

const FIELD: Key = Key(32);
const LABELS: DateFieldLabels<'static> = DateFieldLabels {
    previous_year: "Prev",
    next_year: "Next",
    cancel: "Cancel",
    confirm: "Book",
};
struct Booking {
    date: DateField,
    commits: usize,
}
struct BookingApp;
#[derive(Clone, Copy)]
enum Msg {
    Action(UiAction),
    Pointer(Key, PointerEvent),
}
impl App for BookingApp {
    type Model = Booking;
    type ViewState = ();
    type Msg = Msg;
    fn on_action(_: &Booking, a: UiAction) -> Option<Msg> {
        Some(Msg::Action(a))
    }
    fn on_pointer(_: &Booking, k: Key, e: PointerEvent) -> Option<Msg> {
        Some(Msg::Pointer(k, e))
    }
    fn update(m: &mut Booking, msg: Msg, _: InstantMs) -> Change {
        let changed = match msg {
            Msg::Action(a) => match m.date.on_action(a) {
                DateFieldEvent::Committed(_) => {
                    m.commits += 1;
                    true
                }
                DateFieldEvent::Updated | DateFieldEvent::Cancelled => true,
                DateFieldEvent::Unhandled => false,
            },
            Msg::Pointer(k, e) => m.date.on_pointer(k, e),
        };
        if changed {
            Change::View
        } else {
            Change::Unchanged
        }
    }
    fn view(m: &Booking) -> impl Scene {
        layout(Key(1), Props::new(), move |root| {
            m.date.field(&mut ThemedUi::new(root, Theme::LIGHT))?;
            m.date.overlay(root, Theme::LIGHT, &LABELS)
        })
    }
    fn paint_model(
        m: &Booking,
        key: Key,
        p: &StoredProps,
        c: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        if key == m.date.calendar_key() {
            m.date.paint(p, c)
        } else {
            Ok(())
        }
    }
}
fn step(s: &mut AppSession<'_, '_, BookingApp>, t: &mut InstantMs, input: RawInput) {
    t.0 += 18;
    s.step(*t, Some(input), true).unwrap();
}
#[test]
fn rotary_leap_day_is_committed_once_and_cancel_restores_focus_and_value() {
    let before = CalendarDate::new(2024, 2, 28);
    let leap = CalendarDate::new(2024, 2, 29);
    let mut t = InstantMs(0);
    let mut storage = Box::new(Storage::new());
    let model = Booking {
        date: DateField::new(
            FIELD,
            CalendarState::new(before).with_bounds(Some(before), Some(leap)),
        ),
        commits: 0,
    };
    let fonts =
        FontSet::single(Lf4Font::from_bytes(include_bytes!("assets/settings.lf4")).unwrap());
    let mut s = AppSession::<BookingApp>::with_profile(
        &mut storage,
        model,
        fonts,
        Size::new(240, 200),
        t,
        InputProfile::ENCODER,
        true,
    )
    .unwrap();
    for commit in [false, true] {
        assert_eq!(s.engine().focus().focused_key(), Some(FIELD));
        step(&mut s, &mut t, RawInput::Activate);
        assert_eq!(s.engine().model().date.draft(), Some(before));
        assert_eq!(s.engine().focus().focused_key(), Some(FIELD.sub(3)));
        if !s.engine().focus().editing {
            step(&mut s, &mut t, RawInput::Activate);
        }
        step(&mut s, &mut t, RawInput::Adjust(1));
        assert_eq!(s.engine().model().date.draft(), Some(leap));
        step(&mut s, &mut t, RawInput::Adjust(1));
        assert_eq!(s.engine().model().date.draft(), Some(leap));
        assert_eq!(s.engine().model().date.value(), before);
        step(&mut s, &mut t, RawInput::Back);
        if !commit {
            if s.engine().model().date.is_open() {
                step(&mut s, &mut t, RawInput::Back);
            }
        } else {
            assert!(s.engine().model().date.is_open());
            for _ in 0..6 {
                if s.engine().focus().focused_key() == Some(FIELD.sub(8)) {
                    break;
                }
                step(&mut s, &mut t, RawInput::Adjust(1));
            }
            assert_eq!(s.engine().focus().focused_key(), Some(FIELD.sub(8)));
            step(&mut s, &mut t, RawInput::Activate);
        }
        assert!(!s.engine().model().date.is_open());
        assert_eq!(s.engine().model().commits, usize::from(commit));
        assert_eq!(
            s.engine().model().date.value(),
            if commit { leap } else { before }
        );
        assert_eq!(s.engine().focus().focused_key(), Some(FIELD));
    }
    step(&mut s, &mut t, RawInput::Activate);
    assert_eq!(s.engine().model().date.draft(), Some(leap));
    assert_eq!(s.engine().model().commits, 1);
}

#[test]
fn a_browsed_year_supplies_the_calendar_day_for_the_next_adjustment() {
    let original = CalendarDate::new(2023, 2, 28);
    let mut f = DateField::new(
        FIELD,
        CalendarState::new(original)
            .with_bounds(Some(original), Some(CalendarDate::new(2024, 2, 29))),
    );
    let action = |key, kind| UiAction { key, kind };
    assert_eq!(
        f.on_action(action(FIELD, ActionKind::Activate)),
        DateFieldEvent::Updated
    );
    assert_eq!(
        f.on_action(action(FIELD.sub(6), ActionKind::Activate)),
        DateFieldEvent::Updated
    );
    assert_eq!(f.value(), original);
    assert_eq!(
        f.on_action(action(FIELD.sub(3), ActionKind::Adjust(1))),
        DateFieldEvent::Updated
    );
    let leap = CalendarDate::new(2024, 2, 29);
    assert_eq!(f.draft(), Some(leap));
    assert_eq!(
        f.on_action(action(FIELD.sub(8), ActionKind::Activate)),
        DateFieldEvent::Committed(leap)
    );
    assert_eq!(
        f.on_action(action(FIELD.sub(8), ActionKind::Activate)),
        DateFieldEvent::Unhandled
    );
}

#[test]
fn short_screen_reveals_focused_confirmation_for_touch() {
    let mut t = InstantMs(0);
    let mut storage = Box::new(Storage::new());
    let model = Booking {
        date: DateField::new(FIELD, CalendarState::new(CalendarDate::new(2024, 2, 28))),
        commits: 0,
    };
    let fonts =
        FontSet::single(Lf4Font::from_bytes(include_bytes!("assets/settings.lf4")).unwrap());
    let mut s = AppSession::<BookingApp>::with_profile(
        &mut storage,
        model,
        fonts,
        Size::new(128, 64),
        t,
        InputProfile::HYBRID,
        true,
    )
    .unwrap();
    step(&mut s, &mut t, RawInput::Activate);
    assert!(s.engine().model().date.is_open());
    for _ in 0..6 {
        if s.engine().focus().focused_key() == Some(FIELD.sub(8)) {
            break;
        }
        step(&mut s, &mut t, RawInput::Nav(NavDir::Next));
    }
    assert_eq!(s.engine().focus().focused_key(), Some(FIELD.sub(8)));
    let node = s.engine().active_tree().node_by_key(FIELD.sub(8)).unwrap();
    assert_eq!(node.layout_rect.intersect(node.clip_rect), node.layout_rect);
    assert!(
        node.layout_rect.h >= u32::from(Theme::LIGHT.control_height()),
        "confirmation height {:?}",
        node.layout_rect
    );
    let point = Point::new(node.layout_rect.x + 2, node.layout_rect.y + 2);
    step(
        &mut s,
        &mut t,
        RawInput::PointerDown {
            id: PointerId(0),
            pos: point,
        },
    );
    step(
        &mut s,
        &mut t,
        RawInput::PointerUp {
            id: PointerId(0),
            pos: point,
        },
    );
    assert_eq!(s.engine().model().commits, 1);
}

#[test]
fn direct_year_and_month_selection_obeys_bounds_and_commits_only_after_confirmation() {
    const PICKER: Key = Key(200);
    let original = CalendarDate::new(2001, 1, 31);
    let mut storage = Box::new(Storage::new());
    let mut t = InstantMs(0);
    let model = Booking {
        date: DateField::new(
            FIELD,
            CalendarState::new(original).with_bounds(
                Some(CalendarDate::new(2000, 1, 1)),
                Some(CalendarDate::new(2024, 4, 20)),
            ),
        )
        .with_period_picker(PICKER),
        commits: 0,
    };
    let fonts =
        FontSet::single(Lf4Font::from_bytes(include_bytes!("assets/settings.lf4")).unwrap());
    let mut s = AppSession::<BookingApp>::with_profile(
        &mut storage,
        model,
        fonts,
        Size::new(320, 320),
        t,
        InputProfile::HYBRID,
        true,
    )
    .unwrap();
    fn tap(s: &mut AppSession<'_, '_, BookingApp>, t: &mut InstantMs, key: Key) {
        let n = s.engine().active_tree().node_by_key(key).unwrap();
        let r = n.layout_rect.intersect(n.clip_rect);
        assert!(r.w > 0 && r.h > 0);
        let pos = Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32);
        step(
            s,
            t,
            RawInput::PointerDown {
                id: PointerId(0),
                pos,
            },
        );
        step(
            s,
            t,
            RawInput::PointerUp {
                id: PointerId(0),
                pos,
            },
        );
    }
    for confirm in [false, true] {
        tap(&mut s, &mut t, FIELD);
        tap(&mut s, &mut t, PICKER);
        tap(&mut s, &mut t, PICKER.sub(2));
        tap(&mut s, &mut t, PICKER.sub(2));
        assert!(
            s.engine()
                .active_tree()
                .node_by_key(PICKER.sub(2))
                .is_none()
        );
        tap(&mut s, &mut t, PICKER.sub(3)); // 2024
        assert!(
            s.engine()
                .active_tree()
                .node_by_key(PICKER.sub(7))
                .is_none()
        ); // May
        let month = if confirm { 4 } else { 2 };
        tap(&mut s, &mut t, PICKER.sub(2 + month));
        let expected = if confirm {
            CalendarDate::new(2024, 4, 20)
        } else {
            CalendarDate::new(2024, 2, 29)
        };
        assert_eq!(s.engine().model().date.draft(), Some(expected));
        assert_eq!(s.engine().model().date.value(), original);
        tap(&mut s, &mut t, FIELD.sub(if confirm { 8 } else { 7 }));
        assert_eq!(
            s.engine().model().date.value(),
            if confirm { expected } else { original }
        );
        assert_eq!(s.engine().model().commits, usize::from(confirm));
        assert_eq!(s.engine().focus().focused_key(), Some(FIELD));
    }
}
