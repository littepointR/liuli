# 1bpp 单色降级

:::lead
单色页面通过反白、斜线纹理和边框区分状态。应用按面板的刷新能力选择动效。
:::

:::specs
模块: 单色绘制辅助与页缓冲 | 特性门: `mono` 单色绘制，`flow-motion` 可选动效 | 整屏缓冲: 1,024 B (128×64)
:::

:::playground mono-xray-lab

## 工作原理

:::cards
@item 可选弹簧动效 | 焦点与转场
启用单色流布局的动效特性后，选中条的前后缘可以分别跟随弹簧，页面切换可水平滑动。动画停止后，应用可按下一次输入或定时事件安排刷新。
@item 语义线型与原生列页直刷 | 高对比低功耗
在只有像素点亮与熄灭的黑白屏上避免细文字算法发糊，用实线、虚线与斜线明确区分层级与警戒区；页缓冲区按列八像素纵向打包，提交前仅发送实际改变的连续字节跨度。
:::

:::steps
### 1. 配置单色主题与动效
为 OLED 或液晶页面启用所需的动效。电子纸应用可选择静态主题，或在启用动效的构建中为该页面启用减弱动效选项。

### 2. 异速反白游标与双页连动滑移
选中条两端分别跟随标准与高弹弹簧参数，长按或点击物理按键时两侧先向内收紧，钻取子分支与返回上级时新旧两页同框滑动衔接，进度指示同步平滑过渡。

### 3. 页差分扫描直出总线
逐页对比相邻两帧，找出改变的列。板包负责提交改变的列，并结合输入和定时器决定何时休眠。
:::

## 典型用法

:::tabs
@tab 单色灵动弹簧页面流
```rust
use liuli::render::mono::{changed_columns, MonoFont, MonoFrame};
use liuli::text::misc_fixed::{BOLD_8X13, MEDIUM_6X10};
use liuli_widgets::page::{PageState, InkStyle};

const STYLE: InkStyle<'static> = InkStyle {
    title: MonoFont::new(BOLD_8X13).unwrap(),
    body: MonoFont::new(MEDIUM_6X10).unwrap(),
    inset: 2,
    gap: 3,
    row_height: 13,
    meter_height: 6,
    title_leading: 1,
};
// 启用 flow-motion 后可使用异速弹簧反白游标、按压内缩、进度跟随与双页滑动
let mut page: PageState<'static, { PAGE.node_count() }, 3, 1> = PageState::new(&PAGE, &STYLE, SCREEN);
page.pressed(pressed, now);
if page.draw(&mut next_frame, &values, menu, now) {
    // 仅提交 changed_columns(&prev_frame[p], &next_frame[p])
}
```
@tab 开启单色与电子纸主题
```rust
use liuli_themes::{ThemeVariant, mono};

let oled_theme = mono::theme(ThemeVariant::Dark, FontId::Small12);   // 暗色单色主题，黑底亮字
let st_theme = mono::theme(ThemeVariant::Light, FontId::Small12);    // 亮色单色主题，亮底黑字
let eink_theme = Theme::EINK_LIGHT;                                  // 静态降动效白底黑墨水，适于 SSD1680
let forced_mono = my_theme.with_color_mode(ColorMode::Monochrome1Bit);
```
@tab 自绘单色纹理与防融合字体色
```rust
use liuli_widgets::{
    contrast_text_on, draw_dashed_line, draw_series_marker, fill_pattern_rect,
    FillPattern, SeriesMarker, StrokeDash,
};

if canvas.is_monochrome() {
    fill_pattern_rect(canvas, warn_rect, FillPattern::DiagSlash { step: 3 }, props.fg, None)?;
    draw_dashed_line(canvas, p0, p1, props.fg, 1, StrokeDash::Dashed { on: 4, off: 2 })?;
    draw_series_marker(canvas, pt, SeriesMarker::Diamond, props.fg, Some(bg))?;
}
```
@tab 全控件单色保留树演示
```bash
# 原生桌面交互模拟窗口（默认 OLED 滤镜，可接 --filter oled-cyan|oled-amber|lcd|eink 或 --web）
python tools/build-ui.py --app apps/mono-demo/Cargo.toml --action run --app-features desktop -- --release --bin liuli-mono-demo

# 桌面 128x64 / 240x160 测试与无头运行
cargo test -p liuli-mono-demo --all-features --release
python tools/build-ui.py --app apps/mono-demo/Cargo.toml --action run --app-features desktop -- --release --bin liuli-mono-demo -- --headless

# 交叉编译 STM32U545 全控件展示固件（7 页全控件 + 单键物理按压内缩）
python tools/build-ui.py --app apps/mono-demo/Cargo.toml --firmware boards/nucleo-u545re-q/Cargo.toml -- --target thumbv8m.main-none-eabi --release --features showcase --bin mono-showcase
```
:::

## 配置速查

| 接口与预设 | 用途 | 适用场合 |
|---|---|---|
| `page::PageState` / `InkStyle` (`flow-motion`) | 原生列页弹簧菜单页，含异速反白条、按压内缩、双页滑移与 `set_reduced_motion` | 需要焦点和翻页动效的单色页面 |
| `Theme::MONO_DARK` / `Theme::MONO_LIGHT` / `Theme::MONO_COMPACT_DARK` / `Theme::MONO_COMPACT_LIGHT` / `Theme::mono_for_viewport` | 保留树单色主题预设（微屏与紧凑视口自适应），自带 `Density::MONO_COMPACT`、`Shape::MONO`、`ElevationScale::MONO_DARK`/`ElevationScale::MONO_LIGHT`、`Motion::MONO` 与 `ComponentParts::MONO_DARK`/`MONO_LIGHT` | 全尺寸与微屏 1bpp 保留树 UI (`128×64` / `240×160` / `240×536` / `800×480`) |
| `Engine::set_focused_pressed` / `try_set_focused_pressed` | 将物理按键持续按压态注入当前聚焦节点，实时驱动单色/彩色按压内缩形变 | 单键硬件与板级长按交互 |
| `IndicatorShape::Invert` / `INVERT_ALPHA` | 子内容之后执行的像素异或反白指示器（`*px ^= 0xFFFF`），滑过标签或图形时逐像素实时反转文字与图标 | 单色滑块式标签栏与选中条 |
| `SpringCursor` / `MONO_DEFAULT_POINTS` / `MONO_DEFAULT_CURVE` / `MONO_BOUNCY_POINTS` / `MONO_BOUNCY_CURVE` / `MONO_SPRING_CURVE` | 异速双缘弹簧游标（后缘标准阻尼、前缘微过冲弹跳、按压内缩与 `invert_rounded_rect` 反白绘制） | 自定义单色列表、聚焦高亮条与面板游标 |
| `ColorMode::Monochrome1Bit` / `contrast_text_on` / `is_high_contrast_mono` | 声明单色渲染模式并反选反白内字体色（自绘控件首选 `canvas.is_monochrome()` 继承标记，`is_high_contrast_mono` 保留用于显式配色对比判断） | 所有自绘控件与全局单色切换 |
| `FillPattern` / `StrokeDash` / `SeriesMarker` | 1bpp 斜线/网纹填充、虚线与图例点标记 | 仪表、趋势图、异常警示区 |
| `MonoFrame<W, P>` / `Density::MICRO` | 列页打包 1bpp 帧缓冲与 `128×64` 紧致排版规范 | `< 32 KiB Flash` 极限硬件 |
| `mono-design-system` / `AsciiImeDict` / `ime-zh-font` | 仅装配微屏保留树必需部件并剥离彩色 `surfaces`/`layers`；默认精简 ASCII 输入词库且未引用的拼音词表由链接器剔除，示例包（如 `apps/mono-demo`）另提供 `pinyin` 开关，中文字库通过 `liuli-widgets/ime-zh-font` 按需嵌入 | Flash / RAM 受限的无堆单色保留树固件 |
| `tools/build-ui.py` (`liuli-aux-v1` + `[package.metadata.liuli.capabilities]`) | 从应用容量规划 与清单裁剪声明自动收敛 `MAX_*` 池与渲染能力开关 | 与具体单色终端一并链接最小静态存储 |
| `apps/mono-demo`（`--bin mono-showcase`） | 7 页零堆全控件单色保留树集成示例与 U545 实板双模式回归参考 | 新控件在 1bpp 微视口的整体验证 |
| `liuli_sim::window::{DesktopWindow, DisplayFilter}` | 原生桌面模拟窗口，内置 OLED/LCD/E-Ink 滤镜、F1–F12 调试快捷键与单键按压回放 | 单色交互动画调优与板机一致性验证 |
