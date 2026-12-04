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

:::tabs
@tab 模型与消息
```rust
struct Model {
    volume: i16,
    kelvin: i16,
    temp_band: Control<RangeSliderState>,
}

fn initial_model() -> Model {
    Model {
        volume: 50,
        kelvin: 4500,
        temp_band: Control::new(Key(11), RangeSliderState::new(20, 80, 0, 100, 10)),
    }
}

enum Msg {
    Volume(i16),
    Kelvin(i16),
    Band(InputDispatch<'static>),
}
```
@tab 声明挂载
```rust
let mut ui = ThemedUi::new(root, theme);
ui.slider_range(Key(10), 0, 100, 5, model.volume)?;
ui.ticked_slider(Key(13), 0..=100, model.volume, 10, 6)?;
// 拖动时附带手柄锚定读数气泡（开启 output-routing 时也可传入 bind!(values, field, "{}%")）：
slider_readout(ui.raw(), Key(14), 0..=100, 1, (model.volume, TextRef::Static("50%")), fonts)?;
model.temp_band.mount(ui.raw(), Length::Fill(1), theme)?;
color_temp_slider(ui.raw(), Key(12), model.kelvin, 2700, 6500, theme)?;
```
@tab 事件响应
```rust
fn on_action(m: &Model, ev: UiAction) -> Option<Msg> {
    match (ev.key, ev.kind) {
        (Key(10) | Key(13), ActionKind::SetValue(v)) => Some(Msg::Volume(v)),
        (Key(12), ActionKind::SetValue(k)) => Some(Msg::Kelvin(k)),
        _ if m.temp_band.contains_key(ev.key) => Some(Msg::Band(InputDispatch::action(ev))),
        _ => None,
    }
}

fn on_pointer(m: &Model, key: Key, ev: PointerEvent) -> Option<Msg> {
    m.temp_band.contains_key(key).then_some(Msg::Band(InputDispatch::pointer(key, ev)))
}

fn update(m: &mut Model, msg: Msg, _: InstantMs) -> Change {
    match msg {
        Msg::Band(input) => return input.control(&mut m.temp_band).finish(),
        Msg::Volume(v) => m.volume = v,
        Msg::Kelvin(k) => m.kelvin = k,
    }
    Change::View
}
```
@tab 绘制回调
```rust
// ui.ticked_slider 在默认 widget-behaviors 下已自完备绘制；此处仅绘制自定义 RangeSlider 节点
fn paint_model(m: &Model, key: Key, p: &StoredProps, c: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    PaintDispatch::new(key, p, c).control(&m.temp_band)?;
    Ok(())
}
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `ThemedUi::slider_range` / `slider` | 标准闭区间连续滑块 | 上下限倒置或步长非正时返回 `BuildError::InvalidRange`；`slider` 接受 `impl WidgetValue<i16>` |
| `slider_readout` / `WidgetValue` / `Binding` / `bind!` | 带浮动读数气泡的滑块与字段绑定契约 | 传入 `(value, text)` 字面元组或 `bind!(values, field, fmt)` |
| `number_editor` / `numeric_control` | 数值微调框及加减步进组合控件 | 接受 `impl WidgetValue<i16>`，支持 `output-routing` 局部更新 |
| `ticked_slider` / `paint_ticked_slider` | 内置等分刻度的滑块 | 自完备行为自动叠画刻度，`paint_ticked_slider` 也可在自定义覆盖中复用 |
| `RangeSliderState` / `range_slider` | 双游标区间滑块与状态 | `active_thumb` 为 0 时编辑低端，为 1 时编辑高端，`paint_range_slider` 绘图 |
| `color_temp_slider` / `paint_color_temp_slider` / `paint_color_temp_slider_with_caption` | 开尔文色温调节条 | 例如传入 `2700..=6500` 区间；`_with_caption` 可指定读数字号 |
| `ActionKind::SetValue` / `Adjust` | 滑块绝对赋值与步进动作 | 横向拖拽与编码器增量共用一套协议 |
