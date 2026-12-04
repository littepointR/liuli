# 遥测与数据图表

:::lead
包含多线遥测、面积图、分组与堆叠柱图、横向排行条及环形图，支持单色纹理自动区分。
:::

:::specs
分类: 数据可视化 | 节点: 1 (自绘节点) | 状态: 外部切片或动画序列 (零堆) | 单色: 虚线加标记与斜纹填充
:::

:::playground wg-chart

## 视觉表现

:::cards
@item 多维图表与上下限报警带 | 图表套件
坐标轴规范自动计算边界或固定量程，支持在背后叠画红色上下限安全域填充带，多系列数据切换还支持平滑过渡插值序列。
@item 1bpp 无色相多系列识别 | 二值策略
单色开关生效后，自动组合实线、虚线、点划线与圆、方、菱形数据标记区分多条折线，柱图与面积区域同步转为斜纹与网格填充。
:::

## 交互方式

:::cards
@item 触控游标吸附读数 | 触摸交互
把手指横向坐标直接映射到采样数组索引，实时显示垂直参考线与各通道瞬时读数，指尖拖动顺滑不触发整表重构。
@item 旋钮历史步进检视 | 旋钮输入
通过旋钮增量逐点前后移动采样游标查阅历史帧快照，静态总览图可关闭可聚焦标识以简化按键跳转路径。
:::

## 接入示例

:::tabs
@tab 声明挂载
```rust
ui.raw().custom(
    Key(410),
    NodeProps::new()
        .size(Length::Fill(1), Length::Px(140))
        .fg(theme.text)
        .accent(theme.accent)
        .font(theme.typography.caption),
)?;
```
@tab 事件响应
```rust
fn on_pointer(m: &Model, k: Key, ev: PointerEvent) -> Option<Msg> {
    if k == Key(410) && matches!(ev.phase, PointerPhase::Down | PointerPhase::Move) {
        let axis = ChartAxisSpec::DEFAULT.with_range(0, 100).with_x_labels(&["-30s", "现在"]).with_unit("°C");
        let line_height = m.fonts.small12().line_height();
        let plot = telemetry_plot_rect(ev.size, &axis, 1, line_height);
        if let Some(idx) = chart_index_from_x(plot, m.samples.len(), ev.local.x) {
            return Some(Msg::Cursor(idx));
        }
    }
    None
}
```
@tab 绘制回调
```rust
let series = [ChartSeries { name: "T1", color: theme.accent, values: &m.samples }];
let axis = ChartAxisSpec::DEFAULT.with_range(0, 100).with_x_labels(&["-30s", "现在"]).with_unit("°C");
let band = ThresholdBand::new(theme.danger).with_upper(80).with_lower(15);
paint_telemetry_chart(&series, axis, Some(band), ChartCursor { sample_index: m.cursor }, props, canvas)?;

// 同家族其它图表函数（单色纹理自动从 WidgetCanvas::is_monochrome 继承）：
paint_area_chart(series[0], axis, props, canvas)?;
paint_multi_line_chart(&series, 0, 100, props, canvas)?;
paint_bar_chart(&series, 0, 100, props, canvas)?;
paint_stacked_bar_chart(&series, 200, props, canvas)?;
paint_horizontal_bar_chart(&items, 100, "%", props, canvas)?;
paint_donut_chart(&slices, 56, "78%", props, canvas)?;
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `paint_telemetry_chart` | 全功能多线、报警带与十字游标图 | 搭配 `ChartSeries` / `ChartAxisSpec` / `ThresholdBand` / `ChartCursor` |
| `paint_area_chart` / `paint_multi_line_chart` | 单序列面积与极简多线走势 | 单色启用 `StrokeDash`、`SeriesMarker` 与 `FillPattern` |
| `paint_bar_chart` / `paint_stacked_bar_chart` | 分组竖柱与堆叠柱状图 | 支持固定量程或总值归一 |
| `paint_horizontal_bar_chart` / `paint_horizontal_bar_chart_with_font` / `paint_donut_chart` / `paint_donut_chart_with_font` | 横向排行条 (`HBarItem`) 与环形图 (`DonutSlice`) | 中心文字可标注总占比或关键读数，`_with_font` 支持自定义说明字号 |
| `AnimatedSeries` / `chart_index_from_x` | 系列平滑插值与触控索引反算 | 无堆运行 |
| `TelemetryInteraction` | 绘制时缓存实际绘图区域与行高并直接处理触控游标 | 无需在 `on_pointer` 中重复构造 `ChartAxisSpec` |
| `telemetry_plot_rect` / `telemetry_plot_rect_with_line_height` | 按绘制使用的字幕行高计算命中区域 | 传入已绑定的 `Small12` 字体的实际行高 |
| `CartesianChart` / `ChartKind` / `ChartGeometry` | 从系列和视口计算折线或柱形图的绘制与命中几何 | 排版和命中共用同一份几何数据 |
| `ChartNavigation` / `ChartReading` | 指针拖动、逐项导航与选中位置的读数 | 读数提供系列、样本与屏幕锚点 |

![线检与遥测折线实拍](../../hardware/widget-data.png)
