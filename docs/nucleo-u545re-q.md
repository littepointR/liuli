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

本板包使用 STM32CubeU5 的 ST LL 接口配置时钟、GPIO 和 I²C，CMSIS 提供内核与 SysTick 接口。示例按 SSD1306 的内部电荷泵和页寻址方式初始化，探测七位地址 `0x3C` 和 `0x3D`。断线导致写入失败后，固件每 500 ms 尝试重新连接，成功后刷新全屏。参考板采用默认跳线和关闭 TrustZone 的启动配置。[ST 板卡手册 UM3062](https://www.st.com/resource/en/user_manual/um3062-stm32u5-nucleo64-board-mb1841-stmicroelectronics.pdf)

## 构建与烧录

从仓库或解压的离线 SDK 根目录执行。构建主机需要 Rust、Python 3.11 或更新版本，以及带 ARM 目标的 Clang；安装 Rust 目标后可离线构建。用 STM32CubeProgrammer 的 `-l st-link` 列出探头，把命令中的 `SERIAL` 替换为该板的序列号。

```sh
rustup target add thumbv8m.main-none-eabi
cargo build --manifest-path boards/nucleo-u545re-q/Cargo.toml --locked --offline --release --target thumbv8m.main-none-eabi --bin oled
llvm-objcopy -O ihex boards/nucleo-u545re-q/target/thumbv8m.main-none-eabi/release/oled oled.hex
STM32_Programmer_CLI -c port=SWD sn=SERIAL mode=UR reset=HWrst -d oled.hex -v -rst
```

三块板通过 `apps/liuli-menu-demo` 共享一份行、列、标题、进度条、菜单和说明文字声明，以及同一棵 `Menu`。U545 使用 `liuli-widgets/mono` 把这份声明直接绘制到单色页缓冲；默认的 `motion` 板级特性启用焦点、滚动、切页、按压及进度动效。`--no-default-features` 会裁掉动效状态和周期绘制调度。运行时的 `set_reduced_motion` 则可在有动效的版本中立即收束运动。H743 和 S3 将同一声明挂入保留树，获得触摸命中、主题样式和自适应单双栏。

本固件直接绘制到两个 1,024 字节的单色页缓冲。每个字节表示同一列的 8 个像素。ST LL 驱动使用 I²C 中断，逐页发送首个至末个变化列之间的数据。全部传输收到 STOP 后再发布已提交帧。传输期间可以继续采样 B1，下一帧按当前时间绘制。连接恢复后强制完整发送一次。链接器将整个镜像限制在 32 KiB Flash，并将静态区和栈共同放入 6 KiB SRAM。

## 自动验证

诊断固件提供真实时钟 B1 脉冲、可单步推进的回放时钟、传输确认和耗时直方图。日常固件从板载 B1 采样。

```sh
cargo test --manifest-path boards/nucleo-u545re-q/Cargo.toml --lib --locked --offline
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

运行 `python checks/cost-probe/menu.py` 可交叉编译日常固件，检查链接符号、尺寸和重构前保存的画面摘要。关闭动效后链接结果移除了弹簧计算。另一个对照在关闭单色动效的基础上开启保留树菜单转场和高度样式，但仍只使用单色后端。静态 RAM 相同，两个增强路径的绘制和转场符号都未链接；完整镜像为 19,088 B。该次编译相差 8 B，其中 `AnimatedDemo::frame` 的机器码相差 6 B。
