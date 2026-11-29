#![cfg(all(feature = "desktop", feature = "layer-pool", feature = "enhanced"))]

use liuli::core::layer_memory::{BlockLayout, LayerMemory};
use liuli::prelude::*;
use liuli::storage::MemoryPlan;
use liuli_sim::screen::MemoryScreen;
use liuli_widget_demo::showcase::showcase_fonts;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Calls;
thread_local! {static COUNT: Cell<Option<usize>> = const {Cell::new(None)};}
fn allocation() {
    COUNT.with(|n| n.set(n.get().map(|v| v + 1)));
}
unsafe impl GlobalAlloc for Calls {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        allocation();
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        allocation();
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        allocation();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: Calls = Calls;

struct ResizingLayer;
impl App for ResizingLayer {
    type Model = u16;
    type Msg = u16;
    fn update(m: &mut u16, width: u16, _: InstantMs) -> Change {
        *m = width;
        Change::View
    }
    fn on_action(_: &u16, _: UiAction) -> Option<u16> {
        None
    }
    fn view(width: &u16) -> impl Scene {
        layout(
            Key(1),
            NodeProps::new().bg(Rgb565::new(3, 5, 6)),
            move |root| {
                root.button(
                    Key(2),
                    NodeProps::new()
                        .size(Length::Px(u32::from(*width)), Length::Px(19))
                        .bg(Rgb565::new(20, 40, 30)),
                )?;
                root.decorate(
                    Key(2),
                    SurfaceStyle::FLAT
                        .with_layer(Layer::OPAQUE.with_opacity(9).with_backdrop_radius(2)),
                )
            },
        )
    }
}
fn allocations(memory: LayerMemory) -> usize {
    let mut storage = Storage::new();
    storage.configure_layer_memory(memory).unwrap();
    let mut screen = MemoryScreen::new(64, 24);
    let mut scratch = [0; 64 * 8];
    let mut engine = Engine::<ResizingLayer>::new_in_place_with_fonts(
        &mut storage,
        19,
        showcase_fonts().unwrap(),
        Rect::new(0, 0, 64, 24),
        InstantMs(0),
    )
    .unwrap();
    engine.set_band_height(8);
    engine.present_sync(&mut screen, &mut scratch).unwrap();
    COUNT.set(Some(0));
    for time in 1..65 {
        engine
            .try_message(21 + (time % 7) as u16 * 2, InstantMs(time), false)
            .unwrap();
        engine.present_sync(&mut screen, &mut scratch).unwrap();
    }
    COUNT.replace(None).unwrap()
}
#[test]
fn resizing_filtered_surfaces_uses_no_heap_calls_after_pool_setup() {
    let layout = BlockLayout::from_byte_budgets(128, 32 * 1024, 8 * 1024).unwrap();
    assert_eq!(allocations(LayerMemory::blocks(layout).unwrap()), 0);
    assert!(allocations(LayerMemory::contiguous(40 * 1024)) > 0);
}
#[test]
fn whole_plan_rejects_one_missing_byte_and_binds_to_one_engine_at_a_time() {
    let memory =
        LayerMemory::blocks(BlockLayout::from_byte_budgets(128, 4096, 1024).unwrap()).unwrap();
    let mut plan = MemoryPlan {
        total_bytes: usize::MAX,
        display_bytes: 3072,
        scratch_bytes: 512,
        cache_bytes: 256,
    };
    let full = plan.footprint(&memory).unwrap();
    assert_eq!(full.layer_pixel_bytes, 5120);
    assert_eq!(
        full.total_bytes,
        full.storage_bytes
            + full.layer_slots_bytes
            + full.layer_metadata_bytes
            + 5120
            + 3072
            + 512
            + 256
    );
    let layout = BlockLayout::from_byte_budgets(128, 4096, 1024).unwrap();
    let (pixels, metadata) = layout.required_bytes().unwrap();
    assert_eq!(
        (pixels, metadata),
        (full.layer_pixel_bytes, full.layer_metadata_bytes)
    );
    let mut under = Storage::new();
    COUNT.set(Some(0));
    let rejection = under.configure_blocks(
        MemoryPlan {
            total_bytes: full.total_bytes - 1,
            ..plan
        },
        layout,
    );
    let calls = COUNT.replace(None).unwrap();
    assert!(rejection.is_err());
    assert_eq!(calls, 0);
    let mut first = Storage::new();
    plan.total_bytes = full.total_bytes - 1;
    assert!(first.configure_memory(plan, memory.clone()).is_err());
    plan.total_bytes += 1;
    assert_eq!(first.configure_memory(plan, memory.clone()).unwrap(), full);
    let mut second = Storage::new();
    assert!(second.configure_layer_memory(memory.clone()).is_err());
    drop(first);
    second.configure_layer_memory(memory).unwrap();
}
