//! A separate temperature dial consumer uses only the public SDK.
use liuli::{core::bitmap::Bitmap, prelude::*};
use liuli_sim::session::AppSession;
use liuli_widgets::radial::{DialFace, RadialScale};

static SOURCE: Bitmap = Bitmap::new(4, 1, &[0x07e0, 0xf800, 0xf800, 0xffff]).unwrap();
static NEEDLE: Bitmap = SOURCE.around_pivot(0, 0).unwrap();
const SCALE: RadialScale = RadialScale {
    min: -30,
    max: 30,
    start_deg: -90,
    sweep_deg: 180,
};
struct Thermostat;
impl App for Thermostat {
    type Model = i16;
    type ViewState = ();
    type Msg = i16;
    fn view(m: &i16) -> impl Scene {
        layout(
            Key(1),
            Props::new()
                .width(Length::Fill(1))
                .height(Length::Fill(1))
                .bg(Rgb565::new(0, 0, 0)),
            move |root| {
                root.custom(
                    Key(2),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Fill(1))
                        .value(*m),
                )
            },
        )
    }
    fn on_action(_: &i16, _: UiAction) -> Option<i16> {
        None
    }
    fn update(m: &mut i16, value: i16, _: InstantMs) -> Change {
        *m = value;
        Change::View
    }
    fn paint_model(
        m: &i16,
        _: Key,
        _: &StoredProps,
        c: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        let face = DialFace::fit(c.size(), 0);
        let white = Rgb565::new(31, 63, 31);
        SCALE.arc(face.inset(3), -30, 0, 3, white, c)?;
        SCALE.ticks(face.inset(2), 7, 3, white, c)?;
        let needle = DialFace {
            center: face.center,
            radius: ((NEEDLE.width() - 1) / 2),
        };
        needle.needle(&NEEDLE, SCALE.angle(*m), c)
    }
}

#[test]
fn off_centre_temperature_pointer_stays_on_its_source_texel_and_clears_old_tip() {
    let even = DialFace::fit(Size::new(32, 32), 0);
    assert!(even.point(0).x < 32 && even.point(90).y < 32);
    assert!(SOURCE.around_pivot(4, 0).is_none());
    let r = u32::from(NEEDLE.width() / 2);
    let side = u32::from(NEEDLE.width());
    for (angle, dx, dy) in [(0u8, 3, 0), (64, 0, 3), (128, -3, 0), (192, 0, -3)] {
        assert_eq!(NEEDLE.sample(r, r, side, side, angle), Some(0x07e0));
        assert_eq!(
            NEEDLE.sample(
                (r as i32 + dx) as u32,
                (r as i32 + dy) as u32,
                side,
                side,
                angle
            ),
            Some(0xffff)
        );
        assert_eq!(NEEDLE.sample(0, 0, side, side, angle), None);
    }
    assert_eq!(
        [SCALE.angle(-100), SCALE.angle(0), SCALE.angle(100)],
        [-90, 0, 90]
    );
    let mut storage = Box::new(Storage::new());
    let font = FontSet::single(Lf4Font::from_bytes(include_bytes!("../assets/body.lf4")).unwrap());
    let mut app = AppSession::<Thermostat>::new(
        &mut storage,
        -30,
        font,
        Size::new(41, 41),
        InstantMs(0),
        true,
    )
    .unwrap();
    let at =
        |app: &AppSession<'_, '_, Thermostat>, x: usize, y: usize| app.screen().words()[y * 41 + x];
    assert_eq!(at(&app, 20, 17), 0xffff);
    app.message(InstantMs(16), 0, true).unwrap();
    assert_eq!(at(&app, 20, 20), 0x07e0);
    assert_eq!(at(&app, 20, 17), 0);
    assert_eq!(at(&app, 23, 20), 0xffff);
    app.message(InstantMs(32), 30, true).unwrap();
    assert_eq!(at(&app, 20, 23), 0xffff);
}

#[test]
fn rotation_keeps_alpha_mask_coverage_and_transparent_margin() {
    let bytes = b"L565\x02\x08\x03\x00\x01\x00\x00\x00\x87\x0f";
    let image = Bitmap::from_asset(bytes).unwrap();
    let view = image.around_pivot(1, 0).unwrap();
    let center = usize::from(view.width() / 2);
    assert!(view.is_alpha_mask());
    assert_eq!(view.sample_alpha(center, center), Some(8));
    assert_eq!(view.sample_alpha(center - 1, center), Some(7));
    assert_eq!(view.sample_alpha(center + 1, center), Some(15));
    assert_eq!(view.sample_alpha(0, 0), Some(0));
}
