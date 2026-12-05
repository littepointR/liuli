# 内置面板与触控驱动

:::lead
开箱即用的彩屏初始化指令、差量单色屏幕刷新、电子纸局刷及主流触摸数据包解码。
:::

:::specs
分类: 外设驱动 | 彩屏序列: 5 款 | 单色协议: 4 款 | 触控解码: 4 款免堆解码器
:::

## 面板与触控方案

:::tabs
@tab 彩色面板驱动
```rust
use liuli::render::drivers::{
    DisplayCmdBus, Gc9a01, Ili9341, Ili9488, InitCommand, PanelConfig, Rm67162, St7789,
};

static OVERRIDE_CMDS: [InitCommand; 1] = [InitCommand::new(0xB2, &[0x0C, 0x0C, 0x00, 0x33, 0x33])];
let mut lcd = St7789::new(bus, PanelConfig::new(240, 320))
    .with_extra_init(&OVERRIDE_CMDS); // 也可用 with_init_override 完全替换内置初始化序列
lcd.init()?;

let mut amoled = Rm67162::new(qspi_bus, PanelConfig::new(240, 536));
amoled.set_brightness(200)?;
```
@tab 单色屏幕与电子纸
```rust
use liuli::render::drivers::{EpdRefreshMode, Sh1106, Ssd1306, Ssd1680, St7565};
use liuli::render::mono::{changed_columns, MonoFrame};

let mut oled = Ssd1306::new(i2c_bus, 128, 64);
oled.flush_mono_diff(&prev_frame, &next_frame)?;

let mut sh = Sh1106::new(bus, 128, 64).with_col_offset(2);
sh.flush_pages_diff(&prev_frame.0, &next_frame.0)?;
let mut cog = St7565::new(bus, 128, 64).with_contrast(0x20);

let mut epd = Ssd1680::new(spi_bus, 128, 296);
epd.init()?;
epd.flush_bw_rect(dirty_rect, bw_bytes, EpdRefreshMode::Partial)?;
```
@tab 触控芯片解码器
```rust
use liuli::prelude::{Point, TouchPoint};
use liuli::render::drivers::{Cst816Decoder, Ft3168Decoder, Gt911Decoder, Xpt2046Calibrator};

let mut pts = [TouchPoint::new(0, Point::zero()); 5];
let count = Ft3168Decoder::decode(&raw_i2c_buf, &mut pts);
let gt_cnt = Gt911Decoder::decode(status_byte, &gt_regs, &mut pts).unwrap_or(0);
let cst = Cst816Decoder::decode(&buf6);
let pt = xpt_calibrator.map(raw_x, raw_y);
```
:::

## 驱动与注意事项

| 驱动或组件 | 适用面板与场景 | 工程注意事项 |
|---|---|---|
| `St7789` / `Ili9341` / `Ili9488` / `Gc9a01` / `Rm67162` | RGB565 SPI / QSPI 彩色屏幕 (`DisplayCmdBus`) | 按实际模组在 `PanelConfig` 填写 `x_offset` / `y_offset` |
| `Ssd1306` / `Sh1106` / `St7565` | 1bpp 单色点阵屏 (`MonoFrame`) | `Ssd1306` 提供 `flush_mono_diff`/`flush_mono_frame`，`Sh1106`/`St7565` 使用 `flush_pages_diff(&prev.0, &next.0)` |
| `Ssd1680` | 电子墨水屏 (`EpdRefreshMode`) | 连续几次 `Partial` 局刷建议插一次 `Full` 消除残影 |
| `Gt911Decoder` / `Ft3168Decoder` / `Cst816Decoder` / `Xpt2046Calibrator` | 电容多点与电阻校准触控 | 建议接入 [`TouchTracker`](tick-sleep-signoff.md) 自动合成触摸抬起事件 |
