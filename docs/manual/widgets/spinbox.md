# 定点小数框

:::lead
零浮点整数微调输入控件，支持逐位十进制精度切换、前后缀单位及微屏精简模式。
:::

:::specs
分类: 数值输入 | 节点: 1 (自绘节点) | 状态: 28 字节 (零堆) | 单色: 一像素分格线配加粗焦点框
:::

:::playground wg-spinbox

## 视觉表现

:::cards
@item 单位前后缀与紧凑隐藏 | 版面适配
支持自定义电压、电流或频率前后缀；在百二十八像素超窄单色屏可隐藏两侧加减按键，仅保留居中数字及当前编辑位数底线。
@item 1bpp 单色清晰分界 | 二值策略
黑白模式下舍弃按钮背景填色，改为一像素锐利竖线切分减号、数值与加号三个区域，活动数字位与外部焦点使用两像素粗框突出。
:::

## 交互方式

:::cards
@item 两侧热区按位步进 | 触摸交互
点击左侧减区或右侧加区，即按当前选中的十进制数位增量调整。触摸命中与绘制是否显示按钮配置必须保持严格一致。
@item 旋钮调值与数位游走 | 旋钮输入
旋转编码器对当前下划线标记的十进制位进行增减，按下确认键或在数字段上左右切换可在个位、十分位与百分位间游走，可选越界回绕。
:::

## 接入示例

页面示例使用 `use liuli_widgets::dsl::*;` 导入控件名。

:::tabs
@tab 页面 DSL
```rust
const SPIN_OUT: Output = output!(
    widget(NodeKind::Custom),
    [ref x = Fields::Voltage.source()],
    LeafUpdate::new().revision(x.revision()).segment(x.active_segment())
);

page! { page POWER(Key(1)) {
    inputs: Fields;
    theme: Theme::DARK;
    Column {
        gap: 6;
        // 方式 A：直接使用 spin_box 构建器 + 局部输出绑定
        SpinBox(Key(100)) {
            state: model.spin; width: Fill;
            output: &SPIN_OUT;
        }

        // 方式 B：用 Control<SpinBoxState> 持有业务键和控件状态
        SpinBox(model.voltage.key()) { state: model.voltage.state; width: Fill; }
    }
}}

// impl App 内通过 interactions 统一路由指针、动作与自绘：
page! { interactions(m) {
    pointer(Key(100), ev) => Some(Msg::SpinPointer(ev));
    action(ev) if ev.key == Key(100) => Some(Msg::SpinAction(ev));
    paint(Key(100), props, canvas) => paint_spin_box(m.spin, props, canvas.state, canvas);
}}
```
@tab Control 封装与 Rust 构建器
```rust
// Model：24.50 V (decimals = 2, step = 10 -> 0.10 V)
let voltage = Control::new(
    Key(100),
    SpinBoxState::new(2450, 0, 3000, 10)
        .with_decimals(2)
        .with_digit_cursor(1)
        .with_suffix(" V")
        .with_buttons(true),
);

voltage.mount(ui.raw(), Length::Fill(1), theme)?;

fn on_action(m: &Model, ev: UiAction) -> Option<Msg> {
    m.voltage.contains_key(ev.key).then_some(Msg::Voltage(InputDispatch::action(ev)))
}
fn on_pointer(m: &Model, k: Key, ev: PointerEvent) -> Option<Msg> {
    m.voltage.contains_key(k).then_some(Msg::Voltage(InputDispatch::pointer(k, ev)))
}
fn update(m: &mut Model, msg: Msg, _: InstantMs) -> Change {
    match msg {
        Msg::Voltage(input) => input.control(&mut m.voltage).finish(),
    }
}
```
@tab 绘制与格式化
```rust
fn paint_model(m: &Model, key: Key, props: &StoredProps, canvas: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    PaintDispatch::new(key, props, canvas)
        .control(&m.voltage)?;
    Ok(())
}

// 纯整数定点格式化（写入调用方栈切片，零堆）：
let mut buf = [0u8; 24];
let s: &str = format_fixed_decimal(2450, 2, "$", " V", &mut buf);
```
:::

真实工程实例：[Widget Demo 定点输入](../../../apps/widget-demo/src/showcase/inputs.rs) · [单色 SpinBox](../../../apps/mono-demo/src/pages.rs)

## 接口速查

### 特殊属性与语义约束

- **定点小数与数位游标**：`SpinBoxState::new(val, min, max, step)` 以纯整数存储读数。`with_decimals(0..=4)` 控制小数位数，`with_digit_cursor(place)` 指定当前旋钮高亮并按 `10^place` 增减的十进制位（`active_segment()` 返回活动游标位供焦框或局部更新使用）。
- **紧凑隐藏与 RTL 对称**：`with_buttons(false)` 在 `128 px` 窄屏隐藏左右加减块，命中热区与绘制布局自动保持一致；`with_rtl(bool)` 自动翻转前后缀和加减按钮方向；`with_wrap(bool)` 开启首尾溢出回绕；`with_prefix` / `with_suffix` 接收静态单位串。
- **`WidgetControl` 打包托管**：使用 `Control::new(key, state)` 配合 `InputDispatch` / `PaintDispatch`，可在不编写虚表的前提下统一完成 `mount`、`set_custom_rev`、输入分发与绘制路由。

### 页面 DSL 语法

```rust
SpinBox(Key(100)) {
    state: model.spin;
    width: Fill;
}
```

### 接口与状态速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `SpinBoxState::new` | 初始化定点值、闭区间与基础步长 | 链式支持 `with_decimals` / `with_digit_cursor` / `with_wrap` / `with_prefix` / `with_suffix` / `with_buttons` / `with_rtl` |
| `WidgetControl` / `Control<S>` | 零虚表有状态控件契约与 `Key` 绑定 | `Control::mount` 自动调用 `view` 并同步 `set_custom_rev` |
| `PaintDispatch` / `InputDispatch` | 单态链式绘制与输入分发器 | 无堆、无 `dyn` 虚表分发，逐项匹配 `Control<S>` |
| `spin_box` / `paint_spin_box` | 声明节点与绘制回调 | 前后缀与按钮显隐直接由 `SpinBoxState` 携带 |
| `format_fixed_decimal` | 零堆栈定点小数格式化 | 写入调用方提供的 `&mut [u8]` 切片 |
