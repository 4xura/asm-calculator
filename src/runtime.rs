//! Release-mode Win32 runtime. The library uses core + alloc. The normal
//! Windows CRT launcher initializes the process and invokes main.
use core::{
    alloc::{GlobalAlloc, Layout},
    ffi::c_char,
    panic::PanicInfo,
};

#[link(name = "ucrt")]
#[link(name = "libvcruntime")]
extern "C" {
    fn _aligned_malloc(bytes: usize, align: usize) -> *mut u8;
    fn _aligned_realloc(p: *mut u8, bytes: usize, align: usize) -> *mut u8;
    fn _aligned_free(p: *mut u8);
    fn abort() -> !;
}

struct WindowsAllocator;
// SAFETY: GlobalAlloc requires nonzero sizes and a power-of-two alignment.
// All three functions use the same CRT allocator and are thread safe.
unsafe impl GlobalAlloc for WindowsAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        _aligned_malloc(layout.size(), layout.align())
    }
    unsafe fn dealloc(&self, p: *mut u8, _layout: Layout) {
        _aligned_free(p)
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        _aligned_realloc(p, new_size, layout.align())
    }
}
#[global_allocator]
static ALLOCATOR: WindowsAllocator = WindowsAllocator;

#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! {
    unsafe { abort() }
}

#[no_mangle]
pub extern "C" fn main(_: i32, _: *mut *mut c_char) -> i32 {
    crate::run_window();
    0
}
