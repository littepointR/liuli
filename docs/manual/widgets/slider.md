# 滑块与区间控制

:::lead
覆盖连续滑块、物理刻度尺滑块、双端阈值范围滑块与冷暖色温控制条。
:::

:::specs
分类: 基础交互 | 节点: 1 | 状态: 16位有符号整数 (零堆) | 单色: 空心外框与斜纹区间带
:::

:::playground wg-slider

## 视觉表现

:::cards
@item 四类连续轨道 | 外观形态
连续滑块展示圆角主轨；刻度滑块经由绘制覆写叠加等分标尺；区间滑块严格维持下限不超过上限；色温条自动呈现暖橙至冷白过渡。
@item 1bpp 单色适配 | 二值策略
黑白屏幕上未选轨道退化为一像素空心框，有效区间中段采用高对比实体白条配左右分型游标，色温条转为带高低极标的明暗对比带。
:::

## 交互方式

:::cards
@item 横向锁轴拖拽 | 触摸交互
首次横向滑动超过手势阈值即锁定水平轴拖拽，避免误触发外层竖直列表滚动；区间滑块自动吸附距离手指最近的低值或高值游标。
@item 旋钮增量与句柄切换 | 键盘输入
通过增量动作直接按步长微调数值；按下激活可在区间滑块的下限与上限手柄之间切换，长按方向键四百毫秒后按八十毫秒连发步进。
:::

## 接入示例

`Slider` 默认沿横轴取值。设置 `track: SliderTrack::ARC;` 即切换为[圆弧轨道](arc-knob.md)，仍使用相同的 `range`、`step`、`value` 和 `changed(v)`。

页面示例使用 `use liuli_widgets::dsl::*;` 导入控件名。

要设置底板、轨道、已选段或手柄，请参见[部件填充对照表](../features/styles-and-themes.md)。同一份沿轨道渐变可用于直线和圆弧。

:::tabs
@tab 页面 DSL
```rust
page! { page SLIDERS(Key(1)) {
    inputs: Fields;
    theme: Theme::DARK;
    Column {
        gap: 8;
        // 1. 原生 Slider + 内联字段订阅与变化事件
        Slider(Key(10)) {
            range: 0..=100; step: 5; value: volume;
            changed(v) => Msg::Volume(v);
            adjusted(d) => Msg::Volume((volume + d * 5).clamp(0, 100));
        }
        // 2. 物理刻度尺、手势冒泡读数、双向区间及色温条
        TickedSlider(Key(13)) {
            range: 0..=100; value: model.volume; step: 10; ticks: 6;
            changed(v) => Msg::Volume(v);
        }
        SliderReadout(Key(14)) {
            range: 0..=100; step: 1;
            reading: liuli_widgets::bind!(values, Fields::Volume, "{}%");
            fonts: model.measurer();
        }
        RangeSlider(Key(11)) {
            state: *model.temp_band.state(); width: Fill;
            output: &RANGE_OUT;
        }
        ColorTempSlider(Key(12)) {
            kelvin: model.kelvin; min_k: 2700; max_k: 6500;
        }
    }
}}
```
@tab 模型与局部更新
```rust
struct Model {
    volume: i16,
    kelvin: i16,
    temp_band: Control<RangeSliderState>,
}

output_sources! {
    struct Fields for Model {
        Volume: i16 => volume,
        Band: [RangeSliderState] => temp_band @ |c| c.state().revision(),
    }
}
const RANGE_OUT: Output = output!(
    widget(NodeKind::Custom),
    [ref x = Fields::Band.source()],
    LeafUpdate::new().revision(x.state().revision()).segment(Some(x.state().active_segment()))
);
```
@tab Rust 构建器与绘制
```rust
let mut ui = ThemedUi::new(root, theme);
ui.slider_range(Key(10), 0, 100, 5, model.volume)?;
ui.ticked_slider(Key(13), 0..=100, model.volume, 10, 6)?;
slider_readout(ui.raw(), Key(14), 0..=100, 1, (model.volume, TextRef::Static("50%")), fonts)?;
model.temp_band.mount(ui.raw(), Length::Fill(1), theme)?;
color_temp_slider(ui.raw(), Key(12), model.kelvin, 2700, 6500, theme)?;

// ui.ticked_slider 与 color_temp_slider 在默认 widget-behaviors 下自完备绘制；
// RangeSlider 节点通过 interactions 或 paint_model 分发：
fn paint_model(m: &Model, key: Key, p: &StoredProps, c: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    PaintDispatch::new(key, p, c).control(&m.temp_band)?;
    Ok(())
}
```
:::

真实工程实例：[设备模板滑块](../../../templates/device-ui/src/lib.rs) · [LVGL Profile 浮动读数](../../../apps/lvgl-widgets/src/pages.rs) · [Widget Demo 区间滑块](../../../apps/widget-demo/src/showcase/inputs.rs)

## 接口速查

### 特殊属性与语义约束

- **原生 `Slider` 边界与交互**：默认 `focusable: true`、`range: 0..=100`、`step: 1` 及水平锁轴手势（`PointerCaptureMode::LinearX` / `InputSpec::LINEAR_X`）。若 `min > max` 或 `step <= 0` 在建树或运行期报错 `BuildError::InvalidRange`；模型下发 `value:` 时自动夹紧至区间且不触发 `changed(v)`，仅用户调节派发 `SetValue(v)` / `Adjust(d)`。通过 `ComponentParts::with_slider` 可定制轨道及游标半径/配色。
- **`slider_readout` 联动契约**：由 `#[page_widget(ThemedUi)]` 发布并受 `widget-behaviors` 门控，同一个 `reading` 参数（字面元组 `(value, text)` 或 `bind!(values, field, fmt)`）同时驱动滑块位置与手柄上方浮动读数气泡，须传入 `fonts: &dyn TextMeasurer` 以测算气泡宽高。
- **双端区间与色温条**：`RangeSliderState` 强制维持 `low <= high`（`active_segment()` 返回当前 `0`/`1` 活动游标，`with_rtl(bool)` 支持右向左翻转，`RangeSliderParts` 提供轨道与双游标共享几何）；`color_temp_slider` 将 `[min_k, max_k]` 映射为开尔文色温过渡（`paint_color_temp_slider_with_caption` 支持自定义读数字号）。

### 页面 DSL 语法

```rust
Slider(KEY) { range: 0..=100; step: 5; value: volume; changed(v) => Msg::Volume(v); }
TickedSlider(K) { range: 0..=100; value: v; step: 10; ticks: 5; }
SliderReadout(K) { range: 0..=100; step: 1; reading: r; fonts: f; }
NumberEditor(K) { range: 0..=100; value: v; step: 1; }
RangeSlider(K) { state: range_state; width: Fill; }
ColorTempSlider(K) { kelvin: k; min_k: 2700; max_k: 6500; }
```

### 接口与状态速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `ThemedUi::slider_range` / `slider` | 标准闭区间连续滑块 | 上下限倒置或步长非正时返回 `BuildError::InvalidRange`；`slider` 接受 `impl WidgetValue<i16>` |
| `slider_readout` / `WidgetValue` / `Binding` / `bind!` | 带浮动读数气泡的滑块与字段绑定契约 | 传入 `(value, text)` 字面元组或 `bind!(values, field, fmt)` |
| `number_editor` / `numeric_control` | 数值微调框及加减步进组合控件 | 接受 `impl WidgetValue<i16>`，支持 `output-routing` 局部更新 |
| `ticked_slider` / `paint_ticked_slider` | 内置等分刻度的滑块 | 自完备行为自动叠画刻度，`paint_ticked_slider` 也可在自定义覆盖中复用 |
| `RangeSliderState` / `RangeSliderParts` / `range_slider` | 双游标区间滑块、部件几何与状态 | `active_thumb` 为 `0`/`1`，`paint_range_slider` 绘图，支持 `with_rtl` |
| `color_temp_slider` / `paint_color_temp_slider` / `paint_color_temp_slider_with_caption` | 开尔文色温调节条 | 例如传入 `2700..=6500` 区间；`_with_caption` 可指定读数字号 |
| `ActionKind::SetValue` / `Adjust` | 滑块绝对赋值与步进动作 | 横向拖拽与编码器增量共用一套协议 |
