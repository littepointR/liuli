# 按钮与角标

:::lead
提供六种语义变体、按压波纹、禁用过滤与告警角标组合。
:::

:::specs
分类: 基础交互 | 节点: 1 (角标组合占 3) | 状态: 零堆 | 单色: 实体反白与加粗虚线框
:::

:::playground wg-button

## 视觉表现

:::cards
@item 语义变体与反馈 | 视觉形态
主按钮、次要按钮、线框、幽灵、危险与表面共六种外观。支持局部注入按压底色、圆角与圆散水波纹，未定制节点不占样式表配额。
@item 1bpp 单色适配 | 高对比策略
单色屏下主按钮自动转为全亮填充配反色文字，危险操作转为两像素加粗边框，禁用态降低对比并跳过焦点游走。
:::

## 交互方式

:::cards
@item 触摸点击与防误触 | 触摸交互
轻点松开后触发激活事件。嵌套在可滚动列表中且手指拖动超过阈值时，自动取消按压态并将手势移交外层滚动视口。
@item 编码器与按键导航 | 焦点输入
在焦点环中切换选中并短按触发确认，长按发出长按事件；极窄单色屏多按钮场景建议使用自动折行容器防止水平挤压。
:::

## 接入示例

:::tabs
@tab 声明挂载
```rust
let mut ui = ThemedUi::new(root, theme);
ui.button(Key(10), TextRef::Static("应用设置"), IconKind::Check, ButtonVariant::Primary)?;
ui.button_enabled(Key(11), TextRef::Static("锁定参数"), IconKind::Lock, ButtonVariant::Outline, model.unlocked)?;
ui.elevated_button(Key(12), TextRef::Static("保存预设"), IconKind::Check, ButtonVariant::Primary, Elevation::Raised)?;

badge_button(
    ui.raw(),
    [Key(20), Key(21), Key(22)],
    TextRef::Static("告警"),
    TextRef::Static("12"),
    theme.danger,
    theme,
)?;
```
@tab 事件响应
```rust
fn on_action(_m: &Model, ev: UiAction) -> Option<Msg> {
    match (ev.key, ev.kind) {
        (Key(10), ActionKind::Activate) => Some(Msg::Apply),
        (Key(21), ActionKind::Activate) => Some(Msg::OpenAlarms),
        (Key(10), ActionKind::LongPress) => Some(Msg::SaveDefault),
        _ => None,
    }
}
```
@tab 局部定制
```rust
let parts = ComponentParts::DEFAULT.with_button(
    WidgetPartStyle::new().with_pressed_bg(rgb8(210, 120, 40)),
);
ui.with_parts(parts, |u| {
    let props = with_ink_ripple(
        NodeProps {
            text: TextRef::Static("急停"),
            icon: IconKind::Warning,
            ..u.theme().button(ButtonVariant::Danger).into()
        },
        u.theme().colors.accent,
        220,
    );
    u.raw().leaf(Key(13), NodeKind::Button, props)
})?;
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `ThemedUi::button` | 渲染标准语义按钮 | `(key, text, icon, ButtonVariant)` |
| `ThemedUi::button_enabled` | 受控启用或禁用按钮 | 禁用后自动跳过键盘与编码器焦点 |
| `ThemedUi::elevated_button` | 带抬升表面与投影的按钮 | `(key, text, icon, ButtonVariant, Elevation)` |
| `ThemedUi::button_props` | 挂载已设置主题或绑定的按钮 | `(key, props)` 返回 `Result<(), BuildError>` |
| `badge_button` | 带计数角标的复合按钮 | 需传入 3 个互不冲突的连续 `Key` |
| `ComponentParts::with_button` | 覆写按压底色、圆角与波纹 | 搭配 `WidgetPartStyle` 与 `with_ink_ripple` |
