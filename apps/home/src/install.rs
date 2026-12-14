// SPDX-License-Identifier: GPL-3.0-only
// Framing is the Python app's (apps/python/src/transfer.rs) with the magic `LCAP`: a request is
// `LCAP`, a command byte, the name's length (one byte), the data's length (four bytes,
// little-endian), the name and the data; the reply is `LCAP`, a status byte, the payload's
// length (four bytes, little-endian) and the payload.
//
//   L                    lists the apps: one `address size name` line each, address in hex
//   I name, header+slot  asks where to install the app with this 32-byte header (slot: 0 any,
//                        1 A, 2 B); replies with its address once the user chose and it's erased
//   W data               writes the next part of the app, from byte 32, at most 4 KiB a request
//   F                    finishes the install: the app appears
//   D address            asks to delete the app at this address (four bytes, little-endian)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use librecalc_abi::{Error, ExternalAppHeader, USB_BLOCK_SIZE};

const MAGIC: &[u8; 4] = b"LCAP";
const HEADER: usize = 10;
pub const APP_HEADER: usize = size_of::<ExternalAppHeader>();
const MAX_DATA: usize = 4096 + APP_HEADER;
const BUSY_US: u64 = 30_000;
const IDLE_US: u64 = 5_000;

pub const OK: u8 = 0;
pub const BAD_REQUEST: u8 = 1;
pub const NOT_FOUND: u8 = 2;
pub const CANCELLED: u8 = 3;
pub const NO_SPACE: u8 = 4;
const TOO_LARGE: u8 = 5;
pub const FAILED: u8 = 6;
pub const BUSY: u8 = 7;

pub enum Request {
    Install {
        name: String,
        header: [u8; APP_HEADER],
        slot: u8,
    },
    Delete {
        address: u32,
    },
    Changed,
}

pub struct Progress {
    pub name: String,
    pub written: u32,
    pub size: u32,
}

#[derive(Default)]
pub struct Channel {
    received: Vec<u8>,
    reply: Vec<u8>,
    sent: usize,
    pub progress: Option<Progress>,
}

impl Channel {
    pub fn poll(&mut self) -> (Option<Request>, u64) {
        let start = librecalc_abi::uptime().unwrap_or(0);
        let mut active = start;
        loop {
            if !self.send() {
                return (None, 1);
            }
            match self.receive() {
                Ok(true) => active = librecalc_abi::uptime().unwrap_or(0),
                Ok(false) => {}
                Err(()) => {
                    self.received.clear();
                    self.progress = None;
                    return (None, 500);
                }
            }
            if let Some((command, name, data)) = self.request() {
                if let Some(request) = self.handle(command, name, &data) {
                    return (Some(request), 1);
                }
                active = librecalc_abi::uptime().unwrap_or(0);
                continue;
            }
            let now = librecalc_abi::uptime().unwrap_or(0);
            let streaming = self.progress.is_some() || !self.received.is_empty();
            if !streaming || now - start >= BUSY_US || now - active >= IDLE_US {
                break;
            }
        }
        (None, if self.progress.is_some() { 1 } else { 20 })
    }

    fn receive(&mut self) -> Result<bool, ()> {
        let mut any = false;
        loop {
            let length = self.received.len();
            self.received.resize(length + USB_BLOCK_SIZE, 0);
            let result = librecalc_abi::usb_read(&mut self.received[length..]);
            let read = *result.as_ref().unwrap_or(&0) as usize;
            self.received.truncate(length + read);
            match result {
                Ok(_) if read == USB_BLOCK_SIZE => any = true,
                Ok(_) => return Ok(true),
                Err(Error::EPIPE) => return Err(()),
                Err(_) => return Ok(any),
            }
        }
    }

    pub fn answer(&mut self, status: u8, payload: &[u8]) {
        let length = (payload.len() as u32).to_le_bytes();
        self.reply = [MAGIC.as_slice(), &[status], &length, payload].concat();
        self.sent = 0;
        self.send();
    }

    fn handle(&mut self, command: u8, name: Vec<u8>, data: &[u8]) -> Option<Request> {
        match command {
            b'L' => {
                let mut list = String::new();
                for app in crate::external_apps() {
                    list += &format!("{:08x} {} {}\n", app.address(), app.size, app.name());
                }
                self.answer(OK, list.as_bytes());
            }
            b'I' if data.len() == APP_HEADER + 1 => {
                let header = data[..APP_HEADER].try_into().unwrap();
                let name = String::from_utf8_lossy(&name).into_owned();
                return Some(Request::Install {
                    name,
                    header,
                    slot: data[APP_HEADER],
                });
            }
            b'W' | b'F' if self.progress.is_none() => self.answer(CANCELLED, &[]),
            b'W' => match librecalc_abi::external_app_write(data) {
                Ok(()) => {
                    if let Some(progress) = &mut self.progress {
                        progress.written += data.len() as u32;
                    }
                    self.answer(OK, &[]);
                }
                Err(error) => self.fail(error),
            },
            b'F' => {
                self.progress = None;
                match librecalc_abi::external_app_finish() {
                    Ok(address) => self.answer(OK, &address.to_le_bytes()),
                    Err(error) => self.fail(error),
                }
                return Some(Request::Changed);
            }
            b'D' if data.len() == 4 => {
                return Some(Request::Delete {
                    address: u32::from_le_bytes(data.try_into().unwrap()),
                });
            }
            0 => self.answer(TOO_LARGE, &[]),
            _ => self.answer(BAD_REQUEST, &[]),
        }
        None
    }

    fn fail(&mut self, error: Error) {
        self.progress = None;
        self.answer(FAILED, format!("{error:?}").as_bytes());
    }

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
        if data_length > MAX_DATA {
            self.received.drain(..HEADER);
            return Some((0, Vec::new(), Vec::new()));
        }
        let end = HEADER + name_length + data_length;
        if self.received.len() < end {
            return None;
        }
        let name = self.received[HEADER..HEADER + name_length].to_vec();
        let data = self.received[HEADER + name_length..end].to_vec();
        self.received.drain(..end);
        Some((command, name, data))
    }
}
