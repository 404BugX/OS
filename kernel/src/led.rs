// SPDX-License-Identifier: GPL-3.0-only
use core::cell::RefCell;
use cortex_m::interrupt::Mutex;
use embedded_graphics::pixelcolor::{Rgb565, raw::RawU16};
use n0120_hardware::Led;

static LED: Mutex<RefCell<Option<Led>>> = Mutex::new(RefCell::new(None));

/// Lights the LED in an RGB565 color; 0 turns it off.
pub fn set(color: u16) {
    cortex_m::interrupt::free(|cs| {
        let mut led = LED.borrow(cs).borrow_mut();
        if color != 0 || led.is_some() {
            led.get_or_insert_with(Led::new)
                .set_color(Rgb565::from(RawU16::new(color)));
        }
    })
}
