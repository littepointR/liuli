# QEMU qualification

Run `python3 checks/qemu/qualify.py --offline` from the repository root to compare the application replays, controller readbacks, driver commands and performance counters. Results go to `target/qemu-matrix/summary.json`.

The Rust crate builds the guest replay firmware and the native full-render reference. This directory owns the measurement code, expected results, qualification traces and shared C fixture interface. Each display board declares its adapter in the `screen.firmware` field of its board manifest. The Arm LVGL reference uses the [AN386 board support](../../boards/mps2-an386/lvgl/) and the [LVGL comparison harness](../lvgl-reference/).

For interactive sessions and single-board replay commands see the [QEMU launcher](../../tools/qemu/README.md).
