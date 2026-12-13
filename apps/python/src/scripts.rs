// SPDX-License-Identifier: GPL-3.0-only

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use librecalc_abi::Error;

const EXTENSION: &str = ".py";
// Storage keys are at most 64 bytes.
pub const MAX_NAME: usize = 40;
// The store's limit for one value.
pub const MAX_SIZE: usize = 32 * 1024;
// Python's share of the storage, counting the scripts' text only.
const QUOTA: usize = 256 * 1024;
pub const TEMPLATE: &str = "from math import *\n";

pub fn size(file: &str) -> Option<usize> {
    if !file.ends_with(EXTENSION) {
        return None;
    }
    librecalc_abi::store_read(file.as_bytes(), &mut []).ok().map(|size| size as usize)
}

pub fn load(file: &str) -> Option<String> {
    let mut buffer = vec![0; size(file)?];
    librecalc_abi::store_read(file.as_bytes(), &mut buffer).ok()?;
    String::from_utf8(buffer).ok()
}

pub fn save(file: &str, source: &str) -> Result<(), Error> {
    write(file, source, file)
}

pub fn rename(old: &str, new: &str) -> Result<(), Error> {
    write(new, &load(old).unwrap_or_default(), old)?;
    delete(old);
    Ok(())
}

// `replaced` doesn't count towards the quota: it is overwritten or about to be deleted.
fn write(file: &str, source: &str, replaced: &str) -> Result<(), Error> {
    if source.len() > MAX_SIZE {
        return Err(Error::EMSGSIZE);
    }
    let others: usize = list().iter().filter(|other| *other != replaced).filter_map(|other| size(other)).sum();
    if others + source.len() > QUOTA {
        return Err(Error::ENOSPC);
    }
    librecalc_abi::store_write(file.as_bytes(), source.as_bytes())
}

pub fn error_message(error: Error) -> &'static str {
    if error == Error::EMSGSIZE { "python.script_too_large" } else { "python.storage_full" }
}

pub fn delete(file: &str) {
    let _ = librecalc_abi::store_delete(file.as_bytes());
}

pub fn list() -> Vec<String> {
    let mut files = Vec::new();
    let mut buffer = [0; 64];
    for index in 0.. {
        let Ok(length) = librecalc_abi::store_key(index, &mut buffer) else {
            break;
        };
        let key = &buffer[..(length as usize).min(buffer.len())];
        if let Ok(key) = core::str::from_utf8(key)
            && key.ends_with(EXTENSION)
        {
            files.push(String::from(key));
        }
    }
    files.sort();
    files
}

pub fn file_name(name: &str) -> Option<String> {
    let name = name.strip_suffix(EXTENSION).unwrap_or(name);
    let valid = !name.is_empty()
        && name.len() <= MAX_NAME
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    valid.then(|| alloc::format!("{name}{EXTENSION}"))
}
