// SPDX-License-Identifier: GPL-3.0-only
// A request is `LCPY`, a command byte, the name's length (one byte), the data's length (four
// bytes, little-endian), the name and the data. The reply is `LCPY`, a status byte, the
// payload's length (four bytes, little-endian) and the payload.

use crate::port::Global;
use crate::scripts;
use alloc::string::String;
use alloc::vec::Vec;
use librecalc_abi::{Error, USB_BLOCK_SIZE};

const MAGIC: &[u8; 4] = b"LCPY";
const HEADER: usize = 10;
const BLOCKS_PER_POLL: usize = 16;
/// A request that stops arriving for this long is dropped, so the next one is read on its own.
const STALE_US: u64 = 2_000_000;

const OK: u8 = 0;
const BAD_REQUEST: u8 = 1;
const INVALID_NAME: u8 = 2;
const NOT_FOUND: u8 = 3;
const STORAGE_FULL: u8 = 4;
const TOO_LARGE: u8 = 5;

pub enum Action {
    None,
    Changed,
    Run(String),
}

struct Channel {
    received: Vec<u8>,
    reply: Vec<u8>,
    sent: usize,
    /// The bytes still to come of a request too large to read, which are thrown away.
    skip: usize,
    /// When bytes last arrived.
    heard: u64,
}

static CHANNEL: Global<Channel> = Global::new(Channel {
    received: Vec::new(),
    reply: Vec::new(),
    sent: 0,
    skip: 0,
    heard: 0,
});

pub fn poll() -> (Action, u64) {
    CHANNEL.with(|channel| {
        let mut action = Action::None;
        let mut connected = true;
        if !channel.send() {
            return (action, 10);
        }
        let mut heard = false;
        for _ in 0..BLOCKS_PER_POLL {
            let length = channel.received.len();
            channel.received.resize(length + USB_BLOCK_SIZE, 0);
            let result = librecalc_abi::usb_read(&mut channel.received[length..]);
            let read = *result.as_ref().unwrap_or(&0) as usize;
            channel.received.truncate(length + read);
            heard |= read > 0;
            match result {
                Ok(_) if read == USB_BLOCK_SIZE => {}
                Ok(_) => break,
                Err(Error::EPIPE) => {
                    connected = false;
                    channel.received.clear();
                    channel.skip = 0;
                    break;
                }
                Err(_) => break,
            }
        }
        let now = librecalc_abi::uptime().unwrap_or(0);
        if heard {
            channel.heard = now;
        } else if now.saturating_sub(channel.heard) >= STALE_US {
            channel.received.clear();
            channel.skip = 0;
        }
        if let Some((command, name, data)) = channel.request() {
            let (status, payload, next) = handle(command, &name, &data);
            channel.reply = [
                MAGIC.as_slice(),
                &[status],
                &(payload.len() as u32).to_le_bytes(),
                &payload,
            ]
            .concat();
            channel.sent = 0;
            channel.send();
            action = next;
        }
        (action, if connected { 20 } else { 500 })
    })
}

impl Channel {
    fn send(&mut self) -> bool {
        while self.sent < self.reply.len() {
            match librecalc_abi::usb_write(&self.reply[self.sent..]) {
                Ok(written) => self.sent += written as usize,
                Err(Error::EAGAIN) => return false,
                Err(_) => self.sent = self.reply.len(),
            }
        }
        self.reply.clear();
        self.sent = 0;
        true
    }

    fn request(&mut self) -> Option<(u8, Vec<u8>, Vec<u8>)> {
        let skipped = self.skip.min(self.received.len());
        self.received.drain(..skipped);
        self.skip -= skipped;
        if self.skip > 0 {
            return None;
        }
        let start = self
            .received
            .windows(MAGIC.len())
            .position(|window| window == MAGIC);
        let Some(start) = start else {
            let keep = self.received.len().min(MAGIC.len() - 1);
            self.received.drain(..self.received.len() - keep);
            return None;
        };
        self.received.drain(..start);
        if self.received.len() < HEADER {
            return None;
        }
        let command = self.received[4];
        let name_length = usize::from(self.received[5]);
        let data_length = u32::from_le_bytes(self.received[6..10].try_into().unwrap()) as usize;
        if data_length > scripts::MAX_SIZE {
            // Its name and data must not be read as requests.
            self.skip = HEADER + name_length + data_length;
            let skipped = self.skip.min(self.received.len());
            self.received.drain(..skipped);
            self.skip -= skipped;
            return Some((0, Vec::new(), Vec::new()));
        }
        let end = HEADER + name_length + data_length;
        if self.received.len() < end {
            self.received.reserve_exact(end - self.received.len());
            return None;
        }
        let name = self.received[HEADER..HEADER + name_length].to_vec();
        let rest = self.received.split_off(end);
        let mut data = core::mem::replace(&mut self.received, rest);
        data.drain(..HEADER + name_length);
        Some((command, name, data))
    }
}

fn handle(command: u8, name: &[u8], data: &[u8]) -> (u8, Vec<u8>, Action) {
    if command == 0 {
        return (TOO_LARGE, Vec::new(), Action::None);
    }
    if command == b'L' {
        return (OK, scripts::list().join("\n").into_bytes(), Action::None);
    }
    let Some(file) = core::str::from_utf8(name).ok().and_then(scripts::file_name) else {
        let status = if matches!(command, b'P' | b'G' | b'D' | b'R') {
            INVALID_NAME
        } else {
            BAD_REQUEST
        };
        return (status, Vec::new(), Action::None);
    };
    let exists = scripts::size(&file).is_some();
    match command {
        b'P' => match core::str::from_utf8(data) {
            Ok(source) => match scripts::save(&file, source) {
                Ok(()) => (OK, Vec::new(), Action::Changed),
                Err(_) => (STORAGE_FULL, Vec::new(), Action::None),
            },
            Err(_) => (
                BAD_REQUEST,
                b"scripts are UTF-8 text".to_vec(),
                Action::None,
            ),
        },
        _ if !exists => (NOT_FOUND, Vec::new(), Action::None),
        b'G' => (
            OK,
            scripts::load(&file).unwrap_or_default().into_bytes(),
            Action::None,
        ),
        b'D' => {
            scripts::delete(&file);
            (OK, Vec::new(), Action::Changed)
        }
        b'R' => (OK, Vec::new(), Action::Run(file)),
        _ => (BAD_REQUEST, Vec::new(), Action::None),
    }
}
