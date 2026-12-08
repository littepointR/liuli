# U545 OLED on Cortex-M33

From the repository root, measure a reference checkout and then the working tree. The outputs include the actual release ELF for each configuration.

```sh
python3 checks/cost-probe/menu.py --baseline target/page-execution/before --out target/page-execution/current/u545 --qemu --work-counts
```

The production ELF uses the U545 linker map and STM32 peripheral implementation. The QEMU ELF uses the same Rust entry point and board configuration, with the flash and RAM origins of MPS2-AN505 and a simulated B1 and SSD1306 transport. Both builds retain the 32 KiB flash and 6 KiB RAM limits. Each replay retains its raw input, accepted page/column transfers and reconstructed panel checkpoints. The fault case fails a transfer after two pages and checks the retry against the frozen screen. An extra settled checkpoint checks for zero payload bytes.

The stack watermark includes the replay adapter and foreground loop. MSPLIM guards the bottom of the stack. The stepped diagnostic ELF has an additional mailbox. Its stack space and samples are recorded separately. The disassembly report lists the fixed entry reservations of a direct rendering call chain from the production ELF. A branch can transfer control after restoring the caller's stack. Indirect calls, later stack adjustments and hardware interrupt nesting require separate accounting.

Virtual SysTick samples cover the first service iteration of each raw button sample. QEMU instruction-clock scaling is fixed at shift 2. The transport records payload bytes. Physical I²C timing, optical response and worst-case interrupt nesting require hardware observations.
