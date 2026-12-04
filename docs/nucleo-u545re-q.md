# NUCLEO-U545RE-Q · I²C OLED

128 × 64 黑白屏使用 `liuli-widgets` 的多级菜单。上方显示当前百分比和进度条，下方显示 B1 操作提示。进入 **Level → Presets** 可以选择 25%、50%、75% 或 100%，**Level → Reset to 0%** 可归零。进入 **Display** 可切换正常和反显。复位后从 25% 和正常显示开始。

| 蓝色 B1 的操作 | 松手时的行为 |
|---|---|
| 短按，少于 0.6 秒 | 焦点移到下一项 |
| 长按，0.6 秒至不足 2 秒 | 进入分支或执行当前选项 |
| 按住至少 2 秒 | 返回上一级，恢复原条目的焦点和滚动位置 |

B1 使用 PC13 输入、下拉和 30 ms 去抖。按住即显示按压反馈，松开时分派一次导航或激活动作。移动焦点时选中条的两端分别跟随弹簧目标，长列表的视口随选中项移动。进入和返回时两页同时滑动，中途改变方向保留当前位置和速度。修改预设会让顶部进度条跟随新值。

标题和百分数使用 X11 Misc Fixed 8×13 Bold，菜单和按键提示使用同系列 6×10 Medium。两款均按原始单色点阵绘制，包含 95 个可打印 ASCII 字符与替代字符 U+FFFD。其他应用可启用 `liuli` 的 `misc-fixed` 特性，从 `liuli::text::misc_fixed` 取得字型，按需绑定到 `FontSet`。来源、公共领域声明和可复现的生成脚本随 `liuli-text` 的 `fonts/misc-fixed/` 一起分发。[上游字体说明](https://www.cl.cam.ac.uk/~mgk25/ucs-fonts.html)

| OLED 模块 | Nucleo 接线 |
|---|---|
| SDA | Arduino D14 / SDA，默认 PB7，I²C1 AF4 |
| SCL | Arduino D15 / SCL，默认 PB6，I²C1 AF4 |
| GND | GND |
| VCC | 使用支持 3.3 V 的模块，接 3V3，SDA/SCL 上拉至 3.3 V |

本板包使用 STM32CubeU5 的 ST LL 接口配置时钟、GPIO 和 I²C，CMSIS 提供内核与 SysTick 接口。默认时钟开启 SMPS、VOS Range 1 与 EPOD Booster，锁相环 `PLL1` 将 `HSI16` 倍频至 **160 MHz** `SYSCLK`（Flash 4 等待周期并启用两路 `ICACHE`）；`I2C1` 时钟保持 `HSI16` 并启用 `PB6/PB7` Fast-Mode Plus，按 SSD1306 的内部电荷泵和页寻址方式初始化，优先以 **1 MHz Fast-Mode Plus** 探测七位地址 `0x3C` 和 `0x3D`，若无应答则自动回退至 **400 kHz Fast-Mode**。断线导致写入失败后，固件每 500 ms 尝试重新连接，成功后刷新全屏。参考板采用默认跳线和关闭 TrustZone 的启动配置。[ST 板卡手册 UM3062](https://www.st.com/resource/en/user_manual/um3062-stm32u5-nucleo64-board-mb1841-stmicroelectronics.pdf)

## 构建与烧录

从仓库或解压的离线 SDK 根目录执行。构建主机需要 Rust、Python 3.11 或更新版本，以及带 ARM 目标的 Clang；安装 Rust 目标后可离线构建。用 STM32CubeProgrammer 的 `-l st-link` 列出探头，把命令中的 `SERIAL` 替换为该板的序列号。

```sh
rustup target add thumbv8m.main-none-eabi
cargo build --manifest-path boards/nucleo-u545re-q/Cargo.toml --locked --offline --release --target thumbv8m.main-none-eabi --bin oled
llvm-objcopy -O ihex boards/nucleo-u545re-q/target/thumbv8m.main-none-eabi/release/oled oled.hex
STM32_Programmer_CLI -c port=SWD sn=SERIAL mode=UR reset=HWrst -d oled.hex -v -rst
```

三块板通过 `apps/menu-demo` 共享一份行、列、标题、进度条、菜单和说明文字声明，以及同一棵 `Menu`。板级包将单色页缓冲与 SSD1306 I²C 驱动拆分为独立成员 crate `panel/`（`liuli-u545-panel`，供 `checks/qemu` 回放固件复用），并在 `Cargo.toml` 的 `[package.metadata.b1]` 中声明单键去抖与长短按阈值（同时导出给 `b1.mjs` 浏览器单键适配器，可通过 `node boards/nucleo-u545re-q/tests/browser-b1.mjs` 验证）。U545 使用 `liuli-widgets/mono` 把这份声明直接绘制到单色页缓冲；默认的 `motion` 板级特性启用焦点、滚动、切页、按压及进度动效。`--no-default-features` 会裁掉动效状态和周期绘制调度。运行时的 `set_reduced_motion` 则可在有动效的版本中立即收束运动。H743 和 S3 将同一声明挂入保留树，获得触摸命中、主题样式和自适应单双栏。

本固件直接绘制到两个 1,024 字节的单色页缓冲。每个字节表示同一列的 8 个像素。ST LL 驱动通过 `I2C1` 的 `RELOAD` + `TCR` 三阶段零拷贝中断直接从帧缓冲推送变化列区间（先发页/列命令，再发 `0x40` 控制字节，最后零拷贝连续发出变化列数据直至 `AUTOEND STOP`），不再额外拷贝 129 字节发送暂存区。全部传输收到 STOP 后再发布已提交帧。传输期间可以继续采样 B1，下一帧按当前时间绘制。连接恢复后强制完整发送一次。链接器将 `--bin oled` 整个镜像限制在 32 KiB Flash，并将静态区和栈共同放入 6 KiB SRAM。

## 自动验证

诊断固件提供真实时钟 B1 脉冲、可单步推进的回放时钟、传输确认和耗时直方图。日常固件从板载 B1 采样。

```sh
cargo test --manifest-path boards/nucleo-u545re-q/Cargo.toml --workspace --lib --locked --offline
cargo run --manifest-path boards/nucleo-u545re-q/Cargo.toml --locked --offline --example reference --release -- target/u545-reference
cargo build --manifest-path boards/nucleo-u545re-q/Cargo.toml --locked --offline --release --target thumbv8m.main-none-eabi --bin oled --features diagnostics
llvm-objcopy -O ihex boards/nucleo-u545re-q/target/thumbv8m.main-none-eabi/release/oled oled-diagnostics.hex
STM32_Programmer_CLI -c port=SWD sn=SERIAL mode=UR reset=HWrst -d oled-diagnostics.hex -v -rst
python boards/nucleo-u545re-q/verify.py --serial SERIAL --elf boards/nucleo-u545re-q/target/thumbv8m.main-none-eabi/release/oled --reference target/u545-reference
```

桌面回放使用独立的上游点阵图集核对标题和底部提示。实板验证器先核对板型和 Flash，再从原始 B1 电平驱动同一套去抖逻辑。12 个停稳检查点覆盖三级菜单、焦点、预设、返回和反显。另有 20 个固定时刻的检查点覆盖按压、连按反向和切页中间帧。每次对照都读取已通过 I²C 提交的完整 8,192 个像素。帧时间测至面板总线确认，物理出光需另行光学测量。

重新写入日常固件后，可对该镜像执行下列验收。验证器先比对 Flash 与 ELF，再通过 SWD 切换 PC13 的内部弱上拉和弱下拉。PC13 全程保持输入模式，日常固件通过 ST LL 读取实际 GPIO 电平。验证器比对 12 个停稳画面，读取涂栈水位，最后复位回到首页。

```sh
python boards/nucleo-u545re-q/verify.py --production --serial SERIAL --elf boards/nucleo-u545re-q/target/thumbv8m.main-none-eabi/release/oled --reference target/u545-reference
```

### 重构前基线 · 2026-11-28

参考板以 HSI16 运行，两款 X11 点阵字体均在固件中，OLED 在 `0x3C` 应答。日常镜像的 12 个 GPIO 回放检查点和诊断镜像的 32 个检查点全部逐字节一致。屏幕芯片型号未知，记录对应本板的 SSD1306 兼容协议。

| 镜像 | 整个 Flash 镜像 | 静态 RAM | 回放观测栈高水位 | 合计 RAM | 6 KiB 内余量 |
|---|---:|---:|---:|---:|---:|
| 日常 | 21,028 B | 2,204 B | 3,296 B | 5,500 B | 644 B |
| 诊断 | 21,852 B | 2,756 B | 2,848 B | 5,604 B | 540 B |

两个 1,024 B 的完整页缓冲均已计入静态 RAM。栈按各自 ELF 的链接边界和实板涂栈结果独立统计，数值适用于这次启动及菜单轨迹。

| 诊断固件中的测量区间 | 样本 | 结果 |
|---|---:|---|
| 开始绘制到最后一个变化列传输完成 | 262 帧 | P50 14 ms，P95 22 ms |
| 连续有像素变化时，相邻帧的开始时间间隔 | 177 个间隔 | P50 16 ms，P95 25 ms |
| 原始 B1 按下到首张按压反馈帧提交，含 30 ms 去抖 | 11 次按压 | 平均 49.1 ms，最大 55 ms |

整段真实时钟回放共确认 85,968 字节页数据。固定时刻的中间帧回放单独运行，不计入实时性能分布。

### 共享 Menu 实板复测 · 2026-11-28

同一页和同一输入轨迹在本板分别运行带动效和裁掉动效的日常固件。下表统计完整固件的 Flash 加载跨度以及本次启动和 12 次 GPIO 检查点中的栈水位。两份 1,024 B 页缓冲、驱动静态区和栈均计入 RAM。

| 日常固件 | Flash | 静态 RAM | 实板栈高水位 | 合计 RAM |
|---|---:|---:|---:|---:|
| 默认动效 | 24,348 B | 2,204 B | 2,896 B | 5,100 B |
| 关闭动效 | 19,080 B | 2,204 B | 1,992 B | 4,196 B |

诊断固件使用同一段 11 次按压。默认动效产生 266 个已确认帧，传输 86,764 B；绘制开始至总线确认 P50/P95 为 13/22 ms，连续变化的帧起点间隔为 16/24 ms。含去抖的首次按压反馈平均 47.6 ms、最大 54 ms。关闭动效时只提交首帧和 11 次按下、松开对应的 22 帧，共传输 10,238 B。两种配置的 12 个停稳画面相同；动画版另有 20 个固定时刻与重构前逐像素相同。SWD 验证读取总线提交后的前缓冲。

运行 `python checks/cost-probe/menu.py` 可交叉编译日常固件，检查链接符号、尺寸和重构前保存的画面摘要。开启 160 MHz PLL1、`ICACHE` 与 1 MHz FM+ / 400 kHz 自适应零拷贝驱动并完成字体/存储精简后，`--bin oled` 探针结果为：默认动效 `24,024 B` Flash、`2,084 B` 静态 RAM；关闭动效 `18,304 B` Flash、`2,084 B` 静态 RAM（移除弹簧计算）；开启保留树菜单转场与高度样式占位但保持单色路径为 `18,312 B` Flash（仅多 `+8 B`）。

在实板 `NUCLEO-U545RE-Q` + `I2C1 0x3C` SSD1306（160 MHz `SYSCLK`、`ICACHE`、1 MHz FM+）复测 `--bin oled`：

| `--bin oled` 指标 | 原 HSI16 + 400 kHz 基线 | 160 MHz + 1 MHz FM+ 复测 |
|---|---|---|
| 日常版（`.bss=2,080 B` / `.data=4 B`）栈高水位 | `2,896 B` | `2,832 B`（合计 RAM `4,916 B`，6 KiB 余量 `1,228 B`） |
| 诊断版栈高水位 | `2,848 B` | `2,400 B`（6 KiB 内余量 `1,108 B`） |
| 绘制提交至总线完成 `OLED_TRANSFER_MS` | `n=266`，`P50=13 ms`、`P95=22 ms` | `n=271`，`P50=5 ms`、`P95=9 ms` |
| 连续变化帧间隔 `OLED_INTERVAL_MS` | `n=177+`，`P50=16 ms`、`P95=24–25 ms` | `n=185`，`P50=16 ms`、`P95=16 ms` |
| 原始 `B1` 按下到首帧反馈（含 30 ms 去抖） | `n=11`，均值 `47.6 ms`、最大 `54 ms` | `n=11`，均值 `41.5 ms`、最大 `49 ms` |

## 全控件单色保留树演示（`mono-showcase`）

板级包提供 `--features showcase --bin mono-showcase`，使用器件完整的 `512 KiB Flash / 128 KiB RAM` 运行无堆全控件保留树示例 `apps/mono-demo`。构建时，规划器输出当前版本的节点数、深度与文本槽位。

- **7 个交互分区（`CTL` / `SEL` / `NUM` / `CLK` / `TXT` / `VIS` / `NAV`）**：涵盖基础按钮/开关/复选/进度条、单选/列表/下拉与虚拟滚动、微数字/步进/滑块/旋钮与单位展示、日期选择/时间选择/模拟表盘与秒表、软键盘与只读/富文本编辑反馈、柱状图/折线图/饼图/仪表盘与表格数据展示，以及 HMI 状态栏/指令网格/虚拟菜单/告警条/抽屉导航。
- **单键物理交互与 U545 动效**：单键 `B1`（`PC13`）经 `Engine::set_focused_pressed` 驱动实时按压内缩与 `U545` 异速双缘弹簧游标/`IndicatorShape::Invert` 反白滑移；短按（`< 0.6 s`）在页内移焦，中按（`0.6–2 s`）激活或切换当前控件编辑态，长按（`≥ 2 s`）退出编辑/返回顶部标签栏或切往下一页；同时支持桌面端与 `240×160` 宽视口自适应排版。

### 构建、参考生成与实板校验命令

```bash
# 从仓库或离线 SDK 根目录生成 10 个 B1 检查点和 18 个运动检查点
cargo run --manifest-path boards/nucleo-u545re-q/Cargo.toml --offline --locked --release --features showcase --example showcase_reference -- target/u545-showcase-reference

# 构建两种配置，各自保留用于核对 Flash 的 ELF
python tools/build-ui.py --offline --locked --app apps/mono-demo/Cargo.toml --firmware boards/nucleo-u545re-q/Cargo.toml -- --target-dir target/diagnostics --target thumbv8m.main-none-eabi --release --features showcase,diagnostics --bin mono-showcase
python tools/build-ui.py --offline --locked --app apps/mono-demo/Cargo.toml --firmware boards/nucleo-u545re-q/Cargo.toml -- --target-dir target/production --target thumbv8m.main-none-eabi --release --features showcase --bin mono-showcase

# 将 SERIAL 替换为本板探头序列号。先写入诊断固件，核对 I²C 提交与动画帧
llvm-objcopy -O ihex boards/nucleo-u545re-q/target/diagnostics/thumbv8m.main-none-eabi/release/mono-showcase target/u545-diagnostics.hex
STM32_Programmer_CLI -c port=SWD sn=SERIAL mode=UR reset=HWrst -d target/u545-diagnostics.hex -v -rst
python boards/nucleo-u545re-q/verify_showcase.py --serial SERIAL --elf boards/nucleo-u545re-q/target/diagnostics/thumbv8m.main-none-eabi/release/mono-showcase --reference target/u545-showcase-reference --require-i2c

# 写入日常固件，再校验 PC13 的按键输入
llvm-objcopy -O ihex boards/nucleo-u545re-q/target/production/thumbv8m.main-none-eabi/release/mono-showcase target/u545-production.hex
STM32_Programmer_CLI -c port=SWD sn=SERIAL mode=UR reset=HWrst -d target/u545-production.hex -v -rst
python boards/nucleo-u545re-q/verify_showcase.py --serial SERIAL --elf boards/nucleo-u545re-q/target/production/thumbv8m.main-none-eabi/release/mono-showcase --reference target/u545-showcase-reference --production
```

### 历史复测记录 · 2026-11-30（经特性拆包、`Storage` 紧凑化与 160 MHz + 1 MHz FM+ 优化后）

> 当前启用 `output_pages!` 字段路由局部更新后的 `mono-demo` 规划为 `58` 节点、`10` 级深度、`33` 文本槽、`10` 绑定、`10` 源，链接产物 Flash 为 `465,668 B`、静态 RAM 为 `55,784 B`（详见[最新局部更新回归与双板实测](../checks/scoped-updates/review-regressions/README.md)）。以下保留 2026-11-30 特性拆包基线记录：

通过特性包 `mono-design-system`（解耦彩色 `surfaces` / `layers`）、单色/微屏能力裁剪（关闭 `MASKS`/`SHADOWS`/`PATHS`/`POINTER`/`DMA`/`METRICS` + `AsciiImeDict` 默认英文输入，中文拼音词库经 `pinyin` 按需启用）、`CmdSink` 预检单命令缓冲与 `tools/build-ui.py` `liuli-aux-v1` 自动紧缩边界（`57` 节点、`10` 级深度、`33` 文本槽、`218` 命令、`192 B` 文本、`10` 部件样式、`7` 布局扩展、`4` 特效、`1` 曲线、`3` 模态），加上 `Engine` 静态 `.bss` 构造与 `128×8` 条带暂存区，同一块 `NUCLEO-U545RE-Q` + `I2C1 0x3C` SSD1306 上实测结果对比如下：

| 配置 / 指标 | 优化前（16 MHz / 400 kHz） | 优化后（160 MHz + 1 MHz FM+） | 变化 |
|---|---:|---:|---|
| 生产版 Flash（`.vector_table+.text+.rodata+.data`） | `391,524 B` | `298,356 B`（`291.37 KB`） | `-93,168 B`（`-23.8%`） |
| 生产版 `.rodata` | `30,176 B` | `12,828 B` | `-17,348 B`（`-57.5%`） |
| 生产版静态 RAM（`.bss+.data`） | `71,488 B` | `50,464 B`（`.bss=50,460 B`） | `-21,024 B`（`-29.4%`） |
| 生产版实板栈高水位 | `17,284 B`（余量 `42,300 B`） | `8,264 B`（总栈 `80,604 B`，余量 `72,340 B`） | `-9,020 B`（`-52.2%`） |
| 诊断版实板栈高水位 | `15,284 B`（余量 `43,748 B`） | `8,328 B`（总栈 `80,052 B`，余量 `71,724 B`） | `-6,956 B`（`-45.5%`） |
| `OLED_TRANSFER_MS` | `n=56`，`P50=14`、`P95=27 ms` | `n=108`，`P50=14`、`P95=18 ms` | `P95 -33.3%`（交付动画帧数 `+92.9%`） |
| `OLED_INTERVAL_MS` | `n=35`，`P50=64`、`P95=64 ms` | `n=87`，`P50=16`、`P95=19 ms` | 稳定近 `60 FPS` |
| 原始 `B1` 按下到首帧反馈（含 30 ms 去抖） | `n=9`，均值 `102.6`、最大 `138 ms` | `n=9`，均值 `75.3`、最大 `97 ms` | 均值 `-26.6%`、最大 `-29.7%` |

诊断固件 `10` 个 `B1` 检查点均经 `I2C 0x3C` 提交且 `8,192` 像素全匹配，`18` 个连续运动检查点全匹配（累计变更页字节 `46,155 B`）；生产固件通过 `PC13` 硬件弱上下拉完成全部 `10` 个 `B1` 检查点逐像素验收。

