# 1bpp 单色降级

:::lead
针对 128×64 单色 OLED 与黑白墨水屏，以反白填充、斜线纹理、线型符号和加粗边框保留清晰层次。
:::

:::specs
模块: 单色绘制辅助与页缓冲 | 特性门: 可选 1bpp 直写模式 | 整屏缓冲: 1,024 B (128×64)
:::

:::playground mono-xray-lab

## 工作原理

:::cards
@item 语义线型替代彩屏灰阶 | 高可读性
在只有像素点亮与熄灭的黑白屏上强行算法抖动会造成细文字发糊。引擎选择实线、虚线与斜线点阵图案明确区分状态与趋势曲线。
@item 原生列页映射直刷驱动 | 极小硬件占用
专用的页缓冲区按每列 8 像素字节纵向打包，直接对齐通用 OLED 控制器页寻址格式，局部变更仅提交实际改变的连续字节区间。
:::

:::steps
### 1. 感知当前色彩能力
系统切至单色主题后，容器与控件自动关闭半透明柔和阴影并转为锐利 1 至 2 像素硬边界。

### 2. 语义重绘折线与警戒区
图表曲线自动附着菱形或圆形节点标志，阈值异常区间从渐变底纹转为 45 度斜线或网格填色，选中项全面反白反色字体。

### 3. 页差分局部扫描发送
提交屏幕前仅比对发生改动的列跨度，经通讯总线发送指令与脏列数据，极大缩短 I2C 占用时长并降低功耗。
:::

## 典型用法

:::tabs
@tab 开启单色与电子纸主题
```rust
let oled_theme = Theme::MONO_DARK;  // 黑底亮字，适于 SSD1306 / SH1106
let st_theme = Theme::MONO_LIGHT;   // 亮底黑字，适于 FSTN 工业液晶
let eink_theme = Theme::EINK_LIGHT; // 高对比度白底黑墨水
let forced_mono = my_theme.with_color_mode(ColorMode::Monochrome1Bit);
```
@tab 自绘单色纹理与防融合字体色
```rust
use liuli_widgets::{
    contrast_text_on, draw_dashed_line, draw_series_marker, fill_pattern_rect,
    is_high_contrast_mono, FillPattern, SeriesMarker, StrokeDash,
};

if is_high_contrast_mono(bg, props.fg) {
    fill_pattern_rect(canvas, warn_rect, FillPattern::DiagSlash { step: 3 }, props.fg, None)?;
    draw_dashed_line(canvas, p0, p1, StrokeDash::Dashed, props.fg, 1)?;
    draw_series_marker(canvas, pt, SeriesMarker::Diamond, 3, props.fg, Some(bg))?;
}
```
:::

## 配置速查

| 接口与预设 | 用途 | 适用场合 |
|---|---|---|
| `ColorMode::Monochrome1Bit` / `contrast_text_on` | 声明单色渲染模式并反选反白内字体色 | 所有自绘控件避坑必调 |
| `FillPattern` / `StrokeDash` / `SeriesMarker` | 1bpp 斜线/网纹填充、虚线与图例点标记 | 仪表、趋势图、异常警示区 |
| `MonoFrame<W, P>` / `flow::mono` | 列页打包 1bpp 帧缓冲与无保留树轻量菜单 | `< 32 KiB Flash` 极限硬件 |
| `Density::MICRO` | 紧致内距与低高度规范 | `128×64` 等微屏展示更多控件 |
