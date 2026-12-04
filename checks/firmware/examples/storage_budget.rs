use core::mem::size_of;
use liuli_settings::PREVIEW_BAND_PIXELS;

use liuli::core::node::{RetainedNode, RetainedTree};
use liuli::core::paint::{CommandList, PaintCmd};
use liuli::core::view::DraftTree;
use liuli::prelude::*;

fn main() {
    let storage_sz = size_of::<Storage>();
    let dma_bands_sz = 2 * PREVIEW_BAND_PIXELS * size_of::<u16>();
    let total_core = storage_sz + dma_bands_sz;

    println!(
        "size_of(Storage)={} B, size_of(RetainedTree)={} B, size_of(RetainedNode)={} B, size_of(DraftTree)={} B, size_of(CommandList)={} B, size_of(PaintCmd)={} B, 2xDMA={} B, total={} B",
        storage_sz,
        size_of::<RetainedTree>(),
        size_of::<RetainedNode>(),
        size_of::<DraftTree>(),
        size_of::<CommandList>(),
        size_of::<PaintCmd>(),
        dma_bands_sz,
        total_core
    );

    assert!(size_of::<PaintCmd>() <= 48);
    #[cfg(target_pointer_width = "64")]
    {
        assert!(size_of::<RetainedNode>() <= 232);
        assert!(storage_sz <= 73_120);
    }
    assert!(
        total_core <= 128 * 1024,
        "Storage + 2 DMA bands ({total_core} B) exceeded 128 KiB!"
    );
}
