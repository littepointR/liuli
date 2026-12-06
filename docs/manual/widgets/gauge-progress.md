# 仪表盘与加载圈

:::lead
用整数角度绘制指针仪表，可选开口表盘或 360° 整环。另有分段报警弧、进度条与加载圈。
:::

:::specs
分类: 仪表与进度 | 节点: 1 | 状态: 整数或毫秒时间戳 (零堆) | 单色: 细线外框与分段对比
:::

:::playground wg-gauge

## 视觉表现

:::cards
@item 指针表盘与报警分级 | 仪表外观
工业表盘以定点三角查表准确绘制刻度与轴针；分段弧支持定义警告与危险起点阈值；进度条自动沿圆角填充展示百分比。
@item 1bpp 清晰轮廓与空实段 | 二值策略
单色屏舍去低对比灰弧底轨，降级为一像素细腻圆周外框配实体指针；分段弧通过加长弧节与实心间隔明确标识报警高段位。
:::

## 交互方式

:::cards
@item 只读监控与平滑动效 | 数值随动
仪表组专注实时遥测展示，需用户拨盘调参时请选用[弧形旋钮](arc-knob.md)。挂接状态动画后读数跃变会自动丝滑扫针。
@item 零布局重绘加载圈 | 性能优化
将加载圈键号纳入仅重绘过滤名单后，每帧转圈扫动直接复用上帧布局几何位置，彻底省去整棵控件树的重测量时间。
:::

## 接入示例

想让报警色固定在对应量程，可以把渐变设在已点亮的 `Indicator` 上。在页面的 `Gauge` 中写 `parts: Gauge::parts().indicator(PartStyle::new().fill(&SCALE));`，其中 `SCALE` 是静态的 `PartFill::along_track` 色表。指针转动时不会拉伸色表。详见[部件填充](../features/styles-and-themes.md)。

页面示例使用 `use liuli_widgets::dsl::*;` 导入控件名。

:::tabs
@tab 页面 DSL
```rust
const METER_OUT: Output = output!(value(NodeKind::Custom), [v = Fields::Load.source()], v);
const CPU_RING: GaugeDial = GaugeDial::new(-90, 360);

page! { page TELEMETRY(Key(1)) {
    inputs: Fields;
    theme: Theme::DARK;
    Column {
        gap: 6;
        // 1. 原生进度条（Output::progress 局部刷新）
        ProgressBar(Key(401)) { width: Fill; height: Px(8); value: load; }
        // 2. 仪表盘、极简指示条与加载旋转圈
        Gauge(Key(400)) {
            dial: &CPU_RING; range: 0..=100; value: model.load; ticks: 6; diameter: 88; label: "CPU";
        }
        Meter(Key(404)) { range: 0..=100; value: model.load; output: &METER_OUT; }
        Spinner(Key(402)) { diameter: 28; now: model.now; }
        // 3. 分段告警弧自定义节点
        Custom(Key(405)) { size: (Px(96), Px(64)); }
    }
}}

page! { interactions(m) {
    paint_only(Key(402)) => true; // 加载圈旋转仅重绘，跳过整树布局
    paint(Key(405), props, canvas) => paint_segmented_arc_gauge(m.power, 12, 7, 10, "PWR", props, canvas);
}}
```
@tab Rust 构建器
```rust
let mut ui = ThemedUi::new(root, theme);
ui.gauge(
    Key(400),
    Gauge::new(model.load)
        .range(0..=100)
        .ticks(6)
        .diameter(88)
        .label("CPU"),
)?;
ui.progress_bar(Key(401), model.load)?;
ui.spinner(Key(402), 28, now)?;
```
@tab 分段弧与仅重绘优化
```rust
// 让加载指示器旋转时跳过 Flexbox 重布局，并开启指针值平滑随动：
fn animation_paints_only(k: Key) -> bool { k == Key(402) }

// 默认开启 widget-behaviors 时 gauge、meter 与 spinner 已自完备绘制；
// paint_segmented_arc_gauge 或关闭默认特性时在 paint_model 回调：
fn paint_model(_m: &Model, k: Key, props: &StoredProps, canvas: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    match k {
        Key(405) => paint_segmented_arc_gauge(8, 12, 7, 10, "PWR", props, canvas),
        _ => Ok(()),
    }
}
```
:::

真实工程实例：[告警编辑页仪表](../../../apps/alarms/src/lib.rs) · [设备诊断进度条](../../../apps/settings/src/pages/dashboard.rs) · [独立 Catalog 仪表对比](../../../crates/widgets/examples/catalog.rs)

## 接口速查

### 特殊属性与语义约束

- **原生 `ProgressBar`**：通过 `value: field;` 自动编译为 `Output::progress` 局部更新（也可使用 `range: min..=max;` 归一化比例），并用 `ComponentParts::with_progress` / `ThemedUi::progress_bar_styled` 定制轨道与填充圆角。
- **`Gauge`、`meter` 与 `spinner` 约束**：`Gauge` 在 `min > max` 时返回 `BuildError::InvalidRange`；`meter` 与 `meter_component` 默认在开启 `widget-behaviors` 下自完备绘制（支持 `output: &METER_OUT;` 局部更新数值）；`spinner` 依赖 `now: InstantMs` 推算相位，强烈建议在 `interactions` 中配置 `paint_only(KEY) => true;` 跳过无意义的 Flexbox 重排。
- **分段告警弧**：`paint_segmented_arc_gauge` 根据 `warn_from` 与 `danger_from` 自动着色并在单色屏下调用 `canvas.is_monochrome()` 切换加长高对比弧段。

### 页面 DSL 语法

```rust
ProgressBar(KEY) { value: load; height: Px(8); }
Gauge(Key(400)) { value: model.load; range: 0..=100; diameter: 88; label: "CPU"; }
Meter(Key(404)) { range: 0..=100; value: v; }
Spinner(Key(402)) { diameter: 28; now: now; }
```

### 接口与状态速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `Gauge` / `Gauge::parts` / `paint_gauge` | 定点 `sin_cos_q12` 指针仪表 | `value`/`range`/`dial`/`ticks`/`diameter`/`label`/`with_parts`/`transitions` |
| `GaugeDial::new(start_deg, sweep_deg)` | 右侧为 0°，正扫角顺时针，负扫角逆时针 | 默认 `GaugeDial::DEFAULT` 从 135° 扫过 270°。扫角可取 ±1° 到 ±360°；整环刻度均布，接缝不重复画刻度。 |
| `meter` / `meter_component` / `paint_meter` | 自完备极简数值条/指示表与绘制函数 | `range` 与 `value`，自动响应单色继承；含声明式组件封装 |
| `radial::{RadialScale, DialFace}` | 可配置角度扫角、主次刻度与指针的圆形仪表基础几何 | 用于定制刻度密度、多弧轨或位图指针仪表 |
| `paint_segmented_arc_gauge` | 分段告警阈值弧形仪表 | 设定 `warn_from`、`danger_from` 与标签文字，自动读取 `canvas.is_monochrome()` |
| `ThemedUi::progress_bar` / `progress_bar` / `ThemedUi::progress_bar_styled` | `0..=100` 百分比进度条 | `progress_bar_styled` 接收 `Parts<ProgressBar>` 定制局部外观 |
| `ThemedUi::spinner` / `spinner` / `paint_spinner` | 毫秒时间驱动加载圈 | 建议注册 `App::animation_paints_only` 配 `state_motion(MotionState::Value)` |
