# QEMU qualification

Run `python3 checks/qemu/qualify.py --offline` from the repository root to compare the application replays, controller readbacks, driver commands and performance counters. Results go to `target/qemu-matrix/summary.json`.

The Rust crate builds the guest replay firmware and the native full-render reference. This directory owns the measurement code, expected results, qualification traces and shared C fixture interface. Each display board declares its adapter in the `screen.firmware` field of its board manifest. The Arm LVGL reference uses the [AN386 board support](../../boards/mps2-an386/lvgl/) and the [LVGL comparison harness](../lvgl-reference/).

For interactive sessions and single-board replay commands see the [QEMU launcher](../../tools/qemu/README.md).

## Comparing a page migration

Run the same qualification harness on both source trees, using the same Rust and QEMU versions. Keep each output directory so it can serve as an independent input to the comparison.

```sh
python3 checks/qemu/qualify.py --offline --out target/page-execution/before/matrix
python3 checks/qemu/qualify.py --offline --baseline target/page-execution/before/matrix --out target/page-execution/after/matrix
```

Run the first command from the [frozen reference with matching replay observers](../demo-migration/unified-page.md#重建参照). Pass absolute paths if the checkouts have separate target directories. To compare already completed runs, add `--compare-only` to the second command. The comparison checks the input digest, clock, display size and format, full framebuffer digest, visible keys, logical page, focus and scroll offsets. `comparison.json` gives per-record differences in median, 95th percentile and worst dispatch and present cost, with the unit for each machine. The guest also compares every framebuffer byte with a separately rebuilt desktop frame before writing the report.

The [production OLED replay](../../boards/nucleo-u545re-q/tests/qemu/README.md) exercises the 6 KiB board budget and the submitted SSD1306 bytes.
