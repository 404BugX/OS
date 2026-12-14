// SPDX-License-Identifier: GPL-3.0-only
//! The part of Epsilon that external apps read to save files, through the community helper
//! from framagit.org/Yaya.Cout/numworks-extapp-storage: an N0120 slot info at the start of AXI
//! SRAM points to a userland header, which points to Epsilon's file system in RAM. While an app
//! runs, that file system holds the store's `nwa/` keys; they go back to the store when it exits.

use core::ops::Range;
use librecalc_abi::Error;
use n0120_hardware::NWA_RAM;

use crate::{memory, process::GLOBALS, storage};

const SIZE: usize = 42 * 1024;
const PREFIX: &[u8] = b"nwa/";
const MAGIC: [u8; 4] = 0xBADD_0BEE_u32.to_be_bytes();
const SLOT_INFO_MAGIC: u32 = 0xEFEE_DBBA;
const USERLAND_MAGIC: u32 = 0xDEC0_EDFE;
const USERLAND_HEADER: usize = GLOBALS + 16;
const KERNEL_TO_USERLAND: usize = 0x20000 - 8;
pub const N0110_RAM: Range<usize> = 0x2000_0000..0x2004_0000;

static DEVICE_NAME: &[u8] = b"LibreCalc\0";

pub fn prepare(owner: u32, flash: Range<u32>) -> Result<usize, Error> {
    let files = memory::alloc(owner, SIZE, false)?;
    fill(unsafe { core::slice::from_raw_parts_mut(files as *mut u8, SIZE) });
    let name = DEVICE_NAME.as_ptr_range();
    let slot_info = [
        SLOT_INFO_MAGIC,
        USERLAND_HEADER.wrapping_sub(KERNEL_TO_USERLAND) as u32,
        USERLAND_HEADER as u32,
        SLOT_INFO_MAGIC,
    ];
    let userland_header = [
        USERLAND_MAGIC,
        0, // expected software version: 8 bytes
        0,
        files as u32,
        SIZE as u32,
        flash.start,
        flash.end,
        NWA_RAM.start,
        NWA_RAM.end,
        name.start as u32,
        name.end as u32,
        USERLAND_MAGIC,
    ];
    unsafe {
        core::ptr::copy_nonoverlapping(slot_info.as_ptr(), GLOBALS as *mut u32, slot_info.len());
        core::ptr::copy_nonoverlapping(
            userland_header.as_ptr(),
            USERLAND_HEADER as *mut u32,
            userland_header.len(),
        );
    }
    Ok(files)
}

fn fill(files: &mut [u8]) {
    files[..4].copy_from_slice(&MAGIC);
    let mut at = 4;
    let mut index = 0;
    while let Ok(key) = storage::keys(PREFIX, index) {
        index += 1;
        let name = &key[PREFIX.len()..];
        let Ok(content) = storage::get(key) else {
            continue;
        };
        let size = 2 + name.len() + 1 + content.len();
        // Two zero bytes must stay after the last file.
        if name.is_empty() || name.contains(&0) || size > u16::MAX.into() || at + size + 2 > SIZE {
            continue;
        }
        let record = &mut files[at..at + size];
        record[..2].copy_from_slice(&(size as u16).to_le_bytes());
        record[2..2 + name.len()].copy_from_slice(name);
        record[2 + name.len()] = 0;
        record[3 + name.len()..].copy_from_slice(content);
        at += size;
    }
}

pub fn save(files: usize) {
    let files = unsafe { core::slice::from_raw_parts(files as *const u8, SIZE) };
    if !parse(files, |_, _| {}) {
        return;
    }
    let mut key = [0; 64];
    key[..PREFIX.len()].copy_from_slice(PREFIX);
    parse(files, |name, content| {
        if let Some(target) = key.get_mut(PREFIX.len()..PREFIX.len() + name.len()) {
            target.copy_from_slice(name);
            let _ = storage::set(&key[..PREFIX.len() + name.len()], content);
        }
    });
    let mut index = 0;
    while let Ok(stored) = storage::keys(PREFIX, index) {
        let mut kept = false;
        parse(files, |name, _| kept |= name == &stored[PREFIX.len()..]);
        key[..stored.len()].copy_from_slice(stored);
        if kept || storage::del(&key[..stored.len()]).is_err() {
            index += 1;
        }
    }
}

fn parse(files: &[u8], mut file: impl FnMut(&[u8], &[u8])) -> bool {
    if files[..4] != MAGIC {
        return false;
    }
    let mut at = 4;
    while let Some(size) = files.get(at..at + 2) {
        let size = u16::from_le_bytes([size[0], size[1]]) as usize;
        if size == 0 {
            return true;
        }
        let Some(record) = files.get(at + 2..at + size) else {
            return false;
        };
        let Some(end) = record.iter().position(|&byte| byte == 0) else {
            return false;
        };
        if end > 0 {
            file(&record[..end], &record[end + 1..]);
        }
        at += size;
    }
    true
}
