// SPDX-License-Identifier: GPL-3.0-only
//! The external flash, written through the bootloader's trampoline.

use n0120_hardware::{EXTERNAL_FLASH_START, TRAMPOLINE};

pub const BLOCK: u32 = 64 * 1024;

/// Erases the 64 KiB block at `address`, which must not be the flash's first block.
pub fn erase_block(address: u32) {
    // Trampoline sectors 9 and up are the external flash's 64 KiB blocks, from its second one.
    unsafe { ((*TRAMPOLINE).erase_sector)((address - EXTERNAL_FLASH_START) / BLOCK + 8) };
}

pub fn program(mut address: u32, data: &[u8]) {
    // The trampoline cannot read the flash it writes, so the data goes through RAM.
    let mut stage = [0; 256];
    for chunk in data.chunks(stage.len()) {
        stage[..chunk.len()].copy_from_slice(chunk);
        unsafe { ((*TRAMPOLINE).write_memory)(address as *mut u8, stage.as_ptr(), chunk.len()) };
        address += chunk.len() as u32;
    }
}
