# LibreCalc

LibreCalc is an experimental, independent operating system project for the
NumWorks N0120 calculator.

## Installation
You need an exploit like [Wirehax](https://github.com/NumCrack/Wirehax), [Slothax](https://slothax.andrei1010.dev) or [Librehax](https://librehax.andrei1010.dev/) to unlock the stock bootloader and overwrite it with LibreCalc.

If you want to install LibreCalc using SWD, check https://blog.ayabusa.dev/2025/11/07/lets-create-an-os-for-the-numworks-a-different-approach-part-2/

## Workspace
- `bootloader/` is the bootloader that lives in the internal flash. Its goal is to boot the kernel from external flash, and to provide a DFU interface for flashing.
- `kernel/` is the kernel that lives in the external flash. It is responsible for providing safe access to the hardware for the userspace.
- `hardware/` is the shared hardware library.

## Requirements

- Rustup
- GNU Make
- Python 3
- GNU ARM Embedded Toolchain (arm-none-eabi)

## Build

```sh
make all
```

This creates:

- `build/librecalc-bootloader.{elf,bin}`
- `build/librecalc-bootloader-table.bin`
- `build/librecalc-bootloader.dfu`, containing the bootloader and its matching Epsilon call table.
- `build/librecalc-kernel.{elf,bin}`
- `build/librecalc-firmware.bin`, with the kernel, shared Graphite UI and translations, and bundled apps packed in order.
- `build/librecalc.dfu`, containing the bootloader, call table, and packed firmware, and `build/librecalc-ext.dfu`, containing only the packed firmware.

Build only the bootloader with `make bootloader`, or builtin apps + the kernel with `make kernel`.

Use `build/librecalc-bootloader.dfu` to update the bootloader and call table together
while keeping the external firmware.


## License

LibreCalc is licensed under the GNU General Public License version 3 only.
See [LICENSE](LICENSE).

The LibreCalc Project is not affiliated with, or endorsed by NumWorks SAS.

## Shared variables and clipboard

The variables `Ans` and `A` to `Z` belong to every app: `graphite_ui::shared::{variable,
set_variable, variables}` read and write them, as text in the calculation app's syntax, under the
store keys `var/<name>`.

The clipboard (`clipboard_read`, `clipboard_write`, at most `CLIPBOARD_SIZE` bytes) lives in RAM
until the calculator restarts. In every app, SHIFT + x,n,t copies and SHIFT + toolbox pastes:
`Ui::take_copy` and `Ui::take_paste` report those presses, and text fields handle them already.

## Power

Idle for 30 seconds, the screen dims; after a minute it goes dark (the next key press only lights
it up). After the **Sleep after** time in Settings (5 minutes by default, `AUTO_OFF`), the
calculator sleeps as if ON/OFF had been pressed, unless USB powers it; ON/OFF wakes it with every
app as it was. Home warns once at 10 % battery, and the kernel shuts down when the battery stays
below 3.5 V for 10 seconds without charging, before a brown-out can interrupt a flash write.
