# X11 Misc Fixed

The 6×10 Medium and 8×13 Bold strikes are public-domain bitmap fonts. The LF4 assets preserve the original pixels, advances and baselines for printable ASCII (U+0020–U+007E) and the replacement character (U+FFFD). The original notices in the BDF sources are:

- `6x10.bdf` — “Public domain terminal emulator font.  Share and enjoy.”
- `8x13B.bdf` — “Public domain font.  Share and enjoy.”

The pinned BDF files ship in the `embedded-graphics` 0.8.2 source distribution under `fonts/src`. To reproduce the assets, run `python generate.py <path-to-fonts/src>` from this directory. Add `--check` to verify them. [Upstream fonts and distribution history](https://www.cl.cam.ac.uk/~mgk25/ucs-fonts.html)
