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

页面示例使用 `use liuli_widgets::dsl::*;` 导入控件名。

:::tabs
@tab 页面 DSL
```rust
const OPTS: &[&str] = &["ST7789", "ILI9341", "SSD1306"];

page! { page PICKERS(Key(1)) {
    inputs: Fields;
    theme: Theme::DARK;
    Column {
        gap: 8;
        // 1. 下拉选择（带退场存在状态时改用 dropdown_with_presence）
        DropdownWithPresence {
            keys: [Key(50), Key(51), Key(52)];
            item_base_key: 1000;
            options: OPTS;
            state: model.dd;
            presence: &model.dd_presence;
        } => |ev| {
            let mut next = model.dd;
            let (ch, picked) = next.on_action(ev, Key(50), Key(51), 1000, OPTS.len());
            (!matches!(ch, Change::Unchanged) || picked.is_some()).then_some(Msg::Dropdown(next, picked))
        };
        // 2. 滚筒选择器 + 局部修订号绑定
        Roller(Key(60)) {
            width: Fill; height: 84; state: model.roller;
            output: &ROLLER_REV;
        }
    }
}}

// impl App 内部接入滚筒触摸拖拽、存在状态动画与自绘：
page! { interactions(m) {
    pointer(Key(60), ev) => Some(Msg::RollerPointer(ev)); // m.roller.on_pointer(ev.size, ev)
    animate(Key(51)) => &mut m.dd_presence;
    paint(Key(60), props, canvas) => paint_roller(m.roller, props, canvas.state, canvas);
}}
```
@tab Rust 构建器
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
@tab 存在状态与绘制
```rust
fn paint_model(m: &Model, key: Key, props: &StoredProps, canvas: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    if key == Key(60) {
        return paint_roller(m.roller, props, canvas.state, canvas);
    }
    Ok(())
}
```
:::

真实工程实例：[Widget Demo 选择器页](../../../apps/widget-demo/src/showcase/inputs.rs) · [LVGL Profile 下拉框](../../../apps/lvgl-widgets/src/pages.rs) · [单色滚筒与下拉](../../../apps/mono-demo/src/pages.rs)

## 接口速查

### 特殊属性与语义约束

- **`dropdown` 键规划与宽度自适应**：`keys` 必须依次传入 `[触发按钮键, 浮层键, 选项列表键]`，且所有选项从 `Key(item_base_key + idx)` 连续编号；触发器窄于 `136 px` 时自动隐藏右端箭头以完整展示文本；列表过长时自动开启内部 `ScrollY`；微视口（`Micro`）下自动降级为内联滚筒而不弹出遮罩；使用 `dropdown_with_presence`（需开启 `interactive-overlays`）可在退场渐变期间立即交出触摸拦截权。
- **`RollerState` 统一滚轮物理**：基于 `wheel` 共享滚轮求解器构造，`new(options, selected, wrap)` 中的 `wrap: bool` 控制首尾循环或边界夹紧；`on_pointer(ev.size, ev)` 处理竖向触摸拖拽与邻行点拨，`handle_action(ev.kind)` 处理编码器/方向键步进；`revision()` 可用于 `LeafUpdate` 驱动局部重绘。

### 页面 DSL 语法

```rust
Dropdown {
    keys: [K_TRIG, K_OV, K_LIST];
    item_base_key: 1000;
    options: OPTS;
    state: model.dd;
} => decoder;

DropdownWithPresence {
    keys: [K_TRIG, K_OV, K_LIST];
    item_base_key: 1000;
    options: OPTS;
    state: model.dd;
    presence: &model.dd_presence;
} => decoder;

Roller(K_ROLLER) {
    width: Fill;
    height: 84;
    state: model.roller;
}
```

### 接口与状态速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `dropdown` / `dropdown_with_presence` | 统一悬浮式可滚动下拉（长列表自动启用 `ScrollY`） | `keys: [trigger, overlay, list]`，微屏自动降级内联滚筒 |
| `DropdownState::on_action` / `DropdownState::on_base_action` | 下拉统一事件解码 | 返回 `(Change, Option<usize>)`，同时响应 `Adjust` 与返回键收起 |
| `RollerState` / `roller` / `paint_roller` | 垂直滚筒状态与绘制 | `.step` / `.handle_action` / `.on_pointer` 支持边界夹紧或首尾循环 |
