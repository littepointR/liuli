# 仪表盘与加载圈

:::lead
全整数定点绘制两百七十度表盘、分段报警弧、进度条与跳过布局重建的高效加载动画圈。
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

:::tabs
@tab 声明挂载
```rust
let mut ui = ThemedUi::new(root, theme);
ui.gauge(Key(400), GaugeSpec {
    min: 0, max: 100, value: model.load, ticks: 6, diameter: 88, label: TextRef::Static("CPU"),
})?;
ui.progress_bar(Key(401), model.load)?;
ui.spinner(Key(402), 28, now)?;
```
@tab 重绘优化
```rust
// 让加载指示器旋转时跳过 Flexbox 重布局，并开启指针值平滑随动：
fn animation_paints_only(k: Key) -> bool { k == Key(402) }
```
@tab 绘制回调（关闭 widget-behaviors 时）
```rust
// 默认开启 widget-behaviors 时 gauge 与 spinner 已自完备绘制；
// paint_segmented_arc_gauge 等独立定制仪表或关闭默认特性时在 paint_model 回调：
fn paint_model(_m: &Model, k: Key, props: &StoredProps, canvas: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    match k {
        Key(405) => paint_segmented_arc_gauge(8, 12, 7, 10, "PWR", props, canvas),
        _ => Ok(()),
    }
}
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `GaugeSpec` / `gauge` / `paint_gauge` | `270°` 定点 `sin_cos_q12` 指针仪表 | `min`/`max`/`value`/`ticks`/`diameter`/`label` |
| `meter` / `meter_component` / `paint_meter` | 自完备极简数值条/指示表与绘制函数 | `range` 与 `value`，自动响应单色继承；含声明式组件封装 |
| `radial::{RadialScale, DialFace}` | 可配置角度扫角、主次刻度与指针的圆形仪表基础几何 | 用于定制刻度密度、多弧轨或位图指针仪表 |
| `paint_segmented_arc_gauge` | 分段告警阈值弧形仪表 | 设定 `warn_from`、`danger_from` 与标签文字，自动读取 `canvas.is_monochrome()` |
| `ThemedUi::progress_bar` / `progress_bar` / `ThemedUi::progress_bar_styled` | `0..=100` 百分比进度条 | `progress_bar_styled` 接收 `WidgetPartStyle` 定制局部外观 |
| `ThemedUi::spinner` / `spinner` / `paint_spinner` | 毫秒时间驱动加载圈 | 建议注册 `App::animation_paints_only` 配 `state_motion(MotionState::Value)` |
