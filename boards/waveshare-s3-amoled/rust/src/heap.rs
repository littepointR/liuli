use core::alloc::{GlobalAlloc, Layout};

unsafe extern "C" {
    fn board_alloc(size: usize, alignment: usize) -> *mut u8;
    fn board_free(ptr: *mut u8);
}
struct Psram;
// ESP-IDF heap_caps_aligned_alloc honors the supplied alignment and supports
// concurrent callers. All live allocations belong to this allocator.
unsafe impl GlobalAlloc for Psram {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { board_alloc(layout.size().max(1), layout.align().max(4)) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, _: Layout) {
        unsafe { board_free(ptr) }
    }
}
#[global_allocator]
static ALLOCATOR: Psram = Psram;
