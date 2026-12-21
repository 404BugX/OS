// SPDX-License-Identifier: GPL-3.0-only
//! Tests run on the host: `cargo test -p librecalc-numeric --target x86_64-unknown-linux-gnu`.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

mod expr;
mod float;
mod format;
pub mod solve;
pub mod special;

pub use expr::{Angle, Error, Expr, Names, parse, value_of};
pub use float::{Float, parse_float};
pub use format::format;

#[cfg(any(not(target_os = "none"), feature = "shared-library"))]
#[cfg_attr(target_os = "none", unsafe(export_name = "librecalc_sort_f64"))]
pub extern "Rust" fn sort_f64(values: &mut [f64]) {
    values.sort_by(f64::total_cmp);
}

#[cfg(all(target_os = "none", not(feature = "shared-library")))]
pub fn sort_f64(values: &mut [f64]) {
    unsafe extern "Rust" {
        #[link_name = "librecalc_sort_f64"]
        fn shared(values: &mut [f64]);
    }
    unsafe { shared(values) }
}
