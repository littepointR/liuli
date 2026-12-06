# Slider 圆弧轨道

:::lead
同一个滑块可以沿直线或圆弧调节数值。圆弧默认从左下方顺时针扫过两百七十度，也可以扫满一圈。
:::

:::specs
分类: 基础交互 | 节点: 1 | 状态: 16位整数 (零堆) | 单色: 细圆外框配高对比实弧
:::

:::playground wg-arc-knob

## 视觉表现

:::cards
@item 死区保护弧轨 | 几何结构
默认轨道在正下方留出九十度死区。整环的首尾重合，拖过接缝时停在当前一端，抬手后可重新点选另一端。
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

从 `liuli_widgets` 导入 `SliderTrack`。`Slider` 是原生节点；改变轨道不会改变键、绑定或事件。

本页示例的 GAIN 使用彩虹底轨。启用 `surfaces` 后，给 `Slider` 写 `parts: Slider::parts().track(PartStyle::new().fill(&PartFill::SPECTRUM)).indicator(PartStyle::new().fill(&PartFill::Transparent));` 即可保留完整光谱，只移动手柄。底板、已选段和手柄可以[分别填色](../features/styles-and-themes.md)。

:::tabs
@tab 页面 DSL
```rust
page! { page KNOB(Key(1)) {
    inputs: Fields;
    theme: Theme::DARK;
    Column {
        align: Center;
        Slider(Key(40)) {
            track: SliderTrack::ARC;
            size: (Px(72), Px(72));
            range: 0..=100;
            value: gain;
            step: 5;
            text: "GAIN";
            changed(v) => Msg::SetGain(v);
        }
    }
}}
```
@tab Rust 构建器
```rust
const RING: SliderTrack = SliderTrack::arc(-90, 360);
let props = theme.slider(model.gain)
    .range(0, 100, 5)
    .size(Length::Px(72), Length::Px(72))
    .text(TextRef::Static("GAIN"));
ui.raw().leaf(Key(40), NodeKind::Slider, RING.apply(props))?;
```
:::

真实工程实例：[Widget Demo 旋钮](../../../apps/widget-demo/src/showcase/controls.rs) · [单色旋钮页面](../../../apps/mono-demo/src/pages.rs)

## 接口速查

### 特殊属性与语义约束

- 右侧为 0°，正扫角顺时针。`SliderTrack::arc(start_deg, sweep_deg)` 支持 ±1° 到 ±360°。扫角不足一圈时，缺口内的触点取较近端点；圆心附近忽略角度抖动。
- 默认的 `widget-behaviors` 提供圆弧绘制与触摸行为。`range`、`step` 和可选的末端值与直线滑块一致。

### 页面 DSL 语法

```rust
const RING: SliderTrack = SliderTrack::arc(-90, 360);
// page! 内：
Slider(Key(40)) {
    track: RING; size: (Px(72), Px(72));
    range: 0..=100; step: 5; value: gain;
    changed(v) => Msg::SetGain(v);
}
```

### 接口与状态速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `SliderTrack::LINEAR` / `SliderTrack::ARC` | 水平轨道 / 默认 270° 圆弧 | 省略 `track` 时使用原生水平滑块 |
| `arc_slider_action` | 解算圆弧输入 | `(props, event)` → `Option<ActionKind>` |
| `paint_arc_slider` | 绘制弧轨、手柄与中心文字 | 关闭默认行为时可从原生节点的 `paint_override` 调用 |
| `radial::{RadialScale, DialFace}` | 自定义角刻度、主次刻度线与指针几何 | 适用于自绘仪表盘与旋转指针控件 |
