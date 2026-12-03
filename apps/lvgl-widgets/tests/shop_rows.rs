use liuli::prelude::*;
use liuli_lvgl_widgets::{
    Model, Page, Presentation, WidgetsApp, fonts,
    products::{CATALOG, Product, product_rows},
};
use liuli_sim::session::AppSession;
use liuli_widgets::{Theme, ThemedUi};

static STOCK: [Product; 2] = [
    Product {
        name: "Indigo organic cotton shirt with extra-long sleeves",
        price: "USD 1,234.50",
        ..CATALOG[0]
    },
    CATALOG[1],
];
static REORDERED: [Product; 2] = [STOCK[1], STOCK[0]];

// This catalogue is mounted alongside other content in a wide desktop window.
struct Shelf;
impl App for Shelf {
    type Model = u32;
    type Msg = u32;
    fn on_action(_: &u32, _: UiAction) -> Option<u32> {
        None
    }
    fn update(m: &mut u32, width: u32, _: InstantMs) -> Change {
        *m = width;
        Change::View
    }
    fn view(width: &u32) -> impl Scene {
        layout(Key(1), NodeProps::new(), move |ui| {
            ui.column(
                Key(2),
                NodeProps::new().width(Length::Px(*width)),
                |children| {
                    product_rows(
                        &mut ThemedUi::new(children, Theme::LIGHT),
                        &STOCK,
                        Presentation::default(),
                    )
                },
            )
        })
    }
}
#[test]
fn narrow_shelf_in_wide_window_moves_price_below_description() {
    let mut storage = Box::new(Storage::new());
    let mut s = AppSession::<Shelf>::new(
        &mut storage,
        287,
        fonts(),
        Size::new(800, 480),
        InstantMs(0),
        true,
    )
    .unwrap();
    for (t, width) in [(1, 287), (2, 288), (3, 289), (4, 180)] {
        s.message(InstantMs(t), width, true).unwrap();
        let rect = |key| {
            s.engine()
                .active_tree()
                .node_by_key(Key(key))
                .unwrap()
                .layout_rect
        };
        let (row, name, category, price) = (rect(300), rect(320), rect(330), rect(340));
        assert_eq!(row.w, width);
        assert!(!name.is_empty() && !price.is_empty());
        assert!(name.intersect(price).is_empty() && category.intersect(price).is_empty());
        assert_eq!(row.intersect(price), price);
        assert_eq!(row.intersect(name), name);
        if width < 288 {
            assert_eq!(price.x, row.x);
            assert!(i64::from(price.y) >= category.bottom64());
        } else {
            assert_eq!(price.y, name.y);
            assert!(i64::from(price.x) >= name.right64());
        }
        assert_eq!(s.node_text(Key(320)), Some(STOCK[0].name));
        assert_eq!(s.node_text(Key(340)), Some(STOCK[0].price));
    }
}

#[test]
fn raw_shop_visits_shelf_before_and_after_a_catalogue_reorder() {
    for size in [Size::new(240, 536), Size::new(800, 480)] {
        let mut storage = Box::new(Storage::new());
        let mut model = Model::new(size);
        model.products = &STOCK;
        let mut s =
            AppSession::<WidgetsApp>::new(&mut storage, model, fonts(), size, InstantMs(0), true)
                .unwrap();
        let mut time = InstantMs(0);
        let tap = |s: &mut AppSession<'_, '_, WidgetsApp>, t: &mut InstantMs, key| {
            let r = s
                .engine()
                .active_tree()
                .node_by_key(Key(key))
                .unwrap()
                .visible_rect;
            assert!(!r.is_empty());
            let pos = Point::new(r.x + (r.w / 2) as i32, r.y + (r.h / 2) as i32);
            for input in [
                RawInput::PointerDown {
                    id: PointerId(0),
                    pos,
                },
                RawInput::PointerUp {
                    id: PointerId(0),
                    pos,
                },
            ] {
                t.0 += 16;
                s.step(*t, Some(input), true).unwrap();
            }
        };
        tap(&mut s, &mut time, 12);
        assert_eq!(s.engine().model().page, Page::Shop);
        let tree = s.engine().active_tree();
        let sku_slot = tree.find_slot_by_key(Key(300)).unwrap();
        let sku_id = tree.nodes[usize::from(sku_slot)].id(sku_slot);
        assert!(
            tree.node_by_key(Key(300)).unwrap().layout_rect.y
                < tree.node_by_key(Key(301)).unwrap().layout_rect.y
        );
        s.engine_mut().try_model_mut().unwrap().products = &REORDERED;
        tap(&mut s, &mut time, 13); // Open the palette and rebuild the current Shop.
        tap(&mut s, &mut time, 13);
        let tree = s.engine().active_tree();
        let slot = tree.find_slot_by_key(Key(300)).unwrap();
        assert_eq!(tree.nodes[usize::from(slot)].id(slot), sku_id);
        assert!(
            tree.node_by_key(Key(300)).unwrap().layout_rect.y
                > tree.node_by_key(Key(301)).unwrap().layout_rect.y
        );
        for (name, price, item) in [(320, 340, STOCK[0]), (321, 341, STOCK[1])] {
            assert_eq!(s.node_text(Key(name)), Some(item.name));
            assert_eq!(s.node_text(Key(price)), Some(item.price));
        }
        // Scroll the reordered price into the viewport using actual wheel events.
        for _ in 0..16 {
            let n = s.engine().active_tree().node_by_key(Key(340)).unwrap();
            if n.visible_rect == n.layout_rect && !n.visible_rect.is_empty() {
                break;
            }
            time.0 += 16;
            s.step(
                time,
                Some(RawInput::PointerWheel {
                    pos: Point::new(12, size.height as i32 - 18),
                    delta: Point::new(0, 45),
                }),
                true,
            )
            .unwrap();
        }
        let n = s.engine().active_tree().node_by_key(Key(340)).unwrap();
        assert!(!n.visible_rect.is_empty());
        assert_eq!(n.visible_rect, n.layout_rect);
    }
}
