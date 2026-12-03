# Arm Cortex-M4 QEMU board

This board boots a Rust Thumb ELF on QEMU's Arm MPS2 AN386. At reset the firmware verifies the Cortex-M4 CPUID, constructs the selected application through its public engine entry point, dispatches raw input and rasterizes dirty bands. Each named checkpoint returns the completed panel memory to the runner. The host independently runs the same application and forces a full repaint at each checkpoint. The runner checks every pixel and visible node key before exporting PNGs. [QEMU MPS2 machine documentation](https://www.qemu.org/docs/master/system/arm/mps2.html) · [AN386 memory map in QEMU](https://github.com/qemu/qemu/blob/v11.0.0/hw/arm/mps2.c)

From the repository root, install Python 3.11 or later, Cargo, and QEMU's Arm system emulator. Debian and Ubuntu package it as `qemu-system-arm`, and Homebrew provides it in `qemu`. Then run

```sh
rustup target add thumbv7em-none-eabihf
python3 boards/qemu-m4/run.py
```

| Demo | Logical panel | Default checkpoints |
| --- | --- | --- |
| `mono` | 128×64, SSD1306 pages | Controls and month calendar after raw taps and scrolling |
| `widget` | 800×480, RGB565 | Overview chart legend and both axes in Chinese and English, then controls |
| `menu` | 800×480, RGB565 | The shared Menu Demo mounted in Showcase, then an open submenu |
| `studio` | 800×480, RGB565 | Studio catalog and keyboard focus |
| `settings` | 320×240, RGB565 | Chinese settings before and after editing brightness, sound and theme |
| `terminal` | 320×240, RGB565 | Dashboard and settings tab |
| `alarms` | 240×536, RGB565 | Alarm list and a selected record |
| `lvgl` | 320×240, RGB565 | Profile and birthday picker, Analytics charts, Shop, and Profile name editing with touch keycaps, IME preedit and submission |

Select demos or replay a custom trace with

```sh
python3 boards/qemu-m4/run.py --demo mono --demo widget
python3 boards/qemu-m4/run.py --demo lvgl --trace apps/lvgl-widgets/traces/qemu.trace
```

The default output directory is `target/qemu-m4/frames/<demo>`. Each PNG has a corresponding entry in `result.json` with its timestamp, pixel format, raw pixel SHA-256 and visible keys. The report includes the ELF and trace hashes, initial stack pointer, reset vector, linked image bytes in SSRAM1, and static bytes reserved in SSRAM2/3. The image total includes the board runner. The static total includes the capture buffers. Elapsed host time depends on QEMU and semihosting. Physical display transfer timing and stack high-water marks require separate measurements. Use `--out <dir>` for a separate capture and `--offline` once Cargo dependencies have been fetched.

The core boots from the 4 MiB SSRAM1 at address 0. The other 4 MiB SSRAM bank starts at `0x20000000` and holds data and the stack. The firmware uses a logical RGB565 display or the U545 board's SSD1306 page adapter. QEMU's AN386 model does not implement the board VGA device. Arm semihosting carries the fixed input file and captured frame bytes in a fresh temporary directory. QEMU exits with a failing status on a guest panic. [Arm semihosting specification](https://github.com/ARM-software/abi-aa/blob/main/semihosting/semihosting.rst)

Traces use the repository's `liuli-trace 1` format and fixed panel dimensions. Use `shot name` at the timestamps to capture. The board accepts raw pointer, keyboard and encoder input, clock ticks, profile changes, focused presses, text and composition presses. Coordinates are logical panel pixels. The input envelope allows 64 KiB per replay, a single decoded text record allows 1,024 UTF-8 bytes, and shot names use letters, digits, underscores and hyphens. [Raw input format](../../docs/replay-format.md) · [Calendar trace](traces/mono.trace)

## Interactive display

Start a persistent Cortex-M4 and open its panel in a browser with

```sh
python3 boards/qemu-m4/run.py --demo lvgl --live --open
```

Select any of the eight demos above, or omit `--demo` for the native three-page app. The URL printed by the runner listens on `127.0.0.1`. Add `--port 8765` for a fixed port. Click, drag or scroll on the canvas. Tab and arrows move focus, Enter activates a control, + and − adjust, and Esc goes back. Closing the runner with Ctrl+C also stops its QEMU guest.

Focus a text field to type, paste or use the system input method. The browser forwards preedit, commit, cancellation, caret movement and backspace to the focused guest editor. A focus generation on each event protects the new field from delayed input. On the native Profile page the password field masks both committed text and preedit. The editor summary in `/state` reports the focused control, its rectangle, and the byte count and hash of the displayed text.

The browser forwards raw input and displays the guest framebuffer. A single guest owns its engine, focus and app model across requests. Timing follows the guest's next requested wakeup. The guest blocks in the semihosting console when waiting for input. `/state` returns the current guest page ID, focus key, dimensions, frame number and next wakeup. `/frame.png` returns the most recent displayed frame.

For an automated test of the live console, run the command below. It boots a second persistent guest, sends the bundled trace at its recorded times and checks its captures against the batch run and host full redraw.

The native Profile replay opens the name field with a touch and captures the keyboard, including the `123`, `ABC`, `Space`, `Sym` and `OK` bottom row. It taps Space, sends the platform preedit `ni`, commits `你` and taps OK. The live check verifies the field owner and displayed text at all three checkpoints. The final frame must contain the name field with the keyboard dismissed.

```sh
python3 boards/qemu-m4/run.py --demo lvgl --check-live
```

## Official LVGL C reference on the same Cortex-M4

The C reference runner builds the pinned LVGL 9.6.0 Widgets Demo for the host and AN386 using the same fonts, seed, simulated ticks and pointer samples. It drives 22 checked states at 320×240, 800×480 and 240×536, covering keyboard editing, the birthday overlay, revenue chart gestures, the speed scale, Shop notifications, theme changes and return navigation. It compares physical input samples, widget observations and complete PPMs at all 66 checkpoints. [Scenario matrix and cross-implementation runner](../../checks/lvgl-reference/README.md)

With CMake, Ninja, a native C/C++ compiler and an Arm GNU toolchain containing newlib and rdimon semihosting, run

```sh
python3 boards/qemu-m4/run_reference.py
```

The host configuration fetches the archive using the pinned URL and SHA-256 in the shared harness. Pass `--upstream /path/to/lvgl-80ca777e37a2b176770726a02e07a6fb79ef0b39` to reuse an already verified source tree offline. The runner exports PNGs, PPMs, input traces and the exact comparison report to `target/qemu-m4/upstream`.

On Debian or Ubuntu, the toolchain packages are `gcc-arm-none-eabi`, `libnewlib-arm-none-eabi` and `libnewlib-dev`. When using a compiler distributed without a C library, set `QEMU_M4_NEWLIB_INCLUDE` to the matching newlib header directory and `QEMU_M4_NEWLIB_LIB` to the Cortex-M4 soft-float multilib directory containing `libc.a`, `libm.a` and `librdimon.a` at initial CMake configuration. The C reference uses the AN386 SRAM banks and a reset vector independent of the Rust firmware. [Debian newlib](https://packages.debian.org/bookworm/libnewlib-arm-none-eabi) · [QEMU semihosting options](https://www.qemu.org/docs/master/system/invocation.html)

Cross-implementation replay and physical panel fixtures can be generated with the command below. The native board runner also accepts `--demo lvgl --size 800x480` or `--size 240x536` with a matching trace, or with `--live` for an interactive panel. Without a size option it uses 320×240 and its bundled trace.

```sh
python3 checks/lvgl-reference/compare.py
```
