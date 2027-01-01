//! Static Switch builds use devkitPro newlib for storage and termination.
//! All codec logic and the public C ABI are shared with the host build.
use core::alloc::{GlobalAlloc, Layout};
use core::panic::PanicInfo;

extern "C" {
    fn memalign(alignment: usize, size: usize) -> *mut u8;
    fn free(ptr: *mut u8);
    fn abort() -> !;
}

struct Newlib;

// SAFETY: newlib memalign returns null or storage compatible with free.
// Layout requires a nonzero size and a power-of-two alignment. Round small
// alignments up to the platform pointer size without reducing larger ones.
unsafe impl GlobalAlloc for Newlib {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { memalign(layout.align().max(core::mem::size_of::<usize>()), layout.size()) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, _: Layout) {
        unsafe { free(ptr) }
    }
}

#[global_allocator]
static ALLOCATOR: Newlib = Newlib;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    // Never unwind through C. Decode errors use the ordinary RCC status codes.
    unsafe { abort() }
}
