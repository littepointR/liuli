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

:::tabs
@tab 声明挂载
```rust
// Model：24.50 V (decimals = 2, step = 10 -> 0.10 V)
let voltage = SpinBoxState::new(2450, 0, 3000, 10)
    .with_decimals(2)
    .with_digit_cursor(1);

spin_box(ui.raw(), Key(100), model.voltage, Length::Fill(1), theme)?;
```
@tab 事件响应
```rust
fn on_action(m: &Model, ev: UiAction) -> Option<Msg> {
    if ev.key == Key(100) {
        let mut next = m.voltage;
        if next.on_action(ev) { return Some(Msg::Voltage(next)); }
    }
    None
}
fn on_pointer(m: &Model, k: Key, ev: PointerEvent) -> Option<Msg> {
    if k == Key(100) {
        let mut next = m.voltage;
        if next.on_pointer(ev.size, ev, true) { return Some(Msg::Voltage(next)); }
    }
    None
}
```
@tab 绘制回调
```rust
fn paint_model(m: &Model, key: Key, props: &StoredProps, ps: PaintState, canvas: &mut WidgetCanvas<'_>) -> Result<(), BuildError> {
    if key == Key(100) {
        let spec = SpinBoxSpec::DEFAULT.with_prefix("").with_suffix(" V").with_buttons(true);
        return paint_spin_box(m.voltage, spec, props, ps, canvas);
    }
    Ok(())
}
```
:::

## 接口速查

| 接口或类型 | 职责 | 参数与约束 |
|---|---|---|
| `SpinBoxState::new` | 初始化定点值、闭区间与基础步长 | 链式支持 `with_decimals` / `with_digit_cursor` / `with_wrap` |
| `SpinBoxSpec` | 定制前后缀文本与加减按钮显隐 | 提供 `with_prefix` / `with_suffix` / `with_buttons` |
| `spin_box` / `paint_spin_box` | 声明节点与绘制回调 | `on_pointer` 按钮布尔值须与 `SpinBoxSpec` 一致 |
| `format_fixed_decimal` | 零堆栈定点小数格式化 | 写入调用方提供的 `&mut [u8]` 切片 |
