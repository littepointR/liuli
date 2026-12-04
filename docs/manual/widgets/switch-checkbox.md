# 开关与选择控件

:::lead
包含滑动开关、整行开关、复选框、单选圆钮与互斥选择组，覆盖布尔与枚举配置。
:::

:::specs
分类: 基础交互 | 节点: 1 至 3 | 状态: 布尔或索引 (零堆) | 单色: 实心块与锐利外环
:::

:::playground wg-switch-checkbox

## 视觉表现

:::cards
@item 开关行与自绘选项 | 布局结构
整行开关把文字说明与带平滑过渡的滑动开关合为一体；复选框与单选钮以自绘节点紧贴标签排列，适配置密配置清单与多栏表单。
@item 1bpp 单色适配 | 二值区分
单色屏舍弃弱灰度混合，开启状态直接以全亮方块或两像素加粗圆环配实心内核区隔，强光反射屏幕下依然一目了然。
:::

## 交互方式

:::cards
@item 整行加宽触摸热区 | 触摸交互
整行开关将点击范围延伸至整条列表行；复选框与单选钮把命中区域覆盖到文本标签右端，小尺寸屏幕也能稳定单指点中。
@item 单按直翻布尔态 | 旋钮输入
焦点落于开关或复选框时，无需先进入二级编辑态，按下确认键直接翻转状态并保持原焦点不丢失；互斥选项由应用控制仅一项选中。
:::

## 接入示例

:::tabs
@tab 声明挂载
```rust
let mut ui = ThemedUi::new(root, theme);
ui.toggle_row(Key(20), Key(200), Key(21), TextRef::Static("蜂鸣提示"), model.beep)?;
ui.toggle(Key(25), model.fast_mode)?;
checkbox(ui.raw(), Key(22), TextRef::Static("记住校准参数"), model.remember, theme)?;
radio(ui.raw(), Key(23), TextRef::Static("自动量程"), model.mode == 0, theme)?;
selector(
    ui.raw(),
    Key(24),
    &[(Key(30), TextRef::Static("ECO")), (Key(31), TextRef::Static("标准"))],
    Key(30 + model.preset),
    theme,
)?;
```
@tab 事件响应
```rust
fn on_action(_m: &Model, ev: UiAction) -> Option<Msg> {
    match (ev.key, ev.kind) {
        (Key(21), ActionKind::Activate | ActionKind::Toggle) => Some(Msg::ToggleBeep),
        (Key(22), ActionKind::Activate) => Some(Msg::ToggleRemember),
        (Key(23), ActionKind::Activate) => Some(Msg::SetMode(0)),
        (Key(30) | Key(31), ActionKind::Activate) => Some(Msg::SetPreset(ev.key.0 - 30)),
        _ => None,
    }
}
```
@tab 绘制回调（关闭 widget-behaviors 时）
```rust
// 默认开启 widget-behaviors 时 checkbox / radio 已自完备绘制；
// 若通过 default-features = false 关闭默认特性，则在 paint_model 中显式回调：
fn paint_model(_m: &Model, key: Key, props: &StoredProps, canvas: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    let state = canvas.state;
    match key {
        Key(22) => paint_checkbox(props, state, canvas),
        Key(23) => paint_radio(props, state, canvas),
        _ => Ok(()),
    }
}
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `ThemedUi::toggle_row` / `toggle` | 声明整行或独立滑动开关 | 响应 `ActionKind::Toggle` 与 `Activate` |
| `checkbox` / `ThemedUi::checkbox` | 声明带文本的复选框 | 默认 `widget-behaviors` 自动绘制；无该特性时在 `paint_model` 调用 `paint_checkbox` |
| `radio` / `paint_radio` | 声明并绘制互斥单选圆钮 | 多选一互斥逻辑由应用层状态保证 |
| `selector` | 声明一组垂直互斥选择按钮 | `(ui, key, items, selected_key, theme)` |
