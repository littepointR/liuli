# Widgets Demo reference scenarios

This suite drives the LVGL 9.6.0 Widgets Demo and Liuli's Profile, Analytics and Shop screens with real input. The scenario contract lists 22 observable outcomes in order. Each implementation derives coordinates from its own layout. The capture sizes are 320×240, 800×480 (H743) and 240×536 (ESP32-S3). [Scenario contract](intents.tsv)

From the repository root, with Python 3.11+, CMake, Ninja, Cargo, QEMU, the Rust Thumb target and an Arm GNU toolchain with newlib and rdimon, run

```sh
python3 checks/lvgl-reference/compare.py
```

For offline execution, supply the original LVGL source tarball and use cached Cargo dependencies. Both forms verify the archive against SHA-256 `1c10f77b8e5e7776366d56de5645958f3312b3926b71a2a811d819fc0ad0cbaa`. The comparison also accepts `--upstream <directory>` when the caller has independently verified an unpacked source tree. The report records which verification path was used. [Source pin and build settings](CMakeLists.txt) · [Runtime configuration](lv_conf.h) · [Board toolchain setup](../../tools/qemu/README.md)

```sh
python3 checks/lvgl-reference/compare.py --offline --archive target/lvgl-reference/upstream.tar.gz
```

Open `target/lvgl-semantic/index.html` to compare the two Cortex-M4 images by panel and intent. The suite checks pixels within each implementation. For LVGL, it compares the native and Cortex-M4 traces and PPMs byte for byte. For Liuli, it compares every board image with both the forced full repaint in the board runner and the separately generated RGB565 from the public host session. It also checks the timestamp and order of the physical inputs and checkpoints in each implementation.

| Behavior | Shared checks | Observed policy differences |
| --- | --- | --- |
| Profile and editing | Enter Profile, open the name field, tap the rendered q key and close the keyboard. | LVGL starts the name field empty and the keyboard supplies a dismiss key. Liuli starts with Elena Smith and this trace uses Back. Both preserve the typed q on dismissal. |
| Birthday | Open the calendar, select day 15 and return to Profile with the edited date retained. | LVGL opens January 1990 and commits on day selection. Liuli uses June 1995, maintains a draft and requires Apply. |
| Analytics | Hold a visible revenue group, release, pan horizontally and select again, end another gesture and reveal the Network Speed scale. | LVGL uses transient press readouts. Liuli can pin a group on release. LVGL uses release after panning to end a gesture. Liuli also exercises device pointer cancellation. Sample indices, units and chart geometry belong to each implementation. |
| Shop and appearance | Scroll to Notifications, press without activating, cancel, toggle by tapping, choose a new accent, then revisit all three tabs. | The reference changes the page theme through a floating palette. Liuli exposes its palette in the header. The reference cancels a checkbox by dragging away. The Liuli panel trace sends a lost contact. |

Liuli additionally renders five native scenes for each of Arabic RTL with dark theme and large text on the portrait panel, long English with large text on the compact landscape panel, and Chinese with large text on the wide panel. The host checks incremental rendering against a full repaint, inspects field and keyboard bounds, uses actual chart input, and scrolls to product prices. The gallery links these sources separately because the pinned English LVGL demo supplies its own language and font assets.

## Artifacts and physical panel input

The `--out` option overrides the default `target/lvgl-semantic` directory.

| Path under output | Contents |
| --- | --- |
| `upstream/<size>/` | LVGL framebuffer in PPM and PNG, input samples with LVGL milliseconds, intent list and observed widget values. |
| `native/<size>/` | Independent Liuli screenshot per checkpoint in PNG and row-major little-endian RGB565, `input.trace`, `states.tsv`, `observations.tsv` and `metrics.tsv`. |
| `board/<size>/lvgl/` | Actual Cortex-M4 screenshots and per-frame report including visible keys, frame hashes, reset vector and firmware hash. |
| `adversarial/<size>-<variant>/` | Raw input, screenshots, state and render counters for the language, direction, font and theme cases. |
| `result.json` | Scenario and viewport mapping, per-renderer hashes, event clocks, software render counts, checked firmware, font and image asset hashes. |

Generate just the physical board fixtures from the same consumer using

```sh
cargo run --locked --offline -p liuli-lvgl-widgets --example semantic-reference -- 800 480 target/lvgl-semantic/native/800x480
cargo run --locked --offline -p liuli-lvgl-widgets --example semantic-reference -- 240 536 target/lvgl-semantic/native/240x536
```

Feed `input.trace` to the matching panel. Its `liuli-trace 1` header declares the hybrid profile and actual panel size. It uses pointer ID 0 and physical pointer, wheel, Back and shot records. SHA-256 of each `<name>.rgb565` covers exactly `width × height × 2` bytes. Firmware can compare its readback at that shot to the same raw file. Per-frame color ordering for display buses is the board adapter's responsibility. [Panel trace compiler](../../boards/panel-trace/src/lib.rs)

The software metrics distinguish the shot step from the interval since the previous shot. An idle capture has zero submitted pixels but still has an active tree and command buffer. Interval counters include inputs and actual pixel submissions, including the capture step. The initial host render precedes the first interval. Hardware bus timing, scanout, memory high-water marks and optical latency need board measurements. The reference uses a 1 ms LVGL clock and fixed seed 42. Liuli uses the recorded event clock. The gallery pairs outcomes, so elapsed milliseconds need not match between the C and Rust implementations.
