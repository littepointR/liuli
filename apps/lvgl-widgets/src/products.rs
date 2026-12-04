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
    for product in products {
        let n = product.sku as u32;
        ui.responsive_grid(
            Key(300 + n),
            &COMPACT_PRODUCT,
            breakpoint,
            NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Content)
                .align_cross(Align::Stretch)
                .gap(6),
            |ui| {
                ui.custom(
                    Key(310 + n),
                    NodeProps::new()
                        .width(Length::Fill(1))
                        .height(Length::Px(38)),
                )?;
                let label = |props: NodeProps, value| {
                    props
                        .text(locale.text(value).into())
                        .height(Length::Content)
                        .wrap(WrapMode::Word)
                        .max_lines(0)
                        .ellipsis(EllipsisMode::None)
                };
                ui.raw().leaf(
                    Key(320 + n),
                    NodeKind::Label,
                    label(t.paragraph(), product.name),
                )?;
                ui.raw().leaf(
                    Key(330 + n),
                    NodeKind::Label,
                    label(t.caption(), product.category),
                )?;
                ui.raw().leaf(
                    Key(340 + n),
                    NodeKind::Label,
                    label(t.paragraph(), product.price),
                )
            },
        )?;
    }
    Ok(())
}
