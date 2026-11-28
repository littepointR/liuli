# NUCLEO-U545RE-Q · I²C OLED

128 × 64 黑白屏使用 `liuli-widgets` 的多级菜单。上方显示当前百分比和进度条，下方显示 B1 操作提示。进入 **Level → Presets** 可以选择 25%、50%、75% 或 100%，**Level → Reset to 0%** 可归零。进入 **Display** 可切换正常和反显。复位后从 25% 和正常显示开始。

| 蓝色 B1 的操作 | 松手时的行为 |
|---|---|
| 短按，少于 0.6 秒 | 焦点移到下一项 |
| 长按，0.6 秒至不足 2 秒 | 进入分支或执行当前选项 |
| 按住至少 2 秒 | 返回上一级，恢复原条目的焦点和滚动位置 |

B1 使用 PC13 输入、下拉和 30 ms 去抖。一次按压在松开时只产生一个原始输入事件。焦点、切层、滚动和返回均由菜单控件和引擎处理。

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
python tools/build-ui.py --app boards/nucleo-u545re-q/Cargo.toml --locked --offline -- --release --target thumbv8m.main-none-eabi --bin oled
llvm-objcopy -O ihex boards/nucleo-u545re-q/target/thumbv8m.main-none-eabi/release/oled oled.hex
STM32_Programmer_CLI -c port=SWD sn=SERIAL mode=UR reset=HWrst -d oled.hex -v -rst
```

含预构建固件的 SDK 可直接写入 `boards/nucleo-u545re-q/firmware/oled.elf`。应用用 RGB565 条带绘制，板包将其转换为 1,024 字节页缓存。每位对应同一列的一行像素，每页高 8 行。一次局部重绘只发送变化的页，成功收到 STOP 后才标记该页已同步。

## 自动验证

宿主测试覆盖跨页局部更新和 I²C 失败后续传。诊断固件增加一个 SWD 输入槽和帧状态字；日常固件只采样 B1。

```sh
cargo test --manifest-path boards/nucleo-u545re-q/Cargo.toml --lib --locked --offline
python tools/build-ui.py --app boards/nucleo-u545re-q/Cargo.toml --locked --offline --action run -- --example reference --release -- target/u545-reference
python tools/build-ui.py --app boards/nucleo-u545re-q/Cargo.toml --locked --offline -- --release --target thumbv8m.main-none-eabi --bin oled --features diagnostics
llvm-objcopy -O ihex boards/nucleo-u545re-q/target/thumbv8m.main-none-eabi/release/oled oled-diagnostics.hex
STM32_Programmer_CLI -c port=SWD sn=SERIAL mode=UR reset=HWrst -d oled-diagnostics.hex -v -rst
python boards/nucleo-u545re-q/verify.py --serial SERIAL --elf boards/nucleo-u545re-q/target/thumbv8m.main-none-eabi/release/oled --reference target/u545-reference
```

桌面回放使用独立的上游点阵图集，逐像素核对标题和底部按键提示。实板验证器先核对板型和 Flash 镜像，再通过 SWD 注入 B1 高电平持续时间。模拟按压与实际 GPIO 采样进入同一去抖和时长识别路径。12 个检查点覆盖三级菜单、焦点移动、50% 预设、逐级返回与反显。每次读回均核对 8,192 个像素和 I²C 传输完成状态。面板的物理出光方向和亮度需要光学观察。

2026-11-28 的实板复测中，OLED 在 `0x3C` 应答，菜单回放的 12 帧均与宿主参考逐字节一致。刷回日常固件后，25% 首页的 1,024 字节与参考相符，8 个 OLED 页均已完成 I²C 写入。实际屏幕芯片型号未知，本次按 SSD1306 兼容协议验收。
