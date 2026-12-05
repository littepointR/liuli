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
@tab 页面 DSL
```rust
page! { page ANALYTICS(Key(1)) {
    inputs: Fields;
    theme: Theme::DARK;
    Column {
        gap: 6;
        // 挂载带横向拖拽游标的自绘遥测图节点；font 决定坐标轴刻度的测量字号
        Custom(Key(410)) {
            size: (Fill, Px(140));
            fg: theme.text;
            accent: theme.accent;
            font: theme.typography.caption;
            input: InputSpec::SCRUB_X;
            revision: model.chart_rev;
        }
    }
}}

// impl App 内接入游标缓存 TelemetryInteraction、增量数据源隔离与重绘：
page! { interactions(m) {
    sources(Key(410)) => Fields::Samples.source().mask() | Fields::Cursor.source().mask();
    paint(Key(410), props, canvas) => {
        let series = [ChartSeries { name: "T1", color: m.theme.accent, values: &m.samples }];
        let axis = ChartAxisSpec::DEFAULT
            .with_range(0, 100)
            .with_x_labels(&["-30s", "现在"])
            .with_unit("°C")
            .with_caption_font(m.theme.typography.caption);
        let band = ThresholdBand::new(m.theme.danger).with_upper(80).with_lower(15);
        m.telemetry.paint_with_cursor(&series, axis, Some(band), m.cursor, props, canvas)
    };
}}
```
@tab TelemetryInteraction 游标缓存
```rust
// Model: telemetry: TelemetryInteraction::new()（绘时缓存绘图区与字高，避免 on_pointer 重复建表）
fn on_pointer(m: &Model, k: Key, ev: PointerEvent) -> Option<Msg> {
    if k == Key(410) {
        let mut cursor = m.telemetry;
        if cursor.on_pointer(ev) {
            return Some(Msg::SetCursor(cursor.sample_index()));
        }
    }
    None
}

// 若不缓存，也可手动用 telemetry_plot_rect + chart_index_from_x 反算：
let axis = ChartAxisSpec::DEFAULT.with_range(0, 100).with_x_labels(&["-30s", "现在"]).with_unit("°C");
let line_height = m.fonts.small12().line_height();
let plot = telemetry_plot_rect(ev.size, &axis, 1, line_height);
let idx = chart_index_from_x(plot, m.samples.len(), ev.local.x);
```
@tab 多家族图表绘制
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
paint_horizontal_bar_chart_with_font(&items, 100, "%", theme.typography.caption, props, canvas)?;
paint_donut_chart_with_font(&slices, 56, "78%", theme.typography.caption, props, canvas)?;
```
:::

真实工程实例：[Widget Demo 遥测交互缓存](../../../apps/widget-demo/src/showcase/overview.rs) · [仪表盘采样图](../../../apps/settings/src/pages/dashboard.rs)

## 接口速查

### 特殊属性与语义约束

- **游标零重建缓存 (`TelemetryInteraction`)**：遥测图坐标系边界随标签单位与 `ChartAxisSpec::with_caption_font` 变化；通过 `TelemetryInteraction::paint` / `paint_with_cursor` 在绘制阶段同步记录实际绘图区与字体行高，`on_pointer(ev)` 可直接从 `ev.local.x` 映射最近采样下标并在触摸释放外不再重复构造坐标配置。
- **输入角色与增量数据源**：开启触屏游标拖拽需在 `Custom` 上声明 `input: InputSpec::SCRUB_X;`（静态图表保留默认只读即可简化焦点环）；启用 `output-routing` 时配合 `interactions { sources(KEY) => ...; }` 精确限定触发该图表重绘的模型字段，并用 `revision` 通知画布内容已变更。
- **多家族字体与单色策略**：`paint_horizontal_bar_chart_with_font` 与 `paint_donut_chart_with_font` 支持传入自定义说明字号（否则继承 `props.font` 或小字号）；单色模式下自动组合 `StrokeDash`、`SeriesMarker` 与 `FillPattern` 区分系列。

### 页面 DSL 语法

```rust
Custom(Key(410)) {
    size: (Fill, Px(140));
    fg: theme.text; accent: theme.accent; font: theme.typography.caption;
    input: InputSpec::SCRUB_X;
    revision: model.chart_rev;
}
```

### 接口与状态速查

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
