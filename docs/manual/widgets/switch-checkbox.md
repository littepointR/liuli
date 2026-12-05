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

页面示例使用 `use liuli_widgets::dsl::*;` 导入控件名。

:::tabs
@tab 页面 DSL
```rust
const CHOICE_ITEMS: &[(Key, TextRef)] = &[
    (Key(30), TextRef::Static("ECO")),
    (Key(31), TextRef::Static("标准")),
];

page! { page SETTINGS(Key(1)) {
    inputs: Fields;
    theme: Theme::DARK;
    Column {
        gap: 6;
        // 1. 原生开关与局部绑定（模型更新 checked 不会触发 toggled）
        Toggle(Key(25)) {
            checked: fast_mode;
            toggled => Msg::ToggleFast;
        }
        // 2. 整行开关、复选框、单选钮与互斥选择器
        ToggleRow {
            row_key: Key(20); label_key: Key(200); toggle_key: Key(21);
            label: TextRef::Static("蜂鸣提示"); checked: model.beep;
        } => |ev| (ev.key == Key(21) && matches!(ev.kind, ActionKind::Activate | ActionKind::Toggle)).then_some(Msg::ToggleBeep);
        CheckboxEnabled(Key(22)) {
            label: TextRef::Static("记住校准参数"); checked: model.remember; enabled: model.unlocked;
            activated => Msg::ToggleRemember;
        }
        Radio(Key(23)) {
            label: TextRef::Static("自动量程"); selected: model.mode == 0;
            activated => Msg::SetMode(0);
        }
        Selector(Key(24)) {
            items: CHOICE_ITEMS; selected: Key(30 + model.preset);
        } => |ev| (ev.kind == ActionKind::Activate && CHOICE_ITEMS.iter().any(|(key, _)| *key == ev.key))
            .then(|| Msg::SetPreset(ev.key.0 - 30));
    }
}}
```
@tab Rust 构建器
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

真实工程实例：[设置页开关行](../../../apps/settings/src/pages/settings.rs) · [独立 Catalog 示例](../../../crates/widgets/examples/catalog.rs) · [单色开关页面](../../../apps/mono-demo/src/pages.rs)

## 接口速查

### 特殊属性与语义约束

- **原生 Toggle 语义**：默认携带 `InputSpec::TOGGLE`，点击或按确认触发 `ActionKind::Toggle`；由模型字段更新 `checked` 时绝不反向派发 `toggled`。静态开关支持局部属性提交，带 `state_motion` 的开关在切换时通过完整提交启动滑块过渡；可用 `ComponentParts::with_toggle` 定制轨道/滑块部件。
- **自绘单双选与互斥权责**：`checkbox`、`inputs::checkbox_enabled` 与 `radio` 在默认 `widget-behaviors` 下自完备绘制；`radio` 与 `selector` 的单选互斥均由应用模型保证（按激活键更新选中项）。`inputs::checkbox_enabled` 在 `enabled: false` 时自动降低对比并跳过焦点环。
- **键区预留**：`toggle_row` 需分别传入行容器 `row_key`、说明标签 `label_key` 与内部开关 `toggle_key`；`selector` 的事件来自选项自身的 `Key`。

### 页面 DSL 语法

```rust
// 原生 Toggle
Toggle(KEY) { checked: armed; toggled => Msg::Toggle; } // 或 output: &ARM_SWITCH;

// 命名参数组合控件
Checkbox(K) { label: TextRef::Static("启用"); checked: flag; }
CheckboxEnabled(K) {
    label: TextRef::Static("锁定"); checked: flag; enabled: can_edit;
}
Radio(K) { label: TextRef::Static("选项"); selected: on; }
Selector(K_GRP) { items: ITEMS; selected: cur_key; } => decode;
```

### 接口与状态速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `ThemedUi::toggle_row` / `toggle` | 声明整行或独立滑动开关 | 响应 `ActionKind::Toggle` 与 `Activate` |
| `checkbox` / `inputs::checkbox_enabled` / `ThemedUi::checkbox` | 声明带文本或带启用受控的复选框 | 默认 `widget-behaviors` 自动绘制；无该特性时在 `paint_model` 调用 `paint_checkbox` |
| `radio` / `paint_radio` | 声明并绘制互斥单选圆钮 | 多选一互斥逻辑由应用层状态保证 |
| `selector` | 声明一组垂直互斥选择按钮 | `(ui, key, items, selected_key, theme)` |
