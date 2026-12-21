// SPDX-License-Identifier: GPL-3.0-only

#![no_std]

pub use graphite_ui::*;
extern crate graphite_plot;
extern crate librecalc_eigenmath;
extern crate librecalc_i18n;
extern crate librecalc_numeric;

use core::alloc::{GlobalAlloc, Layout};
use librecalc_abi::app::APP_HEAP;

struct AppHeap;

unsafe impl GlobalAlloc for AppHeap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { ((*APP_HEAP).alloc)(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { ((*APP_HEAP).dealloc)(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: AppHeap = AppHeap;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    librecalc_abi::app::crash()
}
