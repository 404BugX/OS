// SPDX-License-Identifier: GPL-3.0-only
//! A variable is kept as text, in the calculation app's syntax (`3/4`, `√2`, `[1,2]`), under the
//! store key `var/<name>`. COPY is SHIFT + x,n,t and PASTE is SHIFT + toolbox, in every app.

use alloc::{string::String, vec, vec::Vec};
use n0120_hardware::keyboard::Key;

const PREFIX: &str = "var/";

pub const VARIABLES: [&str; 27] = [
    "Ans", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q",
    "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
];

fn read(read: impl Fn(&mut [u8]) -> Result<u32, librecalc_abi::Error>) -> Option<String> {
    let mut buffer = vec![0; 256];
    let length = read(&mut buffer).ok()? as usize;
    if length > buffer.len() {
        buffer.resize(length, 0);
        read(&mut buffer).ok()?;
    }
    buffer.truncate(length);
    String::from_utf8(buffer).ok()
}

pub fn variable(name: &str) -> Option<String> {
    #[cfg(all(target_os = "none", not(feature = "shared-library")))]
    {
        unsafe extern "Rust" {
            #[link_name = "librecalc_var_get"]
            fn shared(name: &str)  -> Option<String>;
        }
        return unsafe { shared(name) };
    }
    #[cfg(any(not(target_os = "none"), feature = "shared-library"))]
    {

    let value = librecalc_abi::store_get(alloc::format!("{PREFIX}{name}").as_bytes()).ok()?;
    String::from_utf8(value.into()).ok()

    }
}

/// Stores `value` in the variable `name`, for every app.
pub fn set_variable(name: &str, value: &str) {
    #[cfg(all(target_os = "none", not(feature = "shared-library")))]
    {
        unsafe extern "Rust" {
            #[link_name = "librecalc_var_set"]
            fn shared(name: &str, value: &str) ;
        }
        return unsafe { shared(name, value) };
    }
    #[cfg(any(not(target_os = "none"), feature = "shared-library"))]
    {

    let _ = librecalc_abi::store_set(
        alloc::format!("{PREFIX}{name}").as_bytes(),
        value.as_bytes(),
    );

    }
}

pub fn delete_variable(name: &str) {
    #[cfg(all(target_os = "none", not(feature = "shared-library")))]
    {
        unsafe extern "Rust" {
            #[link_name = "librecalc_var_del"]
            fn shared(name: &str) ;
        }
        return unsafe { shared(name) };
    }
    #[cfg(any(not(target_os = "none"), feature = "shared-library"))]
    {

    let _ = librecalc_abi::store_del(alloc::format!("{PREFIX}{name}").as_bytes());

    }
}

pub fn variables() -> Vec<(String, String)> {
    #[cfg(all(target_os = "none", not(feature = "shared-library")))]
    {
        unsafe extern "Rust" {
            #[link_name = "librecalc_vars"]
            fn shared()  -> Vec<(String, String)>;
        }
        return unsafe { shared() };
    }
    #[cfg(any(not(target_os = "none"), feature = "shared-library"))]
    {

    let mut names: Vec<String> = (0..)
        .map_while(|index| librecalc_abi::store_keys(PREFIX.as_bytes(), index).ok())
        .filter_map(|key| {
            core::str::from_utf8(&key[PREFIX.len()..])
                .ok()
                .map(String::from)
        })
        .collect();
    let rank = |name: &str| {
        VARIABLES
            .iter()
            .position(|&known| known == name)
            .unwrap_or(usize::MAX)
    };
    names.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.cmp(b)));
    names
        .into_iter()
        .filter_map(|name| Some((variable(&name)?, name)).map(|(value, name)| (name, value)))
        .collect()

    }
}

pub fn copy(text: &str) {
    #[cfg(all(target_os = "none", not(feature = "shared-library")))]
    {
        unsafe extern "Rust" {
            #[link_name = "librecalc_copy"]
            fn shared(text: &str) ;
        }
        return unsafe { shared(text) };
    }
    #[cfg(any(not(target_os = "none"), feature = "shared-library"))]
    {

    let mut end = text.len().min(librecalc_abi::CLIPBOARD_SIZE);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let _ = librecalc_abi::clipboard_write(&text.as_bytes()[..end]);

    }
}

pub fn paste() -> Option<String> {
    #[cfg(all(target_os = "none", not(feature = "shared-library")))]
    {
        unsafe extern "Rust" {
            #[link_name = "librecalc_paste"]
            fn shared()  -> Option<String>;
        }
        return unsafe { shared() };
    }
    #[cfg(any(not(target_os = "none"), feature = "shared-library"))]
    {

    read(librecalc_abi::clipboard_read).filter(|text| !text.is_empty())

    }
}

impl crate::Ui {
    pub fn take_copy(&mut self) -> bool {
        #[cfg(all(target_os = "none", not(feature = "shared-library")))]
        {
            unsafe extern "Rust" {
                #[link_name = "librecalc_take_copy"]
                fn shared(ui: &mut crate::Ui)  -> bool;
            }
            return unsafe { shared(self) };
        }
        #[cfg(any(not(target_os = "none"), feature = "shared-library"))]
        {

        self.held(Key::ShiftOn) && self.take(Key::XNT)
    
        }
    }

    pub fn take_paste(&mut self) -> Option<String> {
        #[cfg(all(target_os = "none", not(feature = "shared-library")))]
        {
            unsafe extern "Rust" {
                #[link_name = "librecalc_take_paste"]
                fn shared(ui: &mut crate::Ui)  -> Option<String>;
            }
            return unsafe { shared(self) };
        }
        #[cfg(any(not(target_os = "none"), feature = "shared-library"))]
        {

        (self.held(Key::ShiftOn) && self.take(Key::Toolbox))
            .then(paste)
            .flatten()
    
        }
    }
}

#[cfg(all(target_os = "none", feature = "shared-library"))]
mod exports {
    use super::*;

    #[unsafe(export_name = "librecalc_var_get")]
    pub extern "Rust" fn get(name: &str) -> Option<String> {
        variable(name)
    }
    #[unsafe(export_name = "librecalc_var_set")]
    pub extern "Rust" fn set(name: &str, value: &str) {
        set_variable(name, value);
    }
    #[unsafe(export_name = "librecalc_var_del")]
    pub extern "Rust" fn del(name: &str) {
        delete_variable(name);
    }
    #[unsafe(export_name = "librecalc_vars")]
    pub extern "Rust" fn vars() -> Vec<(String, String)> {
        variables()
    }
    #[unsafe(export_name = "librecalc_copy")]
    pub extern "Rust" fn do_copy(text: &str) {
        copy(text);
    }
    #[unsafe(export_name = "librecalc_paste")]
    pub extern "Rust" fn do_paste() -> Option<String> {
        paste()
    }
    #[unsafe(export_name = "librecalc_take_copy")]
    pub extern "Rust" fn do_take_copy(ui: &mut crate::Ui) -> bool {
        ui.take_copy()
    }
    #[unsafe(export_name = "librecalc_take_paste")]
    pub extern "Rust" fn do_take_paste(ui: &mut crate::Ui) -> Option<String> {
        ui.take_paste()
    }
}
