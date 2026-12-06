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

页面示例使用 `use liuli_widgets::dsl::*;` 导入控件名。

:::tabs
@tab 页面 DSL
```rust
page! { page PANEL(Key(1)) {
    inputs: Fields;
    theme: Theme::DARK;
    Column {
        gap: 6;
        // 1. 原生按钮：省略 input 时声明 long_pressed 会自动启用长按标志
        Button(Key(10)) {
            text: "应用设置";
            icon: IconKind::Check;
            variant: Primary;
            activated => Msg::Apply;
            long_pressed => Msg::SaveDefault;
        }
        // 2. 动态禁用态与字段插值
        Button(Key(11)) {
            text: "次数 {count}";
            variant: Outline;
            enabled: model.unlocked;
            activated => Msg::Run;
        }
        // 3. 告警角标复合按钮（占用 [20, 21, 22]，点击事件目标为中间按键 Key(21)）
        BadgeButton {
            keys: [Key(20), Key(21), Key(22)];
            label: TextRef::Static("告警");
            badge_text: TextRef::Static("12");
            badge_bg: theme.danger;
        } => |ev| (ev.key == Key(21) && ev.kind == ActionKind::Activate).then_some(Msg::OpenAlarms);
    }
}}
```
@tab Rust 构建器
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
@tab 局部定制与波纹
```rust
let parts = ui.theme().parts.merge(Button::parts().background(
    PartStyle::new().on(VisualState::PRESSED, PartStyle::new().solid(rgb8(210, 120, 40)))
));
ui.with_theme(Theme { parts, ..ui.theme() }, |u| {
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

真实工程实例：[设备模板按钮](../../../templates/device-ui/src/lib.rs) · [设置页按钮](../../../apps/settings/src/pages/settings.rs) · [Widget Demo 控件页](../../../apps/widget-demo/src/showcase/controls.rs)

## 接口速查

### 特殊属性与语义约束

- **默认输入角色**：原生 `Button` 默认携带 `InputSpec::TRIGGER`（点击、键盘/旋钮确认均可激活）。未显式覆盖 `input:` 时，声明 `long_pressed`、`swiped_left`/`swiped_right` 或 `toggled` 会自动补齐相应手势标志；`enabled: false` 自动跳过焦点环并屏蔽按压。
- **专有属性**：`variant`（`Surface`/`Primary`/`Secondary`/`Outline`/`Ghost`/`Danger`，切换变体或禁用态会刷新主题预设解析）、`checked`（切换/选中态外观）、`icon`（27 类 `IconKind`）、`text`（支持 `"{field}"` 局部订阅，不可声明 `changed(v)`）、`max_lines` / `wrap` / `ellipsis` / `fit_font` / `font` / `text_align`、`fg` / `palette`、`focus_ring: (color, style)`、`press_feedback`、`parts`（可注入 `PartStyle::painter` 替换图标画法）。
- **复合按钮键规划**：`badge_button` 必须提供 3 个互不冲突的 `keys: [容器键, 按钮键, 角标键]`，用户触发的 `ActionKind::Activate` 来自 `keys[1]`。

### 页面 DSL 语法

```rust
// 原生 Button 完整属性
Button(KEY) {
    text: "确定";          // 或 "{field:>3}" 局部订阅 / TextRef 表达式
    variant: Primary;      // 简写枚举，也支持 ButtonVariant::...
    icon: IconKind::Check;
    checked: is_selected;
    enabled: can_click;
    focusable: true;
    clickable: true;
    activated => Msg::Confirm;
    long_pressed => Msg::Options;
}

// 命名参数复合组件（theme 省略时继承当前页面主题）
BadgeButton {
    keys: [K_ROW, K_BTN, K_BADGE];
    label: TextRef::Static("告警");
    badge_text: TextRef::Static("3");
    badge_bg: theme.danger;
} => |ev| (ev.key == K_BTN && ev.kind == ActionKind::Activate).then_some(Msg::Open);
```

### 接口与状态速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `ThemedUi::button` | 渲染标准语义按钮 | `(key, text, icon, ButtonVariant)` |
| `ThemedUi::button_enabled` | 受控启用或禁用按钮 | 禁用后自动跳过键盘与编码器焦点 |
| `ThemedUi::elevated_button` | 带抬升表面与投影的按钮 | `(key, text, icon, ButtonVariant, Elevation)` |
| `ThemedUi::button_props` | 挂载已设置主题或绑定的按钮 | `(key, props)` 返回 `Result<(), BuildError>` |
| `badge_button` | 带计数角标的复合按钮 | 需传入 3 个互不冲突的连续 `Key`；支持 `BadgeButton { ... }` |
| `Button::parts` / `IconPainter` | 覆写按压底色、圆角、波纹或自定义图标画法 | 搭配 `PartStyle::painter`与 `with_ink_ripple` |
