# ulab

[ulab](https://github.com/v923z/micropython-ulab) by Zoltán Vörös and contributors, MIT
(see `LICENSE`). It is the Python app's `numpy`.

- `code` is ulab `6.12.1` (`git clone --branch 6.12.1`), without its MicroPython build files
  and without `numpy/io/io.c` (`load`, `save`, `loadtxt`, `savetxt`), which needs a file
  system.
- Its features are chosen in `vendor/micropython/port/lc_ulab_config.h`: everything but
  complex numbers, scipy, `utils` and files.
- After changing either, regenerate MicroPython's QSTRs (see `vendor/micropython/README.md`).
