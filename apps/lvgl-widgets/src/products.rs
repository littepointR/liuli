use crate::Presentation;
use liuli::prelude::*;
use liuli_widgets::ThemedUi;

/// The five stock-keeping units displayed by the sample clothing shop.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Sku {
    ExtraSmall,
    Small,
    Medium,
    Large,
    ExtraLarge,
}
#[derive(Clone, Copy)]
pub struct Product {
    pub sku: Sku,
    pub name: &'static str,
    pub category: &'static str,
    pub price: &'static str,
}
impl Product {
    const fn shirt(sku: Sku, price: &'static str) -> Self {
        Self {
            sku,
            name: "Blue T-shirt",
            category: "Clothes",
            price,
        }
    }
}
pub const CATALOG: [Product; 5] = [
    Product::shirt(Sku::ExtraSmall, "$722"),
    Product::shirt(Sku::Small, "$411"),
    Product::shirt(Sku::Medium, "$917"),
    Product::shirt(Sku::Large, "$64"),
    Product::shirt(Sku::ExtraLarge, "$805"),
];

const SHOP_ROW: GridTemplate = GridTemplate {
    columns: &[GridTrack::Px(44), GridTrack::Fr(1), GridTrack::Content],
    rows: &[GridTrack::Content; 2],
    cells: &[
        GridCell::new(0, 0, 1, 2),
        GridCell::new(1, 0, 1, 1),
        GridCell::new(1, 1, 1, 1),
        GridCell::new(2, 0, 1, 2),
    ],
};
const COMPACT_PRODUCT: GridTemplate = GridTemplate {
    columns: &[GridTrack::Px(44), GridTrack::Fr(1)],
    rows: &[GridTrack::Content; 3],
    cells: &[
        GridCell::new(0, 0, 1, 2),
        GridCell::new(1, 0, 1, 1),
        GridCell::new(1, 1, 1, 1),
        GridCell::new(0, 2, 2, 1),
    ],
};

const WIDE_PRODUCT: GridBreakpoint = GridBreakpoint {
    min_width: 288,
    template: &SHOP_ROW,
};
const WIDE_LARGE_PRODUCT: GridBreakpoint = GridBreakpoint {
    min_width: 508,
    template: &SHOP_ROW,
};

/// Insert keyed rows into the shop shelf. Each SKU can appear once, in any order.
#[liuli::page_widget(::liuli_widgets::ThemedUi, name = ProductRows)]
pub fn product_rows(
    ui: &mut ThemedUi<'_, '_, '_>,
    products: &[Product],
    presentation: Presentation,
) -> Result<(), BuildError> {
    let t = ui.theme();
    let locale = presentation.locale;
    let breakpoint = if presentation.large_text {
        &WIDE_LARGE_PRODUCT
    } else {
        &WIDE_PRODUCT
    };
    let sample = |i: usize| {
        let stock = CATALOG[i];
        products
            .iter()
            .find(|p| p.sku == stock.sku)
            .copied()
            .unwrap_or(stock)
    };
    let label = |style: NodeProps, text| {
        style
            .text(locale.text(text).into())
            .height(Length::Content)
            .wrap(WrapMode::Word)
            .max_lines(0)
            .ellipsis(EllipsisMode::None)
    };
    page! { children(ui.raw()) {
        for product in products.iter().copied() bounded(CATALOG.len(), sample) {
            Grid(Key(300 + product.sku as u32)) {
                tracks: &COMPACT_PRODUCT; breakpoint: breakpoint;
                width: Fill; height: Content; align_cross: Align::Stretch; gap: 6; monochrome: t.is_monochrome();
                let n = product.sku as u32;
                Custom(Key(310 + n)) { width: Fill; height: Px(38); monochrome: t.is_monochrome(); }
                Label(Key(320 + n)) { props: label(t.paragraph(), product.name); }
                Label(Key(330 + n)) { props: label(t.caption(), product.category); }
                Label(Key(340 + n)) { props: label(t.paragraph(), product.price); }
            }
        }
    }}
}
