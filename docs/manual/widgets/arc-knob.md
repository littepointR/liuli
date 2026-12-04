# 弧形旋钮

:::lead
带九十度底部对称死区的两百七十度旋钮，全整数定点解算触控角度与编码器步进。
:::

:::specs
分类: 基础交互 | 节点: 1 | 状态: 16位整数 (零堆) | 单色: 细圆外框配高对比实弧
:::

:::playground wg-arc-knob

## 视觉表现

:::cards
@item 死区保护弧轨 | 几何结构
有效弧轨跨度两百七十度，正下方保留九十度对称隔离区。满值与零值不首尾相连，防止指尖滑过底端中心时发生剧烈跳变。
@item 1bpp 单色适配 | 清晰度降级
彩屏以柔和底环衬托亮色值弧；单色 OLED 与墨水屏自动切换为一像素精准圆环轮廓与高对比实心亮弧段。
:::

## 交互方式

:::cards
@item 全整数角坐标解算 | 触摸交互
触控期间自动采样指针相对于旋钮圆心的角度，经定点反正切量化为离散步进值，无任何浮点运算开销。
@item 同向旋钮增量 | 旋钮输入
物理编码器与键盘方向键直接按设定步长增减数值，焦点激活时外围完整环绕焦点指示框，支持按住连发调节。
:::

## 接入示例

:::tabs
@tab 声明挂载
```rust
arc_knob(
    ui.raw(),
    Key(40),
    72,          // 控件直径 (px)
    0..=100,     // 合法闭区间
    model.gain,  // 当前数值
    5,           // 量化步长
    TextRef::Static("GAIN"),
    theme,
)?;
```
@tab 事件响应
```rust
// 默认开启 widget-behaviors 时，arc_knob 自动解算触摸角度并派发 SetValue；
// 关闭默认特性时可通过 on_pointer + arc_knob_from_pointer 手动换算。
fn on_action(m: &Model, ev: UiAction) -> Option<Msg> {
    match (ev.key, ev.kind) {
        (Key(40), ActionKind::SetValue(v)) => Some(Msg::SetGain(v)),
        (Key(40), ActionKind::Adjust(s))   => Some(Msg::SetGain(m.gain + s * 5)),
        _ => None,
    }
}
```
@tab 绘制回调（关闭 widget-behaviors 时）
```rust
// 默认 widget-behaviors 已自动绘制；仅关闭默认特性时在 paint_model 回调：
fn paint_model(_m: &Model, key: Key, props: &StoredProps, canvas: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    if key == Key(40) {
        return paint_arc_knob(props, canvas.state, canvas);
    }
    Ok(())
}
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `arc_knob` | 声明弧形旋钮自定义节点 | `(ui, key, diameter, range, value, step, label, theme)` |
| `arc_knob_from_pointer` | 指针位置转量化数值 | `(ev, min, max, step)` -> 对齐步长的 `i16` |
| `paint_arc_knob` | 绘制弧轨、刻度与中心读数 | 默认 `widget-behaviors` 自动绘制；关闭时需在 `App::paint_model` 中回调 |
| `radial::{RadialScale, DialFace}` | 自定义角刻度、主次刻度线与指针几何 | 适用于自绘仪表盘与旋转指针控件 |
