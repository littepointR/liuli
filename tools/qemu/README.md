# QEMU replay tools

The shared launcher lives in `tools/qemu/`. The [cross-board checks](../../checks/qemu/README.md) own the comparison firmware, diagnostic counters and acceptance thresholds. Each simulated board has its own `boards/<board-id>/board.toml`, alongside the physical boards. Open a board directory to see its chip, linker windows or memory map, screen and peripherals. For example, compare the [STM32L475 application board](../../boards/stm32l475/board.toml), the [SiFive U54 with SPI NOR](../../boards/sifive-u54-nor/board.toml), and the [RealView PL111 display board](../../boards/realview-pb-a8/board.toml). The shared runner discovers these files in the checkout and the packaged SDK.

The catalog contains 29 board configurations. Sixteen run applications on a logical framebuffer. The other thirteen cover four display-controller boards, two LED boards, two RAMFB boards, three display-driver command captures, one I²C shield and one SPI flash board. For example, `virt-rv64` and `virt-rv64-ramfb` use the same QEMU machine. The RAMFB variant attaches a scanout device and reads back its displayed pixels. A driver command capture records the bytes submitted to the bus.

From the repository root, list the boards or enter one to run its default replay.

```sh
python3 tools/qemu/board.py list
cd boards/virt-rv64-ramfb
python3 ../../tools/qemu/board.py run --offline
```

The default machine boots a Rust Thumb ELF on QEMU's Arm MPS2 AN386. At reset the firmware reports the architectural CPUID to the runner, which checks it against the selected machine. The firmware constructs the selected application through its public engine entry point, dispatches raw input and rasterizes dirty bands. Each named checkpoint returns the completed panel memory to the runner. The host independently runs the same application and disables local scene commits, then rebuilds the scene and repaints the whole screen at each checkpoint. The runner checks every pixel and visible node key before exporting PNGs. [QEMU MPS2 machine documentation](https://www.qemu.org/docs/master/system/arm/mps2.html) · [AN386 memory map in QEMU](https://github.com/qemu/qemu/blob/v11.0.0/hw/arm/mps2.c)

From the repository root, install Python 3.11 or later, Cargo, and QEMU's Arm system emulator. Debian and Ubuntu package it as `qemu-system-arm`, and Homebrew provides it in `qemu`. Then run

```sh
rustup target add thumbv7em-none-eabihf
python3 tools/qemu/run.py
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
python3 tools/qemu/run.py --demo mono --demo widget
python3 tools/qemu/run.py --demo lvgl --trace apps/lvgl-widgets/traces/qemu.trace
```

The default output directory is `target/qemu/frames/<demo>`. Each PNG has a corresponding entry in `result.json` with its timestamp, pixel format, raw pixel SHA-256 and visible keys. The report includes the ELF and trace hashes, initial stack pointer, reset vector, linked image bytes in SSRAM1, and static bytes reserved in SSRAM2/3. The image total includes the board runner. The static total includes the capture buffers. Elapsed host time depends on QEMU and semihosting. Physical display transfer timing and stack high-water marks require separate measurements. Use `--out <dir>` for a separate capture and `--offline` once Cargo dependencies have been fetched.

The core boots from the 4 MiB SSRAM1 at address 0. The other 4 MiB SSRAM bank starts at `0x20000000` and holds data and the stack. The firmware uses a logical RGB565 display or the U545 board's SSD1306 page adapter. QEMU's AN386 model does not implement the board VGA device. Arm semihosting carries the fixed input file and captured frame bytes in a fresh temporary directory. QEMU exits with a failing status on a guest panic. [Arm semihosting specification](https://github.com/ARM-software/abi-aa/blob/main/semihosting/semihosting.rst)

Traces use the repository's `liuli-trace 1` format and fixed panel dimensions. Use `shot name` at the timestamps to capture. The board accepts raw pointer, keyboard and encoder input, clock ticks, profile changes, focused presses, text and composition presses. Coordinates are logical panel pixels. The input envelope allows 64 KiB per replay, a single decoded text record allows 1,024 UTF-8 bytes, and shot names use letters, digits, underscores and hyphens. [Raw input format](../../docs/replay-format.md) · [Calendar trace](../../apps/mono-demo/replays/qemu-mono.trace)

## Board-free qualification

Install Python 3.11+, Cargo, QEMU 11 ARM and RISC-V system emulators, and ARM bare-metal GCC. On Debian the emulator binaries are in `qemu-system-arm` and `qemu-system-riscv`. Homebrew ships all three in `qemu`. After populating Cargo's dependency cache the runners accept `--offline`.

```sh
rustup target add thumbv7m-none-eabi thumbv7em-none-eabihf thumbv8m.main-none-eabi riscv32imac-unknown-none-elf riscv64imac-unknown-none-elf
python3 tools/qemu/board.py list
python3 tools/qemu/board.py run sifive-u54 --demo settings --live
python3 tools/qemu/board.py run stm32f405 --offline
python3 tools/qemu/board.py run mps3-an547 --demo lvgl --helium --offline
python3 tools/qemu/board.py run b-l475e-iot01a --offline
python3 tools/qemu/board.py run virt-rv32-drivers --offline
python3 tools/qemu/board.py bench virt-rv32 --offline
python3 checks/qemu/qualify.py --offline
```

The single-board runner builds its source frames as needed. The summary of a complete run is in `target/qemu-matrix/summary.json`. Every application checkpoint compares the full pixel buffer and visible keys against a separate native engine with full scene rebuild and full repaint.

| Application board | Execution and peripherals |
| --- | --- |
| Arm MPS2 AN385, AN386, AN500, AN505, AN521 | M3, M4, M7, secure M33 and dual M33 (CPU0). AN505 uses modeled PL081 DMA for every dirty RGB565 row. |
| Arm MPS3 AN547 | M55 boots through ITCM vectors into the 2 MiB SRAM code bank. Includes a native-size 1024×600 LVGL navigation and idle replay. The optional Helium backend uses 128-bit vector stores for clipped opaque RGB565 spans, with software handling short tails and alpha planes. |
| Netduino 2, Netduino Plus 2, B-L475E-IOT01A | Mono runs on STM32F205, F405 and L475 with 1 MiB flash and 128/128/96 KiB contiguous RAM respectively. A 4 KiB trace inbox leaves stack space for the actual application. The separate L475 shield profile drives DM163. |
| RISC-V virt RV32/RV64, Shakti C, AMD MicroBlaze V generic RV32 | Bare-metal application runs on hart 0. The two virt RAMFB profiles expose actual packed RGB888 and XRGB8888 scanouts through fw_cfg DMA; the display is checked after boot, brightness adjustment and idle. RV32 also lays out LVGL at 480×480. |
| SiFive U34, HiFive Unleashed U54, PolarFire SoC Icicle | Application runs on hart 1; other harts park. Dirty scanlines use PDMA channel 0 and verify completion and zero remaining bytes. U34 is QEMU's 32-bit variant of SiFive U. The U54 NOR profile reads JEDEC ID and settings over single-lane SPI from a file-backed 32 MiB IS25WP256. Two input images drive different dashboard and settings screens. |

The RISC-V runner checks ELF class, machine type, entry address, mapped sections, MISA extension bits and guest hart ID. QEMU reports zero vendor ID on some SiFive CPU models. Arm ports check CPUID, initial stack and reset vectors. ELF sizes include the simulator's trace and frame storage. [Arm FPGA boards](https://www.qemu.org/docs/master/system/arm/mps2.html) · [SiFive U](https://www.qemu.org/docs/master/system/riscv/sifive_u.html) · [PolarFire Icicle kit](https://www.qemu.org/docs/master/system/riscv/microchip-icicle-kit.html)

| Display path | Device and format | Pixel check |
| --- | --- | --- |
| I²C, Stellaris LM3S811 | SSD0303, 96×16, 1 bit, vertical pages | Mono lays out the boot page and a touch-selected tab at the native 96×16 size. The guest sends the corresponding pages to visible controller columns 36–131. |
| SSI/SPI and GPIO D/C, Stellaris LM3S6965 | SSD0323, 128×64, 4-bit grayscale | A color crop of Showcase exercises packed high/low nibbles, including intermediate gray levels. |
| Parallel TFT framebuffer, RealView PB-A8 | PL111, 800×480 or 320×240 RGB565, 320×240 indexed 8-bit color, and 240×536 XRGB8888 | PL081 copies the display buffer in bounded transfers. Each completion is acknowledged before enabling scanout. |
| Virtio MMIO GPU, Arm virt Cortex-A15 | 320×240 B8G8R8X8 virtual scanout | Guest creates a 2D resource, attaches backing memory, uploads pixels, binds scanout 0 and flushes. The checker requires five successful control-queue completions and verifies the displayed RGB bytes. |

The display tests start from verified application captures and replay pixels through separate controller guests. The runner reads QEMU's graphical console with `screendump` and checks every RGB byte against an independent conversion, including the 4× magnification of the two OLED models. Under the qualification output directory (e.g. `target/qemu-matrix/`), images and DMA counts are written to `panels/`. The dimensions and input crop of every case are recorded there. [Stellaris device wiring](https://github.com/qemu/qemu/blob/v11.0.0/hw/arm/stellaris.c) · [RealView device wiring](https://github.com/qemu/qemu/blob/v11.0.0/hw/arm/realview.c) · [Virtio 1.2 GPU device](https://docs.oasis-open.org/virtio/virtio/v1.2/virtio-v1.2.html)

The PL111 set also includes 480×480 and 1024×600 framebuffers produced by the corresponding native-size LVGL application. Each simulated controller emits its own screenshot. The nRF51 micro:bit fixture scans a 5×5 crop of two verified application frames on its three GPIO rows and nine column pins. The host decodes the register readback carried by its UART and verifies TIMER0 advanced. The B-L475E-IOT01A fixture shifts both DM163 current and PWM banks over GPIO. It repeatedly pulses one row per capture and checks every RGB byte in all eight 800×800 magnified row captures. These two fixtures test small-display transports using application crops. [STM32L475 peripherals modeled by QEMU](https://www.qemu.org/docs/master/system/arm/b-l475e-iot01a.html)

The same nine public display drivers run on Cortex-M3, RV32 and RV64. The runner requires identical raw command streams across all three. For ST7789, ILI9341, ILI9488, GC9A01 and RM67162 it checks the initialization, memory access control, color mode, final address window and RGB565/RGB666 wire bytes. Cases include a rotated 135×240 surface with offsets, a 240×240 round-panel controller and a 240×536 AMOLED controller. SSD1306, SH1106 and ST7565 send a two-column dirty span and suppress the identical repeat. SSD1680 uses a 296×128 plane and exercises full, partial and fast refresh commands. Under the output root (`target/qemu-matrix/`), `drivers/commands.bin` and `drivers/commands.json` contain the actual guest bus calls. These checks cover driver commands and pixel payloads. Physical QSPI lane timing, DSI packets, optical round masks and e-paper waveforms are outside that measurement.

The I²C sensor test attaches a TMP105 and a file-backed AT24C EEPROM to a modeled MPS2 expansion bus. The CPU boots with external temperatures of +23.5 °C and −5.5 °C, reads saved brightness from the EEPROM, and writes back the two raw sensor bytes. The host checks the entire EEPROM image and both application pages against independently seeded models. Both peripheral images and input data are local to the test. [QEMU MPS2 bus map](https://github.com/qemu/qemu/blob/v11.0.0/hw/arm/mps2.c)

To run a single layer:

```sh
python3 tools/qemu/run.py --offline --machine mps2-an505 --demo settings
python3 checks/qemu/check-panels.py --frames target/qemu-matrix
python3 checks/qemu/check-drivers.py --offline
python3 checks/qemu/check-sensor.py --offline
```

The panel checker consumes the raw captures produced by qualification. Use `--raw` to export those bytes in an individual run. For a non-default machine, the output directory includes the machine name so comparisons can share one output root.

## Comparing performance

The M55 benchmark runs the scalar and Helium rasterizers on both update policies. The CSV names the raster backend for every sample. The corresponding JSON reports how many eight-pixel vectors each capture used since the previous checkpoint. A separate nine-checkpoint LVGL trace also compares the scalar and vector images byte for byte.

Under the output root (`target/qemu-matrix/`), `performance/samples.csv` contains raw samples from five cold boots per policy and application board that supports Settings. `performance/result.json` includes P50, nearest-rank P95, worst, ELF/trace hashes and image hashes. Both policies run the same instrumented ELF, ordered inputs and presentation cadence. Full mode forces scene reconstruction at model commit; damage handling stays enabled. Measure the first presentation separately from engine creation. Subsequent samples surround input dispatch and presentation separately; checkpoint export and counter logging occur outside those windows.

QEMU uses fixed TCG instruction pacing (`-icount shift=2,sleep=off`). The Arm columns count the board model's SysTick ticks, with window overflow rejected. The RISC-V columns read the low 32 bits of `minstret` within each short window. Compare counts on the same board and QEMU version. These instrumented costs include reading the counters. They do not predict physical frame time, caches, SDRAM contention, interrupt latency or panel response. [QEMU instruction counting](https://www.qemu.org/docs/master/devel/tcg-icount.html)

`drivers/wire.json` projects the last verified driver update onto chosen bus clocks. The default assumptions are 400 kHz I²C (one address and control byte per driver call plus ACKs), 40 MHz SPI, 10 MHz 8-bit 8080 and the Waveshare RM67162 board's 40 MHz QSPI header and four-lane pixel transfer. These are ideal clocked-transfer lower bounds. Controller setup, chip-select gaps, stretching, optical refresh, DMA waits and vertical blanking require separate timing evidence. Pass clock overrides to reproduce another bus setting.

```sh
python3 checks/qemu/wire.py --commands target/qemu-matrix/drivers/commands.json --i2c-hz 100000 --out target/qemu-matrix/drivers/wire-100k.json
```

## Interactive display

Start a persistent Cortex-M4 and open its panel in a browser with

```sh
python3 tools/qemu/run.py --demo lvgl --live --open
```

Select any of the eight demos above, or omit `--demo` for the native three-page app. The URL printed by the runner listens on `127.0.0.1`. Add `--port 8765` for a fixed port. Click, drag or scroll on the canvas. Tab and arrows move focus, Enter activates a control, + and − adjust, and Esc goes back. Closing the runner with Ctrl+C also stops its QEMU guest.

Focus a text field to type, paste or use the system input method. The browser forwards preedit, commit, cancellation, caret movement and backspace to the focused guest editor. A focus generation on each event protects the new field from delayed input. On the native Profile page the password field masks both committed text and preedit. The editor summary in `/state` reports the focused control, its rectangle, and the byte count and hash of the displayed text.

The browser forwards raw input and displays the guest framebuffer. A single guest owns its engine, focus and app model across requests. Timing follows the guest's next requested wakeup. The guest blocks in the semihosting console when waiting for input. `/state` returns the current guest page ID, focus key, dimensions, frame number and next wakeup. `/frame.png` returns the most recent displayed frame.

For an automated test of the live console, run the command below. It boots a second persistent guest, sends the bundled trace at its recorded times and checks its captures against the batch run and host full redraw.

The native Profile replay opens the name field with a touch and captures the keyboard, including the `123`, `ABC`, `Space`, `Sym` and `OK` bottom row. It taps Space, sends the platform preedit `ni`, commits `你` and taps OK. The live check verifies the field owner and displayed text at all three checkpoints. The final frame must contain the name field with the keyboard dismissed.

```sh
python3 tools/qemu/run.py --demo lvgl --check-live
```

## Official LVGL C reference on the same Cortex-M4

The C reference runner builds the pinned LVGL 9.6.0 Widgets Demo for the host and AN386 using the same fonts, seed, simulated ticks and pointer samples. It drives 22 checked states at 320×240, 800×480 and 240×536, covering keyboard editing, the birthday overlay, revenue chart gestures, the speed scale, Shop notifications, theme changes and return navigation. It compares physical input samples, widget observations and complete PPMs at all 66 checkpoints. [Scenario matrix and cross-implementation runner](../../checks/lvgl-reference/README.md)

With CMake, Ninja, a native C/C++ compiler and an Arm GNU toolchain containing newlib and rdimon semihosting, run

```sh
python3 checks/lvgl-reference/run_reference.py
```

The host configuration fetches the archive using the pinned URL and SHA-256 in the shared harness. Pass `--upstream /path/to/lvgl-80ca777e37a2b176770726a02e07a6fb79ef0b39` to reuse an already verified source tree offline. The runner exports PNGs, PPMs, input traces and the exact comparison report to `target/qemu/upstream`.

On Debian or Ubuntu, the toolchain packages are `gcc-arm-none-eabi`, `libnewlib-arm-none-eabi` and `libnewlib-dev`. When using a compiler distributed without a C library, set `QEMU_M4_NEWLIB_INCLUDE` to the matching newlib header directory and `QEMU_M4_NEWLIB_LIB` to the Cortex-M4 soft-float multilib directory containing `libc.a`, `libm.a` and `librdimon.a` at initial CMake configuration. The C reference uses the AN386 SRAM banks and a reset vector independent of the Rust firmware. [Debian newlib](https://packages.debian.org/bookworm/libnewlib-arm-none-eabi) · [QEMU semihosting options](https://www.qemu.org/docs/master/system/invocation.html)

Cross-implementation replay and physical panel fixtures can be generated with the command below. The native board runner also accepts `--demo lvgl` with `--size 800x480`, `240x536`, `480x480` or `1024x600`, or `--demo mono --size 96x16` with a matching trace, or `--live` for an interactive panel. Without a size option it uses 320×240 and its bundled trace.

```sh
python3 checks/lvgl-reference/compare.py
```
