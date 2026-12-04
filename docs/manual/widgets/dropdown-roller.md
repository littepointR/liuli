# 下拉与滚筒选择

:::lead
同时覆盖点击展开的锚定浮层下拉框与支持首尾循环的滑动居中放大滚筒。
:::

:::specs
分类: 基础交互 | 节点: 滚筒占 1 / 下拉按选项展开 | 状态: 8 字节 (零堆) | 单色: 实线外框配反白聚焦条
:::

:::playground wg-dropdown-roller

## 视觉表现

:::cards
@item 锚定防裁切浮层 | 浮层定位
标准下拉在文档流内直接展开；锚定下拉浮层不挤压下方排版，触及屏幕上下边缘时自动翻转展开方向，退场支持平滑淡隐。
@item 居中渐变滚筒 | 列表滚动
滚筒中心行突出显示，相邻上下条目逐步弱化；动效开启后按滚动进度连续插值，单色屏自动切换为线框居中高亮条。
:::

下拉按钮按实际分配的宽度显示箭头。按钮窄于 136 像素时，选择值占用整个文字区。分栏扩宽后箭头重新出现。

## 交互方式

:::cards
@item 点击选定与滑滚切项 | 触摸交互
点开下拉选项并选中某行后面板自动闭合；滚筒支持竖直滑动切换，并可开启首尾回绕满足高频串口波特率或音阶循环。
@item 不展开快速步进 | 旋钮按键
物理编码器与键盘聚焦状态可直接步进切选条目，在展开态按返回键安全收起面板并将焦点归还原触发器。
:::

## 接入示例

:::tabs
@tab 声明挂载
```rust
// Model: DropdownState::new(0), RollerState::new(&["115200", "921600", "2000000"], 1, true)
dropdown(
    ui.raw(), [Key(50), Key(51), Key(52)], 1000,
    &["ST7789", "ILI9341", "SSD1306"], model.dd, theme,
)?;

roller(
    ui.raw(), Key(60), Length::Fill(1), 84,
    model.roller, theme,
)?;
```
@tab 事件响应
```rust
fn on_pointer(m: &Model, key: Key, ev: PointerEvent) -> Option<Msg> {
    (key == Key(60)).then_some(Msg::RollerPointer(ev)) // m.roller.on_pointer(ev.size, ev)
}

fn on_action(m: &Model, ev: UiAction) -> Option<Msg> {
    // 统一浮层下拉（传入 [trigger, overlay] = Key(50), Key(51)）：
    // let (ch, picked) = m.dd.on_action(ev, Key(50), Key(51), 1000, 3);
    // Roller 同时支持 m.roller.on_pointer(ev.size, ev) 竖向跟手拖拽与 m.roller.handle_action(ev.kind) 步进
    Some(Msg::Dispatch(ev))
}
```
@tab 绘制与浮层
```rust
fn paint_model(m: &Model, key: Key, props: &StoredProps, canvas: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    if key == Key(60) {
        return paint_roller(m.roller, props, canvas.state, canvas);
    }
    Ok(())
}
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `dropdown` / `dropdown_with_presence` | 统一悬浮式可滚动下拉（长列表自动启用 `ScrollY`） | `keys: [trigger, overlay, list]`，微屏自动降级内联滚筒 |
| `DropdownState::on_action` / `DropdownState::on_base_action` | 下拉统一事件解码 | 返回 `(Change, Option<usize>)`，同时响应 `Adjust` 与返回键收起 |
| `RollerState` / `roller` / `paint_roller` | 垂直滚筒状态与绘制 | `.step` / `.handle_action` 支持边界夹紧或首尾循环 |
